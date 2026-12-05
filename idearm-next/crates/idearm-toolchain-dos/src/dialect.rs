//! The three DOSBox dialects proven in Phase 0 and S7: they share the batch
//! protocol, but not their switches, their isolation or whether a build can run
//! without a window.
//!
//! - DOSBox-X has a silent mode.
//! - DOSBox 0.74-3 has none, but builds without any window when SDL is given its
//!   "dummy" video driver (S7); its `-noconsole` switch exists only on Windows.
//! - Staging crashes with the dummy driver (S7), so its builds show a window.

use std::path::Path;

use idearm_domain::CodedError;
use idearm_domain::execution::dosbox;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum DosBoxDialect {
    DosBoxX,
    Staging,
    Classic,
}

impl DosBoxDialect {
    pub const ALL: [DosBoxDialect; 3] = [DosBoxDialect::DosBoxX, DosBoxDialect::Staging, DosBoxDialect::Classic];

    /// The `[autoexec]` line that forbids MOUNT, IMGMOUNT and BOOT for the rest of
    /// the session, so a program cannot reach a host folder; verified in all three
    /// dialects (S7). It must come after the IDE's own mounts.
    pub const SECURE_MODE: &'static str = "config -securemode";

    pub fn for_id(id: &str) -> Result<Self, CodedError> {
        match id.to_lowercase().as_str() {
            dosbox::X | "dosboxx" => Ok(Self::DosBoxX),
            dosbox::STAGING | "staging" => Ok(Self::Staging),
            dosbox::CLASSIC | "dosbox074" | dosbox::AUTO => Ok(Self::Classic),
            _ => Err(
                CodedError::new("environment.unsupported", format!("Unknown DOSBox dialect: {id}"))
                    .with_arguments([id]),
            ),
        }
    }

    /// The registry role of this dialect.
    pub fn id(self) -> &'static str {
        match self {
            Self::DosBoxX => dosbox::X,
            Self::Staging => dosbox::STAGING,
            Self::Classic => dosbox::CLASSIC,
        }
    }

    pub fn read_only_mounts(self) -> bool {
        matches!(self, Self::DosBoxX | Self::Staging)
    }

    /// Whether a build session runs without showing any window.
    pub fn invisible_build(self) -> bool {
        matches!(self, Self::DosBoxX | Self::Classic)
    }

    /// Environment variables a build session needs, such as the SDL dummy driver
    /// that hides 0.74-3's window.
    pub fn build_environment(self) -> Vec<(String, String)> {
        match self {
            Self::Classic => vec![
                ("SDL_VIDEODRIVER".to_string(), "dummy".to_string()),
                ("SDL_AUDIODRIVER".to_string(), "dummy".to_string()),
            ],
            _ => Vec::new(),
        }
    }

    /// A headless build session that exits when its batch ends.
    pub fn command(self, executable: &Path, configuration: &Path) -> Vec<String> {
        let options: &[&str] = match self {
            Self::DosBoxX => &["-silent", "-exit", "-fastlaunch"],
            Self::Staging => &["-noprimaryconf", "-nolocal", "-exit"],
            Self::Classic => &["-exit"],
        };
        let mut command = Self::with_options(executable, options);
        // 0.74-3 opens a second "status" console window on Windows unless told not to; the switch exists only there.
        if self == Self::Classic && cfg!(windows) {
            command.push("-noconsole".to_string());
        }
        Self::with_configuration(command, configuration)
    }

    /// A session the user sees and uses: the program's run, or a debugger. 0.74-3 keeps its status
    /// console here, next to its window, so the emulator's own messages can be read (ADR-002).
    pub fn session_command(self, executable: &Path, configuration: &Path) -> Vec<String> {
        let options: &[&str] = match self {
            Self::DosBoxX => &["-fastlaunch"],
            Self::Staging => &["-noprimaryconf", "-nolocal"],
            Self::Classic => &[],
        };
        Self::with_configuration(Self::with_options(executable, options), configuration)
    }

    fn with_options(executable: &Path, options: &[&str]) -> Vec<String> {
        let mut command = vec![executable.to_string_lossy().into_owned()];
        command.extend(options.iter().map(|option| option.to_string()));
        command
    }

    fn with_configuration(mut command: Vec<String>, configuration: &Path) -> Vec<String> {
        command.push("-conf".to_string());
        command.push(configuration.to_string_lossy().into_owned());
        command
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_classic_dialect_hides_its_window_only_through_sdl() {
        assert!(DosBoxDialect::Classic.invisible_build());
        let environment = DosBoxDialect::Classic.build_environment();
        assert!(environment.contains(&("SDL_VIDEODRIVER".to_string(), "dummy".to_string())));
        assert!(DosBoxDialect::DosBoxX.build_environment().is_empty());
        assert!(
            !DosBoxDialect::Staging.invisible_build(),
            "Staging crashes with the dummy driver (S7)"
        );
    }

    #[test]
    fn a_dialect_is_found_by_any_of_its_names() {
        assert_eq!(DosBoxDialect::for_id("DOSBox-X").unwrap(), DosBoxDialect::DosBoxX);
        assert_eq!(DosBoxDialect::for_id("staging").unwrap(), DosBoxDialect::Staging);
        assert_eq!(DosBoxDialect::for_id("dosbox").unwrap(), DosBoxDialect::Classic);
        assert_eq!(
            DosBoxDialect::for_id("qemu").unwrap_err().code,
            "environment.unsupported"
        );
        for dialect in DosBoxDialect::ALL {
            assert_eq!(DosBoxDialect::for_id(dialect.id()).unwrap(), dialect);
        }
    }

    #[test]
    fn a_build_exits_on_its_own_and_a_session_does_not() {
        let build = DosBoxDialect::DosBoxX.command(Path::new("dosbox-x"), Path::new("build.conf"));
        assert_eq!(
            build,
            ["dosbox-x", "-silent", "-exit", "-fastlaunch", "-conf", "build.conf"]
        );
        let session = DosBoxDialect::Staging.session_command(Path::new("dosbox"), Path::new("run.conf"));
        assert_eq!(session, ["dosbox", "-noprimaryconf", "-nolocal", "-conf", "run.conf"]);
        let classic = DosBoxDialect::Classic.command(Path::new("dosbox"), Path::new("build.conf"));
        assert_eq!(classic.contains(&"-noconsole".to_string()), cfg!(windows));
    }

    #[test]
    fn a_classic_session_keeps_its_status_console() {
        let session = DosBoxDialect::Classic.session_command(Path::new("dosbox"), Path::new("run.conf"));
        assert_eq!(
            session,
            ["dosbox", "-conf", "run.conf"],
            "The owner reads the emulator's messages there"
        );
    }
}
