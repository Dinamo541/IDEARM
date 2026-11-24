//! The composition root, after `idearm-cli/src/composition.rs`: every adapter and
//! provider the use cases need, built by hand.

use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use idearm_application::{BuildProject, DebugProject, RunProject};
use idearm_domain::DomainError;
use idearm_domain::port::{DebugEnvironmentProvider, ExecutionEnvironmentProvider, ProcessLauncher, ToolchainProvider};
use idearm_emu8086::Emu8086DebugEnvironmentProvider;
use idearm_infrastructure::persistence::{FileBreakpointStore, TomlProjectRepository};
use idearm_infrastructure::process::{
    CompositeToolRunner, GdbDebugEnvironmentProvider, HostExecutionEnvironmentProvider, HostProcessToolRunner,
    JobProcessLauncher, ProcessService,
};
use idearm_infrastructure::tools::DefaultToolRegistry;
use idearm_infrastructure::workspace::{FileBuildWorkspace, LocalProjectFiles, staging_location};
use idearm_toolchain_dos::HybridToolRunner;
use idearm_toolchain_dos::borland::BorlandToolchainProvider;
use idearm_toolchain_dos::execution::{DosBoxDebugEnvironmentProvider, DosBoxExecutionEnvironmentProvider};
use idearm_toolchain_dos::microsoft::Microsoft16ToolchainProvider;
use idearm_toolchain_nasm::NasmToolchainProvider;

pub struct Composition {
    pub projects: TomlProjectRepository,
    pub files: LocalProjectFiles,
    pub breakpoints: FileBreakpointStore,
    workspace: FileBuildWorkspace,
    tools: DefaultToolRegistry,
    /// Native tools run on the host; everything else builds inside DOSBox.
    runner: CompositeToolRunner,
    /// Outside the project and on an ASCII path, because DOSBox has to mount it.
    staging_root: PathBuf,
    toolchains: Vec<Box<dyn ToolchainProvider>>,
    execution_environments: Vec<Box<dyn ExecutionEnvironmentProvider>>,
    debug_environments: Vec<Box<dyn DebugEnvironmentProvider>>,
}

impl Composition {
    /// What this machine offers: its registered and detected tools, and its staging folder.
    pub fn system() -> Self {
        let staging_root = staging_location::resolve();
        // One launcher owns every emulator it starts, so none outlives the program (ADR-002).
        let launcher: Arc<dyn ProcessLauncher> = Arc::new(JobProcessLauncher::new());
        let runner = CompositeToolRunner::new(
            HostProcessToolRunner::with(Box::new(ProcessService::new()), &staging_root),
            Box::new(HybridToolRunner::new(Arc::new(ProcessService::new()), &staging_root)),
        );
        Self {
            projects: TomlProjectRepository::new(),
            files: LocalProjectFiles::new(),
            breakpoints: FileBreakpointStore::new(),
            workspace: FileBuildWorkspace::new(),
            tools: DefaultToolRegistry::system(),
            runner,
            staging_root,
            toolchains: vec![
                Box::new(BorlandToolchainProvider),
                Box::new(Microsoft16ToolchainProvider::new()),
                Box::new(NasmToolchainProvider),
            ],
            execution_environments: vec![
                Box::new(DosBoxExecutionEnvironmentProvider::new(Arc::clone(&launcher))),
                Box::new(HostExecutionEnvironmentProvider::new()),
            ],
            debug_environments: vec![
                Box::new(Emu8086DebugEnvironmentProvider),
                Box::new(GdbDebugEnvironmentProvider::new()),
                Box::new(DosBoxDebugEnvironmentProvider::new(launcher)),
            ],
        }
    }

    fn toolchains(&self) -> Vec<&dyn ToolchainProvider> {
        self.toolchains.iter().map(|provider| provider.as_ref()).collect()
    }

    /// `timeout` bounds one whole build and must be positive.
    pub fn build_project(&self, timeout: Duration) -> Result<BuildProject<'_>, DomainError> {
        BuildProject::new(&self.projects, &self.tools, self.toolchains(), &self.workspace, &self.runner, timeout)
    }

    pub fn run_project<'a>(&'a self, builder: &'a BuildProject<'a>) -> RunProject<'a> {
        RunProject::new(
            &self.projects,
            &self.tools,
            self.execution_environments.iter().map(|provider| provider.as_ref()).collect(),
            self.toolchains(),
            &self.workspace,
            builder,
            &self.staging_root,
        )
    }

    pub fn debug_project<'a>(&'a self, builder: &'a BuildProject<'a>) -> DebugProject<'a> {
        DebugProject::new(
            &self.projects,
            &self.tools,
            self.debug_environments.iter().map(|provider| provider.as_ref()).collect(),
            self.toolchains(),
            &self.workspace,
            builder,
            &self.breakpoints,
            &self.staging_root,
        )
    }
}
