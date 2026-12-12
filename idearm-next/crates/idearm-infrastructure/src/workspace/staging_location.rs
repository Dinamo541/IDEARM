//! Where the IDE keeps its disposable build and run folders.
//!
//! DOSBox mounts them, so they need an ASCII path without spaces
//! (`dosbox::is_mountable`). The obvious place, the user's local application data,
//! fails that rule for a Windows account such as "Juan Perez" or "José". The first
//! usable candidate wins:
//!
//! 1. `IDEARM_STAGING_DIR`, when the user sets it (used as given);
//! 2. Windows: `%LOCALAPPDATA%\IDEARM\staging`, then its 8.3 short name, then
//!    `%ProgramData%\IDEARM\staging`, then `%SystemDrive%\IDEARM\staging`;
//! 3. other systems: `$XDG_CACHE_HOME/idearm/staging` (or
//!    `~/.cache/idearm/staging`), then `/tmp/idearm-<user>/staging`, private to
//!    the user.
//!
//! When none is mountable the first candidate is returned: native builds still
//! work there, and a DOS build reports why it cannot.

use std::collections::HashMap;
use std::env;
use std::fs;
use std::path::{Path, PathBuf};

use idearm_domain::execution::dosbox::is_mountable;
use idearm_domain::port::StagingLocation;

use super::short_paths;

pub const OVERRIDE: &str = "IDEARM_STAGING_DIR";

/// The machine facts the choice depends on, so tests can describe any machine.
struct Host<'a> {
    environment: HashMap<String, String>,
    windows: bool,
    home: PathBuf,
    temp: PathBuf,
    user: String,
    short_name: &'a dyn Fn(&Path) -> Option<String>,
    usable: &'a dyn Fn(&Path) -> bool,
}

/// The staging location of this machine, resolved each time it is asked.
#[derive(Debug, Clone, Copy, Default)]
pub struct SystemStagingLocation;

impl StagingLocation for SystemStagingLocation {
    fn root(&self) -> PathBuf {
        resolve()
    }
}

/// The staging root for this machine.
pub fn resolve() -> PathBuf {
    let environment: HashMap<String, String> = env::vars_os()
        .filter_map(|(name, value)| Some((name.into_string().ok()?, value.into_string().ok()?)))
        .collect();
    let user = ["USERNAME", "USER"]
        .iter()
        .find_map(|name| environment.get(*name).cloned());
    resolve_on(&Host {
        environment,
        windows: cfg!(windows),
        home: env::home_dir().unwrap_or_else(|| PathBuf::from(".")),
        temp: env::temp_dir(),
        user: user.unwrap_or_else(|| "user".into()),
        short_name: &short_paths::short_name,
        usable: &prepare,
    })
}

fn resolve_on(host: &Host) -> PathBuf {
    if let Some(custom) = host.variable(OVERRIDE) {
        return PathBuf::from(custom);
    }
    let candidates = if host.windows {
        windows_candidates(host)
    } else {
        unix_candidates(host)
    };
    for candidate in &candidates {
        if is_mountable(&candidate.to_string_lossy()) && (host.usable)(candidate) {
            return candidate.clone();
        }
        // A long Windows path may still have an ASCII short name that DOSBox can mount.
        if host.windows
            && (host.usable)(candidate)
            && let Some(short) = (host.short_name)(candidate).filter(|short| is_mountable(short))
        {
            return PathBuf::from(short);
        }
    }
    candidates
        .into_iter()
        .next()
        .unwrap_or_else(|| host.temp.join("idearm-staging"))
}

impl Host<'_> {
    /// A variable that is set to something, without surrounding whitespace.
    fn variable(&self, name: &str) -> Option<&str> {
        self.environment
            .get(name)
            .map(|value| value.trim())
            .filter(|value| !value.is_empty())
    }
}

fn windows_candidates(host: &Host) -> Vec<PathBuf> {
    let mut candidates = Vec::new();
    for base in ["LOCALAPPDATA", "ProgramData"] {
        if let Some(base) = host.variable(base) {
            candidates.push(Path::new(base).join("IDEARM").join("staging"));
        }
    }
    if let Some(drive) = host.variable("SystemDrive") {
        candidates.push(PathBuf::from(format!("{drive}\\")).join("IDEARM").join("staging"));
    }
    candidates.push(host.temp.join("idearm-staging"));
    candidates
}

fn unix_candidates(host: &Host) -> Vec<PathBuf> {
    let cache = match host.variable("XDG_CACHE_HOME") {
        Some(cache) => PathBuf::from(cache),
        None => host.home.join(".cache"),
    };
    let user: String = host
        .user
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '_' || c == '-' {
                c
            } else {
                '_'
            }
        })
        .collect();
    let user = if user.trim().is_empty() { "user" } else { &user };
    vec![
        cache.join("idearm").join("staging"),
        Path::new("/tmp").join(format!("idearm-{user}")).join("staging"),
    ]
}

