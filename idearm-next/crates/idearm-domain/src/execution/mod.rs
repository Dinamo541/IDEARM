//! Running the user's program: what is launched, where, and how it ended.

pub mod dosbox;
pub mod run_settings;

use std::path::PathBuf;
use std::time::Duration;

use crate::model::ToolInstallation;

/// A runtime capability an execution environment exposes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum EnvCapability {
    Window,
    ConsoleCapture,
    ExternalDebugger,
    GdbRsp,
    Shell,
}

/// How far an execution environment keeps the program away from the host.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum IsolationLevel {
    Emulated,
    Virtualized,
    Container,
    Native,
}

/// Lifecycle states of an execution session.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SessionState {
    Starting,
    Running,
    Exited,
    Stopped,
    Failed,
}

impl SessionState {
    /// The name in files and in what scripts read. It never changes: `tools.toml`, the command line's JSON
    /// and the contract carry it.
    pub fn name(self) -> &'static str {
        match self {
            SessionState::Starting => "STARTING",
            SessionState::Running => "RUNNING",
            SessionState::Exited => "EXITED",
            SessionState::Stopped => "STOPPED",
            SessionState::Failed => "FAILED",
        }
    }
}

/// How a program execution finished or was terminated.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExitInfo {
    pub exit_code: i32,
    pub duration: Duration,
    pub was_stopped: bool,
    /// The environment was closed from outside before the program ended: its window was closed or its
    /// process was ended. `exit_code` is then the environment's own, not the program's.
    pub interrupted: bool,
    pub message: String,
}

impl ExitInfo {
    pub fn success(duration: Duration) -> Self {
        Self {
            exit_code: 0,
            duration,
            was_stopped: false,
            interrupted: false,
            message: "Program terminated successfully.".into(),
        }
    }

    pub fn stopped(duration: Duration) -> Self {
        Self {
            exit_code: -1,
            duration,
            was_stopped: true,
            interrupted: false,
            message: "Execution stopped by user.".into(),
        }
    }

    pub fn error(exit_code: i32, duration: Duration, message: impl Into<String>) -> Self {
        Self {
            exit_code,
            duration,
            was_stopped: false,
            interrupted: false,
            message: message.into(),
        }
    }

    /// The environment ended with `process_exit_code` while the program was still running in it.
    pub fn interrupted(process_exit_code: i32, duration: Duration, message: impl Into<String>) -> Self {
        Self {
            interrupted: true,
            ..Self::error(process_exit_code, duration, message)
        }
    }
}

/// What an execution environment needs to launch an isolated session.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LaunchSpec {
    pub executable: PathBuf,
    pub project_root: PathBuf,
    pub resources: Vec<PathBuf>,
    pub args: Vec<String>,
    pub keep_open: bool,
    pub cycles: String,
    /// Megabytes of emulated memory; always at least 1.
    pub memsize: u32,
    pub staging_directory: PathBuf,
    pub environment_installation: ToolInstallation,
}

impl LaunchSpec {
    /// The memory an emulator gets when the project does not say.
    pub const DEFAULT_MEMSIZE: u32 = 16;
}

/// Handle to an active or completed execution session.
///
/// Most sessions give the program its own window (DOSBox, a Windows console),
/// where it reads the keyboard and writes its output. An interactive session has
/// no window: its output reaches `on_output` listeners and `send_input` feeds its
/// standard input, so the IDE shows it instead.
pub trait ExecutionSession: Send + Sync {
    fn state(&self) -> SessionState;

    /// How the program ended, waiting up to `timeout` for it; `None` while it still runs.
    fn wait_exit(&self, timeout: Duration) -> Option<ExitInfo>;

    fn stop(&self);

    fn staging_directory(&self) -> PathBuf;

    /// Whether the program's input and output go through this session instead of a window of its own.
    fn interactive(&self) -> bool {
        false
    }

    /// Receives the program's output as it is written; only interactive sessions produce any.
    fn on_output(&self, _listener: Box<dyn Fn(String) + Send + Sync>) {}

    /// Writes to the program's standard input; ignored by sessions whose program has a window of its own.
    fn send_input(&self, _text: &str) {}

    /// Frees what the session holds once the run is over.
    fn close(&self) {
        self.stop();
    }
}
