//! Fakes and fixtures shared by the unit tests of this crate.

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::sync::atomic::{AtomicU32, AtomicUsize, Ordering};
use std::time::{Duration, SystemTime};

use idearm_domain::CodedError;
use idearm_domain::build::{
    self, AssembleRequest, BuildPhase, BuildPlan, BuildStatus, CancellationToken, LinkRequest, ToolInvocation,
    ToolResult, ToolRunResult,
};
use idearm_domain::debug::ExternalDebugger;
use idearm_domain::diagnostic::Diagnostic;
use idearm_domain::files::absolute_normalized;
use idearm_domain::model::{
    BuildConfiguration, DebugConfiguration, HostKind, Project, ProjectInfo, ResolvedToolchain, TargetSupport,
    ToolInstallation,
};
use idearm_domain::port::{
    AssemblerAdapter, BuildWorkspace, DiagnosticParser, LinkerAdapter, ProjectRepository, ToolRegistry, ToolRunner,
    ToolchainProvider, WorkspaceLock,
};

use crate::paths;

/// A folder of its own under the system temporary directory, removed when dropped.
pub(crate) struct TempDir(PathBuf);

impl TempDir {
    pub(crate) fn new(tag: &str) -> Self {
        static NEXT: AtomicU32 = AtomicU32::new(0);
        let name = format!(
            "idearm-test-{}-{}-{tag}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::SeqCst)
        );
        let path = absolute_normalized(&std::env::temp_dir().join(name));
        fs::create_dir_all(&path).unwrap();
        Self(path)
    }

    pub(crate) fn path(&self) -> &Path {
        &self.0
    }

    /// The absolute path of a file given relative to this folder, with forward slashes.
    pub(crate) fn file(&self, relative: &str) -> PathBuf {
        paths::resolve(&self.0, relative)
    }

    /// Writes a file, creating its folders; an existing file is replaced.
    pub(crate) fn write(&self, relative: &str, content: &str) {
        let file = self.file(relative);
        fs::create_dir_all(file.parent().unwrap()).unwrap();
        fs::write(file, content).unwrap();
    }

