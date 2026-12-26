//! Building, running and debugging. Each task works on its own thread and
//! reports through the event channels of `idearm-contract`.

use std::collections::{HashMap, VecDeque};
use std::panic::{self, AssertUnwindSafe};
use std::path::Path;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};
use std::thread;

use idearm_application::{BuildEvent, CleanProject, ManageBreakpoints, RunEvent, RunEventSink, RunResult};
use idearm_contract::events::{self, TaskEvent};
use idearm_contract::{
    Breakpoint, CallFrame, CommandError, DebugCapability, DisasmLine, MemoryAddress, MemoryAddressing, MemoryView,
    PackagedProject, RegisterState, StackFrame, TaskId,
};
use idearm_domain::CodedError;
use idearm_domain::build::{BuildStatus, CancellationToken};
use idearm_domain::debug::DebugEvent;
use idearm_domain::diagnostic::{Diagnostic, Severity};
use idearm_domain::execution::{ExecutionSession, SessionState};
use idearm_domain::port::{DebugEventSink, DebugSession};

use super::{Backend, session_log, wire};

/// What a task that broke inside the IDE is reported with.
const CRASHED: &str = "The task ended because of an internal error.";

/// How many finished tasks are remembered, so the last state of a program that ended can still be read.
const FINISHED_KEPT: usize = 8;

/// A build, run or debug session, running or finished.
#[derive(Clone)]
struct Task {
    project_root: String,
    cancellation: CancellationToken,
    run: Option<Arc<dyn ExecutionSession>>,
    debug: Option<Arc<dyn DebugSession>>,
    /// A run or a debug session, of which only one is alive at a time; a build is not one.
    program: bool,
    finished: bool,
}

/// The tasks the commands can address: the ones that run and the last ones that ended.
#[derive(Default)]
pub(super) struct Tasks {
    last: AtomicU32,
    entries: Mutex<Entries>,
}

#[derive(Default)]
struct Entries {
    tasks: HashMap<u32, Task>,
    /// The tasks that ended, oldest first.
    finished: VecDeque<u32>,
}

impl Tasks {
    fn entries(&self) -> MutexGuard<'_, Entries> {
        self.entries.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    /// Registers a task that starts now. Identifiers start at 1.
    fn start(&self, project_root: &str) -> (u32, CancellationToken) {
        let id = self.last.fetch_add(1, Ordering::Relaxed) + 1;
        let cancellation = CancellationToken::new();
        let task = Task {
            project_root: project_root.into(),
            cancellation: cancellation.clone(),
            run: None,
            debug: None,
            program: false,
            finished: false,
        };
        self.entries().tasks.insert(id, task);
        (id, cancellation)
    }

    /// Registers a run or a debug session that starts now. It is refused while another one is alive:
    /// two programs would share the console, the debug views and the Stop button of one window.
    fn start_program(&self, project_root: &str) -> Result<(u32, CancellationToken), CommandError> {
        let mut entries = self.entries();
        if entries.tasks.values().any(|task| task.program && !task.finished) {
            return Err(CommandError {
                code: "task.program-running".into(),
                message: "A program is already running. Stop it before starting another one.".into(),
                arguments: Vec::new(),
            });
        }
        let id = self.last.fetch_add(1, Ordering::Relaxed) + 1;
        let cancellation = CancellationToken::new();
        let task = Task {
            project_root: project_root.into(),
            cancellation: cancellation.clone(),
            run: None,
            debug: None,
            program: true,
            finished: false,
        };
        entries.tasks.insert(id, task);
        Ok((id, cancellation))
    }

    /// Marks a task as ended. It stays readable until enough later tasks have ended.
    fn finish(&self, id: u32) {
        let mut entries = self.entries();
        let Some(task) = entries.tasks.get_mut(&id) else { return };
        task.finished = true;
        entries.finished.push_back(id);
        while entries.finished.len() > FINISHED_KEPT {
            if let Some(forgotten) = entries.finished.pop_front() {
                entries.tasks.remove(&forgotten);
            }
        }
    }

    fn attach_run(&self, id: u32, session: Arc<dyn ExecutionSession>) {
        if let Some(task) = self.entries().tasks.get_mut(&id) {
            task.run = Some(session);
        }
    }

