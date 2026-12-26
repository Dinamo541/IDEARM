//! The program Run, Debug and Package work with, rebuilt first whenever it is
//! older than what it is made of.
//!
//! Reusing any executable that merely exists meant that, after the first build,
//! pressing Run showed the old program no matter what the user had changed. A
//! build is up to date only when every planned artifact exists and is newer than
//! the project description, every source and every file in the include folders.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use idearm_domain::CodedError;
use idearm_domain::build::{self, BuildPlan, BuildStatus, CancellationToken};
use idearm_domain::model::Project;
use idearm_domain::port::ToolchainProvider;

use crate::build::{BuildEvent, BuildProject, BuildResult};
use crate::{include_resolver, paths};

/// Either the executable to use, with the plan that produced it, or the build that failed to produce it.
pub(crate) enum Outcome {
    Ready(Box<ReadyBuild>),
    Failed(BuildResult),
}

/// What a run or a debug session says when the build before it did not give a program: how it ended, in
/// a few words. What the tools printed is in the build log, and the problems are in the diagnostics.
pub(crate) fn failure_summary(failed: &BuildResult) -> String {
    match failed.status {
        BuildStatus::Cancelled => "The build was stopped.".to_string(),
        BuildStatus::TimedOut => "The build timed out.".to_string(),
        _ => {
            let errors = failed.diagnostics.iter().filter(|problem| problem.is_error()).count();
            format!("The build failed with {errors} error(s).")
        }
    }
}

pub(crate) struct ReadyBuild {
    pub plan: BuildPlan,
    pub build_directory: PathBuf,
    pub executable: PathBuf,
}

impl ReadyBuild {
    /// Each assembled source with the absolute path of its listing, for source-level debugging.
    pub(crate) fn listings(&self) -> Vec<(String, PathBuf)> {
        self.plan
            .listings
            .iter()
            .map(|(source, listing)| (source.clone(), paths::resolve(&self.build_directory, listing)))
            .collect()
    }
}

/// Makes sure the configuration's artifacts match the sources, building them if needed.
///
/// `project` must have its source patterns already expanded; `events` receives the
/// build's progress when a build runs.
pub(crate) fn ensure(
    root: &Path,
    project: &Project,
    configuration: &str,
    toolchains: &[&dyn ToolchainProvider],
    builder: &BuildProject,
    cancellation: &CancellationToken,
    events: &dyn Fn(BuildEvent),
) -> Result<Outcome, CodedError> {
    let provider = toolchains
        .iter()
        .copied()
        .find(|provider| provider.id() == project.toolchain.id)
        .ok_or_else(|| {
            CodedError::new(
                "toolchain.provider.unavailable",
                format!("No toolchain provider for {}", project.toolchain.id),
            )
            .with_arguments([&project.toolchain.id])
        })?;
    let dos_names = build::plan(project, configuration, provider)?.target.is_dos();
    let includes = include_resolver::resolve(project, root, dos_names);
    let plan = build::plan_with_includes(
        project,
        configuration,
        provider,
        &includes.dependencies,
        &includes.search_path,
    )?;
    let build_directory = root.join("build").join(configuration);
    // An include that cannot be found is not a reason to reuse the old program: the build reports it properly.
    if includes.has_errors() || !up_to_date(root, project, &plan, &build_directory) {
        let result = builder.execute(root, configuration, cancellation, events);
        if !result.succeeded() {
            return Ok(Outcome::Failed(result));
        }
    }
    let executable = paths::resolve(&build_directory, &plan.executable);
    if !paths::is_regular_file(&executable) {
        let shown = executable.to_string_lossy();
        return Err(
            CodedError::new("build.executable.missing", format!("The build did not produce {shown}"))
                .with_arguments([shown]),
        );
    }
    Ok(Outcome::Ready(Box::new(ReadyBuild {
        plan,
        build_directory,
        executable,
    })))
}

pub(crate) fn up_to_date(root: &Path, project: &Project, plan: &BuildPlan, build_directory: &Path) -> bool {
    // An artifact or input that is missing or unreadable cannot be judged; the build reports it properly.
    let judge = || -> io::Result<bool> {
        let mut oldest_output: Option<SystemTime> = None;
        for output in &plan.outputs {
            let modified = modified(&paths::resolve(build_directory, output))?;
            oldest_output = Some(oldest_output.map_or(modified, |oldest| oldest.min(modified)));
        }
        let Some(oldest_output) = oldest_output else {
            return Ok(false);
        };
        for input in inputs(root, project, plan)? {
            // Equal times rebuild too: a save in the same clock tick as the build must not be missed.
            if modified(&input)? >= oldest_output {
                return Ok(false);
            }
        }
        Ok(true)
    };
    judge().unwrap_or(false)
}