    pub(crate) fn create_dir(&self, relative: &str) -> PathBuf {
        let folder = self.file(relative);
        fs::create_dir_all(&folder).unwrap();
        folder
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

/// A DOS project with one source and only a debug configuration.
pub(crate) fn sample_project() -> Project {
    Project {
        info: ProjectInfo::new("SAMPLE", "1.0.0"),
        build: [("debug".to_string(), BuildConfiguration::debug())].into(),
        debug: DebugConfiguration::new(DebugConfiguration::EXTERNAL),
        ..Project::hello("SAMPLE")
    }
}

/// Puts a project on disk whose build is already published and newer than its
/// sources, as after a real build.
pub(crate) fn publish_build(
    root: &Path,
    project: &Project,
    provider: &dyn ToolchainProvider,
    configuration: &str,
) -> BuildPlan {
    let now = SystemTime::now();
    let sources_written = now - Duration::from_secs(2 * 3600);
    let outputs_written = now - Duration::from_secs(3600);
    let write = |file: PathBuf, content: &str, time: SystemTime| {
        fs::create_dir_all(file.parent().unwrap()).unwrap();
        if !file.exists() {
            fs::write(&file, content).unwrap();
        }
        set_modified(&file, time);
    };
    write(root.join("idearm.toml"), "schema = 1\n", sources_written);
    write(
        paths::resolve(root, &project.sources.entry),
        "; entry\n",
        sources_written,
    );
    for module in &project.sources.modules {
        write(paths::resolve(root, module), "; module\n", sources_written);
    }
    let plan = build::plan(project, configuration, provider).unwrap();
    let build_directory = root.join("build").join(configuration);
    for output in &plan.outputs {
        write(paths::resolve(&build_directory, output), "MZ", outputs_written);
    }
    plan
}

/// Marks a file as edited after the last build.
pub(crate) fn mark_edited(file: &Path) {
    set_modified(file, SystemTime::now());
}

fn set_modified(file: &Path, time: SystemTime) {
    fs::File::options()
        .write(true)
        .open(file)
        .unwrap()
        .set_modified(time)
        .unwrap();
}

type Report = Box<dyn Fn(&str) -> Vec<Diagnostic> + Send + Sync>;

/// A TASM-like toolchain whose steps name their inputs. Its assembler reports
/// whatever `reporting` was given, and its linker nothing.
pub(crate) struct FakeToolchain {
    assembler_report: Report,
    silent: Silent,
}

struct Silent;

impl FakeToolchain {
    pub(crate) fn borland() -> Self {
        Self {
            assembler_report: Box::new(|_| Vec::new()),
            silent: Silent,
        }
    }

    pub(crate) fn reporting(mut self, report: impl Fn(&str) -> Vec<Diagnostic> + Send + Sync + 'static) -> Self {
        self.assembler_report = Box::new(report);
        self
    }
}

impl ToolchainProvider for FakeToolchain {
    fn id(&self) -> &str {
        "borland-tasm"
    }

    fn supports(&self) -> Vec<TargetSupport> {
        vec![
            TargetSupport::new(16, "OMF", "MZ", "DOS"),
            TargetSupport::new(64, "COFF", "PE32+", "Windows"),
        ]
    }

    fn assembler(&self) -> &dyn AssemblerAdapter {
        self
    }

    fn linker(&self) -> &dyn LinkerAdapter {
        self
    }

    fn resolve(&self, _project: &Project, _registry: &dyn ToolRegistry) -> Result<ResolvedToolchain, CodedError> {
        Ok(ResolvedToolchain {
            provider_id: "borland-tasm".into(),
            tools: Default::default(),
            environment: Some(ToolInstallation::registered(
                "dosbox",
                "0.74",
                "dosbox.exe",
                HostKind::Win32Console,
            )),
        })
    }

    fn external_debugger(&self) -> Option<ExternalDebugger> {
        Some(ExternalDebugger {
            kind: "td",
            tool_ids: &["td", "turbo-debugger", "cv"],
            name: "Turbo Debugger",
            executable: "TD.EXE",
            assembler: "TASM",
        })
    }
}

fn invocation(tool_id: &str, phase: BuildPhase, arguments: Vec<String>, output: &str) -> ToolInvocation {
    ToolInvocation {
        tool_id: tool_id.into(),
        phase,
        host_kind: HostKind::DosReal,
        arguments,
        response_file_name: None,
        response_file_contents: None,
        outputs: vec![output.to_string()],
    }
}

impl AssemblerAdapter for FakeToolchain {
    fn assemble(&self, request: &AssembleRequest) -> ToolInvocation {
        invocation(
            "tasm",
            BuildPhase::Assemble,
            vec![request.source.clone()],
            &request.object_file,
        )
    }

    fn diagnostics(&self) -> &dyn DiagnosticParser {
        self
    }

    fn host(&self) -> HostKind {
        HostKind::DosReal
    }
}

impl LinkerAdapter for FakeToolchain {
    fn link(&self, request: &LinkRequest) -> ToolInvocation {
        invocation(
            "tlink",
            BuildPhase::Link,
            request.object_files.clone(),
            &request.executable,
        )
    }

    fn diagnostics(&self) -> &dyn DiagnosticParser {
        &self.silent
    }

    fn host(&self) -> HostKind {
        HostKind::DosReal
    }
}

impl DiagnosticParser for FakeToolchain {
    fn parse(&self, output: &str, _source_paths: &dyn Fn(&str) -> String) -> Vec<Diagnostic> {
        (self.assembler_report)(output)
    }
}

impl DiagnosticParser for Silent {
    fn parse(&self, _output: &str, _source_paths: &dyn Fn(&str) -> String) -> Vec<Diagnostic> {
        Vec::new()
    }
}

/// A repository that holds one project, whatever folder is asked for, and records what is saved.
pub(crate) struct FakeRepository {
    project: Mutex<Option<Project>>,
    saved: Mutex<Vec<(PathBuf, Project)>>,
}

impl FakeRepository {
    pub(crate) fn empty() -> Self {
        Self {
            project: Mutex::new(None),
            saved: Mutex::new(Vec::new()),
        }
    }

    pub(crate) fn holding(project: Project) -> Self {
        Self {
            project: Mutex::new(Some(project)),
            saved: Mutex::new(Vec::new()),
        }
    }

    pub(crate) fn update(&self, change: impl FnOnce(&mut Project)) {
        change(self.project.lock().unwrap().as_mut().unwrap());
    }

    /// The folders projects were saved to, in order.
    pub(crate) fn saved_roots(&self) -> Vec<PathBuf> {
        self.saved
            .lock()
            .unwrap()
            .iter()
            .map(|(root, _)| root.clone())
            .collect()
    }
}

impl ProjectRepository for FakeRepository {
    fn load(&self, _project_root: &Path) -> Result<Project, CodedError> {
        self.project
            .lock()
            .unwrap()
            .clone()
            .ok_or_else(|| CodedError::new("project.not-found", "Not found"))
    }

    fn save(&self, project_root: &Path, project: &Project) -> Result<(), CodedError> {
        self.saved
            .lock()
            .unwrap()
            .push((project_root.to_path_buf(), project.clone()));
        Ok(())
    }
}

type Lookup = Box<dyn Fn(&str) -> Option<ToolInstallation> + Send + Sync>;

pub(crate) struct FakeRegistry(Lookup);

impl FakeRegistry {
    pub(crate) fn with(lookup: impl Fn(&str) -> Option<ToolInstallation> + Send + Sync + 'static) -> Self {
        Self(Box::new(lookup))
    }

    pub(crate) fn empty() -> Self {
        Self::with(|_| None)
    }

    /// Answers every id with an installation of that id.
    pub(crate) fn echoing() -> Self {
        Self::with(|id| {
            Some(ToolInstallation::registered(
                id,
                "1.0",
                format!("{id}.exe"),
                HostKind::Win64,
            ))
        })
    }
}

impl ToolRegistry for FakeRegistry {
    fn find(&self, tool_id: &str) -> Option<ToolInstallation> {
        (self.0)(tool_id)
    }
}

/// A workspace that accepts everything and keeps a journal of what was asked of it.
#[derive(Default)]
pub(crate) struct FakeWorkspace {
    journal: Mutex<Vec<&'static str>>,
}

impl FakeWorkspace {
    pub(crate) fn journal(&self) -> Vec<&'static str> {
        self.journal.lock().unwrap().clone()
    }

    fn note(&self, what: &'static str) -> Result<(), CodedError> {
        self.journal.lock().unwrap().push(what);
        Ok(())
    }
}

struct FakeLock<'a>(&'a FakeWorkspace);

