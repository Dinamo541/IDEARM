//! An interactive host terminal (PowerShell on Windows, the user's shell
//! elsewhere) whose whole process tree the IDE owns.

use std::env;
use std::io::{self, Read, Write};
use std::path::Path;
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::{Arc, Mutex, MutexGuard};
use std::thread;
use std::time::Duration;

use idearm_domain::CodedError;
use idearm_domain::port::{TerminalRunner, TerminalSession};

use super::hide_console;
use super::text::Utf8Chunks;
use super::tree::{ProcessTree, wait_shared};

const LINE_END: &str = if cfg!(windows) { "\r\n" } else { "\n" };

type Listener = Arc<dyn Fn(String) + Send + Sync>;

#[derive(Debug, Default)]
pub struct HostTerminalRunner;

impl HostTerminalRunner {
    pub fn new() -> Self {
        Self
    }
}

/// The program a session runs: PowerShell on Windows, the user's shell elsewhere.
fn shell_program() -> String {
    if cfg!(windows) {
        return "powershell.exe".into();
    }
    env::var("SHELL").ok().filter(|shell| !shell.trim().is_empty()).unwrap_or_else(|| "/bin/bash".into())
}

fn shell_command() -> Command {
    let mut command = Command::new(shell_program());
    if cfg!(windows) {
        command.arg("-NoLogo");
    }
    command
}

fn start(working_directory: &Path, listener: Listener) -> io::Result<HostTerminalSession> {
    let (reader, writer) = io::pipe()?;
    let mut command = shell_command();
    command.stdin(Stdio::piped()).stdout(writer.try_clone()?).stderr(writer);
    if working_directory.is_dir() {
        command.current_dir(working_directory);
    }
    hide_console(&mut command);
    let tree = ProcessTree::prepare(&mut command)?;
    let mut child = command.spawn()?;
    // The command keeps the writing ends of the pipe; the output only ends once they are closed.
    drop(command);
    if let Err(cause) = tree.adopt(&mut child) {
        tree.terminate(&mut child);
        return Err(cause);
    }
    let input = Mutex::new(child.stdin.take());
    let listeners = Arc::new(Mutex::new(vec![listener]));
    let readers = Arc::clone(&listeners);
    thread::Builder::new().name("idearm-terminal-reader".into()).spawn(move || pump(reader, &readers))?;
    Ok(HostTerminalSession { child: Mutex::new(child), tree, input, listeners })
}

fn pump(mut output: impl Read, listeners: &Mutex<Vec<Listener>>) {
    let mut decoder = Utf8Chunks::default();
    let mut buffer = [0u8; 1024];
    while let Ok(count @ 1..) = output.read(&mut buffer) {
        let text = decoder.push(&buffer[..count]);
        if text.is_empty() {
            continue;
        }
        // The listeners are called without the lock, so one of them may add another.
        let current = locked(listeners).clone();
        for listener in current {
            listener(text.clone());
        }
    }
}

fn locked<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
}

impl TerminalRunner for HostTerminalRunner {
    fn shell_name(&self) -> String {
        let program = shell_program();
        Path::new(&program).file_stem().map_or(program.clone(), |name| name.to_string_lossy().into_owned())
    }

    fn start_session(
        &self,
        working_directory: &Path,
        output: Box<dyn Fn(String) + Send + Sync>,
    ) -> Result<Box<dyn TerminalSession>, CodedError> {
        match start(working_directory, Arc::from(output)) {
            Ok(session) => Ok(Box::new(session)),
            Err(cause) => {
                Err(CodedError::new("terminal.launch.failed", format!("Failed to start terminal shell: {cause}"))
                    .with_arguments([cause.to_string()]))
            }
        }
    }
}

struct HostTerminalSession {
    child: Mutex<Child>,
    tree: ProcessTree,
    input: Mutex<Option<ChildStdin>>,
    listeners: Arc<Mutex<Vec<Listener>>>,
}

impl TerminalSession for HostTerminalSession {
    fn send_input(&self, input: &str) {
        if !self.is_alive() {
            return;
        }
        if let Some(shell) = locked(&self.input).as_mut() {
            // A shell that just ended has nobody to type to.
            let _ = shell.write_all(format!("{input}{LINE_END}").as_bytes()).and_then(|()| shell.flush());
        }
    }

    fn on_output(&self, listener: Box<dyn Fn(String) + Send + Sync>) {
        locked(&self.listeners).push(Arc::from(listener));
    }

    fn is_alive(&self) -> bool {
        matches!(locked(&self.child).try_wait(), Ok(None))
    }

    fn terminate(&self) {
        if self.is_alive() {
            self.tree.terminate(&mut locked(&self.child));
        }
    }

    fn wait_exit(&self, timeout: Duration) -> Option<i32> {
        wait_shared(&self.child, timeout)
    }
}

impl Drop for HostTerminalSession {
    fn drop(&mut self) {
        self.terminate();
    }
}

#[cfg(test)]
mod tests {
    use std::sync::mpsc;
    use std::time::Instant;

    use super::*;
    use crate::testing::TempDir;

    #[test]
    fn a_shell_runs_what_is_typed_and_ends_when_terminated() {
        let temp = TempDir::new();
        let (sender, output) = mpsc::channel();
        let sender = Mutex::new(sender);
        let listener = move |text: String| {
            let _ = sender.lock().unwrap().send(text);
        };
        let runner = HostTerminalRunner::new();
        assert_eq!(runner.shell_name() == "powershell", cfg!(windows));
        let session = runner.start_session(temp.path(), Box::new(listener)).unwrap();
        assert!(session.is_alive());
        assert_eq!(session.wait_exit(Duration::from_millis(20)), None);

        session.send_input("echo idearm-terminal-check");

        let deadline = Instant::now() + Duration::from_secs(60);
        let mut shown = String::new();
        // The typed line may be echoed; the answer is the text on a line of its own.
        while !shown.lines().any(|line| line.trim() == "idearm-terminal-check") {
            let remaining = deadline.saturating_duration_since(Instant::now());
            let Ok(text) = output.recv_timeout(remaining) else {
                panic!("no answer from the shell: {shown}");
            };
            shown.push_str(&text);
        }

        session.terminate();
        assert!(session.wait_exit(Duration::from_secs(10)).is_some());
        assert!(!session.is_alive());
    }
}
