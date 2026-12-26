//! What a run and a debug session share: the emulator's process, how it ended,
//! and the disposable staging folder that is removed afterwards.

use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use idearm_domain::execution::{ExitInfo, SessionState};
use idearm_domain::port::LaunchedProcess;

use crate::support::{delete_quietly, is_regular_file};

/// How long one wait holds the process, so a stop from another thread is never kept waiting for long.
const SLICE: Duration = Duration::from_millis(50);

pub(super) struct DosBoxSession {
    process: Mutex<Box<dyn LaunchedProcess>>,
    session_directory: PathBuf,
    drive_c: PathBuf,
    started: Instant,
    stopped: AtomicBool,
    released: AtomicBool,
    exit: Mutex<Option<ExitInfo>>,
}

impl DosBoxSession {
    pub(super) fn new(process: Box<dyn LaunchedProcess>, session_directory: PathBuf, drive_c: PathBuf) -> Self {
        Self {
            process: Mutex::new(process),
            session_directory,
            drive_c,
            started: Instant::now(),
            stopped: AtomicBool::new(false),
            released: AtomicBool::new(false),
            exit: Mutex::new(None),
        }
    }

    pub(super) fn drive_c(&self) -> &Path {
        &self.drive_c
    }

    pub(super) fn alive(&self) -> bool {
        self.process.lock().unwrap().alive()
    }

    pub(super) fn state(&self) -> SessionState {
        if self.stopped.load(Ordering::SeqCst) {
            SessionState::Stopped
        } else if self.alive() {
            SessionState::Running
        } else {
            SessionState::Exited
        }
    }

    /// How the session ended, waiting up to `timeout` for the emulator. `natural`
    /// describes an emulator that ended on its own, from its exit code and the
    /// time it ran; a stopped session keeps reporting that it was stopped.
    pub(super) fn wait_exit(&self, timeout: Duration, natural: &dyn Fn(i32, Duration) -> ExitInfo) -> Option<ExitInfo> {
        let deadline = Instant::now().checked_add(timeout);
        loop {
            if let Some(exit) = self.exit.lock().unwrap().clone() {
                return Some(exit);
            }
            let remaining = deadline.map_or(SLICE, |deadline| deadline.saturating_duration_since(Instant::now()));
            let code = self.process.lock().unwrap().wait(remaining.min(SLICE));
            if let Some(code) = code {
                let mut exit = self.exit.lock().unwrap();
                if exit.is_none() && !self.stopped.load(Ordering::SeqCst) {
                    *exit = Some(natural(code, self.started.elapsed()));
                }
                if exit.is_some() {
                    return exit.clone();
                }
            }
            if remaining.is_zero() {
                return None;
            }
        }
    }

    pub(super) fn stop(&self) {
        if !self.stopped.swap(true, Ordering::SeqCst) {
            self.process.lock().unwrap().stop();
            self.exit
                .lock()
                .unwrap()
                .get_or_insert_with(|| ExitInfo::stopped(self.started.elapsed()));
        }
    }

    /// Removes the staging copy, once. Windows may still hold a handle; the next run sweeps what is left.
    pub(super) fn release(&self) {
        if !self.released.swap(true, Ordering::SeqCst) {
            delete_quietly(&self.session_directory);
        }
    }

    /// How an emulator that ended on its own ended. The batch writes the program's status when the program
    /// ends; DOSBox itself reports nothing about it. Without a valid status the emulator went away while
    /// the program was still running: its window was closed or its process was ended, and its own exit
    /// code says nothing about the program.
    pub(super) fn natural_exit(&self, process_exit_code: i32, duration: Duration, what: &str) -> ExitInfo {
        let recorded = self
            .exit_sentinel()
            .and_then(|content| {
                content
                    .strip_prefix("RC=")
                    .unwrap_or(&content)
                    .trim()
                    .parse::<i32>()
                    .ok()
            })
            .filter(|code| (0..=255).contains(code));
        match recorded {
            Some(code) => ExitInfo::error(code, duration, format!("{what} terminated with exit code {code}")),
            None => ExitInfo::interrupted(
                process_exit_code,
                duration,
                format!(
                    "DOSBox was closed before the program finished; DOSBox's own exit code was {process_exit_code}"
                ),
            ),
        }
    }

    /// The text of the exit sentinel the generated batch left on drive C:, if any.
    fn exit_sentinel(&self) -> Option<String> {
        let sentinel = self.drive_c.join(super::EXIT_SENTINEL);
        if !is_regular_file(&sentinel) {
            return None;
        }
        std::fs::read(&sentinel)
            .ok()
            .map(|bytes| String::from_utf8_lossy(&bytes).trim().to_string())
    }
}
