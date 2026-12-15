//! Path and text helpers shared by the use cases that read the project tree.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

/// `base` extended by a project-relative path, whichever separator it was written with.
pub(crate) fn resolve(base: &Path, relative: &str) -> PathBuf {
    let mut path = base.to_path_buf();
    path.extend(relative.split(['/', '\\']).filter(|segment| !segment.is_empty()));
    path
}

/// The path of `file` below `root`, spelled with forward slashes as project files spell paths.
pub(crate) fn relative_slashed(root: &Path, file: &Path) -> Option<String> {
    let relative = file.strip_prefix(root).ok()?;
    Some(
        relative
            .components()
            .map(|part| part.as_os_str().to_string_lossy())
            .collect::<Vec<_>>()
            .join("/"),
    )
}

/// Whether the path is a regular file itself, not a link to one.
pub(crate) fn is_regular_file(path: &Path) -> bool {
    fs::symlink_metadata(path).is_ok_and(|metadata| metadata.is_file())
}

/// Whether the path is a folder itself, not a link to one.
pub(crate) fn is_directory(path: &Path) -> bool {
    fs::symlink_metadata(path).is_ok_and(|metadata| metadata.is_dir())
}

/// Every regular file under `root`, at most `max_depth` levels down (a file
/// directly in `root` is at level 1). Links are neither followed nor listed, and
/// each folder is read in name order so results do not depend on the file system.
pub(crate) fn walk_files(root: &Path, max_depth: usize) -> io::Result<Vec<PathBuf>> {
    fn visit(folder: &Path, depth: usize, max_depth: usize, files: &mut Vec<PathBuf>) -> io::Result<()> {
        let mut entries = fs::read_dir(folder)?.collect::<io::Result<Vec<_>>>()?;
        entries.sort_by_key(|entry| entry.file_name());
        for entry in entries {
            let kind = entry.file_type()?;
            if kind.is_file() {
                files.push(entry.path());
            } else if kind.is_dir() && depth < max_depth {
                visit(&entry.path(), depth + 1, max_depth, files)?;
            }
        }
        Ok(())
    }

    let mut files = Vec::new();
    if max_depth > 0 {
        visit(root, 1, max_depth, &mut files)?;
    }
    Ok(files)
}

/// A source file as text. DOS sources are usually CP437; reading each byte as one
/// character never rejects a byte, and only ASCII directives matter to callers.
pub(crate) fn read_source(file: &Path) -> io::Result<String> {
    Ok(fs::read(file)?.into_iter().map(char::from).collect())
}

/// The lines of a source, whichever line ending it uses.
pub(crate) fn lines(source: &str) -> impl Iterator<Item = &str> {
    source
        .split('\n')
        .flat_map(|line| line.strip_suffix('\r').unwrap_or(line).split('\r'))
}

/// Windows and DOS both match names without regard to case.
pub(crate) fn fold(path: &str) -> String {
    path.replace('\\', "/").trim().to_uppercase()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::TempDir;

    #[test]
    fn splits_lines_on_every_line_ending() {
        assert_eq!(lines("a\r\nb\nc\rd").collect::<Vec<_>>(), ["a", "b", "c", "d"]);
        assert_eq!(lines("a\n\nb\n").collect::<Vec<_>>(), ["a", "", "b", ""]);
    }

    #[test]
    fn walks_regular_files_in_name_order_down_to_the_given_depth() {
        let root = TempDir::new("walk");
        root.write("b.asm", "");
        root.write("a/one.asm", "");
        root.write("a/deep/two.asm", "");
        let names = |depth| -> Vec<String> {
            walk_files(root.path(), depth)
                .unwrap()
                .iter()
                .map(|file| relative_slashed(root.path(), file).unwrap())
                .collect()
        };
        assert_eq!(names(16), ["a/deep/two.asm", "a/one.asm", "b.asm"]);
        assert_eq!(names(2), ["a/one.asm", "b.asm"]);
        assert_eq!(names(1), ["b.asm"]);
    }

    #[test]
    fn resolves_relative_paths_written_with_either_separator() {
        let base = Path::new("project");
        assert_eq!(
            resolve(base, "src/lib\\io.asm"),
            base.join("src").join("lib").join("io.asm")
        );
    }
}
