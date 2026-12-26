//! Debugs native 32-bit and 64-bit programs with GDB, driven through its machine
//! interface (GDB/MI).
//!
//! GDB and everything it starts are owned as one process tree, so ending the
//! session, or the IDE, ends the program.

use std::io;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::Arc;
use std::time::Instant;

use idearm_domain::CodedError;
use idearm_domain::debug::DebugLaunchSpec;
use idearm_domain::files::absolute_normalized;
use idearm_domain::model::TargetProfile;
use idearm_domain::port::{DebugEnvironmentProvider, DebugEventSink, DebugSession};

use super::gdb_session::{GdbProcess, GdbProcessDebugSession};
use super::hide_console;
use super::host_execution::runs_on_this_machine;
use super::tree::ProcessTree;
use crate::tools::detector;

pub const ID: &str = "gdb";

#[derive(Debug, Default)]
pub struct GdbDebugEnvironmentProvider;

impl GdbDebugEnvironmentProvider {
    pub fn new() -> Self {
        Self
    }
}

impl DebugEnvironmentProvider for GdbDebugEnvironmentProvider {
    fn id(&self) -> &str {
        ID
    }

    /// GDB debugs programs this machine can run: Windows programs on Windows, Linux programs on Linux.
    fn supports(&self, profile: &TargetProfile) -> bool {
        !profile.is_dos() && runs_on_this_machine(profile)
    }

    fn launch_debug(&self, spec: DebugLaunchSpec, events: DebugEventSink) -> Result<Arc<dyn DebugSession>, CodedError> {
        let gdb = resolve_gdb_executable(&spec)?;
        let session = start(&gdb, &spec, events).map_err(|cause| {
            CodedError::new("debug.launch.failed", format!("Failed launching GDB debugger: {cause}"))
                .with_arguments([cause.to_string()])
        })?;
        session.initialize(&spec)?;
        Ok(Arc::new(session))
    }
}

fn start(gdb: &Path, spec: &DebugLaunchSpec, events: DebugEventSink) -> io::Result<GdbProcessDebugSession> {
    let (output, writer) = io::pipe()?;
    let mut command = Command::new(absolute_normalized(gdb));
    command.args(["--interpreter=mi3", "--nx", "--quiet"]);
    command.stdin(Stdio::piped()).stdout(writer.try_clone()?).stderr(writer);
    if spec.project_root.is_dir() {
        command.current_dir(&spec.project_root);
    } else if let Some(folder) = spec.executable.parent().filter(|folder| !folder.as_os_str().is_empty()) {
        command.current_dir(folder);
    }
    hide_console(&mut command);
    // A machine that cannot give GDB a process tree of its own still debugs; the session then ends GDB itself.
    let tree = ProcessTree::prepare(&mut command).ok();
    let started = Instant::now();
    let mut child = command.spawn()?;
    // The command keeps the writing ends of the pipe; the output only ends once they are closed.
    drop(command);
    if let Some(Err(cause)) = tree.as_ref().map(|tree| tree.adopt(&mut child)) {
        let _ = child.kill();
        return Err(cause);
    }
    let commands = child.stdin.take().ok_or(io::ErrorKind::BrokenPipe)?;
    let process = GdbProcess { child, tree };
    Ok(GdbProcessDebugSession::start(
        Box::new(commands),
        Box::new(output),
        Some(process),
        events,
        started,
    ))
}

/// The GDB the registry chose; without one, the first GDB found on this machine (MSYS2 folders, PATH).
fn resolve_gdb_executable(spec: &DebugLaunchSpec) -> Result<PathBuf, CodedError> {
    if spec.debugger_installation.executable.is_file() {
        return Ok(spec.debugger_installation.executable.clone());
    }
    detector::detect_all()
        .first(ID)
        .map(|gdb| gdb.executable.clone())
        .ok_or_else(|| {
            CodedError::new(
                "debug.gdb.missing",
                "GDB (the GNU Debugger) was not found. Install it, for example with MSYS2: \
             pacman -S mingw-w64-ucrt-x86_64-gdb",
            )
        })
}

#[cfg(test)]
mod tests {
    use idearm_domain::model::target_profiles;

    use super::*;

    #[test]
    fn provider_identification_and_support() {
        let provider = GdbDebugEnvironmentProvider::new();
        assert_eq!(provider.id(), "gdb");

        // GDB debugs what this machine runs: Windows programs on Windows, Linux programs elsewhere.
        assert_eq!(provider.supports(&target_profiles::win_pe64_console()), cfg!(windows));
        assert_eq!(provider.supports(&target_profiles::win_pe32_console()), cfg!(windows));
        assert_eq!(provider.supports(&target_profiles::linux_elf64()), !cfg!(windows));
        assert!(!provider.supports(&target_profiles::dos_exe_16()));
    }
}
