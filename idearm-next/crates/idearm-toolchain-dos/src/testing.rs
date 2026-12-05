//! Fakes and sample data shared by the unit tests of this crate.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use idearm_domain::CodedError;
use idearm_domain::build::{CancellationToken, ProcessRequest, ProcessResult};
use idearm_domain::model::{
    BuildConfiguration, DebugConfiguration, DistConfiguration, HostKind, Project, ProjectInfo, Resources,
    RunConfiguration, Sources, TargetSelection, ToolInstallation, ToolchainSelection,
};
use idearm_domain::port::{LaunchedProcess, ProcessExecutor, ProcessLauncher, ToolRegistry};

/// A registry that knows exactly the roles added to it.
#[derive(Default)]
pub(crate) struct MapRegistry(BTreeMap<String, ToolInstallation>);

impl MapRegistry {
    pub(crate) fn add(&mut self, role: &str, installation: ToolInstallation) -> &mut Self {
        self.0.insert(role.to_string(), installation);
        self
    }
}

impl ToolRegistry for MapRegistry {
    fn find(&self, tool_id: &str) -> Option<ToolInstallation> {
        self.0.get(tool_id).cloned()
    }
}

pub(crate) fn installation(tool_id: &str, version: &str, executable: &Path, host_kind: HostKind) -> ToolInstallation {
    ToolInstallation {
        source: "test".into(),
        ..ToolInstallation::registered(tool_id, version, executable, host_kind)
    }
}

/// An empty file standing for a tool's program.
pub(crate) fn touch(path: PathBuf) -> PathBuf {
    std::fs::write(&path, "").unwrap();
    path
}

pub(crate) fn project(toolchain: &str, version: &str, environment: &str) -> Project {
    Project {
        schema: 1,
        info: ProjectInfo::new("APP", "1.0.0"),
        target: TargetSelection::new("dos-exe-16", "8086"),
        toolchain: ToolchainSelection::new(toolchain, version),
        sources: Sources::entry_only("src/MAIN.ASM"),
        resources: Resources::default(),
        build: BTreeMap::from([("release".to_string(), BuildConfiguration::release())]),
        run: RunConfiguration {
            environment: environment.into(),
            ..RunConfiguration::default()
        },
        debug: DebugConfiguration::new("external"),
        dist: DistConfiguration {
            launcher: true,
            zip: false,
        },
    }
}

/// A fixture captured from a real tool, under `fixtures/diagnostics` at the repository root.
pub(crate) fn fixture(path: &str) -> String {
    let file = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../../fixtures/diagnostics")
        .join(path);
    std::fs::read_to_string(&file).unwrap_or_else(|error| panic!("Fixture not found: {}: {error}", file.display()))
}

/// The path a tool printed, unchanged.
pub(crate) fn identity(path: &str) -> String {
    path.to_string()
}

type Run = dyn Fn(&ProcessRequest) -> ProcessResult + Send + Sync;

/// A process executor that plays the tool: it writes what the tool would and returns its result.
pub(crate) struct FakeExecutor(Box<Run>);

impl FakeExecutor {
    pub(crate) fn new(run: impl Fn(&ProcessRequest) -> ProcessResult + Send + Sync + 'static) -> Arc<Self> {
        Arc::new(Self(Box::new(run)))
    }
}

impl ProcessExecutor for FakeExecutor {
    fn run(&self, request: &ProcessRequest, _cancellation: &CancellationToken) -> Result<ProcessResult, CodedError> {
        Ok((self.0)(request))
    }
}

pub(crate) fn finished(output: &str) -> ProcessResult {
    ProcessResult {
        exit_code: 0,
        output: output.into(),
        cancelled: false,
        timed_out: false,
    }
}

/// A launcher that remembers the session folder it was started in and hands out one controllable process.
#[derive(Default)]
pub(crate) struct CapturingLauncher {
    pub(crate) request: Mutex<Option<ProcessRequest>>,
    pub(crate) exit: Arc<Mutex<Option<i32>>>,
}

impl CapturingLauncher {
    pub(crate) fn working_directory(&self) -> PathBuf {
        self.request
            .lock()
            .unwrap()
            .as_ref()
            .and_then(|request| request.working_directory().cloned())
            .unwrap()
    }
}

impl ProcessLauncher for CapturingLauncher {
    fn start(&self, request: &ProcessRequest) -> Result<Box<dyn LaunchedProcess>, CodedError> {
        *self.request.lock().unwrap() = Some(request.clone());
        Ok(Box::new(FakeProcess(Arc::clone(&self.exit))))
    }
}

/// A process that runs until its exit code is set, and ends with 1 when stopped.
struct FakeProcess(Arc<Mutex<Option<i32>>>);

impl LaunchedProcess for FakeProcess {
    fn pid(&self) -> u32 {
        1234
    }

    fn alive(&self) -> bool {
        self.0.lock().unwrap().is_none()
    }

    fn wait(&self, _timeout: Duration) -> Option<i32> {
        *self.0.lock().unwrap()
    }

    fn stop(&self) {
        self.0.lock().unwrap().get_or_insert(1);
    }
}
