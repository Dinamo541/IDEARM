//! Running a project in the execution environment its target needs.

use std::fmt;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use idearm_domain::CodedError;
use idearm_domain::build::{CancellationToken, file_name_rules};
use idearm_domain::diagnostic::{Diagnostic, Severity};
use idearm_domain::execution::{
    ExecutionSession, ExitInfo, IsolationLevel, LaunchSpec, SessionState, dosbox, run_settings,
};
use idearm_domain::files::absolute_normalized;
use idearm_domain::model::{HostKind, Project, TargetProfile, ToolInstallation};
use idearm_domain::port::{
    BuildWorkspace, ExecutionEnvironmentProvider, ProjectRepository, ToolRegistry, ToolchainProvider,
};

use crate::build::{BuildEvent, BuildProject, BuildResult};
use crate::fresh_build::{self, Outcome};
use crate::{paths, source_set};

/// How often a running session is asked whether it ended, which bounds how late a cancellation is noticed.
const POLL: Duration = Duration::from_millis(30);

/// Events emitted while a project runs.
#[derive(Clone)]
pub enum RunEvent {
    Started {
        project: PathBuf,
        environment: String,
    },
    /// A line of the IDE's own log, such as the build that ran first.
    Output(String),
    /// The build this run started has ended, well or not. A run whose program was up to date has none.
    Built(BuildResult),
    /// A program whose console is the IDE (a native program outside Windows)
    /// started: text typed for it goes to the session's `send_input`.
    SessionAttached(Arc<dyn ExecutionSession>),
    /// What such a program printed, exactly as it printed it.
    ProgramOutput(String),
    Exited(ExitInfo),
}

impl fmt::Debug for RunEvent {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            RunEvent::Started { project, environment } => f
                .debug_struct("Started")
                .field("project", project)
                .field("environment", environment)
                .finish(),
            RunEvent::Output(text) => f.debug_tuple("Output").field(text).finish(),
            RunEvent::Built(result) => f.debug_tuple("Built").field(result).finish(),
            RunEvent::SessionAttached(_) => f.write_str("SessionAttached"),
            RunEvent::ProgramOutput(text) => f.debug_tuple("ProgramOutput").field(text).finish(),
            RunEvent::Exited(exit) => f.debug_tuple("Exited").field(exit).finish(),
        }
    }
}

/// Where a run reports what happens. An interactive session calls it from its own threads.
pub type RunEventSink = Arc<dyn Fn(RunEvent) + Send + Sync>;

/// Result of running a project in an execution environment.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RunResult {
    pub state: SessionState,
    /// How the program ended; `None` when it never started.
    pub exit_info: Option<ExitInfo>,
    pub diagnostics: Vec<Diagnostic>,
    pub output: String,
}

