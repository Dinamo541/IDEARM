//! Debugging a project: picks the debugger its target and settings ask for,
//! launches the session and watches it until it ends.

use std::collections::VecDeque;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Condvar, Mutex, MutexGuard};
use std::thread::{self, ThreadId};
use std::time::Duration;

use idearm_domain::CodedError;
use idearm_domain::build::CancellationToken;
use idearm_domain::debug::{DebugEvent, DebugLaunchSpec};
use idearm_domain::diagnostic::{Diagnostic, Severity};
use idearm_domain::execution::{ExitInfo, SessionState, dosbox, run_settings};
use idearm_domain::files::absolute_normalized;
use idearm_domain::model::{HostKind, Project, TargetProfile, ToolInstallation, target_profiles};
use idearm_domain::port::{
    BreakpointStore, BuildWorkspace, DebugEnvironmentProvider, DebugEventSink, ProjectRepository, ToolRegistry,
    ToolchainProvider,
};

use crate::build::{BuildEvent, BuildProject};
use crate::fresh_build::{self, Outcome};
use crate::run::runtime_resources;
use crate::source_set;

/// How long one wait for the session's exit lasts, which bounds how late a cancellation is noticed.
const QUANTUM: Duration = Duration::from_millis(20);

/// Outcome of a debugging session.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DebugResult {
    pub state: SessionState,
    /// How the program ended; `None` when no session was launched.
    pub exit_info: Option<ExitInfo>,
    pub diagnostics: Vec<Diagnostic>,
    pub output: String,
}

impl DebugResult {
    pub fn failed(diagnostics: Vec<Diagnostic>, output: impl Into<String>) -> Self {
        Self {
            state: SessionState::Failed,
            exit_info: None,
            diagnostics,
            output: output.into(),
        }
    }

    pub fn completed(exit_info: ExitInfo, output: impl Into<String>) -> Self {
        Self {
            state: SessionState::Exited,
            exit_info: Some(exit_info),
            diagnostics: Vec::new(),
            output: output.into(),
        }
    }

    pub fn stopped(exit_info: ExitInfo, output: impl Into<String>) -> Self {
        Self {
            state: SessionState::Stopped,
            exit_info: Some(exit_info),
            diagnostics: Vec::new(),
            output: output.into(),
        }
    }
}

/// The environment that hosts the session and the tools it is launched with.
struct Backend<'a> {
    environment: &'a dyn DebugEnvironmentProvider,
    environment_tool: ToolInstallation,
    debugger_tool: ToolInstallation,
    debugger_kind: &'static str,
}

/// Orchestrates launching an interactive or emulated debugging session for a project.
pub struct DebugProject<'a> {
    projects: &'a dyn ProjectRepository,
    tools: &'a dyn ToolRegistry,
    environments: Vec<&'a dyn DebugEnvironmentProvider>,
    toolchains: Vec<&'a dyn ToolchainProvider>,
    workspace: &'a dyn BuildWorkspace,
    builder: &'a BuildProject<'a>,
    breakpoint_store: &'a dyn BreakpointStore,
    staging_root: PathBuf,
}