    fn attach_debug(&self, id: u32, session: Arc<dyn DebugSession>) {
        if let Some(task) = self.entries().tasks.get_mut(&id) {
            task.debug = Some(session);
        }
    }

    fn get(&self, task: TaskId) -> Result<Task, CommandError> {
        self.entries().tasks.get(&task.0).cloned().ok_or_else(|| CommandError {
            code: "task.unknown".into(),
            message: format!("Task {} does not exist.", task.0),
            arguments: vec![task.0.to_string()],
        })
    }

    /// The debug session of a task, also after the program ended.
    fn debug_session(&self, task: TaskId) -> Result<Arc<dyn DebugSession>, CommandError> {
        self.get(task)?.debug.ok_or_else(|| CommandError {
            code: "task.not-debugging".into(),
            message: format!("Task {} has no debug session.", task.0),
            arguments: vec![task.0.to_string()],
        })
    }

    /// The debug sessions of a project that are still running.
    pub(super) fn debug_sessions_of(&self, project_root: &str) -> Vec<Arc<dyn DebugSession>> {
        let entries = self.entries();
        let running = entries
            .tasks
            .values()
            .filter(|task| !task.finished && task.project_root == project_root);
        running.filter_map(|task| task.debug.clone()).collect()
    }
}

// ---------------------------------------------------------------- build and run

impl Backend {
    /// Runs `work` on a new thread as a task that `stop_task` can cancel. A task always ends: if `work`
    /// panics, the task is finished all the same and `crashed` tells the window, which would otherwise
    /// wait for an ending for ever.
    fn spawn(
        self: &Arc<Self>,
        project_root: &str,
        work: impl FnOnce(&Arc<Backend>, TaskId, &CancellationToken) + Send + 'static,
        crashed: impl FnOnce(TaskId, idearm_contract::Diagnostic) + Send + 'static,
    ) -> TaskId {
        self.launch(self.tasks.start(project_root), work, crashed)
    }

    /// As [`Backend::spawn`], for a run or a debug session: refused while another one is alive.
    fn spawn_program(
        self: &Arc<Self>,
        project_root: &str,
        work: impl FnOnce(&Arc<Backend>, TaskId, &CancellationToken) + Send + 'static,
        crashed: impl FnOnce(TaskId, idearm_contract::Diagnostic) + Send + 'static,
    ) -> Result<TaskId, CommandError> {
        Ok(self.launch(self.tasks.start_program(project_root)?, work, crashed))
    }

    fn launch(
        self: &Arc<Self>,
        (id, cancellation): (u32, CancellationToken),
        work: impl FnOnce(&Arc<Backend>, TaskId, &CancellationToken) + Send + 'static,
        crashed: impl FnOnce(TaskId, idearm_contract::Diagnostic) + Send + 'static,
    ) -> TaskId {
        let backend = Arc::clone(self);
        thread::spawn(move || {
            let outcome = panic::catch_unwind(AssertUnwindSafe(|| work(&backend, TaskId(id), &cancellation)));
            backend.tasks.finish(id);
            if outcome.is_err() {
                let problem = Diagnostic::new(Severity::Error, "task.crashed", CRASHED, None, "idearm", "");
                crashed(TaskId(id), wire::diagnostic(problem));
            }
        });
        TaskId(id)
    }

    /// Builds in the background; `emit` receives what happens.
    pub fn build_project(
        self: &Arc<Self>,
        project_root: String,
        configuration: String,
        emit: impl Fn(TaskEvent<events::BuildEvent>) + Send + Sync + 'static,
    ) -> TaskId {
        let emit = Arc::new(self.logged(&project_root, session_log::build_ending, emit));
        let (report, crashed_configuration) = (Arc::clone(&emit), configuration.clone());
        self.spawn(
            &project_root.clone(),
            move |backend, task, cancellation| {
                let report = |event| {
                    // The warnings of every source follow the build's own problems, unless it was stopped.
                    let event = match event {
                        BuildEvent::Finished(mut result) if result.status != BuildStatus::Cancelled => {
                            result.diagnostics.extend(backend.project_warnings(&project_root));
                            BuildEvent::Finished(result)
                        }
                        other => other,
                    };
                    report(TaskEvent {
                        task,
                        event: wire::build_event(event),
                    })
                };
                let builder = backend.services.build_project();
                builder.execute(Path::new(&project_root), &configuration, cancellation, &report);
            },
            move |task, problem| {
                let result = idearm_contract::BuildResult {
                    status: idearm_contract::BuildStatus::Failed,
                    configuration: crashed_configuration,
                    diagnostics: vec![problem],
                    artifacts: Vec::new(),
                    output: String::new(),
                };
                emit(TaskEvent {
                    task,
                    event: events::BuildEvent::Finished { result },
                });
            },
        )
    }

