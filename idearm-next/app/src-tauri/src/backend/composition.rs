//! The composition root, after `idearm-cli/src/composition.rs`: every adapter and
//! provider the use cases need, built by hand.

use std::env;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use idearm_application::{
    BuildProject, DebugProject, EditProjectProperties, ImplicitProjects, PackageProject, ProjectSetup, RunProject,
    SourceClassifier,
};
use idearm_domain::port::{
    DebugEnvironmentProvider, DistPackager, ExecutionEnvironmentProvider, ProcessLauncher, StagingLocation,
    ToolchainProvider,
};
use idearm_emu8086::Emu8086DebugEnvironmentProvider;
use idearm_infrastructure::persistence::{
    FileBreakpointStore, FileImplicitChoiceStore, FileRecentItemsStore, FileSessionLog, FileSessionStore,
    FileWindowBackgroundStore, FileWindowPlacementStore, TomlProjectRepository,
};
use idearm_infrastructure::process::{
    CompositeToolRunner, GdbDebugEnvironmentProvider, HostExecutionEnvironmentProvider, HostProcessToolRunner,
    HostTerminalRunner, JobProcessLauncher, ProcessService,
};
use idearm_infrastructure::tools::DefaultToolRegistry;
use idearm_infrastructure::workspace::{
    DosDistPackager, FileBuildWorkspace, FileSourceMirror, LocalDocumentFiles, LocalProjectFiles, NativeDistPackager,
    staging_location::SystemStagingLocation,
};
use idearm_toolchain_dos::HybridToolRunner;
use idearm_toolchain_dos::borland::BorlandToolchainProvider;
use idearm_toolchain_dos::execution::{DosBoxDebugEnvironmentProvider, DosBoxExecutionEnvironmentProvider};
use idearm_toolchain_dos::microsoft::Microsoft16ToolchainProvider;
use idearm_toolchain_nasm::NasmToolchainProvider;

/// A build that goes past this is assumed to be a tool waiting for input (ADR-002).
const DEFAULT_BUILD_TIMEOUT: Duration = Duration::from_secs(60);

/// Raises or lowers the build timeout, in seconds, for a slow machine or a large project. The command line
/// and the Java product read the same variable.
const BUILD_TIMEOUT_VARIABLE: &str = "IDEARM_BUILD_TIMEOUT_SECONDS";

/// Moves the folder that holds the settings of this user, as in the Java product.
const USER_DATA_VARIABLE: &str = "IDEARM_USER_DATA_DIR";

pub struct Composition {
    pub projects: TomlProjectRepository,
    pub files: LocalProjectFiles,
    pub documents: LocalDocumentFiles,
    pub breakpoints: FileBreakpointStore,
    pub recent_items: FileRecentItemsStore,
    /// The folder, documents and carets of the last session, and where its window was.
    pub session: FileSessionStore,
    pub window_placement: FileWindowPlacementStore,
    /// The colour of the theme in use, for the window of the next start.
    pub window_background: FileWindowBackgroundStore,
    /// How each build, run and debug session ended: `logs/session.log` in the settings folder.
    pub session_log: FileSessionLog,
    /// How the user said to build the loose sources of a folder (ADR-019).
    implicit_choices: FileImplicitChoiceStore,
    /// Holds one mirror per folder whose sources run without a project.
    implicit_mirrors: PathBuf,
    source_mirror: FileSourceMirror,
    pub terminals: HostTerminalRunner,
    pub workspace: FileBuildWorkspace,
    pub tools: DefaultToolRegistry,
    /// Native tools run on the host; everything else builds inside DOSBox.
    runner: CompositeToolRunner,
    /// Outside the project and on an ASCII path, because DOSBox has to mount it.
    staging_root: PathBuf,
    build_timeout: Duration,
    toolchains: Vec<Box<dyn ToolchainProvider>>,
    execution_environments: Vec<Box<dyn ExecutionEnvironmentProvider>>,
    debug_environments: Vec<Box<dyn DebugEnvironmentProvider>>,
    dist_packagers: Vec<Box<dyn DistPackager>>,
}

impl Composition {
    /// What this machine offers: its registered and detected tools, its staging folder and the settings of
    /// its user.
    pub fn system() -> Self {
        let configured = env::var(BUILD_TIMEOUT_VARIABLE).ok();
        Self::with(&user_data_directory(), build_timeout(configured.as_deref()))
    }

    /// As [`Composition::system`], keeping the user's settings in `user_data`.
    pub fn with(user_data: &Path, build_timeout: Duration) -> Self {
        Self::with_tools(
            user_data,
            build_timeout,
            DefaultToolRegistry::system(),
            &SystemStagingLocation,
        )
    }

