//! An interactive host terminal (PowerShell on Windows, the user's shell
//! elsewhere) in a pseudo-terminal, whose whole process tree the IDE owns.
//!
//! The shell believes it talks to a real terminal (ADR-018): it echoes, edits its line, completes, colors
//! its output and learns the size of the panel. On Windows the pseudo-terminal is ConPTY.

use std::env;
use std::io::{Read, Write};
use std::path::Path;
use std::sync::{Arc, Mutex, MutexGuard};
use std::thread;
use std::time::{Duration, Instant};

use idearm_domain::CodedError;
use idearm_domain::port::{TerminalRunner, TerminalSession, TerminalSize};
use portable_pty::{Child, CommandBuilder, MasterPty, PtySize, native_pty_system};

use super::text::Utf8Chunks;
#[cfg(windows)]
use super::tree::ProcessTree;

const POLL: Duration = Duration::from_millis(5);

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
    env::var("SHELL")
        .ok()
        .filter(|shell| !shell.trim().is_empty())
        .unwrap_or_else(|| "/bin/bash".into())
}

fn shell_command(working_directory: &Path) -> CommandBuilder {
    let mut command = CommandBuilder::new(shell_program());
    if cfg!(windows) {
        command.arg("-NoLogo");
    } else {
        // What the panel understands; without it a shell assumes a terminal that cannot do colors.
        command.env("TERM", "xterm-256color");
    }
    if working_directory.is_dir() {
        command.cwd(working_directory);
    }
    command
}

fn cells(size: TerminalSize) -> PtySize {
    PtySize {
        rows: size.rows,
        cols: size.columns,
        pixel_width: 0,
        pixel_height: 0,
    }
}

fn start(working_directory: &Path, size: TerminalSize, listener: Listener) -> Result<HostTerminalSession, String> {
    let failed = |cause: &dyn std::fmt::Display| cause.to_string();
    let pty = native_pty_system()
        .openpty(cells(size))
        .map_err(|cause| failed(&cause))?;
    listen_to_control_c();
    let mut child = pty
        .slave
        .spawn_command(shell_command(working_directory))
        .map_err(|cause| failed(&cause))?;
    // Only the shell keeps the other end, so the output ends when the shell and what it started are gone.
    drop(pty.slave);
    #[cfg(windows)]
    let tree = match child.as_raw_handle().map(ProcessTree::owning) {
        Some(Ok(tree)) => tree,
        owned => {
            let _ = child.kill();
            return Err(owned
                .and_then(Result::err)
                .map_or_else(|| "the shell has no handle".into(), |cause| failed(&cause)));
        }
    };
    let streams = pty
        .master
        .try_clone_reader()
        .and_then(|reader| Ok((reader, pty.master.take_writer()?)));
    let (reader, input) = match streams {
        Ok(streams) => streams,
        Err(cause) => {
            let _ = child.kill();
            return Err(failed(&cause));
        }
    };
    let listeners = Arc::new(Mutex::new(vec![listener]));
    let readers = Arc::clone(&listeners);
    let pump = thread::Builder::new()
        .name("idearm-terminal-reader".into())
        .spawn(move || pump(reader, &readers));
    if let Err(cause) = pump {
        let _ = child.kill();
        return Err(failed(&cause));
    }
    Ok(HostTerminalSession {
        child: Mutex::new(child),
        master: Mutex::new(pty.master),
        input: Mutex::new(input),
        listeners,
        #[cfg(windows)]
        tree,
    })
}

/// A process started in a new process group, as launchers and test runners start theirs, ignores Ctrl+C,
/// and everything it starts inherits that: the shell's commands would never see the Ctrl+C typed in the
/// terminal. The IDE has no console of its own to be interrupted from, so it stops ignoring it.
fn listen_to_control_c() {
    #[cfg(windows)]
    // SAFETY: no handler is passed; the call only clears the flag new processes inherit.
    unsafe {
        windows_sys::Win32::System::Console::SetConsoleCtrlHandler(None, 0);
    }
}

fn pump(mut output: impl Read, listeners: &Mutex<Vec<Listener>>) {
    let mut decoder = Utf8Chunks::default();
    let mut buffer = [0u8; 4096];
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

fn locked<T: ?Sized>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
}

impl TerminalRunner for HostTerminalRunner {
    fn shell_name(&self) -> String {
        let program = shell_program();
        Path::new(&program)
            .file_stem()
            .map_or(program.clone(), |name| name.to_string_lossy().into_owned())
    }

    fn start_session(
        &self,
        working_directory: &Path,
        size: TerminalSize,
        output: Box<dyn Fn(String) + Send + Sync>,
    ) -> Result<Box<dyn TerminalSession>, CodedError> {
        match start(working_directory, size, Arc::from(output)) {
            Ok(session) => Ok(Box::new(session)),
            Err(cause) => Err(CodedError::new(
                "terminal.launch.failed",
                format!("Failed to start terminal shell: {cause}"),
            )
            .with_arguments([cause])),
        }
    }
}