impl<'a> DebugProject<'a> {
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        projects: &'a dyn ProjectRepository,
        tools: &'a dyn ToolRegistry,
        environments: Vec<&'a dyn DebugEnvironmentProvider>,
        toolchains: Vec<&'a dyn ToolchainProvider>,
        workspace: &'a dyn BuildWorkspace,
        builder: &'a BuildProject<'a>,
        breakpoint_store: &'a dyn BreakpointStore,
        staging_root: impl Into<PathBuf>,
    ) -> Self {
        Self {
            projects,
            tools,
            environments,
            toolchains,
            workspace,
            builder,
            breakpoint_store,
            staging_root: staging_root.into(),
        }
    }

    /// Builds the configuration if needed and debugs it until the program ends or
    /// `cancellation` is requested. A blank `configuration` means `debug`. Exactly
    /// one terminal event (`Exited` or `Stopped`) reaches `events` once a session
    /// was started.
    pub fn execute(
        &self,
        project_root: &Path,
        configuration: &str,
        cancellation: &CancellationToken,
        events: &DebugEventSink,
    ) -> DebugResult {
        let configuration = if configuration.trim().is_empty() {
            "debug"
        } else {
            configuration
        };
        let root = absolute_normalized(project_root);
        match self.debug(&root, configuration, cancellation, events) {
            Ok(result) => result,
            Err(failure) if failure.is_cancellation() => {
                DebugResult::stopped(ExitInfo::stopped(Duration::ZERO), "Execution was cancelled.")
            }
            Err(failure) => {
                let output = failure.message.clone();
                DebugResult::failed(vec![failure_diagnostic(failure)], output)
            }
        }
    }

    fn debug(
        &self,
        root: &Path,
        configuration: &str,
        cancellation: &CancellationToken,
        events: &DebugEventSink,
    ) -> Result<DebugResult, CodedError> {
        let _lock = self.workspace.lock(root)?;
        cancellation.check()?;
        let project = source_set::expand(&self.projects.load(root)?, root)?;
        let forward_build_output = |event: BuildEvent| {
            if let BuildEvent::Output(text) = event
                && !text.trim().is_empty()
            {
                events(DebugEvent::Output(text));
            }
        };
        let build = match fresh_build::ensure(
            root,
            &project,
            configuration,
            &self.toolchains,
            self.builder,
            cancellation,
            &forward_build_output,
        )? {
            Outcome::Ready(build) => build,
            Outcome::Failed(failed) => {
                let summary = fresh_build::failure_summary(&failed);
                return Ok(DebugResult::failed(failed.diagnostics, summary));
            }
        };

        let profile = target_profiles::require(&project.target.profile)?;
        // Arguments reach the program's command tail and the generated batch files, so they are checked first.
        let settings = run_settings::problems(&project.run, &profile);
        if let Some(first) = settings.first() {
            let output = first.message.clone();
            return Ok(DebugResult::failed(settings, output));
        }
        let backend = self.backend(&project, &profile)?;
        let breakpoints = self
            .breakpoint_store
            .load_breakpoints(root)?
            .into_iter()
            .filter(|breakpoint| breakpoint.enabled)
            .collect();
        let spec = DebugLaunchSpec {
            executable: build.executable.clone(),
            project_root: root.to_path_buf(),
            resources: runtime_resources(root, &project)?,
            args: project.run.args.clone(),
            environment_installation: backend.environment_tool,
            debugger_installation: backend.debugger_tool.clone(),
            breakpoints,
            staging_directory: self.staging_root.clone(),
            debugger_kind: backend.debugger_kind.to_string(),
            listings: build.listings(),
        };

        let coordinator = Arc::new(LifecycleCoordinator::new(Arc::clone(events)));
        coordinator.emit(DebugEvent::Started {
            project_root: root.to_path_buf(),
            debugger: backend.debugger_tool.tool_id,
        });
        let session_events: DebugEventSink = {
            let coordinator = Arc::clone(&coordinator);
            Arc::new(move |event| coordinator.emit(event))
        };
        let session = match backend.environment.launch_debug(spec, session_events) {
            Ok(session) => session,
            Err(failure) if cancellation.cancelled() || failure.is_cancellation() => {
                let stopped = ExitInfo::stopped(Duration::ZERO);
                coordinator.ensure_terminal(true, &stopped);
                return Ok(DebugResult::stopped(stopped, "Debug was cancelled."));
            }
            Err(failure) => {
                let message = message_of(&failure);
                let exit = ExitInfo::error(1, Duration::ZERO, format!("Debug launch failed: {message}"));
                let diagnostic = failure_diagnostic(failure);
                coordinator.emit(DebugEvent::Problem(diagnostic.clone()));
                coordinator.ensure_terminal(false, &exit);
                return Ok(failed_session(exit, vec![diagnostic], message));
            }
        };
        coordinator.emit(DebugEvent::SessionAttached(Arc::clone(&session)));

        // A session that already ended is never turned into a stopped one by a late cancellation.
        let mut cancelled_while_running = false;
        let exit = loop {
            if let Some(exit) = session.wait_exit(QUANTUM) {
                break Some(exit);
            }
            if cancellation.cancelled() {
                cancelled_while_running = true;
                session.stop();
                break session.wait_exit(Duration::ZERO);
            }
        };
        let (info, exit_failure) = match exit {
            Some(Ok(info)) => (Some(info), None),
            Some(Err(failure)) => (None, Some(failure)),
            None => (None, None),
        };
        // Asked before the session is closed: closing stops whatever is left of it, and a session that
        // ended by itself would then look like one the user stopped.
        let stopped_itself = session.state() == SessionState::Stopped;
        let close_problem = session.close().err().map(|failure| {
            let message = message_of(&failure);
            let text = format!("Debug session cleanup failed: {message}");
            (problem("debug.close.failed", text, &message), message)
        });
        let duration = info.as_ref().map_or(Duration::ZERO, |info| info.duration);
        let stopped_info = || {
            info.clone()
                .filter(|info| info.was_stopped)
                .unwrap_or_else(|| ExitInfo::stopped(duration))
        };

        if cancelled_while_running {
            if let Some((diagnostic, _)) = close_problem {
                coordinator.emit(DebugEvent::Problem(diagnostic));
            }
            let stopped = stopped_info();
            coordinator.ensure_terminal(true, &stopped);
            return Ok(DebugResult::stopped(stopped, "Debug session stopped."));
        }
        if let Some(failure) = exit_failure {
            let message = message_of(&failure);
            let diagnostic = problem(
                "debug.session.failed",
                format!("Debug session failed: {message}"),
                &message,
            );
            let exit = ExitInfo::error(1, Duration::ZERO, format!("Debug session failed: {message}"));
            coordinator.emit(DebugEvent::Problem(diagnostic.clone()));
            coordinator.ensure_terminal(false, &exit);
            let diagnostics = std::iter::once(diagnostic).chain(close_problem.map(|(diagnostic, _)| diagnostic));
            return Ok(failed_session(exit, diagnostics.collect(), message));
        }
        if let Some((diagnostic, message)) = close_problem {
            coordinator.emit(DebugEvent::Problem(diagnostic.clone()));
            let exit = ExitInfo::error(1, duration, format!("Debug session cleanup failed: {message}"));
            coordinator.ensure_terminal(false, &exit);
            return Ok(failed_session(exit, vec![diagnostic], message));
        }
        if stopped_itself || info.as_ref().is_some_and(|info| info.was_stopped) {
            let stopped = stopped_info();
            coordinator.ensure_terminal(true, &stopped);
            return Ok(DebugResult::stopped(stopped, "Debug session stopped."));
        }
        let completed = info.unwrap_or_else(|| ExitInfo::success(Duration::ZERO));
        coordinator.ensure_terminal(false, &completed);
        Ok(DebugResult::completed(completed, "Debug session completed."))
    }

    /// GDB debugs native programs; a DOS program is debugged in the built-in
    /// emulator or, when the project asks for it, by the toolchain's own debugger
    /// in a DOSBox window.
    fn backend(&self, project: &Project, profile: &TargetProfile) -> Result<Backend<'a>, CodedError> {
        let environment = |id: &str| {
            self.environments
                .iter()
                .copied()
                .find(|env| env.id().eq_ignore_ascii_case(id))
        };
        let unavailable = |what: &str| {
            CodedError::new("debug.environment.unavailable", what.to_string()).with_arguments([&profile.id])
        };
        let emulator = |environment| {
            let installation =
                |tool_id: &str| ToolInstallation::registered(tool_id, "1.0", "emu8086", HostKind::Win32Console);
            Backend {
                environment,
                environment_tool: installation("emu8086"),
                debugger_tool: installation("emu8086-debug"),
                debugger_kind: "emu8086",
            }
        };

        if !profile.is_dos() {
            let gdb_environment = environment("gdb").filter(|env| env.supports(profile)).ok_or_else(|| {
                unavailable(&format!(
                    "No GDB debug execution environment supports the {} target.",
                    profile.id
                ))
            })?;
            let gdb = self.tools.find("gdb").ok_or_else(|| {
                CodedError::new(
                    "debug.gdb.missing",
                    "GDB (the GNU Debugger) was not found. Install it, for example with MSYS2: \
                     pacman -S mingw-w64-ucrt-x86_64-gdb",
                )
            })?;
            return Ok(Backend {
                environment: gdb_environment,
                environment_tool: gdb.clone(),
                debugger_tool: gdb,
                debugger_kind: "gdb",
            });
        }
        if project.debug.uses_emulator() {
            return environment("emu8086")
                .map(emulator)
                .ok_or_else(|| unavailable("No emu8086 debug execution environment found."));
        }
        let Some(dosbox_environment) = environment("dosbox") else {
            // Without DOSBox the built-in emulator still debugs the program.
            return environment("emu8086")
                .map(emulator)
                .ok_or_else(|| unavailable("No DOSBox debug execution environment found."));
        };
        // Debug in the DOSBox dialect the project selected (e.g. "dosbox-x"), falling back to the
        // automatic order (0.74-3 first) when that specific one is not installed on this machine.
        let environment_id = project.run.environment.as_str();
        let environment_tool = Some(environment_id)
            .filter(|id| dosbox::is_dosbox(id))
            .and_then(|id| self.tools.find(id))
            .or_else(|| self.tools.find(dosbox::AUTO))
            .ok_or_else(|| {
                CodedError::new(
                    "debug.emulator.missing",
                    "No DOSBox was found. Install DOSBox 0.74-3, DOSBox-X or DOSBox Staging.",
                )
            })?;
        // Which debugger reads the program's debug information is the toolchain's knowledge.
        let debugger = self
            .toolchains
            .iter()
            .find(|toolchain| toolchain.id() == project.toolchain.id)
            .and_then(|toolchain| toolchain.external_debugger())
            .ok_or_else(|| {
                CodedError::new(
                    "debug.external.unsupported",
                    format!(
                        "The {} toolchain has no DOS debugger. Choose the built-in 8086 emulator in Project \
                         Properties.",
                        project.toolchain.id
                    ),
                )
                .with_arguments([&project.toolchain.id])
            })?;
        let debugger_tool = debugger
            .tool_ids
            .iter()
            .find_map(|tool_id| self.tools.find(tool_id))
            .ok_or_else(|| {
                CodedError::new(
                    "debug.tool.missing",
                    format!(
                        "{} ({}) was not found in registered tool paths. Register it, or choose the built-in 8086 \
                     emulator in Project Properties, which needs no extra tool.",
                        debugger.name, debugger.executable
                    ),
                )
                .with_arguments([debugger.name, debugger.executable, debugger.assembler])
            })?;
        Ok(Backend {
            environment: dosbox_environment,
            environment_tool,
            debugger_tool,
            debugger_kind: debugger.kind,
        })
    }
}

