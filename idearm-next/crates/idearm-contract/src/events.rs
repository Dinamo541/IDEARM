//! Events the backend emits while a task runs.
//!
//! Each channel carries a [`TaskEvent`] whose `event` is the enum named beside the channel.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::{BuildResult, Diagnostic, ExitInfo, RegisterState, TaskId};

/// Carries [`BuildEvent`].
pub const BUILD_EVENT: &str = "build-event";
/// Carries [`RunEvent`].
pub const RUN_EVENT: &str = "run-event";
/// Carries [`DebugEvent`].
pub const DEBUG_EVENT: &str = "debug-event";

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct TaskEvent<E> {
    pub task: TaskId,
    pub event: E,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", rename_all_fields = "camelCase", tag = "type")]
#[ts(export)]
pub enum BuildEvent {
    Started { project_root: String, configuration: String },
    Output { text: String },
    DiagnosticsPublished { diagnostics: Vec<Diagnostic> },
    Finished { result: BuildResult },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", rename_all_fields = "camelCase", tag = "type")]
#[ts(export)]
pub enum RunEvent {
    Started { project_root: String, environment: String },
    /// Text from the IDE or the environment, not from the user's program.
    Output { text: String },
    ProgramOutput { text: String },
    Exited { exit_info: ExitInfo },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", rename_all_fields = "camelCase", tag = "type")]
#[ts(export)]
pub enum DebugEvent {
    Started { project_root: String, debugger: String },
    Paused { file: String, line: u32, registers: RegisterState },
    Resumed,
    Output { text: String },
    WaitingForInput,
    Problem { diagnostic: Diagnostic },
    Stopped,
    Exited { exit_info: ExitInfo },
}