struct HostTerminalSession {
    child: Mutex<Box<dyn Child + Send + Sync>>,
    /// The terminal's side of the pseudo-terminal. Dropping it closes the pseudo-terminal.
    master: Mutex<Box<dyn MasterPty + Send>>,
    input: Mutex<Box<dyn Write + Send>>,
    listeners: Arc<Mutex<Vec<Listener>>>,
    /// The Job Object of the shell: what it started ends with it, even when the IDE dies abruptly.
    #[cfg(windows)]
    tree: ProcessTree,
}

impl HostTerminalSession {
    /// Signals the process group the shell leads: a pseudo-terminal starts its shell as a session leader.
    #[cfg(unix)]
    fn signal_group(&self, signal: libc::c_int) {
        let leader = locked(&self.child)
            .process_id()
            .and_then(|id| libc::pid_t::try_from(id).ok());
        if let Some(group) = leader {
            // SAFETY: signalling a process group has no memory-safety requirements.
            unsafe { libc::kill(-group, signal) };
        }
    }
}

impl TerminalSession for HostTerminalSession {
    fn send_input(&self, input: &str) {
        if !self.is_alive() {
            return;
        }
        let mut shell = locked(&self.input);
        // A shell that just ended has nobody to type to.
        let _ = shell.write_all(input.as_bytes()).and_then(|()| shell.flush());
    }

    fn resize(&self, size: TerminalSize) {
        // A shell that just ended has nothing to redraw.
        let _ = locked(&self.master).resize(cells(size));
    }

    fn on_output(&self, listener: Box<dyn Fn(String) + Send + Sync>) {
        locked(&self.listeners).push(Arc::from(listener));
    }

    fn is_alive(&self) -> bool {
        matches!(locked(&self.child).try_wait(), Ok(None))
    }

    fn terminate(&self) {
        if !self.is_alive() {
            return;
        }
        #[cfg(windows)]
        self.tree.terminate_all();
        #[cfg(unix)]
        self.signal_group(libc::SIGHUP);
        let _ = locked(&self.child).kill();
        #[cfg(unix)]
        self.signal_group(libc::SIGKILL);
        self.wait_exit(Duration::from_secs(2));
    }

    fn wait_exit(&self, timeout: Duration) -> Option<i32> {
        let deadline = Instant::now() + timeout;
        loop {
            // The shell is only held for an instant at a time, so another thread may stop it meanwhile.
            let status = locked(&self.child).try_wait();
            match status {
                // Windows reports codes above `i32::MAX`, such as 0xC000013A; they keep their bits.
                Ok(Some(status)) => return Some(status.exit_code() as i32),
                Ok(None) if Instant::now() < deadline => thread::sleep(POLL),
                _ => return None,
            }
        }
    }
}

impl Drop for HostTerminalSession {
    fn drop(&mut self) {
        self.terminate();
    }
}

#[cfg(test)]
mod tests {
    use std::process::Command;
    use std::sync::mpsc::{self, Receiver};

    use super::*;
    use crate::testing::TempDir;

    /// What the shell wrote so far, and the channel that brings more.
    struct Screen {
        output: Receiver<String>,
        shown: String,
    }

    impl Screen {
        /// Waits until the shell wrote `expected` after everything a previous call consumed.
        fn expect(&mut self, session: &dyn TerminalSession, expected: &str) -> String {
            let deadline = Instant::now() + Duration::from_secs(60);
            loop {
                if let Some(at) = self.shown.find(expected) {
                    let rest = self.shown.split_off(at + expected.len());
                    return std::mem::replace(&mut self.shown, rest);
                }
                let remaining = deadline.saturating_duration_since(Instant::now());
                let Ok(text) = self.output.recv_timeout(remaining) else {
                    panic!("the shell never wrote {expected:?}: {:?}", self.shown);
                };
                // ConPTY asks where the cursor is before it lets the shell write, and waits for the answer
                // a terminal gives.
                if text.contains("\u{1b}[6n") {
                    session.send_input("\u{1b}[1;1R");
                }
                self.shown.push_str(&text);
            }
        }

        /// Waits until the shell stayed silent for a second, and forgets what it wrote meanwhile.
        fn settle(&mut self) {
            while self.output.recv_timeout(Duration::from_secs(1)).is_ok() {}
            self.shown.clear();
        }
    }

    const CELLS: TerminalSize = TerminalSize { columns: 80, rows: 24 };

    fn open(folder: &Path, size: TerminalSize) -> (Box<dyn TerminalSession>, Screen) {
        let (sender, output) = mpsc::channel();
        let sender = Mutex::new(sender);
        let listener = move |text: String| {
            let _ = sender.lock().unwrap().send(text);
        };
        let session = HostTerminalRunner::new()
            .start_session(folder, size, Box::new(listener))
            .unwrap();
        (
            session,
            Screen {
                output,
                shown: String::new(),
            },
        )
    }

    fn process_exists(id: &str) -> bool {
        let listed = if cfg!(windows) {
            Command::new("tasklist")
                .args(["/NH", "/FO", "CSV", "/FI", &format!("PID eq {id}")])
                .output()
        } else {
            Command::new("ps").args(["-o", "pid=", "-p", id]).output()
        };
        String::from_utf8_lossy(&listed.unwrap().stdout).contains(id)
    }

