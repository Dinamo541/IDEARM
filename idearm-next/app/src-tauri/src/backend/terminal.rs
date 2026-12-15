//! The shell sessions of the terminal panel, each in a pseudo-terminal. Each one reports through
//! `terminal-event` what its shell writes and when it ends.

use std::collections::HashMap;
use std::env;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;

use idearm_contract::events::{TerminalEvent, TerminalMessage};
use idearm_contract::{CommandError, TerminalId};
use idearm_domain::port::{TerminalRunner, TerminalSession, TerminalSize};

use super::{Backend, locked, wire};

/// How often a session is asked whether its shell ended.
const POLL: Duration = Duration::from_millis(100);

/// Where a terminal reports; the window in the application.
pub type Emit = Arc<dyn Fn(TerminalMessage) + Send + Sync>;

struct Terminal {
    session: Mutex<Box<dyn TerminalSession>>,
    /// The user closed it, so its exit code is not news.
    closed: AtomicBool,
}

/// The shell sessions that are running.
#[derive(Default)]
pub(super) struct Terminals {
    last: AtomicU32,
    sessions: Arc<Mutex<HashMap<u32, Arc<Terminal>>>>,
}

impl Terminals {
    /// Starts a shell in the folder, in a terminal of the given size. `Started` is sent before anything the
    /// shell writes, and `Exited` once. A shell that cannot start is only an error: no terminal exists, so no
    /// event speaks of one.
    pub fn start(
        &self,
        runner: &dyn TerminalRunner,
        folder: &Path,
        size: TerminalSize,
        emit: Emit,
    ) -> Result<TerminalId, CommandError> {
        let id = self.last.fetch_add(1, Ordering::Relaxed) + 1;
        let send = Arc::new(move |event| {
            emit(TerminalMessage {
                terminal: TerminalId(id),
                event,
            })
        });
        // What the shell writes before `Started` was sent waits here; `None` once it was.
        let early = Arc::new(Mutex::new(Some(Vec::new())));
        let output = {
            let (send, early) = (Arc::clone(&send), Arc::clone(&early));
            move |text: String| match locked(&early).as_mut() {
                Some(waiting) => waiting.push(text),
                None => send(TerminalEvent::Output { text }),
            }
        };
        let session = runner
            .start_session(folder, size, Box::new(output))
            .map_err(wire::error)?;
        {
            let mut early = locked(&early);
            send(TerminalEvent::Started {
                shell: runner.shell_name(),
                working_directory: wire::path(folder),
            });
            for text in early.take().unwrap_or_default() {
                send(TerminalEvent::Output { text });
            }
        }
        let terminal = Arc::new(Terminal {
            session: Mutex::new(session),
            closed: AtomicBool::new(false),
        });
        locked(&self.sessions).insert(id, Arc::clone(&terminal));

        let sessions = Arc::clone(&self.sessions);
        thread::spawn(move || {
            let exit_code = loop {
                let (exit_code, alive) = {
                    let session = locked(&terminal.session);
                    (session.wait_exit(Duration::ZERO), session.is_alive())
                };
                if exit_code.is_some() || !alive {
                    break exit_code;
                }
                thread::sleep(POLL);
            };
            locked(&sessions).remove(&id);
            let closed = terminal.closed.load(Ordering::SeqCst);
            send(TerminalEvent::Exited {
                exit_code: exit_code.filter(|_| !closed),
            });
        });
        Ok(TerminalId(id))
    }

    fn running(&self, terminal: TerminalId) -> Result<Arc<Terminal>, CommandError> {
        locked(&self.sessions)
            .get(&terminal.0)
            .cloned()
            .ok_or_else(|| CommandError {
                code: "terminal.closed".into(),
                message: format!("Terminal {} is closed.", terminal.0),
                arguments: vec![terminal.0.to_string()],
            })
    }

    /// Types the text into the terminal exactly as given: keystrokes, control characters and the answers of
    /// the terminal to what the shell asks.
    pub fn write(&self, terminal: TerminalId, text: &str) -> Result<(), CommandError> {
        let terminal = self.running(terminal)?;
        locked(&terminal.session).send_input(text);
        Ok(())
    }

    /// Tells the shell how many cells the panel shows now.
    pub fn resize(&self, terminal: TerminalId, size: TerminalSize) -> Result<(), CommandError> {
        let terminal = self.running(terminal)?;
        locked(&terminal.session).resize(size);
        Ok(())
    }

    /// Ends the shell and everything it started. Closing a terminal that already ended does nothing.
    pub fn close(&self, terminal: TerminalId) {
        if let Ok(terminal) = self.running(terminal) {
            terminal.closed.store(true, Ordering::SeqCst);
            locked(&terminal.session).terminate();
        }
    }
}

