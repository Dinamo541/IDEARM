//! Host processes the IDE starts and owns: build tools, the user's program, a
//! terminal and GDB.

mod environment;
mod gdb_mi;
mod gdb_provider;
mod gdb_session;
mod host_execution;
mod launcher;
mod service;
mod terminal;
mod text;
mod tool_runner;
mod tree;

use std::process::Command;

pub use gdb_provider::GdbDebugEnvironmentProvider;
pub use host_execution::{HostExecutionEnvironmentProvider, HostExecutionSession};
pub use launcher::JobProcessLauncher;
pub use service::ProcessService;
pub use terminal::HostTerminalRunner;
pub use tool_runner::{CompositeToolRunner, HostProcessToolRunner};

/// Starts a console program without a console window of its own. The IDE is a
/// windowed program, so without this every build tool would flash one.
pub(crate) fn hide_console(command: &mut Command) {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        command.creation_flags(CREATE_NO_WINDOW);
    }
    #[cfg(not(windows))]
    let _ = command;
}
