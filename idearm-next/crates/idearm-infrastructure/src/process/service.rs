//! Runs a tool to completion: argument vectors are started directly, their output
//! is drained and the process tree is owned for its whole life. No shell interpolation.

use std::io::{self, Read};
use std::process::Stdio;
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use idearm_domain::CodedError;
use idearm_domain::build::{CancellationToken, ProcessRequest, ProcessResult};
use idearm_domain::port::ProcessExecutor;

use super::environment;
use super::tree::{ProcessTree, exit_code};

const OUTPUT_LIMIT: usize = 1024 * 1024;
const POLL: Duration = Duration::from_millis(5);
/// How long the output may keep coming after the process ended before it is given up on.
const DRAIN_TIMEOUT: Duration = Duration::from_secs(2);

#[derive(Debug, Default)]
pub struct ProcessService;

impl ProcessService {
    pub fn new() -> Self {
        Self
    }
}

/// What a process printed, kept up to a limit so a runaway tool cannot exhaust memory.
#[derive(Default)]
struct BoundedOutput {
    bytes: Vec<u8>,
    truncated: bool,
}

impl BoundedOutput {
    fn text(&self) -> String {
        let marker = if self.truncated {
            "\n[process.output.truncated]\n"
        } else {
            ""
        };
        format!("{}{marker}", String::from_utf8_lossy(&self.bytes))
    }
}

fn drain(mut stream: impl Read, output: &Mutex<BoundedOutput>) {
    let mut chunk = [0u8; 8192];
    // An error here is the pipe of a terminated process closing; the status comes from the process.
    while let Ok(count @ 1..) = stream.read(&mut chunk) {
        let mut output = output.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        let keep = count.min(OUTPUT_LIMIT - output.bytes.len());
        output.bytes.extend_from_slice(&chunk[..keep]);
        output.truncated |= keep < count;
    }
}

impl ProcessExecutor for ProcessService {
    fn run(&self, request: &ProcessRequest, cancellation: &CancellationToken) -> Result<ProcessResult, CodedError> {
        if cancellation.cancelled() {
            return Ok(ProcessResult {
                exit_code: -1,
                output: String::new(),
                cancelled: true,
                timed_out: false,
            });
        }
        let failed = |cause: io::Error| {
            let program = request.command()[0].clone();
            CodedError::new("process.execution.failed", format!("Cannot start {program}: {cause}"))
                .with_arguments([program, cause.to_string()])
        };

        // Output and errors arrive merged, in the order the tool wrote them.
        let (reader, writer) = io::pipe().map_err(failed)?;
        let mut command = environment::command(request);
        command
            .stdin(Stdio::null())
            .stdout(writer.try_clone().map_err(failed)?)
            .stderr(writer);
        let tree = ProcessTree::prepare(&mut command).map_err(failed)?;
        let mut child = command.spawn().map_err(failed)?;
        // The command keeps the writing ends of the pipe; the output only ends once they are closed.
        drop(command);
        if let Err(cause) = tree.adopt(&mut child) {
            tree.terminate(&mut child);
            return Err(failed(cause));
        }

        let output = Arc::new(Mutex::new(BoundedOutput::default()));
        let drainer = {
            let output = Arc::clone(&output);
            thread::spawn(move || drain(reader, &output))
        };
        let started = Instant::now();
        let (mut cancelled, mut timed_out) = (false, false);
        let status = loop {
            match child.try_wait() {
                Ok(Some(status)) => break Some(status),
                Ok(None) => {}
                Err(_) => break None,
            }
            cancelled = cancellation.cancelled();
            timed_out = !cancelled && started.elapsed() >= request.timeout();
            if cancelled || timed_out {
                break tree.terminate(&mut child);
            }
            thread::sleep(POLL);
        };
        // Releasing the tree also terminates children left behind by an already-exited parent.
        drop(tree);
        let drained = Instant::now() + DRAIN_TIMEOUT;
        while !drainer.is_finished() && Instant::now() < drained {
            thread::sleep(POLL);
        }
        let output = output.lock().unwrap_or_else(|poisoned| poisoned.into_inner()).text();
        Ok(ProcessResult {
            exit_code: status.map_or(-1, exit_code),
            output,
            cancelled,
            timed_out,
        })
    }
}

/// Covers the guarantees a build depends on: reproducible environment, timeouts and cancellation.
#[cfg(test)]
mod tests {
    use std::env;

    use super::*;
    use crate::testing::shell;