/// When a regular file was last written; a link or a folder in its place is an error.
fn modified(file: &Path) -> io::Result<SystemTime> {
    let metadata = fs::symlink_metadata(file)?;
    if !metadata.is_file() {
        return Err(io::Error::other(format!("not a regular file: {}", file.display())));
    }
    metadata.modified()
}

fn inputs(root: &Path, project: &Project, plan: &BuildPlan) -> io::Result<Vec<PathBuf>> {
    let mut inputs = vec![root.join("idearm.toml"), paths::resolve(root, &project.sources.entry)];
    inputs.extend(
        project
            .sources
            .modules
            .iter()
            .map(|module| paths::resolve(root, module)),
    );
    // Editing an included file changes the program just as much as editing the source that includes it.
    inputs.extend(
        plan.dependencies
            .iter()
            .map(|dependency| paths::resolve(root, dependency)),
    );
    for include in &project.sources.include {
        let folder = paths::resolve(root, include);
        if paths::is_directory(&folder) {
            inputs.extend(paths::walk_files(&folder, usize::MAX)?);
        }
    }
    Ok(inputs)
}

#[cfg(test)]
mod tests {
    use std::fs;

    use super::*;
    use crate::testing::{FakeToolchain, TempDir, mark_edited, publish_build, sample_project};

    /// A file written as it was before the last build, so only a later edit can make the build stale.
    fn stale(root: &TempDir, relative: &str, as_old_as: &str) -> PathBuf {
        root.write(relative, "manzana DB 1\n");
        let age = fs::metadata(root.file(as_old_as)).unwrap().modified().unwrap();
        fs::File::options()
            .write(true)
            .open(root.file(relative))
            .unwrap()
            .set_modified(age)
            .unwrap();
        root.file(relative)
    }

    fn plan_including(project: &Project, provider: &FakeToolchain) -> BuildPlan {
        build::plan_with_includes(
            project,
            "debug",
            provider,
            &["src/manzana.inc".to_string()],
            &["src".to_string()],
        )
        .unwrap()
    }

    /// Reusing a program that is older than a file it includes meant that, after editing macros.inc, Run showed the
    /// previous build. An included file is a build input just as much as the source that includes it.
    #[test]
    fn editing_an_included_file_makes_the_build_stale() {
        let (root, project, provider) = (TempDir::new("fresh-edit"), sample_project(), FakeToolchain::borland());
        publish_build(root.path(), &project, &provider, "debug");
        let included = stale(&root, "src/manzana.inc", "src/main.asm");
        let plan = plan_including(&project, &provider);
        let build_directory = root.file("build/debug");

        assert!(
            up_to_date(root.path(), &project, &plan, &build_directory),
            "nothing changed since the build"
        );

        mark_edited(&included);
        assert!(
            !up_to_date(root.path(), &project, &plan, &build_directory),
            "the included file is newer than the program"
        );
    }

    #[test]
    fn an_included_file_that_disappeared_forces_a_rebuild_so_the_build_can_report_it() {
        let (root, project, provider) = (
            TempDir::new("fresh-missing"),
            sample_project(),
            FakeToolchain::borland(),
        );
        publish_build(root.path(), &project, &provider, "debug");
        let included = stale(&root, "src/manzana.inc", "src/main.asm");
        let plan = plan_including(&project, &provider);

        fs::remove_file(included).unwrap();
        assert!(!up_to_date(root.path(), &project, &plan, &root.file("build/debug")));
    }

    #[test]
    fn a_missing_artifact_is_never_up_to_date() {
        let (root, project, provider) = (
            TempDir::new("fresh-artifact"),
            sample_project(),
            FakeToolchain::borland(),
        );
        let plan = publish_build(root.path(), &project, &provider, "debug");
        assert!(up_to_date(root.path(), &project, &plan, &root.file("build/debug")));

        fs::remove_file(root.file("build/debug/map/main.map")).unwrap();
        assert!(!up_to_date(root.path(), &project, &plan, &root.file("build/debug")));
    }
}