    /// Makes the distribution of the project in its `dist/` folder. Waits for the build that may be using
    /// the project, and builds its release configuration when that is not current.
    pub fn package_project(&self, project_root: &str) -> Result<PackagedProject, CommandError> {
        let builder = self.services.build_project();
        let packaged = self
            .services
            .package_project(&builder)
            .execute(Path::new(project_root), &CancellationToken::new())
            .map_err(wire::error)?;
        let name = |file: &Path| {
            file.file_name()
                .unwrap_or(file.as_os_str())
                .to_string_lossy()
                .into_owned()
        };
        Ok(PackagedProject {
            directory: wire::path(&packaged.dist_directory),
            executable: name(&packaged.main_executable),
            launcher: packaged.launcher_script.as_deref().map(name),
            files: u32::try_from(packaged.packaged_files.len()).unwrap_or(u32::MAX),
            warnings: packaged.warnings,
        })
    }

    /// Waits for the build that may be using the project.
    pub fn clean_project(&self, project_root: &str) -> Result<(), CommandError> {
        CleanProject::new(&self.services.workspace)
            .execute(Path::new(project_root))
            .map_err(wire::error)
    }

    /// Builds if needed and runs in the background; `emit` receives what happens.
    pub fn run_project(
        self: &Arc<Self>,
        project_root: String,
        configuration: String,
        emit: impl Fn(TaskEvent<events::RunEvent>) + Send + Sync + 'static,
    ) -> Result<TaskId, CommandError> {
        let emit = Arc::new(self.logged(&project_root, session_log::run_ending, emit));
        let (crashed, root) = (Arc::clone(&emit), project_root.clone());
        let work = move |backend: &Arc<Backend>, task: TaskId, cancellation: &CancellationToken| {
            let builder = backend.services.build_project();
            let runner = backend.services.run_project(&builder);
            let emit = Arc::new(move |event| emit(TaskEvent { task, event }));
            let exited = Arc::new(AtomicBool::new(false));
            let sink: RunEventSink = {
                let (backend, emit, exited) = (Arc::clone(backend), Arc::clone(&emit), Arc::clone(&exited));
                Arc::new(move |event| {
                    if let RunEvent::SessionAttached(session) = &event {
                        backend.tasks.attach_run(task.0, Arc::clone(session));
                    }
                    exited.fetch_or(matches!(event, RunEvent::Exited(_)), Ordering::SeqCst);
                    if let Some(event) = wire::run_event(event) {
                        emit(event);
                    }
                })
            };
            let result = runner.execute(Path::new(&project_root), &configuration, None, cancellation, &sink);
            if !exited.load(Ordering::SeqCst) {
                emit(run_ending(result));
            }
        };
        self.spawn_program(&root, work, move |task, problem| {
            let event = events::RunEvent::Failed {
                diagnostics: vec![problem],
                message: CRASHED.into(),
            };
            crashed(TaskEvent { task, event });
        })
    }

    /// Stopping a task that already ended does nothing.
    pub fn stop_task(&self, task: TaskId) -> Result<(), CommandError> {
        self.tasks.get(task)?.cancellation.cancel();
        Ok(())
    }

    pub fn send_program_input(&self, task: TaskId, text: &str) -> Result<(), CommandError> {
        let task = self.tasks.get(task)?;
        if let Some(session) = task.debug {
            session.send_input(text);
        } else if let Some(session) = task.run {
            session.send_input(text);
        }
        Ok(())
    }
}

