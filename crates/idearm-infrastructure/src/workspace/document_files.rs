//! The editor's documents on the local disk.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use idearm_domain::CodedError;
use idearm_domain::port::DocumentFiles;

#[derive(Debug, Default)]
pub struct LocalDocumentFiles;

impl LocalDocumentFiles {
    pub fn new() -> Self {
        Self
    }
}

fn failure(code: &str, file: &Path, cause: io::Error) -> CodedError {
    let shown = file.to_string_lossy();
    CodedError::new(code, format!("{shown}: {cause}")).with_arguments([shown.into_owned(), cause.to_string()])
}

/// The real path of what exists, and under it the part of the path that does not exist yet, as given.
fn real_path(path: &Path) -> io::Result<PathBuf> {
    match fs::canonicalize(path) {
        Err(missing) if missing.kind() == io::ErrorKind::NotFound => match (path.parent(), path.file_name()) {
            (Some(parent), Some(name)) => Ok(real_path(parent)?.join(name)),
            _ => Err(missing),
        },
        resolved => resolved,
    }
}

impl DocumentFiles for LocalDocumentFiles {
    fn resolve(&self, file: &Path) -> Result<PathBuf, CodedError> {
        real_path(file).map_err(|cause| failure("file.resolve.failed", file, cause))
    }

    fn exists(&self, file: &Path) -> bool {
        // Anything but "not found" means something is there, even if it cannot be looked at.
        !matches!(fs::metadata(file), Err(cause) if cause.kind() == io::ErrorKind::NotFound)
    }

    fn read(&self, file: &Path) -> Result<Vec<u8>, CodedError> {
        // A file that is gone has a code of its own: the editor marks its tab instead of reporting a failure.
        fs::read(file).map_err(|cause| match cause.kind() {
            io::ErrorKind::NotFound => failure("file.read.missing", file, cause),
            _ => failure("file.read.failed", file, cause),
        })
    }

    fn write(&self, file: &Path, bytes: &[u8]) -> Result<(), CodedError> {
        fs::write(file, bytes).map_err(|cause| failure("file.write.failed", file, cause))
    }
}

#[cfg(test)]
mod tests {
    use std::process::{Command, Stdio};

    use super::*;
    use crate::testing::TempDir;

    #[test]
    fn writes_a_new_file_and_reads_it_back() {
        let temp = TempDir::new();
        let file = temp.file("notes.asm");
        let files = LocalDocumentFiles::new();
        assert!(!files.exists(&file));

        files.write(&file, b"mov ax, 1\n").unwrap();

        assert!(files.exists(&file));
        assert_eq!(files.read(&file).unwrap(), b"mov ax, 1\n");
    }

    #[test]
    fn a_missing_file_fails_with_a_code_and_its_path() {
        let temp = TempDir::new();
        let file = temp.file("missing.asm");

        let failure = LocalDocumentFiles::new().read(&file).unwrap_err();

        assert_eq!(failure.code, "file.read.missing");
        assert_eq!(failure.arguments[0], file.to_string_lossy());
    }

    #[test]
    fn a_file_that_does_not_exist_yet_resolves_under_the_real_path_of_its_folder() {
        let temp = TempDir::new();
        temp.create_dir("src");
        let files = LocalDocumentFiles::new();
        let root = files.resolve(temp.path()).unwrap();

        assert_eq!(
            files.resolve(&temp.file("src/new.asm")).unwrap(),
            root.join("src").join("new.asm")
        );
        assert_eq!(
            files.resolve(&temp.file("not/yet/new.asm")).unwrap(),
            root.join("not").join("yet").join("new.asm")
        );
    }

    /// Windows finds a file under any letter case; the resolved path is the one spelling the disk has.
    #[cfg(windows)]
    #[test]
    fn paths_that_differ_in_letter_case_resolve_to_the_same_path() {
        let temp = TempDir::new();
        let file = temp.write("Src/Main.asm", "nop\n");
        let files = LocalDocumentFiles::new();
        let shouted = PathBuf::from(file.to_string_lossy().to_uppercase());
        let whispered = PathBuf::from(file.to_string_lossy().to_lowercase());

        let resolved = files.resolve(&shouted).unwrap();

        assert_eq!(resolved, files.resolve(&whispered).unwrap());
        assert!(resolved.ends_with("Src/Main.asm"), "{}", resolved.display());
        assert!(
            resolved.starts_with(
                files
                    .resolve(&PathBuf::from(temp.path().to_string_lossy().to_lowercase()))
                    .unwrap()
            )
        );
    }

    /// A folder that is a link to `target`: a junction on Windows, which needs no privilege, a symbolic
    /// link elsewhere. `false` when this machine cannot make one.
    fn link_folder(link: &Path, target: &Path) -> bool {
        #[cfg(windows)]
        let made = Command::new("cmd")
            .args(["/c", "mklink", "/J"])
            .arg(link)
            .arg(target)
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()
            .is_ok_and(|status| status.success());
        #[cfg(not(windows))]
        let made = std::os::unix::fs::symlink(target, link).is_ok();
        made && fs::symlink_metadata(link).is_ok()
    }

    #[test]
    fn a_link_resolves_to_where_it_points() {
        let temp = TempDir::new();
        let outside = temp.create_dir("outside");
        temp.write("outside/secret.txt", "secret");
        temp.create_dir("project");
        if !link_folder(&temp.file("project/shared"), &outside) {
            eprintln!("skipped: this machine cannot create a folder link");
            return;
        }
        let files = LocalDocumentFiles::new();
        let project = files.resolve(&temp.file("project")).unwrap();

        let existing = files.resolve(&temp.file("project/shared/secret.txt")).unwrap();
        let new = files.resolve(&temp.file("project/shared/new.asm")).unwrap();

        assert!(!existing.starts_with(&project), "{}", existing.display());
        assert!(!new.starts_with(&project), "{}", new.display());
        assert_eq!(existing, files.resolve(&temp.file("outside/secret.txt")).unwrap());
    }
}
