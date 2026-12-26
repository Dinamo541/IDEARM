//! File-system helpers shared by staging, runs and debug sessions.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

use idearm_domain::{CodedError, DomainError};

/// What can stop a staged operation: a broken rule, which is reported as it is,
/// or the file system, which the caller wraps in its own failure code.
#[derive(Debug)]
pub(crate) enum Failure {
    Io(io::Error),
    Coded(CodedError),
}

impl Failure {
    /// The rule that was broken, or `code` with the file-system message after `context`.
    pub(crate) fn into_coded(self, code: &str, context: &str) -> CodedError {
        match self {
            Failure::Coded(error) => error,
            Failure::Io(error) => {
                let message = error.to_string();
                CodedError::new(code, format!("{context}: {message}")).with_arguments([message])
            }
        }
    }
}

impl From<io::Error> for Failure {
    fn from(error: io::Error) -> Self {
        Failure::Io(error)
    }
}

impl From<CodedError> for Failure {
    fn from(error: CodedError) -> Self {
        Failure::Coded(error)
    }
}

impl From<DomainError> for Failure {
    fn from(error: DomainError) -> Self {
        Failure::Io(io::Error::other(error.0))
    }
}

/// The lines of a tool's output, whatever line ending it used; a `\r\n` yields
/// an empty line in between, which no diagnostic pattern matches.
pub(crate) fn lines(output: &str) -> impl Iterator<Item = &str> {
    output.split(['\r', '\n'])
}

/// A slash- or backslash-separated logical path under `root`, with `.` and `..`
/// resolved by name only.
pub(crate) fn resolve(root: &Path, logical: &str) -> PathBuf {
    let mut path = root.to_path_buf();
    for segment in logical.split(['/', '\\']) {
        match segment {
            "" | "." => {}
            ".." => {
                path.pop();
            }
            name => path.push(name),
        }
    }
    path
}

/// Whether the path is a regular file itself, not a link to one.
pub(crate) fn is_regular_file(path: &Path) -> bool {
    fs::symlink_metadata(path).is_ok_and(|metadata| metadata.is_file())
}

/// Whether the path is a folder itself, not a link to one.
pub(crate) fn is_directory(path: &Path) -> bool {
    fs::symlink_metadata(path).is_ok_and(|metadata| metadata.is_dir())
}

/// Copies a file to a place that must still be free.
pub(crate) fn copy_new(source: &Path, target: &Path) -> io::Result<()> {
    if fs::symlink_metadata(target).is_ok() {
        return Err(io::Error::new(
            io::ErrorKind::AlreadyExists,
            format!("{} already exists", target.display()),
        ));
    }
    fs::copy(source, target).map(|_| ())
}

/// Every regular file under a folder; links are neither followed nor listed.
pub(crate) fn walk_files(directory: &Path) -> io::Result<Vec<PathBuf>> {
    let mut files = Vec::new();
    let mut pending = vec![directory.to_path_buf()];
    while let Some(folder) = pending.pop() {
        for entry in fs::read_dir(&folder)? {
            let path = entry?.path();
            let metadata = fs::symlink_metadata(&path)?;
            if metadata.is_dir() {
                pending.push(path);
            } else if metadata.is_file() {
                files.push(path);
            }
        }
    }
    Ok(files)
}

/// Creates a folder with a new name under `parent`. The name is made of the
/// prefix and hexadecimal digits, so it never stops DOSBox from mounting it.
pub(crate) fn unique_directory(parent: &Path, prefix: &str) -> io::Result<PathBuf> {
    static COUNTER: AtomicU64 = AtomicU64::new(0);
    loop {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |elapsed| elapsed.subsec_nanos());
        let count = COUNTER.fetch_add(1, Ordering::Relaxed);
        let directory = parent.join(format!("{prefix}{:x}{nanos:08x}{count:x}", std::process::id()));
        match fs::create_dir(&directory) {
            Ok(()) => return Ok(directory),
            Err(error) if error.kind() == io::ErrorKind::AlreadyExists => {}
            Err(error) => return Err(error),
        }
    }
}

/// Removes a session folder; what cannot be removed is left for the next sweep.
pub(crate) fn delete_quietly(directory: &Path) {
    let _ = fs::remove_dir_all(directory);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn logical_paths_resolve_by_name() {
        let root = Path::new("project");
        assert_eq!(resolve(root, "src/main.asm"), root.join("src").join("main.asm"));
        assert_eq!(resolve(root, "src\\..\\main.asm"), root.join("main.asm"));
        assert!(!resolve(root, "../other").starts_with(root));
    }

    #[test]
    fn a_copy_never_replaces_a_file() {
        let folder = tempfile::tempdir().unwrap();
        let first = folder.path().join("a.txt");
        fs::write(&first, "a").unwrap();
        let second = folder.path().join("b.txt");
        copy_new(&first, &second).unwrap();
        assert_eq!(
            copy_new(&first, &second).unwrap_err().kind(),
            io::ErrorKind::AlreadyExists
        );
    }

    #[test]
    fn new_folders_never_share_a_name() {
        let folder = tempfile::tempdir().unwrap();
        let first = unique_directory(folder.path(), "S").unwrap();
        let second = unique_directory(folder.path(), "S").unwrap();
        assert_ne!(first, second);
        assert!(first.is_dir() && second.is_dir());
    }
}