/// What ends a run whose program reported no exit: it was stopped before it started, or it never started.
fn run_ending(result: RunResult) -> events::RunEvent {
    match result.exit_info {
        Some(exit) => events::RunEvent::Exited {
            exit_info: wire::exit_info(exit),
        },
        None => events::RunEvent::Failed {
            diagnostics: wire::diagnostics(result.diagnostics),
            message: result.output,
        },
    }
}

// ---------------------------------------------------------------- debugging

impl Backend {
    /// Builds the configuration if needed and debugs it in the background; `emit` receives what happens.
    pub fn debug_start(
        self: &Arc<Self>,
        project_root: String,
        configuration: String,
        emit: impl Fn(TaskEvent<events::DebugEvent>) + Send + Sync + 'static,
    ) -> Result<TaskId, CommandError> {
        let emit = Arc::new(self.logged(&project_root, session_log::debug_ending, emit));
        let (crashed, root) = (Arc::clone(&emit), project_root.clone());
        let work = move |backend: &Arc<Backend>, task: TaskId, cancellation: &CancellationToken| {
            let builder = backend.services.build_project();
            let debugger = backend.services.debug_project(&builder);
            let report = Arc::new(DebugReport::new(move |event| emit(TaskEvent { task, event })));
            let sink: DebugEventSink = {
                let (backend, report) = (Arc::clone(backend), Arc::clone(&report));
                Arc::new(move |event| {
                    if let DebugEvent::SessionAttached(session) = &event {
                        backend.tasks.attach_debug(task.0, Arc::clone(session));
                        report.attached();
                    }
                    if let Some(event) = wire::debug_event(event) {
                        report.event(event);
                    }
                })
            };
            let result = debugger.execute(Path::new(&project_root), &configuration, cancellation, &sink);
            let failed = result.state == SessionState::Failed;
            report.finish(failed, wire::diagnostics(result.diagnostics), result.output);
        };
        self.spawn_program(&root, work, move |task, problem| {
            let event = events::DebugEvent::Failed {
                diagnostics: vec![problem],
                message: CRASHED.into(),
            };
            crashed(TaskEvent { task, event });
        })
    }

    pub fn debug_continue(&self, task: TaskId) -> Result<(), CommandError> {
        self.tasks.debug_session(task).map(|session| session.resume())
    }

    pub fn debug_step_into(&self, task: TaskId) -> Result<(), CommandError> {
        self.tasks.debug_session(task).map(|session| session.step_into())
    }

    pub fn debug_step_over(&self, task: TaskId) -> Result<(), CommandError> {
        self.tasks.debug_session(task).map(|session| session.step_over())
    }

    pub fn debug_step_out(&self, task: TaskId) -> Result<(), CommandError> {
        self.tasks.debug_session(task).map(|session| session.step_out())
    }

    pub fn debug_pause(&self, task: TaskId) -> Result<(), CommandError> {
        self.tasks.debug_session(task).map(|session| session.pause())
    }

    pub fn debug_capabilities(&self, task: TaskId) -> Result<Vec<DebugCapability>, CommandError> {
        Ok(self
            .tasks
            .debug_session(task)?
            .capabilities()
            .into_iter()
            .map(wire::capability)
            .collect())
    }

    /// How the session says its program addresses memory.
    pub fn debug_memory_addressing(&self, task: TaskId) -> Result<MemoryAddressing, CommandError> {
        Ok(wire::memory_addressing(
            self.tasks.debug_session(task)?.memory_addressing(),
        ))
    }

    pub fn debug_registers(&self, task: TaskId) -> Result<RegisterState, CommandError> {
        Ok(wire::registers(self.tasks.debug_session(task)?.registers()))
    }

    pub fn debug_read_memory(
        &self,
        task: TaskId,
        address: MemoryAddress,
        length: usize,
    ) -> Result<MemoryView, CommandError> {
        let session = self.tasks.debug_session(task)?;
        let view = match address {
            MemoryAddress::Segmented { segment, offset } => session.read_memory(segment, offset, length),
            MemoryAddress::Flat { address } => {
                let named = session.registers().extended_value(&address);
                let flat = named
                    .or_else(|| u64::from_str_radix(&address, 16).ok())
                    .ok_or_else(|| CommandError {
                        code: "debug.memory.address.invalid".into(),
                        message: format!("{address} is not an address or a register."),
                        arguments: vec![address],
                    })?;
                session.read_flat_memory(flat, length)
            }
        };
        Ok(wire::memory(view))
    }

