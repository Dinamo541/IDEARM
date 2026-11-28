//! The project tree on disk: generated folders, the explorer's view, packaging
//! and the place disposable build and run folders live in.

mod build_workspace;
mod dist_packager;
mod document_files;
mod dos_dist_packager;
mod project_files;
mod recycle_bin;
mod source_mirror;
pub(crate) mod safe_paths;
pub(crate) mod short_paths;
pub mod staging_location;
mod watcher;

pub use build_workspace::FileBuildWorkspace;
pub use dist_packager::NativeDistPackager;
pub use document_files::LocalDocumentFiles;
pub use dos_dist_packager::DosDistPackager;
pub use project_files::LocalProjectFiles;
pub use source_mirror::FileSourceMirror;
