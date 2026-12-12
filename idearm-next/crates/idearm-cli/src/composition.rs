//! The composition root: every adapter and provider the use cases need, built by
//! hand. Nothing is discovered at run time, so a provider that is not listed here
//! does not exist for the program.

use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use idearm_application::{BuildProject, PackageProject, RunProject};
use idearm_domain::DomainError;
use idearm_domain::port::{
    DebugEnvironmentProvider, DistPackager, ExecutionEnvironmentProvider, ProcessLauncher, StagingLocation,
    ToolchainProvider,
};
use idearm_emu8086::Emu8086DebugEnvironmentProvider;
use idearm_infrastructure::persistence::TomlProjectRepository;
use idearm_infrastructure::process::{
    CompositeToolRunner, GdbDebugEnvironmentProvider, HostExecutionEnvironmentProvider, HostProcessToolRunner,
    JobProcessLauncher, ProcessService,
};
use idearm_infrastructure::tools::DefaultToolRegistry;
use idearm_infrastructure::workspace::{
    DosDistPackager, FileBuildWorkspace, NativeDistPackager, staging_location::SystemStagingLocation,
};
use idearm_toolchain_dos::HybridToolRunner;
use idearm_toolchain_dos::borland::BorlandToolchainProvider;
use idearm_toolchain_dos::execution::{DosBoxDebugEnvironmentProvider, DosBoxExecutionEnvironmentProvider};
use idearm_toolchain_dos::microsoft::Microsoft16ToolchainProvider;
use idearm_toolchain_nasm::NasmToolchainProvider;

pub struct Composition {
    pub projects: TomlProjectRepository,
    pub workspace: FileBuildWorkspace,
    pub tools: DefaultToolRegistry,
    /// Native tools run on the host; everything else builds inside DOSBox.
    pub runner: CompositeToolRunner,
    /// Outside the project and on an ASCII path, because DOSBox has to mount it.
    pub staging_root: PathBuf,
    toolchains: Vec<Box<dyn ToolchainProvider>>,
    execution_environments: Vec<Box<dyn ExecutionEnvironmentProvider>>,
    debug_environments: Vec<Box<dyn DebugEnvironmentProvider>>,
    dist_packagers: Vec<Box<dyn DistPackager>>,
}

impl Composition {
    /// What this machine offers: its registered and detected tools, and its staging folder.
    pub fn system() -> Self {
        Self::new(DefaultToolRegistry::system(), &SystemStagingLocation)
    }

    pub fn new(tools: DefaultToolRegistry, staging: &dyn StagingLocation) -> Self {
        let staging_root = staging.root();
        // One launcher owns every emulator it starts, so none outlives the program (ADR-002).
        let launcher: Arc<dyn ProcessLauncher> = Arc::new(JobProcessLauncher::new());
        let runner = CompositeToolRunner::new(
            HostProcessToolRunner::with(Box::new(ProcessService::new()), &staging_root),
            Box::new(HybridToolRunner::new(Arc::new(ProcessService::new()), &staging_root)),
        );
        Self {
            projects: TomlProjectRepository::new(),
            workspace: FileBuildWorkspace::new(),
            tools,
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
            dist_packagers: vec![Box::new(NativeDistPackager::new()), Box::new(DosDistPackager::new())],
        }
    }

    pub fn toolchains(&self) -> Vec<&dyn ToolchainProvider> {
        self.toolchains.iter().map(|provider| provider.as_ref()).collect()
    }

    pub fn execution_environments(&self) -> Vec<&dyn ExecutionEnvironmentProvider> {
        self.execution_environments
            .iter()
            .map(|provider| provider.as_ref())
            .collect()
    }

    pub fn debug_environments(&self) -> Vec<&dyn DebugEnvironmentProvider> {
        self.debug_environments
            .iter()
            .map(|provider| provider.as_ref())
            .collect()
    }

    pub fn dist_packagers(&self) -> Vec<&dyn DistPackager> {
        self.dist_packagers.iter().map(|packager| packager.as_ref()).collect()
    }

    /// `timeout` bounds one whole build and must be positive.
    pub fn build_project(&self, timeout: Duration) -> Result<BuildProject<'_>, DomainError> {
        BuildProject::new(
            &self.projects,
            &self.tools,
            self.toolchains(),
            &self.workspace,
            &self.runner,
            timeout,
        )
    }

    pub fn run_project<'a>(&'a self, builder: &'a BuildProject<'a>) -> RunProject<'a> {
        RunProject::new(
            &self.projects,
            &self.tools,
            self.execution_environments(),
            self.toolchains(),
            &self.workspace,
            builder,
            &self.staging_root,
        )
    }

    pub fn package_project<'a>(&'a self, builder: &'a BuildProject<'a>) -> PackageProject<'a> {
        PackageProject::new(
            &self.projects,
            &self.workspace,
            self.dist_packagers(),
            self.toolchains(),
            builder,
        )
    }
}