    pub fn debug_stack(&self, task: TaskId, depth: usize) -> Result<Vec<StackFrame>, CommandError> {
        Ok(self
            .tasks
            .debug_session(task)?
            .stack(depth)
            .into_iter()
            .map(wire::stack_frame)
            .collect())
    }

    pub fn debug_call_stack(&self, task: TaskId) -> Result<Vec<CallFrame>, CommandError> {
        const DEPTH: usize = 64;
        let frames = self
            .tasks
            .debug_session(task)?
            .call_stack(DEPTH)
            .into_iter()
            .map(wire::call_frame);
        let project_root = self.tasks.get(task)?.project_root;
        let frames = frames.map(|frame| CallFrame {
            // A debugger without symbols knows the line: the procedure or label above it names the frame.
            function: match self.code_symbol_at(&project_root, &frame.file, frame.line) {
                Some(name) if frame.function == idearm_domain::debug::CallFrame::UNKNOWN_FUNCTION => name,
                _ => frame.function,
            },
            // A frame of an implicit project names the file of the user's folder, never its mirror.
            file: self.shown_path(task, &frame.file),
            ..frame
        });
        Ok(frames.collect())
    }

    pub fn debug_disassemble(&self, task: TaskId, count: usize) -> Result<Vec<DisasmLine>, CommandError> {
        Ok(self
            .tasks
            .debug_session(task)?
            .disassemble(count)
            .into_iter()
            .map(wire::disasm_line)
            .collect())
    }

    pub fn list_breakpoints(&self, project_root: &str) -> Result<Vec<Breakpoint>, CommandError> {
        let breakpoints = ManageBreakpoints::new(&self.services.breakpoints)
            .breakpoints(Path::new(project_root))
            .map_err(wire::error)?;
        Ok(breakpoints.iter().map(wire::breakpoint).collect())
    }

    pub fn toggle_breakpoint(
        &self,
        project_root: &str,
        path: &str,
        line: u32,
    ) -> Result<Vec<Breakpoint>, CommandError> {
        self.change_breakpoints(project_root, |manager, root| {
            manager.toggle_breakpoint(root, path, line).map(drop)
        })
    }

    /// A disabled breakpoint keeps its line and does not stop the program.
    pub fn set_breakpoint_enabled(
        &self,
        project_root: &str,
        path: &str,
        line: u32,
        enabled: bool,
    ) -> Result<Vec<Breakpoint>, CommandError> {
        self.change_breakpoints(project_root, |manager, root| {
            manager.set_breakpoint_enabled(root, path, line, enabled)
        })
    }

    pub fn clear_breakpoints(&self, project_root: &str) -> Result<Vec<Breakpoint>, CommandError> {
        self.change_breakpoints(project_root, |manager, root| manager.clear_breakpoints(root))
    }

    /// Returns the project's breakpoints after the change, and hands them to its running debug sessions.
    fn change_breakpoints(
        &self,
        project_root: &str,
        change: impl FnOnce(&ManageBreakpoints, &Path) -> Result<(), CodedError>,
    ) -> Result<Vec<Breakpoint>, CommandError> {
        let manager = ManageBreakpoints::new(&self.services.breakpoints);
        let root = Path::new(project_root);
        change(&manager, root).map_err(wire::error)?;
        let breakpoints = manager.breakpoints(root).map_err(wire::error)?;
        for session in self.tasks.debug_sessions_of(project_root) {
            session.set_breakpoints(&breakpoints);
        }
        Ok(breakpoints.iter().map(wire::breakpoint).collect())
    }

    /// A watch: `None` when the session cannot read the expression where the program stands.
    pub fn debug_evaluate(&self, task: TaskId, expression: &str) -> Result<Option<String>, CommandError> {
        Ok(self.tasks.debug_session(task)?.evaluate_expression(expression))
    }
}