    // What is typed never contains the text the test waits for: the shell has to compute it. So an answer is
    // never mistaken for the echo of the typed line.
    const SAY: &str = if cfg!(windows) {
        "Write-Host ('idearm-' + 'pty-check')\r"
    } else {
        "echo idearm-'pty'-check\r"
    };
    const SIZE: &str = if cfg!(windows) {
        "Write-Host ('size=' + $Host.UI.RawUI.WindowSize.Width + 'x' + $Host.UI.RawUI.WindowSize.Height)\r"
    } else {
        "echo size''=$(stty size | awk '{print $2 \"x\" $1}')\r"
    };
    const BACKGROUND: &str = if cfg!(windows) {
        "$p = Start-Process ping -ArgumentList '-t','127.0.0.1' -NoNewWindow -PassThru; Write-Host ('child' + '=' + $p.Id + '.')\r"
    } else {
        "sleep 600 & echo child''=$!.\r"
    };
    const ENDLESS: &str = if cfg!(windows) {
        "ping -t 127.0.0.1\r"
    } else {
        "ping 127.0.0.1\r"
    };
    // What each answer of the endless command shows. On Unix it is a text the typed line does not have:
    // the echo of that line arrives before the command runs, when Ctrl+C would not reach it.
    const ANSWER: &str = if cfg!(windows) { "127.0.0.1" } else { "bytes from" };

    #[test]
    fn a_shell_in_a_pseudo_terminal_runs_what_is_typed_and_follows_the_size() {
        let temp = TempDir::new();
        let runner = HostTerminalRunner::new();
        assert_eq!(runner.shell_name() == "powershell", cfg!(windows));
        let (session, mut screen) = open(temp.path(), TerminalSize::new(100, 30));
        assert!(session.is_alive());
        assert_eq!(session.wait_exit(Duration::from_millis(20)), None);

        session.send_input(SAY);
        screen.expect(&*session, "idearm-pty-check");

        session.send_input(SIZE);
        screen.expect(&*session, "size=100x30");
        session.resize(TerminalSize::new(90, 20));
        session.send_input(SIZE);
        screen.expect(&*session, "size=90x20");

        session.terminate();
        assert!(session.wait_exit(Duration::from_secs(10)).is_some());
        assert!(!session.is_alive());
    }

    #[test]
    fn a_pseudo_terminal_echoes_keystrokes_and_colors_its_output() {
        let temp = TempDir::new();
        let (session, mut screen) = open(temp.path(), CELLS);
        // A Unix shell only edits a line, and only drops it at Ctrl+C, once its prompt is shown: what is
        // typed earlier stays for the next line. So the prompt is one the test knows when it sees it.
        let prompt = |screen: &mut Screen| {
            if cfg!(unix) {
                screen.expect(&*session, "idearm> ");
            }
        };
        if cfg!(unix) {
            session.send_input("PS1='idearm''> '\r");
        }
        prompt(&mut screen);

        // Typed without a line end: only a terminal echoes it back, a pipe would show nothing.
        session.send_input("idearm-typed");
        screen.expect(&*session, "idearm-typed");
        // Ctrl+C drops the unfinished line.
        session.send_input("\u{3}");
        prompt(&mut screen);

        let colored = if cfg!(windows) {
            "Write-Host ('co' + 'lored') -ForegroundColor Red\r"
        } else {
            "printf '\\033[31mco''lored\\033[0m\\n'\r"
        };
        session.send_input(colored);
        let before = screen.expect(&*session, "colored");
        assert!(
            before.contains("\u{1b}["),
            "no escape sequence before the colored text: {before:?}"
        );
    }

    #[test]
    fn control_c_stops_a_command_that_never_ends() {
        let temp = TempDir::new();
        let (session, mut screen) = open(temp.path(), CELLS);

        session.send_input(ENDLESS);
        screen.expect(&*session, ANSWER);
        // The second answer proves it keeps running.
        screen.expect(&*session, ANSWER);
        session.send_input("\u{3}");
        // What is typed while the command is being interrupted is dropped with it.
        screen.settle();

        // The shell reads the next line only once the command ended.
        session.send_input(SAY);
        screen.expect(&*session, "idearm-pty-check");
        assert!(session.is_alive());
    }

    #[test]
    fn closing_a_terminal_leaves_no_process_behind() {
        let temp = TempDir::new();
        let (session, mut screen) = open(temp.path(), CELLS);

        session.send_input(BACKGROUND);
        screen.expect(&*session, "child=");
        let shown = screen.expect(&*session, ".");
        let child = shown.trim_end_matches('.').to_owned();
        assert!(
            child.chars().all(|digit| digit.is_ascii_digit()) && !child.is_empty(),
            "not a process id: {shown:?}"
        );
        assert!(process_exists(&child), "the background process never started");

        drop(session);

        let deadline = Instant::now() + Duration::from_secs(10);
        while process_exists(&child) {
            assert!(Instant::now() < deadline, "process {child} outlived its terminal");
            thread::sleep(Duration::from_millis(50));
        }
    }
}