fn failed_session(exit: ExitInfo, diagnostics: Vec<Diagnostic>, output: String) -> DebugResult {
    DebugResult {
        state: SessionState::Failed,
        exit_info: Some(exit),
        diagnostics,
        output,
    }
}

/// What a failure says, or its code when it says nothing.
fn message_of(failure: &CodedError) -> String {
    if failure.message.trim().is_empty() {
        failure.code.clone()
    } else {
        failure.message.clone()
    }
}

fn failure_diagnostic(failure: CodedError) -> Diagnostic {
    let raw = failure.message.clone();
    Diagnostic::new(Severity::Error, failure.code, failure.message, None, "debugger", raw)
        .with_arguments(failure.arguments)
}

fn problem(code: &str, text: String, detail: &str) -> Diagnostic {
    Diagnostic::new(Severity::Error, code, text, None, "debugger", detail).with_arguments(vec![detail.to_string()])
}

/// Enforces the single terminal-event contract for debug sessions.
///
/// - Exactly one terminal event (`Exited` or `Stopped`) is delivered downstream.
/// - Duplicate terminal events (a backend emitting `Exited` and then `Stopped`, or
///   both the backend and `DebugProject` reporting the exit) are suppressed.
/// - Silent backends that end without emitting events (an external debugger in
///   DOSBox) have their terminal event synthesized and delivered once.
/// - Events arriving after the terminal one are ignored, except `Problem`, which
///   is always delivered because it explains a failure.
/// - Deliveries are serialized in the order they were accepted, whichever thread
///   they come from, and a caller returns only after its event was delivered.
///   The downstream sink may call back into the session: an event emitted from
///   inside a delivery is queued and delivered right after the current one.
struct LifecycleCoordinator {
    downstream: DebugEventSink,
    state: Mutex<Delivery>,
    idle: Condvar,
}

#[derive(Default)]
struct Delivery {
    terminal_emitted: bool,
    pending: VecDeque<DebugEvent>,
    /// The thread currently handing events to the sink.
    delivering: Option<ThreadId>,
}

impl LifecycleCoordinator {
    fn new(downstream: DebugEventSink) -> Self {
        Self {
            downstream,
            state: Mutex::default(),
            idle: Condvar::new(),
        }
    }

    fn emit(&self, event: DebugEvent) {
        let mut state = self.lock();
        if !matches!(event, DebugEvent::Problem(_)) {
            if state.terminal_emitted {
                return;
            }
            state.terminal_emitted = event.is_terminal();
        }
        state.pending.push_back(event);
        self.deliver(state);
    }

    fn ensure_terminal(&self, was_stopped: bool, info: &ExitInfo) {
        let mut state = self.lock();
        if state.terminal_emitted {
            return;
        }
        state.terminal_emitted = true;
        state.pending.push_back(if was_stopped {
            DebugEvent::Stopped
        } else {
            DebugEvent::Exited(info.clone())
        });
        self.deliver(state);
    }

    fn deliver<'a>(&'a self, mut state: MutexGuard<'a, Delivery>) {
        let current = thread::current().id();
        loop {
            match state.delivering {
                // Called from inside a delivery: the outer call hands this event over next.
                Some(thread) if thread == current => return,
                Some(_) => state = self.idle.wait(state).unwrap_or_else(|poisoned| poisoned.into_inner()),
                // The thread that was delivering handed this event over too.
                None if state.pending.is_empty() => return,
                None => break,
            }
        }
        state.delivering = Some(current);
        // Clears the marker even if the sink panics, so other threads are not left waiting.
        let delivering = Delivering(self);
        while let Some(event) = state.pending.pop_front() {
            drop(state);
            (self.downstream)(event);
            state = self.lock();
        }
        drop(state);
        drop(delivering);
    }

    fn lock(&self) -> MutexGuard<'_, Delivery> {
        self.state.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
    }
}

struct Delivering<'a>(&'a LifecycleCoordinator);