/// Decides how a debug task ends for the window. The use case closes a session that could not be launched
/// with a problem and an exit code, and one that was never tried with nothing at all; the window gets one
/// `Failed` for both, and the usual `Exited` or `Stopped` for a session that did start.
struct DebugReport<F> {
    emit: F,
    state: Mutex<Reported>,
}

#[derive(Default)]
struct Reported {
    /// A session was launched, so what it reports is real.
    attached: bool,
    ended: bool,
    /// Problems and the ending reported before any session was launched.
    held: Vec<events::DebugEvent>,
}

impl<F: Fn(events::DebugEvent)> DebugReport<F> {
    fn new(emit: F) -> Self {
        Self {
            emit,
            state: Mutex::default(),
        }
    }

    fn state(&self) -> MutexGuard<'_, Reported> {
        self.state.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    /// Sends the events once the state is no longer locked, so a slow window never blocks the session.
    fn send(&self, events: Vec<events::DebugEvent>) {
        for event in events {
            (self.emit)(event);
        }
    }

    /// The session is in the task's entry: the window is told, so it asks what the session can do
    /// now and not before.
    fn attached(&self) {
        let mut held = {
            let mut state = self.state();
            state.attached = true;
            std::mem::take(&mut state.held)
        };
        held.push(events::DebugEvent::Attached);
        self.send(held);
    }

    fn event(&self, event: events::DebugEvent) {
        use events::DebugEvent::{Exited, Failed, Problem, Stopped};
        let ending = matches!(event, Exited { .. } | Stopped | Failed { .. });
        {
            let mut state = self.state();
            state.ended |= ending;
            if !state.attached && (ending || matches!(event, Problem { .. })) {
                return state.held.push(event);
            }
        }
        (self.emit)(event);
    }

    /// Called once the use case returned. `failed` says it ended in failure, with these problems.
    fn finish(&self, failed: bool, diagnostics: Vec<idearm_contract::Diagnostic>, message: String) {
        let (mut events, never_started, ended) = {
            let mut state = self.state();
            (std::mem::take(&mut state.held), failed && !state.attached, state.ended)
        };
        if never_started {
            events = vec![events::DebugEvent::Failed { diagnostics, message }];
        } else if !ended {
            // Cancelled before anything started: nothing was reported, and the window still waits for an ending.
            events.push(events::DebugEvent::Stopped);
        }
        self.send(events);
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use idearm_domain::debug::{MemoryAddressing as Addressing, RegisterState as Registers};
    use idearm_domain::diagnostic::{Diagnostic, Severity};
    use idearm_domain::execution::ExitInfo;

    use super::*;
    use crate::backend::composition::Composition;

    /// A session that only knows its registers and how it addresses memory.
    struct EndedSession(Addressing);

    impl DebugSession for EndedSession {
        fn wait_exit(&self, _timeout: Duration) -> Option<Result<ExitInfo, CodedError>> {
            Some(Ok(ExitInfo::success(Duration::ZERO)))
        }

        fn state(&self) -> SessionState {
            SessionState::Exited
        }

        fn stop(&self) {}

        fn close(&self) -> Result<(), CodedError> {
            Ok(())
        }

        fn registers(&self) -> Registers {
            Registers {
                ax: 0x4C00,
                ..Registers::default()
            }
        }

        fn memory_addressing(&self) -> Addressing {
            self.0
        }
    }

    #[test]
    fn the_memory_addressing_is_the_one_the_session_declares() {
        let settings = std::env::temp_dir().join(format!("idearm-shell-addressing-{}", std::process::id()));
        let backend = Backend::new(Composition::with(&settings, Duration::from_secs(60)));
        let addressing_of = |declared| {
            let (id, _) = backend.tasks.start("project");
            backend.tasks.attach_debug(id, Arc::new(EndedSession(declared)));
            backend.debug_memory_addressing(TaskId(id)).unwrap()
        };

        // Neither session has a 32/64-bit register to guess from.
        assert_eq!(addressing_of(Addressing::Flat), MemoryAddressing::Flat);
        assert_eq!(addressing_of(Addressing::Segmented), MemoryAddressing::Segmented);
    }

    #[test]
    fn a_finished_task_still_answers_with_its_last_state() {
        let tasks = Tasks::default();
        let (id, _) = tasks.start("project");
        tasks.attach_debug(id, Arc::new(EndedSession(Addressing::Segmented)));

        tasks.finish(id);

        assert_eq!(tasks.debug_session(TaskId(id)).unwrap().registers().ax, 0x4C00);
        // It no longer counts as a session that runs, so new breakpoints are not sent to it.
        assert!(tasks.debug_sessions_of("project").is_empty());
        tasks.get(TaskId(id)).unwrap().cancellation.cancel();
    }

    type Window<E> = Box<dyn Fn(TaskEvent<E>) + Send + Sync>;

    /// What a task that broke reports, as the window receives it.
    fn crash<E: Send + 'static>(start: impl FnOnce(&Arc<Backend>, Window<E>) -> TaskId) -> E {
        let settings = std::env::temp_dir().join(format!("idearm-shell-tasks-{}", std::process::id()));
        let backend = Arc::new(Backend::new(Composition::with(&settings, Duration::from_secs(60))));
        let (sender, received) = std::sync::mpsc::channel();
        let sender = Mutex::new(sender);
        let task = start(
            &backend,
            Box::new(move |event| drop(sender.lock().unwrap().send(event))),
        );

        let event = received
            .recv_timeout(Duration::from_secs(30))
            .expect("the window is told");
        assert_eq!(event.task, task);
        // The task is over: it can still be addressed, and it no longer runs.
        assert!(backend.tasks.get(task).unwrap().finished);
        event.event
    }

