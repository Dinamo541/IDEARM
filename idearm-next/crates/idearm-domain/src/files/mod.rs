//! Names, paths and text of the files in a project.

pub mod entry_names;
pub mod file_names;
pub mod text_decoding;

use std::path::{Component, Path, PathBuf};

/// The path made absolute against the current directory, with `.` and `..`
/// resolved by name only: nothing on disk is consulted, so links are not followed
/// and the path does not have to exist.
pub fn absolute_normalized(path: &Path) -> PathBuf {
    let absolute = std::path::absolute(path).unwrap_or_else(|_| path.to_path_buf());
    let mut normalized = PathBuf::new();
    for component in absolute.components() {
        match component {
            Component::CurDir => {}
            Component::ParentDir => {
                normalized.pop();
            }
            other => normalized.push(other.as_os_str()),
        }
    }
    normalized
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dots_are_resolved_without_touching_the_disk() {
        let base = absolute_normalized(Path::new("project"));
        assert!(base.is_absolute());
        assert_eq!(
            absolute_normalized(&Path::new("project").join("src").join("..").join(".")),
            base
        );
        assert_eq!(
            absolute_normalized(&base.join("src").join("..").join("main.asm")),
            base.join("main.asm")
        );
    }
}
