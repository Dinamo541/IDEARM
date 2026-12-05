//! Boundary checks shared by the generated-file operations. Links and junctions
//! are never followed.

use std::fs;
use std::io;
use std::path::{Component, Path, PathBuf};

use idearm_domain::files::absolute_normalized;

use crate::failure::reason;

/// The project root as an absolute path, checked to be a real folder.
pub(crate) fn root(root: &Path) -> io::Result<PathBuf> {
    let absolute = absolute_normalized(root);
    inspect(&absolute)?;
    if !fs::symlink_metadata(&absolute)?.is_dir() {
        return Err(reason(format!("project.root.notDirectory: {}", absolute.display())));
    }
    Ok(absolute)
}

/// A slash- or backslash-separated relative path resolved under `root`; it may not leave it.
pub(crate) fn relative(root: &Path, relative: &str) -> io::Result<PathBuf> {
    let normalized = relative.replace('\\', "/");
    let path = Path::new(&normalized);
    let rooted = path
        .components()
        .any(|part| matches!(part, Component::Prefix(_) | Component::RootDir));
    let segments: Vec<&str> = normalized.split('/').filter(|segment| !segment.is_empty()).collect();
    if rooted || segments.is_empty() || relative.trim().is_empty() {
        return Err(reason(format!("path.invalid: {relative}")));
    }
    if segments.iter().any(|segment| *segment == ".." || *segment == ".") {
        return Err(reason(format!("path.traversal: {relative}")));
    }
    Ok(segments
        .iter()
        .fold(root.to_path_buf(), |resolved, segment| resolved.join(segment)))
}

/// Fails unless the path exists, is a plain file or folder, and is reached without a link.
pub(crate) fn inspect(path: &Path) -> io::Result<()> {
    let kind = fs::symlink_metadata(path)?.file_type();
    if kind.is_symlink() || !(kind.is_file() || kind.is_dir()) || !is_link_free(path)? {
        return Err(reason(format!("path.link.disallowed: {}", path.display())));
    }
    Ok(())
}

/// Whether no folder on the way to `path` is a link or junction. Names are never
/// compared, so the Windows 8.3 short name of a staging folder chosen for a user
/// name with spaces or accents is not mistaken for a link.
pub(crate) fn is_link_free(path: &Path) -> io::Result<bool> {
    let mut current = PathBuf::new();
    for part in absolute_normalized(path).components() {
        current.push(part.as_os_str());
        if matches!(part, Component::Normal(_)) && fs::symlink_metadata(&current)?.file_type().is_symlink() {
            return Ok(false);
        }
    }
    Ok(true)
}

/// Inspects `root` and every existing entry between it and `path`.
pub(crate) fn inspect_ancestors(root: &Path, path: &Path) -> io::Result<()> {
    let below = path
        .strip_prefix(root)
        .map_err(|_| reason(format!("path.outsideProject: {}", path.display())))?;
    inspect(root)?;
    let mut current = root.to_path_buf();
    for segment in below.components() {
        current.push(segment.as_os_str());
        if fs::symlink_metadata(&current).is_ok() {
            inspect(&current)?;
        }
    }
    Ok(())
}

#[cfg(all(test, windows))]
mod tests {
    use std::process::{Command, Stdio};

    use super::*;
    use crate::testing::TempDir;
    use crate::workspace::short_paths;

    /// A user folder such as "José Pérez" is reached through its short name, which DOSBox can mount.
    #[test]
    fn a_short_name_is_not_a_link() {
        let temp = TempDir::new();
        let long_folder = temp.create_dir("Jos\u{e9} P\u{e9}rez/staging");
        let out = temp.create_dir("Jos\u{e9} P\u{e9}rez/staging/out");
        let Some(short_name) = short_paths::short_name(&long_folder).filter(|name| Path::new(name) != long_folder)
        else {
            eprintln!("skipped: 8.3 names are disabled on this volume");
            return;
        };
        let short_folder = PathBuf::from(short_name);

        inspect(&short_folder.join("out")).unwrap();
        inspect_ancestors(&short_folder, &short_folder.join("out")).unwrap();
        assert!(out.is_dir());
    }

    #[test]
    fn a_junction_on_the_way_is_still_refused() {
        let temp = TempDir::new();
        let target = temp.create_dir("target/out");
        let junction = temp.file("junction");
        let created = Command::new("cmd")
            .args(["/c", "mklink", "/J"])
            .arg(&junction)
            .arg(target.parent().unwrap())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status();
        if !matches!(created, Ok(status) if status.success()) || fs::symlink_metadata(&junction).is_err() {
            eprintln!("skipped: mklink /J is not available");
            return;
        }

        let failure = inspect(&junction.join("out")).unwrap_err();
        assert!(failure.to_string().starts_with("path.link.disallowed"), "{failure}");
        // The junction is removed without touching the folder it points to.
        fs::remove_dir(&junction).unwrap();
    }
}
