//! Starts long-lived processes (DOSBox sessions, the user's native program) that
//! the IDE owns as a whole tree, so the emulator terminates with the IDE even
//! when the IDE dies abruptly.
//!
//! Unless the request is interactive, output is discarded on purpose: an
//! inherited handle would keep the parent pipes open, and the program's own
//! console lives inside the emulator window.

use std::io::{self, Read, Write};
use std::process::{Child, Stdio};
use std::sync::{Mutex, MutexGuard};
use std::time::Duration;

use idearm_domain::CodedError;
use idearm_domain::build::ProcessRequest;
use idearm_domain::port::{LaunchedProcess, ProcessLauncher};

use super::environment;
use super::tree::{ProcessTree, wait_shared};

#[derive(Debug, Default)]
pub struct JobProcessLauncher;

impl JobProcessLauncher {
    pub fn new() -> Self {
        Self
    }
}

impl ProcessLauncher for JobProcessLauncher {
    fn start(&self, request: &ProcessRequest) -> Result<Box<dyn LaunchedProcess>, CodedError> {
        match start(request) {
            Ok(process) => Ok(Box::new(process)),
            Err(cause) => {
                let program = request.command()[0].clone();
                Err(
                    CodedError::new("process.launch.failed", format!("Cannot start {program}: {cause}"))
                        .with_arguments([program, cause.to_string()]),
                )
            }
        }
    }
}

fn start(request: &ProcessRequest) -> io::Result<JobOwnedProcess> {
    let mut command = environment::command(request);
    let mut output: Option<Box<dyn Read + Send>> = None;
    if request.interactive() {
        // The IDE shows the program's console itself: output and errors arrive merged, input is written.
        let (reader, writer) = io::pipe()?;
        command.stdin(Stdio::piped()).stdout(writer.try_clone()?).stderr(writer);
        output = Some(Box::new(reader));
    } else {
        command.stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null());
    }
    let tree = ProcessTree::prepare(&mut command)?;
    let mut child = command.spawn()?;
    // The command keeps the writing ends of the pipe; the output only ends once they are closed.
    drop(command);
    if let Err(cause) = tree.adopt(&mut child) {
        tree.terminate(&mut child);
        return Err(cause);
    }
    let input = child.stdin.take().map(|input| Box::new(input) as Box<dyn Write + Send>);
    Ok(JobOwnedProcess {
        pid: child.id(),
        child: Mutex::new(child),
        tree,
        output,
        input,
    })
}

/// A started process; dropping it terminates whatever is left of its tree.
struct JobOwnedProcess {
    pid: u32,
    child: Mutex<Child>,
    tree: ProcessTree,
    output: Option<Box<dyn Read + Send>>,
    input: Option<Box<dyn Write + Send>>,
}

impl JobOwnedProcess {
    fn child(&self) -> MutexGuard<'_, Child> {
        self.child.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
    }
}

impl LaunchedProcess for JobOwnedProcess {
    fn pid(&self) -> u32 {
        self.pid
    }

    fn alive(&self) -> bool {
        matches!(self.child().try_wait(), Ok(None))
    }

    fn wait(&self, timeout: Duration) -> Option<i32> {
        wait_shared(&self.child, timeout)
    }

    fn stop(&self) {
        self.tree.terminate(&mut self.child());
    }

    fn take_output(&mut self) -> Option<Box<dyn Read + Send>> {
        self.output.take()
    }

    fn take_input(&mut self) -> Option<Box<dyn Write + Send>> {
        self.input.take()
    }
}

impl Drop for JobOwnedProcess {
    fn drop(&mut self) {
        if self.alive() {
            self.stop();
        }
    }
}

/// A run session must report the program status and must never leave the emulator behind (ADR-002).
#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::shell;

    const WAIT_LONG: &str = if cfg!(windows) {
        "ping -n 60 127.0.0.1 > nul"
    } else {
        "sleep 60"
    };

    #[test]
    fn completes_with_the_process_exit_code() {
        let process = JobProcessLauncher::new()
            .start(&shell("exit 7", Duration::from_secs(30)))
            .unwrap();

        assert_eq!(process.wait(Duration::from_secs(30)), Some(7));
        assert!(!process.alive());
        assert!(process.pid() > 0);
    }

    #[test]
    fn stop_terminates_the_whole_tree() {
        let process = JobProcessLauncher::new()
            .start(&shell(WAIT_LONG, Duration::from_secs(300)))
            .unwrap();
        assert!(process.alive());
        assert_eq!(
            process.wait(Duration::from_millis(50)),
            None,
            "a running process has no exit code yet"
        );

        process.stop();

        assert!(!process.alive(), "Stop must terminate the emulator and its children.");
    }

    /// Whether a process other than a child of this test is still running.
    #[cfg(windows)]
    fn is_running(pid: u32) -> bool {
        let filter = format!("PID eq {pid}");
        let listed = std::process::Command::new("tasklist")
            .args(["/FI", &filter, "/NH"])
            .output()
            .unwrap();
        String::from_utf8_lossy(&listed.stdout).contains(&format!(" {pid} "))
    }

    #[test]
    #[cfg(windows)]
    fn dropping_the_handle_ends_everything_it_started() {
        // cmd starts ping; both belong to the job, so neither may outlive the handle.
        let mut process = JobProcessLauncher::new()
            .start(&shell("ping -n 60 127.0.0.1", Duration::from_secs(300)).as_interactive())
            .unwrap();
        let mut output = process.take_output().unwrap();
        let mut first = [0u8; 16];
        output.read_exact(&mut first).unwrap();
        let cmd = process.pid();
        assert!(is_running(cmd));

        drop(process);

        // The pipe only ends once every process that held its writing end is gone.
        let mut rest = Vec::new();
        let _ = output.read_to_end(&mut rest);
        assert!(!is_running(cmd), "Closing the job must kill the process it owns.");
    }

    #[test]
    fn an_interactive_process_talks_through_its_pipes() {
        let line = if cfg!(windows) {
            "set /p NAME=& call echo Hello, %NAME%!"
        } else {
            "read NAME; echo \"Hello, $NAME!\""
        };
        let mut process = JobProcessLauncher::new()
            .start(&shell(line, Duration::from_secs(30)).as_interactive())
            .unwrap();
        let (mut input, mut output) = (process.take_input().unwrap(), process.take_output().unwrap());
        assert!(process.take_input().is_none() && process.take_output().is_none());

        input.write_all(b"Ana\n").unwrap();
        input.flush().unwrap();
        let mut shown = String::new();
        output.read_to_string(&mut shown).unwrap();

        assert_eq!(shown.trim(), "Hello, Ana!");
        assert_eq!(process.wait(Duration::from_secs(30)), Some(0));
    }

    #[test]
    fn a_program_that_does_not_exist_is_reported() {
        let request =
            ProcessRequest::isolated(vec!["idearm-no-such-tool".to_string()], None, Duration::from_secs(5)).unwrap();
        let failure = JobProcessLauncher::new().start(&request).err().unwrap();

        assert_eq!(failure.code, "process.launch.failed");
    }
}
