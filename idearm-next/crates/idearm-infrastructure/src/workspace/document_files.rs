//! The editor's documents on the local disk.

use std::fs;
use std::io;
use std::path::Path;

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

impl DocumentFiles for LocalDocumentFiles {
    fn read(&self, file: &Path) -> Result<Vec<u8>, CodedError> {
        fs::read(file).map_err(|cause| failure("file.read.failed", file, cause))
    }

    fn write(&self, file: &Path, bytes: &[u8]) -> Result<(), CodedError> {
        fs::write(file, bytes).map_err(|cause| failure("file.write.failed", file, cause))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::TempDir;

    #[test]
    fn writes_a_new_file_and_reads_it_back() {
        let temp = TempDir::new();
        let file = temp.file("notes.asm");
        let files = LocalDocumentFiles::new();

        files.write(&file, b"mov ax, 1\n").unwrap();

        assert_eq!(files.read(&file).unwrap(), b"mov ax, 1\n");
    }

    #[test]
    fn a_missing_file_fails_with_a_code_and_its_path() {
        let temp = TempDir::new();
        let file = temp.file("missing.asm");

        let failure = LocalDocumentFiles::new().read(&file).unwrap_err();

        assert_eq!(failure.code, "file.read.failed");
        assert_eq!(failure.arguments[0], file.to_string_lossy());
    }
}
