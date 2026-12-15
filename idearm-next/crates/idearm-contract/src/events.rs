//! Events the backend emits while a task or a terminal runs.
//!
//! Each task channel carries a [`TaskEvent`] whose `event` is the enum named beside the channel.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::{BuildResult, Diagnostic, ExitInfo, RegisterState, TaskId, TerminalId};

/// Carries [`BuildEvent`].
pub const BUILD_EVENT: &str = "build-event";
/// Carries [`RunEvent`].
pub const RUN_EVENT: &str = "run-event";
/// Carries [`DebugEvent`].
pub const DEBUG_EVENT: &str = "debug-event";
/// Carries [`TerminalMessage`].
pub const TERMINAL_EVENT: &str = "terminal-event";
/// Carries the root of the watched project, a `String`: something changed on disk below it.
pub const PROJECT_FILES_CHANGED: &str = "project-files-changed";
/// Carries a `bool`: whether the pointer is over the maximize button of the title bar (ADR-020).
pub const MAXIMIZE_BUTTON_HOVER: &str = "maximize-button-hover";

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
    Started {
        project_root: String,
        configuration: String,
    },
    Output {
        text: String,
    },
    DiagnosticsPublished {
        diagnostics: Vec<Diagnostic>,
    },
    Finished {
        result: BuildResult,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", rename_all_fields = "camelCase", tag = "type")]
#[ts(export)]
pub enum RunEvent {
    Started {
        project_root: String,
        environment: String,
    },
    /// Text from the IDE or the environment, not from the user's program.
    Output {
        text: String,
    },
    /// The build this run started has ended, well or not. A run whose program was up to date sends none.
    Built {
        result: BuildResult,
    },
    ProgramOutput {
        text: String,
    },
    Exited {
        exit_info: ExitInfo,
    },
    /// The program never started: the build failed, or nothing on this machine can run it. It ends the
    /// task in place of `Exited`. `message` says why in one line and `diagnostics` are the problems found.
    Failed {
        diagnostics: Vec<Diagnostic>,
        message: String,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", rename_all_fields = "camelCase", tag = "type")]
#[ts(export)]
pub enum DebugEvent {
    Started {
        project_root: String,
        debugger: String,
    },
    /// The session exists: from here on the `debug_*` commands answer for the task. A session reports
    /// its first `Paused` while it is launched, so that one may arrive just before this.
    Attached,
    Paused {
        file: String,
        line: u32,
        registers: RegisterState,
    },
    Resumed,
    Output {
        text: String,
    },
    WaitingForInput,
    Problem {
        diagnostic: Diagnostic,
    },
    Stopped,
    Exited {
        exit_info: ExitInfo,
    },
    /// No debug session started: the build failed, or no debugger could be launched. It ends the task in
    /// place of `Stopped` and `Exited`. `message` says why in one line and `diagnostics` are the problems found.
    Failed {
        diagnostics: Vec<Diagnostic>,
        message: String,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct TerminalMessage {
    pub terminal: TerminalId,
    pub event: TerminalEvent,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", rename_all_fields = "camelCase", tag = "type")]
#[ts(export)]
pub enum TerminalEvent {
    /// The first event of a session. `shell` names the program, such as `powershell`.
    Started { shell: String, working_directory: String },
    /// Text the shell wrote, as it arrives.
    Output { text: String },
    /// The shell ended; `None` when it was closed before it reported a code.
    Exited { exit_code: Option<i32> },
}