    #[test]
    fn a_task_that_panics_ends_and_tells_the_window() {
        let ended = crash(|backend, emit| {
            let work = |_: &Arc<Backend>, _: TaskId, _: &CancellationToken| panic!("expected by this test");
            backend.spawn("project", work, move |task, problem| {
                let event = events::RunEvent::Failed {
                    diagnostics: vec![problem],
                    message: CRASHED.into(),
                };
                emit(TaskEvent { task, event });
            })
        });

        let events::RunEvent::Failed { diagnostics, message } = ended else {
            panic!("{ended:?}")
        };
        assert_eq!(
            (diagnostics[0].code.as_str(), message.as_str()),
            ("task.crashed", CRASHED)
        );
    }

    #[test]
    fn only_one_program_runs_at_a_time_and_a_build_is_not_one() {
        let tasks = Tasks::default();
        let (run, _) = tasks.start_program("project").unwrap();

        // A second Run, an F5 pressed twice, a Run of another folder: all refused while the first is alive.
        assert_eq!(
            tasks.start_program("project").err().unwrap().code,
            "task.program-running"
        );
        assert_eq!(tasks.start_program("other").err().unwrap().code, "task.program-running");
        let (build, _) = tasks.start("project");
        tasks.finish(build);
        assert_eq!(
            tasks.start_program("project").err().unwrap().code,
            "task.program-running"
        );

        tasks.finish(run);
        // Run while a build is under way is not refused here: the project lock decides that.
        tasks.start("project");
        assert!(tasks.start_program("project").is_ok());
    }

    #[test]
    fn a_running_task_is_found_by_its_project() {
        let tasks = Tasks::default();
        let (id, _) = tasks.start("project");
        tasks.attach_debug(id, Arc::new(EndedSession(Addressing::Segmented)));

        assert_eq!(id, 1);
        assert_eq!(tasks.debug_sessions_of("project").len(), 1);
        assert!(tasks.debug_sessions_of("other").is_empty());
    }

    #[test]
    fn only_the_last_finished_tasks_are_remembered() {
        let tasks = Tasks::default();
        let (running, _) = tasks.start("project");
        let finished: Vec<u32> = (0..FINISHED_KEPT + 2)
            .map(|_| {
                let (id, _) = tasks.start("project");
                tasks.finish(id);
                id
            })
            .collect();

        for forgotten in &finished[..2] {
            assert_eq!(tasks.get(TaskId(*forgotten)).err().unwrap().code, "task.unknown");
        }
        for kept in &finished[2..] {
            assert!(tasks.get(TaskId(*kept)).is_ok());
        }
        assert!(tasks.get(TaskId(running)).is_ok());
        assert_eq!(
            tasks.debug_session(TaskId(running)).err().unwrap().code,
            "task.not-debugging"
        );
    }

