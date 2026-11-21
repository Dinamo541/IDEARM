//! IDEARM use cases. Each one orchestrates the domain through its ports, which the
//! caller supplies; the project tree is the only thing read directly, to expand
//! source patterns, follow INCLUDEs and judge whether a build is up to date.

mod breakpoints;
mod build;
mod clean;
mod create;
mod debug_project;
mod entry_selection;
mod fresh_build;
mod glob;
mod import;
mod include_resolver;
mod package;
mod paths;
mod program_start;
mod project_files;
pub mod recent_items;
mod run;
mod source_set;
mod tasks;
#[cfg(test)]
mod testing;

pub use breakpoints::ManageBreakpoints;
pub use build::{BuildEvent, BuildProject, BuildResult};
pub use clean::CleanProject;
pub use create::{CreateProject, ProjectOptions};
pub use debug_project::{DebugProject, DebugResult};
pub use entry_selection::{builds_only_the_entry, choose_entry};
pub use import::{ImportProject, ImportRequest};
pub use package::PackageProject;
pub use project_files::ManageProjectFiles;
pub use run::{RunEvent, RunEventSink, RunProject, RunResult};
pub use tasks::{TaskHandle, TaskManager};
