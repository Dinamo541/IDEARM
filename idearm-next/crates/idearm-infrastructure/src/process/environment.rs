//! The command line and environment a child process starts with.
//!
//! Without inheritance only the variables a process needs to start are kept, so
//! tool-specific ones such as INCLUDE, LIB, TASM or MASM cannot change how a build
//! behaves. On Linux a program with a window (DOSBox) also needs the display
//! variables of X11 or Wayland.

use std::env;
use std::process::Command;

use idearm_domain::build::ProcessRequest;

use super::hide_console;

const ESSENTIAL: [&str; 20] = [
    "SystemRoot",
    "windir",
    "SystemDrive",
    "ProgramData",
    "PATH",
    "PATHEXT",
    "TEMP",
    "TMP",
    "USERPROFILE",
    "APPDATA",
    "LOCALAPPDATA",
    "NUMBER_OF_PROCESSORS",
    "PROCESSOR_ARCHITECTURE",
    "HOME",
    "LANG",
    "LC_ALL",
    "DISPLAY",
    "WAYLAND_DISPLAY",
    "XDG_RUNTIME_DIR",
    "XAUTHORITY",
];

/// The command a request describes, ready for its standard streams to be chosen. No shell is involved.
pub(crate) fn command(request: &ProcessRequest) -> Command {
    let mut command = Command::new(&request.command()[0]);
    command.args(&request.command()[1..]);
    if let Some(folder) = request.working_directory() {
        command.current_dir(folder);
    }
    if !request.inherit_environment() {
        command.env_clear();
        for name in ESSENTIAL {
            if let Some(value) = env::var_os(name) {
                command.env(name, value);
            }
        }
    }
    command.envs(request.environment());
    hide_console(&mut command);
    command
}