    const SHOW_ENVIRONMENT: &str = if cfg!(windows) { "set" } else { "env" };
    const WAIT_LONG: &str = if cfg!(windows) {
        "ping -n 20 127.0.0.1 > nul"
    } else {
        "sleep 20"
    };
    /// A variable every session defines that is not on the allowlist.
    const USER_VARIABLE: &str = if cfg!(windows) { "USERNAME" } else { "USER" };
    const KEPT_VARIABLE: &str = if cfg!(windows) { "SYSTEMROOT=" } else { "PATH=" };

    fn run(request: &ProcessRequest) -> ProcessResult {
        ProcessService::new().run(request, &CancellationToken::new()).unwrap()
    }

    #[test]
    fn captures_output_and_exit_code() {
        let result = run(&shell("echo hello && exit 3", Duration::from_secs(30)));

        assert_eq!(result.exit_code, 3);
        assert!(result.output.contains("hello"), "{}", result.output);
        assert!(!result.timed_out && !result.cancelled);
    }

    #[test]
    fn output_and_errors_arrive_merged() {
        let result = run(&shell("echo to-output && echo to-errors 1>&2", Duration::from_secs(30)));

        assert!(
            result.output.contains("to-output") && result.output.contains("to-errors"),
            "{}",
            result.output
        );
    }

    #[test]
    fn keeps_only_the_variables_a_process_needs_to_start() {
        if env::var_os(USER_VARIABLE).is_none() {
            eprintln!("skipped: the host does not define {USER_VARIABLE}");
            return;
        }
        let result = run(&shell(SHOW_ENVIRONMENT, Duration::from_secs(30)));

        let environment = result.output.to_uppercase();
        assert!(
            environment.contains(KEPT_VARIABLE),
            "Essential variables must survive: {}",
            result.output
        );
        assert!(
            !environment.contains(&format!("{USER_VARIABLE}=")),
            "Non-essential variables must be dropped: {}",
            result.output
        );
    }

    #[test]
    fn does_not_leak_tool_variables_into_a_build() {
        // INCLUDE and LIB change how ML 6.11 and LINK resolve files; only the request may set them.
        let request = shell(SHOW_ENVIRONMENT, Duration::from_secs(30))
            .with_environment([("INCLUDE".to_string(), "S:\\INCLUDE".to_string())]);
        let result = run(&request);

        assert!(
            result.output.to_uppercase().contains("INCLUDE=S:\\INCLUDE"),
            "{}",
            result.output
        );
    }

    #[test]
    fn inherits_everything_only_when_asked_to() {
        if env::var_os(USER_VARIABLE).is_none() {
            eprintln!("skipped: the host does not define {USER_VARIABLE}");
            return;
        }
        let result = run(&shell(SHOW_ENVIRONMENT, Duration::from_secs(30)).inheriting_environment());

        assert!(
            result.output.to_uppercase().contains(&format!("{USER_VARIABLE}=")),
            "{}",
            result.output
        );
    }

    #[test]
    fn stops_a_tool_that_waits_forever() {
        // LINK 5.31 prompts for input when the command line has no trailing semicolon: the timeout is the rescue.
        let started = Instant::now();
        let result = run(&shell(WAIT_LONG, Duration::from_millis(400)));

        assert!(
            result.timed_out,
            "A process past its deadline must be reported as timed out."
        );
        assert!(!result.cancelled);
        assert!(
            started.elapsed() < Duration::from_secs(10),
            "the whole tree must be gone, not waited for"
        );
    }

    #[test]
    fn reports_cancellation_without_starting_the_process() {
        let cancellation = CancellationToken::new();
        cancellation.cancel();
        let result = ProcessService::new()
            .run(&shell("echo unreachable", Duration::from_secs(30)), &cancellation)
            .unwrap();

        assert!(result.cancelled);
        assert_eq!(result.output, "");
    }

    #[test]
    fn cancelling_stops_a_running_process() {
        let cancellation = CancellationToken::new();
        let canceller = {
            let cancellation = cancellation.clone();
            thread::spawn(move || {
                thread::sleep(Duration::from_millis(300));
                cancellation.cancel();
            })
        };
        let result = ProcessService::new()
            .run(&shell(WAIT_LONG, Duration::from_secs(60)), &cancellation)
            .unwrap();
        canceller.join().unwrap();

        assert!(result.cancelled && !result.timed_out);
    }

    #[test]
    fn a_program_that_does_not_exist_is_reported() {
        let request =
            ProcessRequest::isolated(vec!["idearm-no-such-tool".to_string()], None, Duration::from_secs(5)).unwrap();
        let failure = ProcessService::new()
            .run(&request, &CancellationToken::new())
            .unwrap_err();

        assert_eq!(failure.code, "process.execution.failed");
        assert_eq!(failure.arguments[0], "idearm-no-such-tool");
    }
}