impl RunResult {
    pub fn failed(diagnostics: Vec<Diagnostic>, output: impl Into<String>) -> Self {
        Self {
            state: SessionState::Failed,
            exit_info: None,
            diagnostics,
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

/// Orchestrates running a project within an execution environment: makes sure the
/// executable is up to date, hands over the runtime resources without exposing
/// the source tree, and watches the session until it ends.
pub struct RunProject<'a> {
    projects: &'a dyn ProjectRepository,
    tools: &'a dyn ToolRegistry,
    environments: Vec<&'a dyn ExecutionEnvironmentProvider>,
    toolchains: Vec<&'a dyn ToolchainProvider>,
    workspace: &'a dyn BuildWorkspace,
    builder: &'a BuildProject<'a>,
    staging_root: PathBuf,
}

impl<'a> RunProject<'a> {
    pub fn new(
        projects: &'a dyn ProjectRepository,
        tools: &'a dyn ToolRegistry,
        environments: Vec<&'a dyn ExecutionEnvironmentProvider>,
        toolchains: Vec<&'a dyn ToolchainProvider>,
        workspace: &'a dyn BuildWorkspace,
        builder: &'a BuildProject<'a>,
        staging_root: impl Into<PathBuf>,
    ) -> Self {
        Self {
            projects,
            tools,
            environments,
            toolchains,
            workspace,
            builder,
            staging_root: staging_root.into(),
        }
    }

    /// Runs the project. A blank `configuration` means `debug`.
    ///
    /// `keep_open_override` is `None` to honour the project setting, which is the
    /// normal case; a value when the user picks "Run (pause on exit)" for this run
    /// only.
    pub fn execute(
        &self,
        project_root: &Path,
        configuration: &str,
        keep_open_override: Option<bool>,
        cancellation: &CancellationToken,
        events: &RunEventSink,
    ) -> RunResult {
        let configuration = if configuration.trim().is_empty() {
            "debug"
        } else {
            configuration
        };
        let root = absolute_normalized(project_root);
        match self.run(&root, configuration, keep_open_override, cancellation, events) {
            Ok(result) => result,
            Err(failure) if failure.is_cancellation() => {
                RunResult::stopped(ExitInfo::stopped(Duration::ZERO), "Execution was cancelled.")
            }
            Err(failure) => {
                let message = failure.message.clone();
                let diagnostic = Diagnostic::new(
                    Severity::Error,
                    failure.code,
                    failure.message,
                    None,
                    "runner",
                    message.clone(),
                )
                .with_arguments(failure.arguments);
                RunResult::failed(vec![diagnostic], message)
            }
        }
    }

    fn run(
        &self,
        root: &Path,
        configuration: &str,
        keep_open_override: Option<bool>,
        cancellation: &CancellationToken,
        events: &RunEventSink,
    ) -> Result<RunResult, CodedError> {
        let _lock = self.workspace.lock(root)?;
        cancellation.check()?;
        let project = source_set::expand(&self.projects.load(root)?, root)?;
        // A build started by Run shows its log where the run's output goes, so the user sees why Run took longer.
        let forward_build_output = |event: BuildEvent| match event {
            BuildEvent::Output(text) if !text.trim().is_empty() => events(RunEvent::Output(text)),
            BuildEvent::Finished(result) => events(RunEvent::Built(result)),
            _ => {}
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
                return Ok(RunResult::failed(failed.diagnostics, summary));
            }
        };
        let target = &build.plan.target;

        // The environment must be able to run this target: a DOS program needs DOSBox, a Windows program
        // runs natively. The configured one is preferred when it can; otherwise any that can is used.
        let environment_id = project.run.environment.as_str();
        let capable: Vec<_> = self
            .environments
            .iter()
            .copied()
            .filter(|env| env.supports(target))
            .collect();
        let Some(first_capable) = capable.first().copied() else {
            return Err(CodedError::new(
                "environment.unavailable",
                format!(
                    "No execution environment can run {} programs on this machine.",
                    target.id
                ),
            )
            .with_arguments([&target.id]));
        };
        let environment = capable
            .iter()
            .copied()
            .find(|env| {
                env.id().eq_ignore_ascii_case(environment_id)
                    || (dosbox::is_dosbox(environment_id) && dosbox::is_dosbox(env.id()))
            })
            .unwrap_or(first_capable);

        // The values written into the emulator's configuration and batch file are checked first: a line break
        // in them would add commands of their own.
        let settings = run_settings::problems(&project.run, target);
        if let Some(first) = settings.first() {
            let output = first.message.clone();
            return Ok(RunResult::failed(settings, output));
        }

        // A native program needs no emulator; an emulated one needs the installed emulator, preferring the
        // dialect the project asked for (e.g. "dosbox-x") and otherwise the automatic order, 0.74-3 first.
        let tool = if environment.isolation() == IsolationLevel::Native {
            ToolInstallation {
                source: "system".into(),
                ..ToolInstallation::registered(environment.id(), "native", &build.executable, HostKind::Win64)
            }
        } else {
            Some(environment_id)
                .filter(|id| dosbox::is_dosbox(id))
                .and_then(|id| self.tools.find(id))
                .or_else(|| self.tools.find(environment.id()))
                .or_else(|| self.tools.find(dosbox::AUTO))
                .ok_or_else(|| {
                    CodedError::new(
                        "environment.tool.missing",
                        format!(
                            "No {} installation is registered; install DOSBox 0.74-3, DOSBox-X or DOSBox Staging.",
                            environment.id()
                        ),
                    )
                    .with_arguments([environment.id()])
                })?
        };

        let resources = runtime_resources(root, &project)?;
        let notes = long_name_notes(&project, target, &tool);
        let spec = LaunchSpec {
            executable: build.executable.clone(),
            project_root: root.to_path_buf(),
            resources,
            args: project.run.args.clone(),
            keep_open: keep_open_override.unwrap_or(project.run.keep_open),
            cycles: project.run.cycles.clone(),
            memsize: if project.run.memsize == 0 {
                LaunchSpec::DEFAULT_MEMSIZE
            } else {
                project.run.memsize
            },
            staging_directory: self.staging_root.clone(),
            environment_installation: tool.clone(),
        };

        events(RunEvent::Started {
            project: root.to_path_buf(),
            environment: tool.tool_id,
        });
        let session = environment.launch(spec)?;
        if session.interactive() {
            events(RunEvent::SessionAttached(Arc::clone(&session)));
            let sink = Arc::clone(events);
            session.on_output(Box::new(move |text| sink(RunEvent::ProgramOutput(text))));
        }
        let exit_info = loop {
            if let Some(exit) = session.wait_exit(POLL) {
                break exit;
            }
            if cancellation.cancelled() {
                session.stop();
                // A stopped session reports its exit once its process tree is gone.
                break wait_until_exit(session.as_ref());
            }
        };
        events(RunEvent::Exited(exit_info.clone()));
        let state = session.state();
        session.close();
        let output = exit_info.message.clone();
        Ok(RunResult {
            state,
            exit_info: Some(exit_info),
            diagnostics: notes,
            output,
        })
    }
}

fn wait_until_exit(session: &dyn ExecutionSession) -> ExitInfo {
    loop {
        if let Some(exit) = session.wait_exit(POLL) {
            return exit;
        }
    }
}

/// The declared runtime resources as absolute paths; each must exist inside the project.
pub(crate) fn runtime_resources(root: &Path, project: &Project) -> Result<Vec<PathBuf>, CodedError> {
    project
        .resources
        .files
        .iter()
        .map(|relative| {
            let resource = absolute_normalized(&paths::resolve(root, relative));
            if !resource.starts_with(root) {
                return Err(CodedError::new(
                    "run.resource.traversal",
                    format!("Resource path attempts directory traversal: {relative}"),
                )
                .with_arguments([relative]));
            }
            if !resource.exists() {
                return Err(CodedError::new(
                    "run.resource.missing",
                    format!("Declared runtime resource does not exist: {relative}"),
                )
                .with_arguments([relative]));
            }
            Ok(resource)
        })
        .collect()
}

/// Only DOSBox-X lets a DOS program open a long file name (Phase 0, S4). With
/// another dialect, a resource such as `inv_bottom.spr` is copied but the program
/// cannot open it, so the user is told which setting helps.
fn long_name_notes(project: &Project, target: &TargetProfile, tool: &ToolInstallation) -> Vec<Diagnostic> {
    if !target.is_dos() || tool.tool_id.eq_ignore_ascii_case(dosbox::X) {
        return Vec::new();
    }
    project
        .resources
        .files
        .iter()
        .filter(|resource| {
            resource
                .split(['/', '\\'])
                .any(|segment| !segment.is_empty() && !file_name_rules::is_dos_name(segment))
        })
        .map(|resource| {
            Diagnostic::new(
                Severity::Info,
                "run.resource.lfn",
                format!(
                    "DOS programs can only open {resource} (not an 8.3 name) in DOSBox-X; choose it in Project \
                     Properties."
                ),
                None,
                "runner",
                "",
            )
            .with_arguments(vec![resource.clone()])
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use std::sync::Mutex;
    use std::sync::atomic::{AtomicBool, Ordering};

    use super::*;
    use crate::testing::{
        FakeRegistry, FakeRepository, FakeRunner, FakeToolchain, FakeWorkspace, TempDir, mark_edited, publish_build,
        sample_project,
    };
    use idearm_domain::build::{BuildStatus, ToolRunResult};
    use idearm_domain::execution::EnvCapability;
    use idearm_domain::model::Resources;

    /// A session that exits when told to, records what is typed and can play the part of an interactive program.
    #[derive(Default)]
    struct FakeSession {
        exit: Mutex<Option<ExitInfo>>,
        stopped: AtomicBool,
        interactive: bool,
        typed: Mutex<String>,
    }

    impl FakeSession {
        fn exited(duration_ms: u64) -> Self {
            Self {
                exit: Mutex::new(Some(ExitInfo::success(Duration::from_millis(duration_ms)))),
                ..Self::default()
            }
        }
    }

    impl ExecutionSession for FakeSession {
        fn state(&self) -> SessionState {
            match (self.stopped.load(Ordering::SeqCst), self.exit.lock().unwrap().is_some()) {
                (true, _) => SessionState::Stopped,
                (false, true) => SessionState::Exited,
                (false, false) => SessionState::Running,
            }
        }

        fn wait_exit(&self, _timeout: Duration) -> Option<ExitInfo> {
            self.exit.lock().unwrap().clone()
        }

        fn stop(&self) {
            let mut exit = self.exit.lock().unwrap();
            if exit.is_none() {
                self.stopped.store(true, Ordering::SeqCst);
                *exit = Some(ExitInfo::stopped(Duration::from_millis(50)));
            }
        }

        fn staging_directory(&self) -> PathBuf {
            PathBuf::from("staging")
        }

        fn interactive(&self) -> bool {
            self.interactive
        }

        fn send_input(&self, text: &str) {
            self.typed.lock().unwrap().push_str(text);
        }

        fn on_output(&self, listener: Box<dyn Fn(String) + Send + Sync>) {
            listener("Name? ".to_string());
            *self.exit.lock().unwrap() = Some(ExitInfo::success(Duration::from_millis(5)));
        }
    }

    /// A DOSBox environment that hands out one prepared session and records what it was asked to launch.
    struct FakeEnvironment {
        session: Arc<FakeSession>,
        launched: Mutex<Vec<LaunchSpec>>,
        on_launch: Box<dyn Fn() + Send + Sync>,
    }

    impl FakeEnvironment {
        fn with(session: FakeSession) -> Self {
            Self {
                session: Arc::new(session),
                launched: Mutex::new(Vec::new()),
                on_launch: Box::new(|| {}),
            }
        }

        fn exiting_at_once() -> Self {
            Self::with(FakeSession::exited(1))
        }

        fn last_launch(&self) -> Option<LaunchSpec> {
            self.launched.lock().unwrap().last().cloned()
        }
    }

    impl ExecutionEnvironmentProvider for FakeEnvironment {
        fn id(&self) -> &str {
            "dosbox"
        }

        fn isolation(&self) -> IsolationLevel {
            IsolationLevel::Emulated
        }

        fn capabilities(&self) -> std::collections::HashSet<EnvCapability> {
            [EnvCapability::Window].into()
        }

        fn supports(&self, _profile: &TargetProfile) -> bool {
            true
        }

        fn launch(&self, spec: LaunchSpec) -> Result<Arc<dyn ExecutionSession>, CodedError> {
            self.launched.lock().unwrap().push(spec);
            (self.on_launch)();
            Ok(self.session.clone())
        }
    }

    struct Fixture {
        root: TempDir,
        repository: FakeRepository,
        tools: FakeRegistry,
        runner: FakeRunner,
        environment: FakeEnvironment,
    }

    impl Fixture {
        /// A project on disk whose debug build is published and up to date.
        fn new(tag: &str, project: Project, environment: FakeEnvironment) -> Self {
            let root = TempDir::new(tag);
            publish_build(root.path(), &project, &FakeToolchain::borland(), "debug");
            Self {
                root,
                repository: FakeRepository::holding(project),
                tools: FakeRegistry::echoing(),
                runner: FakeRunner::new(|_| {
                    Ok(ToolRunResult::new(
                        BuildStatus::Succeeded,
                        vec![],
                        Some("temp-out".into()),
                        "Build OK",
                    ))
                }),
                environment,
            }
        }

        fn run(&self, keep_open: Option<bool>, cancellation: &CancellationToken, events: &RunEventSink) -> RunResult {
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
            RunProject::new(
                &self.repository,
                &self.tools,
                vec![&self.environment],
                vec![&toolchain],
                &workspace,
                &builder,
                self.root.file("staging"),
            )
            .execute(self.root.path(), "debug", keep_open, cancellation, events)
        }

        fn run_plainly(&self) -> RunResult {
            self.run(None, &CancellationToken::new(), &silent())
        }
    }

    fn silent() -> RunEventSink {
        Arc::new(|_| {})
    }

    fn collecting() -> (Arc<Mutex<Vec<RunEvent>>>, RunEventSink) {
        let events = Arc::new(Mutex::new(Vec::new()));
        let sink = Arc::clone(&events);
        (events, Arc::new(move |event| sink.lock().unwrap().push(event)))
    }

    fn project_with_environment(environment: &str) -> Project {
        let mut project = sample_project();
        project.run.environment = environment.into();
        project
    }

    #[test]
    fn runs_successfully_with_fake_environment() {
        let fixture = Fixture::new(
            "run-ok",
            sample_project(),
            FakeEnvironment::with(FakeSession::exited(100)),
        );

        let result = fixture.run_plainly();

        assert_eq!(result.state, SessionState::Exited);
        let exit = result.exit_info.unwrap();
        assert_eq!((exit.exit_code, exit.was_stopped), (0, false));
        let launch = fixture.environment.last_launch().unwrap();
        assert!(launch.keep_open, "ordinary Run honours the project's pause setting");
        assert_eq!(launch.staging_directory, fixture.root.file("staging"));

        fixture.run(Some(false), &CancellationToken::new(), &silent());
        assert!(
            !fixture.environment.last_launch().unwrap().keep_open,
            "an explicit override can turn pause off"
        );
        fixture.run(Some(true), &CancellationToken::new(), &silent());
        assert!(
            fixture.environment.last_launch().unwrap().keep_open,
            "Run with pause overrides the project"
        );
    }

    /// A program whose console is the IDE (native, outside Windows) shows its text there and reads the keyboard.
    #[test]
    fn an_interactive_program_is_attached_and_its_output_forwarded() {
        let session = FakeSession {
            interactive: true,
            ..FakeSession::default()
        };
        let fixture = Fixture::new("run-interactive", sample_project(), FakeEnvironment::with(session));
        let events = Arc::new(Mutex::new(Vec::new()));
        let recorded = Arc::clone(&events);
        let sink: RunEventSink = Arc::new(move |event| {
            if let RunEvent::SessionAttached(session) = &event {
                session.send_input("Ana\n");
            }
            recorded.lock().unwrap().push(event);
        });

        fixture.run(None, &CancellationToken::new(), &sink);

        assert_eq!(*fixture.environment.session.typed.lock().unwrap(), "Ana\n");
        let events = events.lock().unwrap();
        assert!(
            events
                .iter()
                .any(|event| matches!(event, RunEvent::ProgramOutput(text) if text == "Name? "))
        );
        assert!(matches!(events.last(), Some(RunEvent::Exited(_))));
    }

    #[test]
    fn rebuilds_before_running_when_a_source_changed_since_the_last_build() {
        let mut fixture = Fixture::new("run-stale", sample_project(), FakeEnvironment::exiting_at_once());
        mark_edited(&fixture.root.file("src/main.asm"));
        fixture.runner = FakeRunner::new(|_| {
            Ok(ToolRunResult::new(
                BuildStatus::Succeeded,
                vec![],
                Some("temp-out".into()),
                "Assembling main.asm",
            ))
        });
        let (events, sink) = collecting();

        fixture.run(None, &CancellationToken::new(), &sink);

        assert_eq!(
            fixture.runner.runs(),
            1,
            "an edited source must be rebuilt before it runs"
        );
        let events = events.lock().unwrap();
        assert!(
            events
                .iter()
                .any(|event| matches!(event, RunEvent::Output(text) if text == "Assembling main.asm")),
            "the build log reaches the run output: {events:?}"
        );
    }

    /// One-click Run saves, builds, then runs: when the build fails, the program of an earlier build
    /// is still on disk, and running it would show the user something they no longer have.
    #[test]
    fn a_failed_build_launches_nothing_even_when_an_older_program_exists() {
        let mut fixture = Fixture::new("run-build-failed", sample_project(), FakeEnvironment::exiting_at_once());
        mark_edited(&fixture.root.file("src/main.asm"));
        fixture.runner = FakeRunner::new(|_| {
            Ok(ToolRunResult::new(
                BuildStatus::Failed,
                vec![],
                None,
                "**Error** main.asm(3) Undefined symbol: MESAGE",
            ))
        });
        let (events, sink) = collecting();

        let result = fixture.run(None, &CancellationToken::new(), &sink);

        assert_eq!(fixture.runner.runs(), 1);
        assert!(
            fixture.root.file("build/debug/bin/main.exe").is_file(),
            "the older program is still there"
        );
        assert!(
            fixture.environment.last_launch().is_none(),
            "nothing may be launched after a failed build"
        );
        assert_eq!((result.state, result.exit_info), (SessionState::Failed, None));
        assert!(
            result.diagnostics.iter().any(Diagnostic::is_error),
            "{:?}",
            result.diagnostics
        );
        let events = events.lock().unwrap();
        assert!(
            !events
                .iter()
                .any(|event| matches!(event, RunEvent::Started { .. } | RunEvent::Exited(_))),
            "{events:?}"
        );
    }

    #[test]
    fn runs_an_up_to_date_program_without_rebuilding() {
        let fixture = Fixture::new("run-fresh", sample_project(), FakeEnvironment::exiting_at_once());

        let result = fixture.run_plainly();

        assert_eq!(fixture.runner.runs(), 0, "an up-to-date program must not be rebuilt");
        assert_eq!(result.state, SessionState::Exited);
        assert_eq!(
            fixture.environment.last_launch().unwrap().executable,
            fixture.root.file("build/debug/bin/main.exe")
        );
    }

    #[test]
    fn honours_a_specific_dialect_preference_when_installed() {
        // The registry echoes back whichever id is asked for, so the resolved tool id shows what was picked.
        let fixture = Fixture::new(
            "run-pref",
            project_with_environment("dosbox-0.74"),
            FakeEnvironment::exiting_at_once(),
        );
        fixture.run_plainly();
        assert_eq!(
            fixture
                .environment
                .last_launch()
                .unwrap()
                .environment_installation
                .tool_id,
            "dosbox-0.74"
        );
    }

    #[test]
    fn falls_back_to_auto_when_the_preferred_dialect_is_not_installed() {
        // Only the generic "dosbox" auto-pick is registered (here backed by a dosbox-x install); 0.74 is absent.
        let mut fixture = Fixture::new(
            "run-fallback",
            project_with_environment("dosbox-0.74"),
            FakeEnvironment::exiting_at_once(),
        );
        fixture.tools = FakeRegistry::with(|id| {
            id.eq_ignore_ascii_case("dosbox")
                .then(|| ToolInstallation::registered("dosbox-x", "1.0", "dosbox-x.exe", HostKind::Win64))
        });
        fixture.run_plainly();
        assert_eq!(
            fixture
                .environment
                .last_launch()
                .unwrap()
                .environment_installation
                .tool_id,
            "dosbox-x"
        );
    }

    #[test]
    fn a_corrupted_environment_value_never_borrows_an_unrelated_tools_executable() {
        // A hand-edited or stale environment such as "tasm" must not resolve the TASM assembler as the emulator.
        let mut fixture = Fixture::new(
            "run-corrupt",
            project_with_environment("tasm"),
            FakeEnvironment::exiting_at_once(),
        );
        fixture.tools = FakeRegistry::with(|id| match id.to_lowercase().as_str() {
            "tasm" => Some(ToolInstallation::registered(
                "tasm",
                "4.1",
                "tasm.exe",
                HostKind::DosReal,
            )),
            "dosbox" => Some(ToolInstallation::registered(
                "dosbox",
                "0.74",
                "dosbox.exe",
                HostKind::Win64,
            )),
            _ => None,
        });
        fixture.run_plainly();
        assert_eq!(
            fixture
                .environment
                .last_launch()
                .unwrap()
                .environment_installation
                .tool_id,
            "dosbox"
        );
    }

    #[test]
    fn values_that_would_inject_dosbox_commands_never_reach_the_emulator() {
        let mut project = project_with_environment("dosbox");
        project.run.cycles = "auto\r\n[autoexec]\r\nmount d c:\\".into();
        let fixture = Fixture::new("run-injection", project, FakeEnvironment::exiting_at_once());

        let result = fixture.run_plainly();

        assert!(
            fixture.environment.last_launch().is_none(),
            "nothing may be written or launched with such a value"
        );
        assert_eq!(result.state, SessionState::Failed);
        assert_eq!(result.diagnostics[0].code, "run.cycles.invalid");
    }

    #[test]
    fn a_long_resource_name_suggests_dosbox_x_with_other_dialects() {
        let mut project = project_with_environment("dosbox");
        project.resources = Resources {
            files: vec!["assets/inv_bottom.spr".into()],
        };
        let mut fixture = Fixture::new("run-lfn", project, FakeEnvironment::exiting_at_once());
        fixture.root.write("assets/inv_bottom.spr", "sprite");
        fixture.tools = FakeRegistry::with(|_| {
            Some(ToolInstallation::registered(
                "dosbox-0.74",
                "0.74-3",
                "dosbox.exe",
                HostKind::Win32Console,
            ))
        });

        let result = fixture.run_plainly();

        assert_eq!(result.state, SessionState::Exited);
        assert_eq!(result.diagnostics[0].code, "run.resource.lfn");
        assert_eq!(result.diagnostics[0].severity, Severity::Info);
        assert_eq!(
            fixture.environment.last_launch().unwrap().resources,
            [fixture.root.file("assets/inv_bottom.spr")]
        );
    }

    #[test]
    fn a_resource_outside_the_project_or_missing_fails_the_run() {
        let mut project = sample_project();
        project.resources = Resources {
            files: vec!["../outside.dat".into()],
        };
        let fixture = Fixture::new("run-traversal", project, FakeEnvironment::exiting_at_once());
        assert_eq!(fixture.run_plainly().diagnostics[0].code, "run.resource.traversal");

        fixture
            .repository
            .update(|project| project.resources.files = vec!["missing.dat".into()]);
        let result = fixture.run_plainly();
        assert_eq!(result.state, SessionState::Failed);
        assert_eq!(result.diagnostics[0].code, "run.resource.missing");
        assert!(fixture.environment.last_launch().is_none());
    }

    #[test]
    fn stops_running_session_on_cancellation() {
        let cancellation = CancellationToken::new();
        let mut environment = FakeEnvironment::with(FakeSession::default());
        let cancel_on_launch = cancellation.clone();
        environment.on_launch = Box::new(move || cancel_on_launch.cancel());
        let fixture = Fixture::new("run-cancel", sample_project(), environment);

        let result = fixture.run(None, &cancellation, &silent());

        assert!(fixture.environment.session.stopped.load(Ordering::SeqCst));
        assert_eq!(result.state, SessionState::Stopped);
        assert!(result.exit_info.unwrap().was_stopped);
    }

    #[test]
    fn a_run_cancelled_before_it_starts_launches_nothing() {
        let fixture = Fixture::new("run-precancel", sample_project(), FakeEnvironment::exiting_at_once());
        let cancellation = CancellationToken::new();
        cancellation.cancel();

        let result = fixture.run(None, &cancellation, &silent());

        assert_eq!(result.state, SessionState::Stopped);
        assert!(fixture.environment.last_launch().is_none());
    }
}