impl Backend {
    /// Starts a shell in the folder, or in the user's home when the window names none.
    pub fn terminal_start(
        &self,
        working_directory: Option<String>,
        columns: u16,
        rows: u16,
        emit: Emit,
    ) -> Result<TerminalId, CommandError> {
        let home = || env::home_dir().unwrap_or_else(|| PathBuf::from("."));
        let folder = working_directory.map_or_else(home, PathBuf::from);
        self.terminals.start(
            &self.services.terminals,
            &folder,
            TerminalSize::new(columns, rows),
            emit,
        )
    }

    pub fn terminal_write(&self, terminal: TerminalId, text: &str) -> Result<(), CommandError> {
        self.terminals.write(terminal, text)
    }

    pub fn terminal_resize(&self, terminal: TerminalId, columns: u16, rows: u16) -> Result<(), CommandError> {
        self.terminals.resize(terminal, TerminalSize::new(columns, rows))
    }

    pub fn terminal_close(&self, terminal: TerminalId) {
        self.terminals.close(terminal);
    }
}

#[cfg(test)]
mod tests {
    use std::time::Instant;

    use idearm_domain::CodedError;
    use idearm_infrastructure::process::HostTerminalRunner;

    use super::*;

    type Output = Box<dyn Fn(String) + Send + Sync>;

    /// What a scripted shell shares with the test that drives it.
    #[derive(Default)]
    struct Script {
        typed: Mutex<Vec<String>>,
        sizes: Mutex<Vec<TerminalSize>>,
        exit_code: Mutex<Option<i32>>,
        output: Mutex<Option<Output>>,
    }

    struct ScriptedShell {
        script: Arc<Script>,
        /// What the shell writes while it starts.
        banner: Option<&'static str>,
        fails: bool,
    }

    impl ScriptedShell {
        fn new() -> Self {
            Self {
                script: Arc::default(),
                banner: None,
                fails: false,
            }
        }
    }

    impl TerminalRunner for ScriptedShell {
        fn shell_name(&self) -> String {
            "scripted".into()
        }

        fn start_session(
            &self,
            _folder: &Path,
            size: TerminalSize,
            output: Output,
        ) -> Result<Box<dyn TerminalSession>, CodedError> {
            if self.fails {
                return Err(CodedError::new("terminal.launch.failed", "No shell."));
            }
            self.script.sizes.lock().unwrap().push(size);
            if let Some(banner) = self.banner {
                output(banner.into());
            }
            *self.script.output.lock().unwrap() = Some(output);
            Ok(Box::new(ScriptedSession(Arc::clone(&self.script))))
        }
    }

    struct ScriptedSession(Arc<Script>);

    impl TerminalSession for ScriptedSession {
        fn send_input(&self, input: &str) {
            self.0.typed.lock().unwrap().push(input.into());
        }

        fn resize(&self, size: TerminalSize) {
            self.0.sizes.lock().unwrap().push(size);
        }

        fn on_output(&self, _listener: Output) {}

        fn is_alive(&self) -> bool {
            self.0.exit_code.lock().unwrap().is_none()
        }

        fn terminate(&self) {
            *self.0.exit_code.lock().unwrap() = Some(1);
        }

        fn wait_exit(&self, _timeout: Duration) -> Option<i32> {
            *self.0.exit_code.lock().unwrap()
        }
    }

    /// What the window would receive, by the `type` each event has on the wire.
    #[derive(Default, Clone)]
    struct Window(Arc<Mutex<Vec<TerminalMessage>>>);

    impl Window {
        fn emit(&self) -> Emit {
            let window = self.clone();
            Arc::new(move |message| window.0.lock().unwrap().push(message))
        }

        fn events(&self) -> Vec<TerminalEvent> {
            self.0
                .lock()
                .unwrap()
                .iter()
                .map(|message| message.event.clone())
                .collect()
        }

        /// Waits until an event the test expects arrived.
        fn wait_for(&self, expected: impl Fn(&TerminalEvent) -> bool) -> Vec<TerminalEvent> {
            let deadline = Instant::now() + Duration::from_secs(60);
            loop {
                let events = self.events();
                if events.iter().any(&expected) {
                    return events;
                }
                assert!(Instant::now() < deadline, "the event never arrived: {events:?}");
                thread::sleep(Duration::from_millis(10));
            }
        }
    }

    const SIZE: TerminalSize = TerminalSize { columns: 80, rows: 24 };

    fn exited(event: &TerminalEvent) -> bool {
        matches!(event, TerminalEvent::Exited { .. })
    }