    fn problem(code: &str) -> Diagnostic {
        Diagnostic::new(Severity::Error, code, "It did not work.", None, "debugger", "")
    }

    #[test]
    fn a_run_that_never_started_ends_with_its_own_event() {
        let ending = run_ending(RunResult::failed(
            vec![problem("environment.unavailable")],
            "Nothing can run it.",
        ));

        let events::RunEvent::Failed { diagnostics, message } = ending else {
            panic!("{ending:?}")
        };
        assert_eq!(message, "Nothing can run it.");
        assert_eq!(diagnostics[0].code, "environment.unavailable");
    }

    #[test]
    fn a_run_stopped_before_it_started_ends_as_stopped() {
        let ending = run_ending(RunResult::stopped(
            ExitInfo::stopped(Duration::ZERO),
            "Execution was cancelled.",
        ));

        let events::RunEvent::Exited { exit_info } = ending else {
            panic!("{ending:?}")
        };
        assert!(exit_info.was_stopped);
    }

    /// What the window would receive, by the `type` each event has on the wire.
    type Sent = Arc<Mutex<Vec<String>>>;

    /// A report that records what it sends.
    fn recording() -> (Sent, DebugReport<impl Fn(events::DebugEvent)>) {
        let sent = Arc::new(Mutex::new(Vec::new()));
        let sink = Arc::clone(&sent);
        let report = DebugReport::new(move |event| {
            let name = serde_json::to_value(&event).unwrap()["type"]
                .as_str()
                .unwrap()
                .to_string();
            sink.lock().unwrap().push(name);
        });
        (sent, report)
    }

    fn started() -> events::DebugEvent {
        events::DebugEvent::Started {
            project_root: "project".into(),
            debugger: "emu8086".into(),
        }
    }

    fn exited(exit_code: i32) -> events::DebugEvent {
        let exit_info = wire::exit_info(ExitInfo::error(exit_code, Duration::ZERO, ""));
        events::DebugEvent::Exited { exit_info }
    }

    #[test]
    fn a_debug_session_that_was_never_tried_ends_with_failed() {
        let (sent, report) = recording();

        report.finish(
            true,
            wire::diagnostics(vec![problem("build.failed")]),
            "The build failed.".into(),
        );

        assert_eq!(*sent.lock().unwrap(), ["failed"]);
    }

    #[test]
    fn a_debugger_that_could_not_be_launched_ends_with_failed_instead_of_an_exit_code() {
        let (sent, report) = recording();
        report.event(started());
        report.event(events::DebugEvent::Problem {
            diagnostic: wire::diagnostic(problem("debug.launch.failed")),
        });
        report.event(exited(1));

        report.finish(
            true,
            wire::diagnostics(vec![problem("debug.launch.failed")]),
            "No debugger.".into(),
        );

        assert_eq!(*sent.lock().unwrap(), ["started", "failed"]);
    }

    #[test]
    fn a_session_that_started_reports_everything_as_it_happens() {
        let (sent, report) = recording();
        report.event(started());
        report.event(events::DebugEvent::Problem {
            diagnostic: wire::diagnostic(problem("debug.note")),
        });
        report.attached();
        report.event(events::DebugEvent::Resumed);
        report.event(exited(0));
        assert_eq!(
            *sent.lock().unwrap(),
            ["started", "problem", "attached", "resumed", "exited"]
        );

        // Even a session that broke after it started keeps its exit: it did start.
        report.finish(true, Vec::new(), String::new());

        assert_eq!(sent.lock().unwrap().len(), 5);
    }

    #[test]
    fn a_debug_task_cancelled_before_it_started_ends_as_stopped() {
        let (sent, report) = recording();

        report.finish(false, Vec::new(), "Execution was cancelled.".into());

        assert_eq!(*sent.lock().unwrap(), ["stopped"]);
    }

    #[test]
    fn a_launch_cancelled_by_the_user_keeps_the_ending_the_use_case_chose() {
        let (sent, report) = recording();
        report.event(started());
        report.event(events::DebugEvent::Stopped);

        report.finish(false, Vec::new(), "Debug was cancelled.".into());

        assert_eq!(*sent.lock().unwrap(), ["started", "stopped"]);
    }
}
