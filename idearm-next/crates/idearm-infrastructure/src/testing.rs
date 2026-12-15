//! Fixtures shared by the unit tests of this crate.

use std::fs;
use std::path::{Path, PathBuf};
use std::time::Duration;

use idearm_domain::build::ProcessRequest;

/// A folder of its own under the system temporary directory, removed when dropped.
pub(crate) struct TempDir(tempfile::TempDir);

impl TempDir {
    pub(crate) fn new() -> Self {
        Self(tempfile::Builder::new().prefix("idearm-test-").tempdir().unwrap())
    }

    pub(crate) fn path(&self) -> &Path {
        self.0.path()
    }

    /// The path of an entry given relative to this folder, with forward slashes.
    pub(crate) fn file(&self, relative: &str) -> PathBuf {
        relative
            .split('/')
            .fold(self.path().to_path_buf(), |path, segment| path.join(segment))
    }

    /// Writes a file, creating its folders; an existing file is replaced.
    pub(crate) fn write(&self, relative: &str, content: impl AsRef<[u8]>) -> PathBuf {
        let file = self.file(relative);
        fs::create_dir_all(file.parent().unwrap()).unwrap();
        fs::write(&file, content).unwrap();
        file
    }

    pub(crate) fn create_dir(&self, relative: &str) -> PathBuf {
        let folder = self.file(relative);
        fs::create_dir_all(&folder).unwrap();
        folder
    }
}

/// A request that runs a line of the system shell.
pub(crate) fn shell(line: &str, timeout: Duration) -> ProcessRequest {
    let command = if cfg!(windows) {
        ["cmd", "/c", line]
    } else {
        ["sh", "-c", line]
    };
    ProcessRequest::isolated(command.map(str::to_string).to_vec(), None, timeout).unwrap()
}
