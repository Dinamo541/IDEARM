//! IDEARM use cases. Each one orchestrates the domain through its ports, which the
//! caller supplies; the project tree is the only thing read directly, to expand
//! source patterns, follow INCLUDEs, lint the sources and judge whether a build is up
//! to date. The editor and knowledge queries sit on top of `idearm-language`.

mod breakpoints;
mod build;
mod classify;
mod clean;
mod compatibility;
mod create;
mod debug_project;
mod documents;
pub mod editor;
mod entry_selection;
mod fresh_build;
mod glob;
mod implicit_project;
mod import;
mod include_resolver;
pub mod knowledge;
mod lint_project;
mod package;
mod paths;
mod program_start;
mod project_files;
mod project_setup;
mod properties;
pub mod recent_items;
mod run;
mod source_set;
mod tasks;
#[cfg(test)]
mod testing;

pub use breakpoints::ManageBreakpoints;
pub use build::{BuildEvent, BuildProject, BuildResult};
pub use classify::{Candidate, Classification, Confidence, Reason, SourceClassifier};
pub use clean::CleanProject;
pub use compatibility::compatibility_context;
pub use create::{CreateProject, DEFAULT_TARGET_PROFILE, FolderSetup, ProjectOptions, dialog_target_profile};
pub use debug_project::{DebugProject, DebugResult};
pub use documents::ManageDocuments;
pub use entry_selection::{builds_only_the_entry, choose_entry};
pub use implicit_project::{ImplicitProject, ImplicitProjects, PreparedProject};
pub use import::{ImportProject, ImportRequest};
pub use lint_project::LintProject;
pub use package::PackageProject;
pub use project_files::{ManageProjectFiles, sources_after_rename};
pub use project_setup::{DebuggerOption, FolderSurvey, ProjectSetup, TargetOptions, ToolchainOption};
pub use properties::{EditProjectProperties, ProjectProperties};
pub use run::{RunEvent, RunEventSink, RunProject, RunResult};
pub use tasks::{TaskHandle, TaskManager};