/// Creates the folder (private to the user where the file system supports it) and checks it is writable.
fn prepare(folder: &Path) -> bool {
    let is_folder = |folder: &Path| fs::symlink_metadata(folder).is_ok_and(|metadata| metadata.is_dir());
    if !is_folder(folder) {
        if fs::create_dir_all(folder).is_err() {
            return false;
        }
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            if fs::set_permissions(folder, fs::Permissions::from_mode(0o700)).is_err() {
                return false;
            }
        }
    }
    is_folder(folder) && tempfile::tempfile_in(folder).is_ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn no_short_names(_path: &Path) -> Option<String> {
        None
    }

    fn windows<'a>(environment: &[(&str, &str)], short_name: &'a dyn Fn(&Path) -> Option<String>) -> Host<'a> {
        Host {
            environment: environment
                .iter()
                .map(|(name, value)| (name.to_string(), value.to_string()))
                .collect(),
            windows: true,
            home: PathBuf::from("C:\\Users\\x"),
            temp: PathBuf::from("C:\\Temp"),
            user: "x".into(),
            short_name,
            usable: &|_| true,
        }
    }

    fn linux(home: &str, user: &str) -> Host<'static> {
        Host {
            environment: HashMap::new(),
            windows: false,
            home: PathBuf::from(home),
            temp: PathBuf::from("/tmp"),
            user: user.into(),
            short_name: &no_short_names,
            usable: &|_| true,
        }
    }

    #[test]
    fn an_ascii_user_folder_is_used_as_is() {
        let host = windows(
            &[
                ("LOCALAPPDATA", "C:\\Users\\domin\\AppData\\Local"),
                ("ProgramData", "C:\\ProgramData"),
            ],
            &no_short_names,
        );
        assert_eq!(
            resolve_on(&host),
            Path::new("C:\\Users\\domin\\AppData\\Local")
                .join("IDEARM")
                .join("staging")
        );
    }

    #[test]
    fn a_user_folder_with_a_space_falls_back_to_its_short_name() {
        let short_name = |_: &Path| Some("C:\\Users\\JUANPE~1\\AppData\\Local\\IDEARM\\staging".to_string());
        let host = windows(
            &[
                ("LOCALAPPDATA", "C:\\Users\\Juan Perez\\AppData\\Local"),
                ("ProgramData", "C:\\ProgramData"),
            ],
            &short_name,
        );
        assert_eq!(
            resolve_on(&host),
            Path::new("C:\\Users\\JUANPE~1\\AppData\\Local\\IDEARM\\staging")
        );
    }

    #[test]
    fn an_accented_user_folder_without_short_names_uses_program_data() {
        let host = windows(
            &[
                ("LOCALAPPDATA", "C:\\Users\\Jos\u{e9}\\AppData\\Local"),
                ("ProgramData", "C:\\ProgramData"),
                ("SystemDrive", "C:"),
            ],
            &no_short_names,
        );
        assert_eq!(
            resolve_on(&host),
            Path::new("C:\\ProgramData").join("IDEARM").join("staging")
        );
    }

    #[test]
    fn the_system_drive_is_the_last_windows_choice() {
        let host = windows(
            &[
                ("LOCALAPPDATA", "C:\\Users\\Jos\u{e9}\\AppData\\Local"),
                ("ProgramData", "C:\\Datos del programa"),
                ("SystemDrive", "C:"),
            ],
            &no_short_names,
        );
        assert_eq!(resolve_on(&host), Path::new("C:\\").join("IDEARM").join("staging"));
    }

    #[test]
    fn the_user_can_choose_the_folder() {
        let host = windows(
            &[
                ("IDEARM_STAGING_DIR", "D:\\stage"),
                ("LOCALAPPDATA", "C:\\Users\\domin\\AppData\\Local"),
            ],
            &no_short_names,
        );
        assert_eq!(resolve_on(&host), Path::new("D:\\stage"));
    }

    #[test]
    fn linux_uses_the_cache_folder() {
        assert_eq!(
            resolve_on(&linux("/home/ana", "ana")),
            Path::new("/home/ana").join(".cache/idearm/staging")
        );
    }

    #[test]
    fn an_accented_linux_home_falls_back_to_a_private_temporary_folder() {
        let host = linux("/home/jos\u{e9}", "jos\u{e9}");
        assert_eq!(resolve_on(&host), Path::new("/tmp").join("idearm-jos_").join("staging"));
    }
}
