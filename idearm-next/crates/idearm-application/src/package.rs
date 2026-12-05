use std::path::Path;

use idearm_domain::CodedError;
use idearm_domain::build::CancellationToken;
use idearm_domain::dist::DistResult;
use idearm_domain::files::absolute_normalized;
use idearm_domain::port::{BuildWorkspace, DistPackager, ProjectRepository, ToolchainProvider};

use crate::build::BuildProject;
use crate::fresh_build::{self, Outcome};
use crate::{paths, source_set};

/// Creates a standalone, portable distribution in `dist/`: makes sure the release
/// build is current, gathers the runtime resources and hands them to the packager
/// of the project's target.
pub struct PackageProject<'a> {
    projects: &'a dyn ProjectRepository,
    workspace: &'a dyn BuildWorkspace,
    packagers: Vec<&'a dyn DistPackager>,
    toolchains: Vec<&'a dyn ToolchainProvider>,
    builder: &'a BuildProject<'a>,
}

impl<'a> PackageProject<'a> {
    pub fn new(
        projects: &'a dyn ProjectRepository,
        workspace: &'a dyn BuildWorkspace,
        packagers: Vec<&'a dyn DistPackager>,
        toolchains: Vec<&'a dyn ToolchainProvider>,
        builder: &'a BuildProject<'a>,
    ) -> Self {
        Self {
            projects,
            workspace,
            packagers,
            toolchains,
            builder,
        }
    }

    pub fn execute(&self, project_root: &Path, cancellation: &CancellationToken) -> Result<DistResult, CodedError> {
        let root = absolute_normalized(project_root);
        let _lock = self.workspace.lock(&root)?;
        cancellation.check()?;
        let project = source_set::expand(&self.projects.load(&root)?, &root)?;
        let build = match fresh_build::ensure(
            &root,
            &project,
            "release",
            &self.toolchains,
            self.builder,
            cancellation,
            &|_| {},
        )? {
            Outcome::Ready(build) => build,
            Outcome::Failed(failed) => {
                let count = failed.diagnostics.len();
                return Err(CodedError::new(
                    "dist.build.failed",
                    format!("Release build failed with {count} diagnostic(s)."),
                )
                .with_arguments([count.to_string()]));
            }
        };
        let target = &build.plan.target;
        let packager = self
            .packagers
            .iter()
            .find(|packager| packager.supports(target))
            .ok_or_else(|| {
                CodedError::new(
                    "dist.packager.unavailable",
                    format!("No packager found for profile: {}", target.id),
                )
                .with_arguments([&target.id])
            })?;

        let mut resources = Vec::new();
        for relative in &project.resources.files {
            let resource = absolute_normalized(&paths::resolve(&root, relative));
            if !resource.starts_with(&root) {
                return Err(CodedError::new(
                    "dist.resource.traversal",
                    format!("Resource attempts directory traversal: {relative}"),
                )
                .with_arguments([relative]));
            }
            if !resource.exists() {
                return Err(CodedError::new(
                    "dist.resource.missing",
                    format!("Runtime resource does not exist: {relative}"),
                )
                .with_arguments([relative]));
            }
            resources.push(resource);
        }
        packager.package(
            &project,
            &build.executable,
            &root.join("dist"),
            &resources,
            &project.dist,
        )
    }
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::time::Duration;

    use super::*;
    use crate::testing::{
        FakeRegistry, FakeRepository, FakeRunner, FakeToolchain, FakeWorkspace, TempDir, publish_build, sample_project,
    };
    use idearm_domain::model::{BuildConfiguration, DistConfiguration, Project, TargetProfile};

    struct FakePackager {
        supports: bool,
        packaged: AtomicBool,
    }

    impl DistPackager for FakePackager {
        fn supports(&self, _profile: &TargetProfile) -> bool {
            self.supports
        }

        fn package(
            &self,
            _project: &Project,
            _release_executable: &Path,
            dist_directory: &Path,
            _resources: &[PathBuf],
            _config: &DistConfiguration,
        ) -> Result<DistResult, CodedError> {
            self.packaged.store(true, Ordering::SeqCst);
            let (executable, launcher) = (dist_directory.join("main.exe"), dist_directory.join("run.bat"));
            Ok(DistResult {
                dist_directory: dist_directory.to_path_buf(),
                main_executable: executable.clone(),
                launcher_script: Some(launcher.clone()),
                packaged_files: vec![executable, launcher],
                warnings: vec![],
            })
        }
    }

    /// Packages a project whose release build is published and up to date.
    fn package(tag: &str, packager: &FakePackager) -> (TempDir, Result<DistResult, CodedError>) {
        let mut project = sample_project();
        project.build = [("release".to_string(), BuildConfiguration::release())].into();
        let (root, toolchain) = (TempDir::new(tag), FakeToolchain::borland());
        publish_build(root.path(), &project, &toolchain, "release");
        let (repository, tools) = (FakeRepository::holding(project), FakeRegistry::echoing());
        let (workspace, runner) = (FakeWorkspace::default(), FakeRunner::succeeding_every_step());
        let builder = BuildProject::new(
            &repository,
            &tools,
            vec![&toolchain],
            &workspace,
            &runner,
            Duration::from_secs(5),
        )
        .unwrap();
        let result = PackageProject::new(&repository, &workspace, vec![packager], vec![&toolchain], &builder)
            .execute(root.path(), &CancellationToken::new());
        assert_eq!(runner.runs(), 0, "an up-to-date release build is packaged as it is");
        (root, result)
    }

    #[test]
    fn packages_successfully_with_fake_packager() {
        let packager = FakePackager {
            supports: true,
            packaged: AtomicBool::new(false),
        };
        let (root, result) = package("package-ok", &packager);
        let result = result.unwrap();
        assert!(packager.packaged.load(Ordering::SeqCst));
        assert_eq!(result.dist_directory, root.file("dist"));
        assert_eq!(result.main_executable, root.file("dist/main.exe"));
        assert_eq!(result.packaged_files.len(), 2);
    }

    #[test]
    fn fails_when_no_matching_packager_available() {
        let packager = FakePackager {
            supports: false,
            packaged: AtomicBool::new(false),
        };
        let (_root, result) = package("package-none", &packager);
        assert_eq!(result.unwrap_err().code, "dist.packager.unavailable");
        assert!(!packager.packaged.load(Ordering::SeqCst));
    }
}