impl Drop for Delivering<'_> {
    fn drop(&mut self) {
        self.0.lock().delivering = None;
        self.0.idle.notify_all();
    }
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::thread::JoinHandle;

    use super::*;
    use crate::testing::{
        FakeRegistry, FakeRepository, FakeRunner, FakeToolchain, FakeWorkspace, TempDir, publish_build, sample_project,
    };
    use idearm_domain::build::{BuildStatus, ToolResult, ToolRunResult};
    use idearm_domain::debug::{Breakpoint, RegisterState};
    use idearm_domain::port::DebugSession;

    /// What a scripted session does when it is told to stop.
    #[derive(Clone, Copy, PartialEq)]
    enum OnStop {
        /// Nothing: the program had already ended.
        Ignore,
        /// It ends without a word, as an external debugger in a DOSBox window does.
        End,
        /// It ends and reports `Stopped` itself, as the emulator does.
        EndAndReport,
    }

    struct ScriptedSession {
        exit: Mutex<Option<Result<ExitInfo, CodedError>>>,
        state: Mutex<SessionState>,
        on_stop: OnStop,
        stops: AtomicUsize,
        close_failure: Option<CodedError>,
        events: Mutex<Option<DebugEventSink>>,
        /// Runs each time the exit is asked for.
        on_wait: Box<dyn Fn() + Send + Sync>,
    }

    impl ScriptedSession {
        fn running(on_stop: OnStop) -> Self {
            Self {
                exit: Mutex::new(None),
                state: Mutex::new(SessionState::Running),
                on_stop,
                stops: AtomicUsize::new(0),
                close_failure: None,
                events: Mutex::new(None),
                on_wait: Box::new(|| {}),
            }
        }

        fn ended(exit: Result<ExitInfo, CodedError>) -> Self {
            let session = Self::running(OnStop::Ignore);
            session.end(SessionState::Exited, exit);
            session
        }

        fn exited() -> Self {
            Self::ended(Ok(ExitInfo::error(0, Duration::from_millis(50), "OK")))
        }

        fn end(&self, state: SessionState, exit: Result<ExitInfo, CodedError>) {
            *self.state.lock().unwrap() = state;
            *self.exit.lock().unwrap() = Some(exit);
        }

        fn report(&self, event: DebugEvent) {
            // The sink is called without holding any lock of the session: it may call back into it.
            let sink = self.events.lock().unwrap().clone();
            if let Some(sink) = sink {
                sink(event);
            }
        }
    }

    impl DebugSession for ScriptedSession {
        fn wait_exit(&self, _timeout: Duration) -> Option<Result<ExitInfo, CodedError>> {
            let exit = self.exit.lock().unwrap().clone();
            (self.on_wait)();
            exit
        }

        fn state(&self) -> SessionState {
            *self.state.lock().unwrap()
        }

        fn stop(&self) {
            let first = self.stops.fetch_add(1, Ordering::SeqCst) == 0;
            if self.on_stop == OnStop::Ignore || !first {
                return;
            }
            self.end(SessionState::Stopped, Ok(ExitInfo::stopped(Duration::from_millis(20))));
            if self.on_stop == OnStop::EndAndReport {
                self.report(DebugEvent::Stopped);
            }
        }

        fn close(&self) -> Result<(), CodedError> {
            self.stop();
            self.close_failure.clone().map_or(Ok(()), Err)
        }

        /// Plays the end of a program that asked for a name: echo, greeting, exit.
        fn send_input(&self, text: &str) {
            self.report(DebugEvent::Output(format!("{text}\n")));
            self.report(DebugEvent::Output(format!("Hello, {}!\n", text.trim())));
            let exit = ExitInfo::success(Duration::from_millis(35));
            // The order the emulator uses: the exit is known first, and reported right after.
            self.end(SessionState::Exited, Ok(exit.clone()));
            self.report(DebugEvent::Exited(exit));
        }
    }

    struct FakeEnvironment {
        id: &'static str,
        supports: fn(&TargetProfile) -> bool,
        session: Arc<ScriptedSession>,
        launch_failure: Option<CodedError>,
        launched: Mutex<Vec<DebugLaunchSpec>>,
        /// What the backend reports while it launches, before it hands the session back.
        on_launch: Box<dyn Fn(&ScriptedSession) + Send + Sync>,
    }

    impl FakeEnvironment {
        fn new(id: &'static str, session: ScriptedSession) -> Self {
            Self {
                id,
                supports: |_| true,
                session: Arc::new(session),
                launch_failure: None,
                launched: Mutex::new(Vec::new()),
                on_launch: Box::new(|_| {}),
            }
        }

        fn dosbox(session: ScriptedSession) -> Self {
            Self::new("dosbox", session)
        }

        fn last_launch(&self) -> Option<DebugLaunchSpec> {
            self.launched.lock().unwrap().last().cloned()
        }
    }

    impl DebugEnvironmentProvider for FakeEnvironment {
        fn id(&self) -> &str {
            self.id
        }

        fn supports(&self, profile: &TargetProfile) -> bool {
            (self.supports)(profile)
        }

        fn launch_debug(
            &self,
            spec: DebugLaunchSpec,
            events: DebugEventSink,
        ) -> Result<Arc<dyn DebugSession>, CodedError> {
            self.launched.lock().unwrap().push(spec);
            if let Some(failure) = &self.launch_failure {
                return Err(failure.clone());
            }
            *self.session.events.lock().unwrap() = Some(events);
            (self.on_launch)(&self.session);
            Ok(self.session.clone())
        }
    }

    #[derive(Default)]
    struct FakeBreakpoints(Vec<Breakpoint>);

    impl BreakpointStore for FakeBreakpoints {
        fn load_breakpoints(&self, _project_root: &Path) -> Result<Vec<Breakpoint>, CodedError> {
            Ok(self.0.clone())
        }

        fn save_breakpoints(&self, _project_root: &Path, _breakpoints: &[Breakpoint]) -> Result<(), CodedError> {
            Ok(())
        }
    }

    struct Fixture {
        root: TempDir,
        repository: FakeRepository,
        tools: FakeRegistry,
        runner: FakeRunner,
        breakpoints: FakeBreakpoints,
        environments: Vec<FakeEnvironment>,
    }

    impl Fixture {
        /// A project on disk whose debug build is published and up to date, with the usual tools registered.
        fn new(tag: &str, project: Project, environment: FakeEnvironment) -> Self {
            let root = TempDir::new(tag);
            publish_build(root.path(), &project, &FakeToolchain::borland(), "debug");
            Self {
                root,
                repository: FakeRepository::holding(project),
                tools: FakeRegistry::with(|id| match id {
                    "td" | "turbo-debugger" => {
                        Some(ToolInstallation::registered("td", "3.1", "TD.EXE", HostKind::DosReal))
                    }
                    "gdb" => Some(ToolInstallation::registered("gdb", "15.0", "gdb.exe", HostKind::Win64)),
                    id if id.contains("dosbox") => Some(ToolInstallation::registered(
                        "dosbox",
                        "0.74",
                        "dosbox.exe",
                        HostKind::Win32Console,
                    )),
                    _ => None,
                }),
                runner: FakeRunner::succeeding_every_step(),
                breakpoints: FakeBreakpoints::default(),
                environments: vec![environment],
            }
        }

        fn external(tag: &str, session: ScriptedSession) -> Self {
            Self::new(tag, sample_project(), FakeEnvironment::dosbox(session))
        }

        fn emulated(tag: &str, session: ScriptedSession) -> Self {
            Self::new(tag, emulator_project(), FakeEnvironment::new("emu8086", session))
        }

        fn environment(&self) -> &FakeEnvironment {
            &self.environments[0]
        }

        fn session(&self) -> &ScriptedSession {
            &self.environment().session
        }

        fn debug(&self, cancellation: &CancellationToken, events: &DebugEventSink) -> DebugResult {
            self.debug_configuration("debug", cancellation, events)
        }

        fn debug_configuration(
            &self,
            configuration: &str,
            cancellation: &CancellationToken,
            events: &DebugEventSink,
        ) -> DebugResult {
            let (toolchain, workspace) = (FakeToolchain::borland(), FakeWorkspace::default());
            let builder = BuildProject::new(
                &self.repository,
                &self.tools,
                vec![&toolchain],
                &workspace,
                &self.runner,
                Duration::from_secs(5),
            )
            .unwrap();
            let environments = self
                .environments
                .iter()
                .map(|env| env as &dyn DebugEnvironmentProvider)
                .collect();
            DebugProject::new(
                &self.repository,
                &self.tools,
                environments,
                vec![&toolchain],
                &workspace,
                &builder,
                &self.breakpoints,
                self.root.file("staging"),
            )
            .execute(self.root.path(), configuration, cancellation, events)
        }

        /// Debugs to the end, returning the result and every event delivered.
        fn debug_recording(&self) -> (DebugResult, Vec<DebugEvent>) {
            let recorder = Recorder::default();
            let result = self.debug(&CancellationToken::new(), &recorder.sink());
            (result, recorder.events())
        }
    }

    fn emulator_project() -> Project {
        let mut project = sample_project();
        project.debug.backend = "emu8086".into();
        project
    }

    #[derive(Default, Clone)]
    struct Recorder(Arc<Mutex<Vec<DebugEvent>>>);

    impl Recorder {
        fn sink(&self) -> DebugEventSink {
            let recorder = self.clone();
            Arc::new(move |event| recorder.0.lock().unwrap().push(event))
        }

        fn events(&self) -> Vec<DebugEvent> {
            self.0.lock().unwrap().clone()
        }
    }

    fn exits(events: &[DebugEvent]) -> usize {
        events
            .iter()
            .filter(|event| matches!(event, DebugEvent::Exited(_)))
            .count()
    }

    fn stops(events: &[DebugEvent]) -> usize {
        events
            .iter()
            .filter(|event| matches!(event, DebugEvent::Stopped))
            .count()
    }

    fn problems(events: &[DebugEvent]) -> Vec<&str> {
        events
            .iter()
            .filter_map(|event| match event {
                DebugEvent::Problem(diagnostic) => Some(diagnostic.code.as_str()),
                _ => None,
            })
            .collect()
    }

    fn exit_codes(events: &[DebugEvent]) -> Vec<i32> {
        events
            .iter()
            .filter_map(|event| match event {
                DebugEvent::Exited(exit) => Some(exit.exit_code),
                _ => None,
            })
            .collect()
    }

    #[test]
    fn launches_debug_session_successfully() {
        let mut fixture = Fixture::external("debug-ok", ScriptedSession::exited());
        fixture.breakpoints = FakeBreakpoints(vec![
            Breakpoint::new("src/main.asm", 1, true).unwrap(),
            Breakpoint::new("src/main.asm", 9, false).unwrap(),
        ]);

        let (result, events) = fixture.debug_recording();

        assert_eq!(result.state, SessionState::Exited);
        assert_eq!(result.exit_info.unwrap().exit_code, 0);
        assert!(matches!(&events[0], DebugEvent::Started { debugger, .. } if debugger == "td"));
        let spec = fixture.environment().last_launch().unwrap();
        assert_eq!(spec.debugger_kind, "td");
        assert_eq!(spec.environment_installation.tool_id, "dosbox");
        assert_eq!(spec.executable, fixture.root.file("build/debug/bin/main.exe"));
        assert_eq!(
            spec.listings,
            [(
                "src/main.asm".to_string(),
                fixture.root.file("build/debug/lst/main.lst")
            )]
        );
        assert_eq!(spec.breakpoints.len(), 1, "only enabled breakpoints reach the debugger");
        assert_eq!(fixture.runner.runs(), 0, "an up-to-date program is debugged as it is");
    }

    #[test]
    fn debugs_the_configuration_it_is_asked_for() {
        let mut project = sample_project();
        project
            .build
            .insert("release".into(), idearm_domain::model::BuildConfiguration::release());
        let environment = FakeEnvironment::dosbox(ScriptedSession::exited());
        let fixture = Fixture::new("debug-release", project.clone(), environment);
        publish_build(fixture.root.path(), &project, &FakeToolchain::borland(), "release");
        let debug = |configuration: &str| {
            let result =
                fixture.debug_configuration(configuration, &CancellationToken::new(), &Recorder::default().sink());
            assert_eq!(result.state, SessionState::Exited, "{configuration}: {result:?}");
            fixture.environment().last_launch().unwrap().executable
        };

        assert!(debug("release").starts_with(fixture.root.file("build/release")));
        // A blank configuration is the debug one, as when running.
        assert!(debug(" ").starts_with(fixture.root.file("build/debug")));
    }

    #[test]
    fn launches_gdb_debug_session_for_64_bit_target() {
        let mut project = sample_project();
        project.info.name = "SAMPLE64".into();
        project.target = idearm_domain::model::TargetSelection::new("win-pe64-console", "x86-64");
        project.run.environment = "host".into();
        project.debug.backend = "gdb".into();
        let mut environment = FakeEnvironment::new("gdb", ScriptedSession::exited());
        environment.supports = |profile| profile.code_mode == 64;
        let fixture = Fixture::new("debug-gdb", project, environment);

        let (result, _) = fixture.debug_recording();

        assert_eq!(result.state, SessionState::Exited);
        let spec = fixture.environment().last_launch().unwrap();
        assert_eq!(spec.debugger_kind, "gdb");
        assert_eq!(spec.debugger_installation.tool_id, "gdb");
    }

    /// The emulator completes the exit and then reports `Exited`; reporting it again from here duplicated it.
    #[test]
    fn a_backend_that_reports_its_own_exit_delivers_it_once() {
        let mut fixture = Fixture::emulated("debug-hello-input", ScriptedSession::running(OnStop::Ignore));
        fixture.environments[0].on_launch = Box::new(|session| {
            session.report(DebugEvent::Paused {
                file: "src/main.asm".into(),
                line: 1,
                registers: RegisterState::initial_dos_state(),
            });
            session.report(DebugEvent::Resumed);
            session.report(DebugEvent::Output("What is your name? ".into()));
            session.report(DebugEvent::WaitingForInput);
        });
        let recorder = Recorder::default();
        let typing: Arc<Mutex<Option<JoinHandle<()>>>> = Arc::default();
        let (record, typist) = (recorder.sink(), Arc::clone(&typing));
        let sink: DebugEventSink = Arc::new(move |event| {
            if let DebugEvent::SessionAttached(session) = &event {
                let session = Arc::clone(session);
                *typist.lock().unwrap() = Some(thread::spawn(move || session.send_input("Alex")));
            }
            record(event);
        });

        let result = fixture.debug(&CancellationToken::new(), &sink);
        typing.lock().unwrap().take().unwrap().join().unwrap();

        assert_eq!(result.state, SessionState::Exited);
        assert_eq!(result.exit_info.unwrap().exit_code, 0);
        let events = recorder.events();
        assert_eq!(
            exits(&events),
            1,
            "single terminal-event contract violated: duplicate exit events"
        );
        assert_eq!(stops(&events), 0, "a normal exit must not report Stopped");
        assert!(matches!(events[0], DebugEvent::Started { .. }));
        // A backend may emit its initial pause and output during launch, before it returns the session.
        assert_eq!(
            events
                .iter()
                .filter(|event| matches!(event, DebugEvent::SessionAttached(_)))
                .count(),
            1
        );
        assert!(
            events
                .iter()
                .any(|event| matches!(event, DebugEvent::Output(text) if text.contains("Hello, Alex!")))
        );
        assert!(matches!(events.last(), Some(DebugEvent::Exited(_))));
    }

    /// Hand check D20: Turbo Debugger ended by itself in DOSBox and the log said "stopped by the user".
    #[test]
    fn a_session_that_ended_by_itself_is_not_reported_as_stopped_because_closing_it_stops_it() {
        // As a DOSBox session: closing it stops the emulator, which leaves it in the stopped state.
        let session = ScriptedSession::running(OnStop::End);
        session.end(
            SessionState::Exited,
            Ok(ExitInfo::error(3, Duration::from_millis(50), "exit code 3")),
        );
        let fixture = Fixture::external("debug-ended-by-itself", session);

        let (result, events) = fixture.debug_recording();

        assert_eq!(result.state, SessionState::Exited);
        assert_eq!(exit_codes(&events), [3]);
        assert_eq!(stops(&events), 0);
    }

    #[test]
    fn silent_backend_emits_terminal_exited_event_once() {
        let fixture = Fixture::external("debug-silent", ScriptedSession::exited());
        let (result, events) = fixture.debug_recording();
        assert_eq!(result.state, SessionState::Exited);
        assert_eq!(
            exit_codes(&events),
            [0],
            "a silent backend gets exactly one synthesized Exited event"
        );
        assert_eq!(stops(&events), 0);
    }

    #[test]
    fn late_backend_events_after_the_exit_are_dropped() {
        let fixture = Fixture::external("debug-late-events", ScriptedSession::running(OnStop::Ignore));
        let recorder = Recorder::default();
        let exit = ExitInfo::success(Duration::from_millis(50));

        let result = thread::scope(|scope| {
            let debugging = scope.spawn(|| fixture.debug(&CancellationToken::new(), &recorder.sink()));
            fixture.session().end(SessionState::Exited, Ok(exit.clone()));
            debugging.join().unwrap()
        });
        assert_eq!(result.state, SessionState::Exited);

        // A delayed backend thread still reports after the session ended and `execute` returned.
        fixture
            .session()
            .report(DebugEvent::Output("Delayed stdout from background\n".into()));
        fixture.session().report(DebugEvent::Exited(exit));
        fixture.session().report(DebugEvent::Stopped);

        let events = recorder.events();
        assert_eq!(exits(&events), 1, "a late backend event must not duplicate Exited");
        assert_eq!(
            stops(&events),
            0,
            "a late backend event must not introduce a spurious Stopped"
        );
        assert!(
            matches!(events.last(), Some(DebugEvent::Exited(_))),
            "nothing follows the terminal event"
        );
    }

    /// Cancels the debug session as soon as it is attached.
    fn debug_cancelling_on_attach(fixture: &Fixture) -> (DebugResult, Vec<DebugEvent>) {
        let recorder = Recorder::default();
        let cancellation = CancellationToken::new();
        let (record, cancel) = (recorder.sink(), cancellation.clone());
        let sink: DebugEventSink = Arc::new(move |event| {
            if matches!(event, DebugEvent::SessionAttached(_)) {
                cancel.cancel();
            }
            record(event);
        });
        let result = fixture.debug(&cancellation, &sink);
        (result, recorder.events())
    }

    #[test]
    fn a_backend_that_reports_its_stop_delivers_a_single_stopped_event_and_no_exited() {
        let fixture = Fixture::emulated("debug-emitting-stop", ScriptedSession::running(OnStop::EndAndReport));
        let (result, events) = debug_cancelling_on_attach(&fixture);
        assert!(
            fixture.session().stops.load(Ordering::SeqCst) > 0,
            "the session must have been stopped"
        );
        assert_eq!(result.state, SessionState::Stopped);
        assert!(result.exit_info.unwrap().was_stopped);
        assert_eq!(stops(&events), 1, "a stopped session reports exactly one Stopped event");
        assert_eq!(exits(&events), 0, "a stopped session never reports Exited");
    }

    #[test]
    fn silent_backend_cancellation_emits_single_stopped_event() {
        let fixture = Fixture::external("debug-silent-cancel", ScriptedSession::running(OnStop::End));
        let (result, events) = debug_cancelling_on_attach(&fixture);
        assert!(fixture.session().stops.load(Ordering::SeqCst) > 0);
        assert_eq!(result.state, SessionState::Stopped);
        assert!(result.exit_info.unwrap().was_stopped);
        assert_eq!(
            stops(&events),
            1,
            "a silent backend that was stopped gets exactly one synthesized Stopped"
        );
        assert_eq!(exits(&events), 0);
    }

    /// GDB/MI reports the exit and, right after it, a stop.
    #[test]
    fn backend_emitting_exited_followed_by_stopped_delivers_single_terminal_event() {
        let mut fixture = Fixture::external("debug-gdb-mi", ScriptedSession::running(OnStop::Ignore));
        fixture.environments[0].on_launch = Box::new(|session| {
            let exit = ExitInfo::success(Duration::from_millis(25));
            session.end(SessionState::Exited, Ok(exit.clone()));
            session.report(DebugEvent::Exited(exit));
            session.report(DebugEvent::Stopped);
        });
        let (result, events) = fixture.debug_recording();
        assert_eq!(result.state, SessionState::Exited);
        assert_eq!(exits(&events), 1);
        assert_eq!(stops(&events), 0, "a Stopped event after Exited must be suppressed");
    }

    #[test]
    fn pre_cancelled_token_returns_stopped_result_without_launching_session() {
        let fixture = Fixture::external("debug-precancel", ScriptedSession::exited());
        let recorder = Recorder::default();
        let cancellation = CancellationToken::new();
        cancellation.cancel();

        let result = fixture.debug(&cancellation, &recorder.sink());

        assert!(fixture.environment().last_launch().is_none());
        assert_eq!(result.state, SessionState::Stopped);
        assert!(result.exit_info.unwrap().was_stopped);
        assert!(
            recorder.events().is_empty(),
            "no events are emitted if cancelled before starting"
        );
    }

    #[test]
    fn build_failure_returns_failed_result_without_launching_session() {
        let mut fixture = Fixture::external("debug-build-fail", ScriptedSession::exited());
        // Nothing is published, so the program must be built first, and the build fails.
        fixture.root = TempDir::new("debug-build-fail-unbuilt");
        fixture.runner = FakeRunner::new(|plan| {
            let step = ToolResult {
                invocation: plan.steps[0].clone(),
                exit_code: Some(1),
                output: "Syntax error at line 10".into(),
            };
            Ok(ToolRunResult::new(
                BuildStatus::Failed,
                vec![step],
                Some("temp-out".into()),
                "Build Failed",
            ))
        });

        let (result, events) = fixture.debug_recording();

        assert!(fixture.environment().last_launch().is_none());
        assert_eq!(result.state, SessionState::Failed);
        assert_eq!(result.diagnostics[0].code, "build.failed");
        assert_eq!(result.output, "The build failed with 1 error(s).");
        assert!(matches!(&events[..], [DebugEvent::Output(text)] if text == "Build Failed"));
    }

    #[test]
    fn a_backend_that_breaks_reports_failure_rather_than_stop() {
        let crashed = CodedError::new("dosbox.crashed", "DosBox crashed unexpectedly");
        let session = ScriptedSession::ended(Err(crashed));
        *session.state.lock().unwrap() = SessionState::Running;
        let fixture = Fixture::external("debug-backend-crash", session);

        let (result, events) = fixture.debug_recording();

        assert_eq!(
            result.state,
            SessionState::Failed,
            "a broken backend is a failure, not a stop"
        );
        let exit = result.exit_info.unwrap();
        assert_eq!((exit.exit_code, exit.was_stopped), (1, false));
        assert!(result.diagnostics.iter().any(|diagnostic| {
            diagnostic.code == "debug.session.failed" && diagnostic.message.contains("DosBox crashed unexpectedly")
        }));
        assert_eq!(problems(&events), ["debug.session.failed"]);
        assert_eq!(
            exit_codes(&events),
            [1],
            "the terminal event is Exited with the error code"
        );
        assert_eq!(stops(&events), 0);
    }

    #[test]
    fn cancellation_after_completion_preserves_exited_status() {
        let cancellation = CancellationToken::new();
        let mut session = ScriptedSession::ended(Ok(ExitInfo::success(Duration::from_millis(50))));
        let cancel = cancellation.clone();
        session.on_wait = Box::new(move || cancel.cancel());
        let fixture = Fixture::external("debug-cancel-after-complete", session);
        let recorder = Recorder::default();

        let result = fixture.debug(&cancellation, &recorder.sink());

        assert_eq!(
            result.state,
            SessionState::Exited,
            "a late cancellation must not turn an ended session into a stop"
        );
        let exit = result.exit_info.unwrap();
        assert_eq!((exit.exit_code, exit.was_stopped), (0, false));
        assert_eq!(exit_codes(&recorder.events()), [0]);
        assert_eq!(stops(&recorder.events()), 0);
    }

    #[test]
    fn a_session_that_fails_to_close_reports_failure_and_agrees_with_the_terminal_event() {
        let mut session = ScriptedSession::ended(Ok(ExitInfo::success(Duration::from_millis(10))));
        session.close_failure = Some(CodedError::new("staging.locked", "Teardown resource lock failed"));
        let fixture = Fixture::external("debug-close-failing", session);

        let (result, events) = fixture.debug_recording();

        assert_eq!(result.state, SessionState::Failed);
        assert!(result.diagnostics.iter().any(|diagnostic| {
            diagnostic.code == "debug.close.failed" && diagnostic.message.contains("Teardown resource lock failed")
        }));
        assert_eq!(problems(&events), ["debug.close.failed"]);
        assert_eq!(
            exit_codes(&events),
            [1],
            "the terminal event is Exited, agreeing with the failed state"
        );
        assert_eq!(stops(&events), 0);
    }

    #[test]
    fn launch_failure_reports_failure_and_emits_matching_terminal_event() {
        let mut fixture = Fixture::external("debug-launch-fail", ScriptedSession::exited());
        fixture.environments[0].launch_failure =
            Some(CodedError::new("debug.tool.missing", "Debugger binary not executable"));

        let (result, events) = fixture.debug_recording();

        assert_eq!(result.state, SessionState::Failed);
        assert!(result.diagnostics.iter().any(|diagnostic| {
            diagnostic.code == "debug.tool.missing" && diagnostic.message.contains("Debugger binary not executable")
        }));
        assert_eq!(problems(&events), ["debug.tool.missing"]);
        assert_eq!(exit_codes(&events), [1]);
        assert_eq!(stops(&events), 0);
        assert!(
            !events
                .iter()
                .any(|event| matches!(event, DebugEvent::SessionAttached(_)))
        );
    }

    #[test]
    fn a_launch_that_fails_because_it_was_cancelled_is_a_stop() {
        let mut fixture = Fixture::external("debug-launch-cancelled", ScriptedSession::exited());
        fixture.environments[0].launch_failure = Some(CodedError::cancelled());
        let (result, events) = fixture.debug_recording();
        assert_eq!(result.state, SessionState::Stopped);
        assert_eq!((stops(&events), exits(&events)), (1, 0));
    }

    #[test]
    fn a_dos_project_without_dosbox_is_debugged_by_the_emulator() {
        let fixture = Fixture::new(
            "debug-emu-fallback",
            sample_project(),
            FakeEnvironment::new("emu8086", ScriptedSession::exited()),
        );
        let (result, _) = fixture.debug_recording();
        assert_eq!(result.state, SessionState::Exited);
        let spec = fixture.environment().last_launch().unwrap();
        assert_eq!(spec.debugger_kind, "emu8086");
        assert_eq!(spec.debugger_installation.tool_id, "emu8086-debug");
    }

    #[test]
    fn a_missing_external_debugger_is_explained_with_the_way_out() {
        let mut fixture = Fixture::external("debug-no-td", ScriptedSession::exited());
        fixture.tools = FakeRegistry::with(|id| {
            id.contains("dosbox")
                .then(|| ToolInstallation::registered("dosbox", "0.74", "dosbox.exe", HostKind::Win64))
        });

        let (result, events) = fixture.debug_recording();

        assert_eq!(result.state, SessionState::Failed);
        assert_eq!(result.exit_info, None, "no session was launched");
        assert_eq!(result.diagnostics[0].code, "debug.tool.missing");
        assert_eq!(result.diagnostics[0].arguments, ["Turbo Debugger", "TD.EXE", "TASM"]);
        assert!(events.is_empty());
    }

    #[test]
    fn no_environment_for_the_target_fails_before_anything_starts() {
        let mut fixture = Fixture::emulated("debug-no-environment", ScriptedSession::exited());
        fixture.environments.clear();
        let (result, events) = fixture.debug_recording();
        assert_eq!(result.state, SessionState::Failed);
        assert_eq!(result.diagnostics[0].code, "debug.environment.unavailable");
        assert!(events.is_empty());
    }

    #[test]
    fn unsafe_program_arguments_never_reach_the_debugger() {
        let fixture = Fixture::external("debug-unsafe-args", ScriptedSession::exited());
        fixture
            .repository
            .update(|project| project.run.args = vec!["x\r\nmount d c:".into()]);
        let (result, _) = fixture.debug_recording();
        assert_eq!(result.state, SessionState::Failed);
        assert_eq!(result.diagnostics[0].code, "run.argument.unsafe");
        assert!(fixture.environment().last_launch().is_none());
    }

    /// A user interface may stop the session from inside the handler of one of its events.
    #[test]
    fn the_event_sink_may_call_back_into_the_session() {
        let fixture = Fixture::emulated("debug-reentrant", ScriptedSession::running(OnStop::EndAndReport));
        let recorder = Recorder::default();
        let record = recorder.sink();
        let sink: DebugEventSink = Arc::new(move |event| {
            let attached = match &event {
                DebugEvent::SessionAttached(session) => Some(Arc::clone(session)),
                _ => None,
            };
            record(event);
            if let Some(session) = attached {
                session.stop();
            }
        });

        let result = fixture.debug(&CancellationToken::new(), &sink);

        assert_eq!(result.state, SessionState::Stopped);
        let events = recorder.events();
        assert_eq!((stops(&events), exits(&events)), (1, 0));
        assert!(matches!(events.last(), Some(DebugEvent::Stopped)));
    }

    #[test]
    fn the_coordinator_delivers_one_terminal_event_under_a_concurrent_barrage() {
        let recorder = Recorder::default();
        let coordinator = LifecycleCoordinator::new(recorder.sink());
        let exit = ExitInfo::success(Duration::from_millis(10));

        thread::scope(|scope| {
            for id in 0..8 {
                let (coordinator, exit) = (&coordinator, &exit);
                scope.spawn(move || {
                    if id % 2 == 0 {
                        coordinator.emit(DebugEvent::Exited(exit.clone()));
                    } else {
                        coordinator.ensure_terminal(false, exit);
                    }
                    coordinator.emit(DebugEvent::Output(format!("late {id}")));
                    coordinator.emit(DebugEvent::Stopped);
                });
            }
        });

        let events = recorder.events();
        assert_eq!(events.len(), 1, "exactly one event is delivered: {events:?}");
        assert!(matches!(events[0], DebugEvent::Exited(_)));
    }

    #[test]
    fn the_coordinator_always_delivers_problems_and_keeps_the_order_of_events() {
        let recorder = Recorder::default();
        let coordinator = LifecycleCoordinator::new(recorder.sink());
        let failure = |code: &str| DebugEvent::Problem(problem(code, "text".into(), "detail"));

        coordinator.emit(DebugEvent::Output("first".into()));
        coordinator.emit(failure("before"));
        coordinator.ensure_terminal(true, &ExitInfo::stopped(Duration::ZERO));
        coordinator.emit(DebugEvent::Output("late".into()));
        coordinator.emit(failure("after"));
        coordinator.ensure_terminal(false, &ExitInfo::success(Duration::ZERO));

        let events = recorder.events();
        assert!(matches!(&events[0], DebugEvent::Output(text) if text == "first"));
        assert!(matches!(events[2], DebugEvent::Stopped));
        assert_eq!(problems(&events), ["before", "after"]);
        assert_eq!(events.len(), 4);
    }
}