impl WorkspaceLock for FakeLock<'_> {}

impl Drop for FakeLock<'_> {
    fn drop(&mut self) {
        let _ = self.0.note("unlock");
    }
}

impl BuildWorkspace for FakeWorkspace {
    fn lock(&self, _project_root: &Path) -> Result<Box<dyn WorkspaceLock + '_>, CodedError> {
        self.note("lock")?;
        Ok(Box::new(FakeLock(self)))
    }

    fn validate_sources(&self, _project_root: &Path, _project: &Project) -> Result<(), CodedError> {
        self.note("validate")
    }

    fn invalidate(&self, _project_root: &Path, _configuration: &str) -> Result<(), CodedError> {
        self.note("invalidate")
    }

    fn publish(
        &self,
        _project_root: &Path,
        _configuration: &str,
        _staged_output: Option<&Path>,
        _outputs: &[String],
    ) -> Result<(), CodedError> {
        self.note("publish")
    }

    fn clean(&self, _project_root: &Path) -> Result<(), CodedError> {
        self.note("clean")
    }
}

type Run = Box<dyn Fn(&BuildPlan) -> Result<ToolRunResult, CodedError> + Send + Sync>;

/// A runner that answers each plan with what its closure says, and counts what happened to it.
pub(crate) struct FakeRunner {
    run: Run,
    assembled: Mutex<Vec<String>>,
    runs: AtomicUsize,
    released: AtomicUsize,
}

impl FakeRunner {
    pub(crate) fn new(run: impl Fn(&BuildPlan) -> Result<ToolRunResult, CodedError> + Send + Sync + 'static) -> Self {
        Self {
            run: Box::new(run),
            assembled: Mutex::default(),
            runs: AtomicUsize::new(0),
            released: AtomicUsize::new(0),
        }
    }

    /// Every step of the plan exits with 0.
    pub(crate) fn succeeding_every_step() -> Self {
        Self::new(|plan| {
            let steps = plan
                .steps
                .iter()
                .map(|step| ToolResult {
                    invocation: step.clone(),
                    exit_code: Some(0),
                    output: "OK".into(),
                })
                .collect();
            Ok(ToolRunResult::new(
                BuildStatus::Succeeded,
                steps,
                Some("temp-out".into()),
                "Build OK",
            ))
        })
    }

    pub(crate) fn runs(&self) -> usize {
        self.runs.load(Ordering::SeqCst)
    }

    pub(crate) fn released(&self) -> usize {
        self.released.load(Ordering::SeqCst)
    }

    /// The sources handed to the assembler, over every run.
    pub(crate) fn assembled(&self) -> Vec<String> {
        self.assembled.lock().unwrap().clone()
    }
}

impl ToolRunner for FakeRunner {
    fn run(
        &self,
        plan: &BuildPlan,
        _project_root: &Path,
        _toolchain: &ResolvedToolchain,
        _cancellation: &CancellationToken,
        _timeout: Duration,
    ) -> Result<ToolRunResult, CodedError> {
        self.runs.fetch_add(1, Ordering::SeqCst);
        let assembled = plan.steps.iter().filter(|step| step.phase == BuildPhase::Assemble);
        self.assembled
            .lock()
            .unwrap()
            .extend(assembled.flat_map(|step| step.arguments.clone()));
        (self.run)(plan)
    }

    fn release(&self, _result: &ToolRunResult) {
        self.released.fetch_add(1, Ordering::SeqCst);
    }
}
