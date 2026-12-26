//! Packaging a project for distribution.

use std::path::PathBuf;

/// Outcome of packaging a project for standalone distribution.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DistResult {
    pub dist_directory: PathBuf,
    pub main_executable: PathBuf,
    /// The script that starts the program in its emulator, when one was written.
    pub launcher_script: Option<PathBuf>,
    pub packaged_files: Vec<PathBuf>,
    pub warnings: Vec<String>,
}