    /// As [`Composition::with`], building with the tools of `tools` instead of the ones of this machine, in the
    /// staging folder `staging` names.
    pub fn with_tools(
        user_data: &Path,
        build_timeout: Duration,
        tools: DefaultToolRegistry,
        staging: &dyn StagingLocation,
    ) -> Self {
        let staging_root = staging.root();
        // One launcher owns every emulator it starts, so none outlives the program (ADR-002).
        let launcher: Arc<dyn ProcessLauncher> = Arc::new(JobProcessLauncher::new());
        let runner = CompositeToolRunner::new(
            HostProcessToolRunner::with(Box::new(ProcessService::new()), &staging_root),
            Box::new(HybridToolRunner::new(Arc::new(ProcessService::new()), &staging_root)),
        );
        Self {
            projects: TomlProjectRepository::new(),
            files: LocalProjectFiles::new(),
            documents: LocalDocumentFiles::new(),
            breakpoints: FileBreakpointStore::new(),
            recent_items: FileRecentItemsStore::new(user_data.join("recent.json")),
            session: FileSessionStore::new(user_data.join("session.json")),
            window_placement: FileWindowPlacementStore::new(user_data.join("window.json")),
            window_background: FileWindowBackgroundStore::new(user_data.join("window-background.json")),
            session_log: FileSessionLog::new(user_data.join("logs").join("session.log")),
            implicit_choices: FileImplicitChoiceStore::new(user_data.join("implicit-projects.json")),
            implicit_mirrors: user_data.join("implicit"),
            source_mirror: FileSourceMirror::new(),
            terminals: HostTerminalRunner::new(),
            workspace: FileBuildWorkspace::new(),
            tools,
            runner,
            staging_root,
            build_timeout,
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

    fn toolchains(&self) -> Vec<&dyn ToolchainProvider> {
        self.toolchains.iter().map(|provider| provider.as_ref()).collect()
    }

    /// What the project dialogs offer, with the tools of this machine.
    pub fn project_setup(&self) -> ProjectSetup<'_> {
        ProjectSetup::new(&self.tools, self.toolchains())
    }

    pub fn edit_properties(&self) -> EditProjectProperties<'_> {
        EditProjectProperties::new(&self.projects, self.toolchains())
    }

    /// A build bounded by the configured timeout.
    pub fn build_project(&self) -> BuildProject<'_> {
        BuildProject::new(
            &self.projects,
            &self.tools,
            self.toolchains(),
            &self.workspace,
            &self.runner,
            self.build_timeout,
        )
        .expect("the build timeout is positive")
    }

    /// Packages with `builder`, which makes the release build when it is not current.
    pub fn package_project<'a>(&'a self, builder: &'a BuildProject<'a>) -> PackageProject<'a> {
        let packagers = self.dist_packagers.iter().map(|packager| packager.as_ref()).collect();
        PackageProject::new(&self.projects, &self.workspace, packagers, self.toolchains(), builder)
    }

    pub fn run_project<'a>(&'a self, builder: &'a BuildProject<'a>) -> RunProject<'a> {
        RunProject::new(
            &self.projects,
            &self.tools,
            self.execution_environments
                .iter()
                .map(|provider| provider.as_ref())
                .collect(),
            self.toolchains(),
            &self.workspace,
            builder,
            &self.staging_root,
        )
    }

    /// The sources that run without a project: classified with the tools of this machine and mirrored
    /// among the settings of the user.
    pub fn implicit_projects(&self) -> ImplicitProjects<'_> {
        let classifier = SourceClassifier::new(&self.tools, self.toolchains());
        ImplicitProjects::new(
            &self.implicit_choices,
            &self.projects,
            &self.source_mirror,
            classifier,
            &self.implicit_mirrors,
        )
    }

    pub fn debug_project<'a>(&'a self, builder: &'a BuildProject<'a>) -> DebugProject<'a> {
        DebugProject::new(
            &self.projects,
            &self.tools,
            self.debug_environments
                .iter()
                .map(|provider| provider.as_ref())
                .collect(),
            self.toolchains(),
            &self.workspace,
            builder,
            &self.breakpoints,
            &self.staging_root,
        )
    }
}

/// How long one build may take before its tools are killed: the configured number of seconds when it is a
/// positive whole number, a minute otherwise.
pub fn build_timeout(configured: Option<&str>) -> Duration {
    configured
        .and_then(|seconds| seconds.trim().parse::<u64>().ok())
        .filter(|seconds| *seconds > 0)
        .map_or(DEFAULT_BUILD_TIMEOUT, Duration::from_secs)
}

/// Where the settings of this user live: `%APPDATA%\IDEARM` on Windows and `~/.idearm` elsewhere, as in
/// the Java product, unless the environment names another folder.
fn user_data_directory() -> PathBuf {
    let named = |variable: &str| {
        env::var_os(variable)
            .filter(|value| !value.is_empty())
            .map(PathBuf::from)
    };
    named(USER_DATA_VARIABLE)
        .or_else(|| named("APPDATA").map(|folder| folder.join("IDEARM")))
        .unwrap_or_else(|| env::home_dir().unwrap_or_else(|| PathBuf::from(".")).join(".idearm"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_build_timeout_is_the_configured_number_of_seconds() {
        assert_eq!(build_timeout(Some("300")), Duration::from_secs(300));
        assert_eq!(build_timeout(Some(" 5 ")), Duration::from_secs(5));
    }

    #[test]
    fn a_missing_or_unusable_timeout_is_one_minute() {
        for configured in [None, Some(""), Some("0"), Some("-3"), Some("soon"), Some("1.5")] {
            assert_eq!(build_timeout(configured), Duration::from_secs(60), "{configured:?}");
        }
    }
}