    #[test]
    fn a_terminal_starts_with_its_size_and_takes_keystrokes_and_resizes_as_they_come() {
        let shell = ScriptedShell {
            banner: Some("ready> "),
            ..ScriptedShell::new()
        };
        let (window, terminals) = (Window::default(), Terminals::default());

        let id = terminals.start(&shell, Path::new("work"), SIZE, window.emit()).unwrap();
        terminals.write(id, "di").unwrap();
        terminals.write(id, "r\r").unwrap();
        terminals.write(id, "\u{1b}[A\u{3}").unwrap();
        terminals.resize(id, TerminalSize::new(120, 30)).unwrap();

        // Nothing is added or taken away: the shell sees the keys as they were pressed.
        assert_eq!(*shell.script.typed.lock().unwrap(), ["di", "r\r", "\u{1b}[A\u{3}"]);
        assert_eq!(
            *shell.script.sizes.lock().unwrap(),
            [SIZE, TerminalSize { columns: 120, rows: 30 }]
        );
        // The window drops the output of a terminal it has not seen start, so the start comes first.
        let started = TerminalEvent::Started {
            shell: "scripted".into(),
            working_directory: "work".into(),
        };
        assert_eq!(
            window.events(),
            [started, TerminalEvent::Output { text: "ready> ".into() }]
        );
        assert!(window.0.lock().unwrap().iter().all(|message| message.terminal == id));
    }

    #[test]
    fn a_shell_that_ends_reports_its_exit_code_and_takes_no_more_input() {
        let (shell, window, terminals) = (ScriptedShell::new(), Window::default(), Terminals::default());
        let id = terminals.start(&shell, Path::new("work"), SIZE, window.emit()).unwrap();

        *shell.script.exit_code.lock().unwrap() = Some(3);

        let events = window.wait_for(exited);
        assert_eq!(events.last(), Some(&TerminalEvent::Exited { exit_code: Some(3) }));
        assert_eq!(terminals.write(id, "dir\n").unwrap_err().code, "terminal.closed");
        assert_eq!(terminals.resize(id, SIZE).unwrap_err().code, "terminal.closed");
        terminals.close(id);
    }

    #[test]
    fn closing_a_terminal_ends_its_shell_without_an_exit_code() {
        let (shell, window, terminals) = (ScriptedShell::new(), Window::default(), Terminals::default());
        let id = terminals.start(&shell, Path::new("work"), SIZE, window.emit()).unwrap();

        terminals.close(id);

        let events = window.wait_for(exited);
        assert_eq!(events.iter().filter(|event| exited(event)).count(), 1);
        assert_eq!(events.last(), Some(&TerminalEvent::Exited { exit_code: None }));
    }

    #[test]
    fn a_shell_that_cannot_start_is_reported_and_leaves_no_running_terminal() {
        let shell = ScriptedShell {
            fails: true,
            ..ScriptedShell::new()
        };
        let (window, terminals) = (Window::default(), Terminals::default());

        let failure = terminals
            .start(&shell, Path::new("work"), SIZE, window.emit())
            .unwrap_err();

        assert_eq!(failure.code, "terminal.launch.failed");
        assert_eq!(window.events(), []);
    }

    #[test]
    fn each_terminal_has_its_own_number() {
        let (shell, window, terminals) = (ScriptedShell::new(), Window::default(), Terminals::default());

        let first = terminals.start(&shell, Path::new("work"), SIZE, window.emit()).unwrap();
        let second = terminals.start(&shell, Path::new("work"), SIZE, window.emit()).unwrap();

        assert_eq!((first, second), (TerminalId(1), TerminalId(2)));
    }

    /// The real shell of this machine, through the same path the window uses.
    #[test]
    fn the_shell_of_this_machine_runs_a_typed_command() {
        let (window, terminals) = (Window::default(), Terminals::default());
        let id = terminals
            .start(&HostTerminalRunner::new(), &env::temp_dir(), SIZE, window.emit())
            .unwrap();

        // The shell has to compute the answer, so the echo of the typed keys is not mistaken for it:
        // PowerShell on Windows, the user's shell elsewhere.
        let typed = if cfg!(windows) {
            "echo ('idearm-' + 'terminal-check')\r"
        } else {
            "echo idearm-'terminal'-check\r"
        };
        terminals.write(id, typed).unwrap();

        let shown = |events: &[TerminalEvent]| -> String {
            events
                .iter()
                .filter_map(|event| match event {
                    TerminalEvent::Output { text } => Some(text.as_str()),
                    _ => None,
                })
                .collect()
        };
        let deadline = Instant::now() + Duration::from_secs(60);
        let mut asked = false;
        while !shown(&window.events()).contains("idearm-terminal-check") {
            // ConPTY asks where the cursor is before it lets the shell write; the panel's terminal answers.
            if !asked && shown(&window.events()).contains("\u{1b}[6n") {
                terminals.write(id, "\u{1b}[1;1R").unwrap();
                asked = true;
            }
            assert!(
                Instant::now() < deadline,
                "no answer from the shell: {:?}",
                window.events()
            );
            thread::sleep(Duration::from_millis(20));
        }
        assert!(matches!(window.events()[0], TerminalEvent::Started { .. }));
        assert!(!window.events().iter().any(exited), "the shell is still running");

        terminals.close(id);
        window.wait_for(exited);
    }
}
