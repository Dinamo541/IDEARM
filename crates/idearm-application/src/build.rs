//! Building a project: plan, run the tools, read their diagnostics and publish the artifacts.

use std::path::{Path, PathBuf};
use std::time::Duration;

use idearm_domain::build::{self, BuildPhase, BuildPlan, BuildStatus, CancellationToken, ToolRunResult};
use idearm_domain::diagnostic::{Diagnostic, Severity};
use idearm_domain::files::absolute_normalized;
use idearm_domain::port::{BuildWorkspace, ProjectRepository, ToolRegistry, ToolRunner, ToolchainProvider};
use idearm_domain::{CodedError, DomainError};

use crate::{include_resolver, paths, source_set};

/// What a build reports while it runs. Delivery occurs on the thread that builds;
/// a user interface must hand the event over to its own thread.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BuildEvent {
    Started { project: PathBuf, configuration: String },
    Output(String),
    DiagnosticsPublished(Vec<Diagnostic>),
    Finished(BuildResult),
}

/// The outcome of a build, shared by every front end.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BuildResult {
    pub status: BuildStatus,
    pub configuration: String,
    pub diagnostics: Vec<Diagnostic>,
    /// The published files, as absolute paths; empty unless the build succeeded.
    pub artifacts: Vec<PathBuf>,
    pub output: String,
}

impl BuildResult {
    pub fn succeeded(&self) -> bool {
        self.status == BuildStatus::Succeeded
    }
}

/// Orchestrates a build without process, DOS or user-interface knowledge.
pub struct BuildProject<'a> {
    projects: &'a dyn ProjectRepository,
    tools: &'a dyn ToolRegistry,
    providers: Vec<&'a dyn ToolchainProvider>,
    workspace: &'a dyn BuildWorkspace,
    runner: &'a dyn ToolRunner,
    timeout: Duration,
}

impl<'a> BuildProject<'a> {
    /// `timeout` bounds the whole tool run and must be positive.
    pub fn new(
        projects: &'a dyn ProjectRepository,
        tools: &'a dyn ToolRegistry,
        providers: Vec<&'a dyn ToolchainProvider>,
        workspace: &'a dyn BuildWorkspace,
        runner: &'a dyn ToolRunner,
        timeout: Duration,
    ) -> Result<Self, DomainError> {
        if timeout.is_zero() {
            return Err(DomainError("Timeout must be positive.".into()));
        }
        Ok(Self {
            projects,
            tools,
            providers,
            workspace,
            runner,
            timeout,
        })
    }

    /// Builds one configuration. A build never fails as a call: whatever goes wrong
    /// is a diagnostic of the result. Every exit publishes the diagnostics and
    /// then announces that the build ended, in that order.
    pub fn execute(
        &self,
        root: &Path,
        configuration: &str,
        cancellation: &CancellationToken,
        events: &dyn Fn(BuildEvent),
    ) -> BuildResult {
        events(BuildEvent::Started {
            project: root.to_path_buf(),
            configuration: configuration.to_string(),
        });
        let mut diagnostics = Vec::new();
        let mut output = String::new();
        let outcome = self.build(root, configuration, cancellation, events, &mut diagnostics, &mut output);
        let (status, artifacts) = outcome.unwrap_or_else(|failure| {
            let status = if failure.is_cancellation() {
                BuildStatus::Cancelled
            } else {
                BuildStatus::Failed
            };
            diagnostics.push(problem(&failure.code, failure.message, failure.arguments));
            (status, Vec::new())
        });
        let result = BuildResult {
            status,
            configuration: configuration.to_string(),
            diagnostics,
            artifacts,
            output,
        };
        events(BuildEvent::DiagnosticsPublished(result.diagnostics.clone()));
        events(BuildEvent::Finished(result.clone()));
        result
    }

    fn build(
        &self,
        root: &Path,
        configuration: &str,
        cancellation: &CancellationToken,
        events: &dyn Fn(BuildEvent),
        diagnostics: &mut Vec<Diagnostic>,
        output: &mut String,
    ) -> Result<(BuildStatus, Vec<PathBuf>), CodedError> {
        let _lock = self.workspace.lock(root)?;
        cancellation.check()?;
        let expansion = source_set::expansion(&self.projects.load(root)?, root)?;
        let project = expansion.project;
        // A file left out of the build is said in Problems, or its edits would seem to have no effect.
        diagnostics.extend(expansion.other_programs);
        let mut matching = self
            .providers
            .iter()
            .copied()
            .filter(|provider| provider.id() == project.toolchain.id);
        let (Some(provider), None) = (matching.next(), matching.next()) else {
            return Err(CodedError::new(
                "toolchain.provider.unavailable",
                format!("Expected one provider for toolchain: {}", project.toolchain.id),
            )
            .with_arguments([&project.toolchain.id]));
        };
        // Planning is pure, so a first pass only answers which target this is; resolving INCLUDE needs that
        // answer to know whether DOS name rules apply before it can judge a name.
        let dos_names = build::plan(&project, configuration, provider)?.target.is_dos();
        let includes = include_resolver::resolve(&project, root, dos_names);
        let unresolved = includes.has_errors();
        diagnostics.extend(includes.problems);
        if unresolved {
            // Stopping here is what makes an unresolved include readable: the tools would report it as a fatal
            // error against a staged drive path, at the line of the INCLUDE but in a file the editor cannot open.
            return Ok((BuildStatus::Failed, Vec::new()));
        }
        let plan = build::plan_with_includes(
            &project,
            configuration,
            provider,
            &includes.dependencies,
            &includes.search_path,
        )?;
        self.workspace.invalidate(root, configuration)?;
        self.workspace.validate_sources(root, &project)?;
        let resolved = provider.resolve(&project, self.tools)?;
        cancellation.check()?;

        let execution = self.runner.run(&plan, root, &resolved, cancellation, self.timeout)?;
        output.clone_from(&execution.output);
        events(BuildEvent::Output(execution.output.clone()));
        let concluded = self.conclude(root, &plan, provider, &execution, cancellation, diagnostics);
        self.runner.release(&execution);
        concluded
    }

    /// Reads what the tools reported, decides how the build ended and publishes a successful one.
    fn conclude(
        &self,
        root: &Path,
        plan: &BuildPlan,
        provider: &dyn ToolchainProvider,
        execution: &ToolRunResult,
        cancellation: &CancellationToken,
        diagnostics: &mut Vec<Diagnostic>,
    ) -> Result<(BuildStatus, Vec<PathBuf>), CodedError> {
        for (index, step) in execution.steps.iter().enumerate() {
            if plan.steps.get(index) != Some(&step.invocation) {
                return Err(CodedError::new(
                    "build.protocol.invalid",
                    "Runner returned an unexpected build step.",
                ));
            }
            let parser = match step.invocation.phase {
                BuildPhase::Link => provider.linker().diagnostics(),
                BuildPhase::Assemble => provider.assembler().diagnostics(),
            };
            diagnostics.extend(parser.parse(&step.output, &*execution.source_paths));
        }
        let complete =
            execution.steps.len() == plan.steps.len() && execution.steps.iter().all(|step| step.exit_code == Some(0));
        let errors = diagnostics.iter().any(Diagnostic::is_error);
        let status = match if cancellation.cancelled() {
            BuildStatus::Cancelled
        } else {
            execution.status
        } {
            BuildStatus::Succeeded if !complete || errors => BuildStatus::Failed,
            status => status,
        };
        let failure = match status {
            BuildStatus::Succeeded => {
                cancellation.check()?;
                self.workspace.publish(
                    root,
                    &plan.configuration,
                    execution.output_directory.as_deref(),
                    &plan.outputs,
                )?;
                let published = absolute_normalized(root).join("build").join(&plan.configuration);
                return Ok((
                    status,
                    plan.outputs
                        .iter()
                        .map(|path| paths::resolve(&published, path))
                        .collect(),
                ));
            }
            BuildStatus::Cancelled => Some(("task.cancelled", "Build did not complete successfully.")),
            BuildStatus::TimedOut => Some((
                "build.timedOut",
                "The build exceeded its timeout. A tool may be waiting for input.",
            )),
            // The tools' own errors already say why the build failed.
            BuildStatus::Failed if errors => None,
            BuildStatus::Failed => Some(("build.failed", "Build did not complete successfully.")),
        };
        if let Some((code, message)) = failure {
            diagnostics.push(problem(code, message.to_string(), Vec::new()));
        }
        Ok((status, Vec::new()))
    }
}

fn problem(code: &str, detail: String, arguments: Vec<String>) -> Diagnostic {
    let severity = if code == idearm_domain::error::TASK_CANCELLED {
        Severity::Info
    } else {
        Severity::Error
    };
    Diagnostic::new(severity, code, detail, None, "idearm", "").with_arguments(arguments)
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;

    use super::*;
    use crate::testing::{
        FakeRegistry, FakeRepository, FakeRunner, FakeToolchain, FakeWorkspace, TempDir, sample_project,
    };
    use idearm_domain::build::ToolResult;
    use idearm_domain::diagnostic::Location;
    use idearm_domain::model::BuildConfiguration;

    fn build_with(
        repository: &FakeRepository,
        provider: &FakeToolchain,
        runner: &FakeRunner,
        root: &Path,
        cancellation: &CancellationToken,
        events: &dyn Fn(BuildEvent),
    ) -> BuildResult {
        let (tools, workspace) = (FakeRegistry::empty(), FakeWorkspace::default());
        BuildProject::new(
            repository,
            &tools,
            vec![provider],
            &workspace,
            runner,
            Duration::from_secs(10),
        )
        .unwrap()
        .execute(root, "release", cancellation, events)
    }

    fn release_project() -> FakeRepository {
        let mut project = sample_project();
        project.build = [("release".to_string(), BuildConfiguration::release())].into();
        FakeRepository::holding(project)
    }

    /// Builds the sample project in a folder that does not exist, where only the runner decides the outcome.
    fn build_in_fake_root(runner: &FakeRunner) -> BuildResult {
        let (repository, provider) = (release_project(), FakeToolchain::borland());
        build_with(
            &repository,
            &provider,
            runner,
            Path::new("fake-root"),
            &CancellationToken::new(),
            &|_| {},
        )
    }

    #[test]
    fn builds_successfully_with_fake_runner() {
        let events = RefCell::new(Vec::new());
        let result = build_with(
            &release_project(),
            &FakeToolchain::borland(),
            &FakeRunner::succeeding_every_step(),
            Path::new("fake-root"),
            &CancellationToken::new(),
            &|event| events.borrow_mut().push(event),
        );

        assert!(result.succeeded());
        assert_eq!(result.configuration, "release");
        assert!(result.diagnostics.is_empty(), "{:?}", result.diagnostics);
        let published = absolute_normalized(Path::new("fake-root"))
            .join("build")
            .join("release");
        assert_eq!(
            result.artifacts,
            [
                published.join("obj").join("main.obj"),
                published.join("bin").join("main.exe")
            ]
        );

        let events = events.into_inner();
        assert!(matches!(&events[0], BuildEvent::Started { configuration, .. } if configuration == "release"));
        assert_eq!(events[1], BuildEvent::Output("Build OK".into()));
        assert_eq!(events[2], BuildEvent::DiagnosticsPublished(vec![]));
        assert_eq!(events[3], BuildEvent::Finished(result));
    }

    #[test]
    fn handles_diagnostic_errors_and_fails() {
        let provider = FakeToolchain::borland().reporting(|output| {
            vec![Diagnostic::new(
                Severity::Error,
                "",
                "Syntax error",
                Some(Location::new("main.asm", Some(10), Some(1))),
                "tasm",
                output,
            )]
        });
        let runner = FakeRunner::new(|plan| {
            let step = ToolResult {
                invocation: plan.steps[0].clone(),
                exit_code: Some(1),
                output: "Error at line 10".into(),
            };
            Ok(ToolRunResult::new(
                BuildStatus::Failed,
                vec![step],
                Some("temp-out".into()),
                "Build Failed",
            ))
        });

        let result = build_with(
            &release_project(),
            &provider,
            &runner,
            Path::new("fake-root"),
            &CancellationToken::new(),
            &|_| {},
        );

        assert!(!result.succeeded());
        assert_eq!(result.status, BuildStatus::Failed);
        assert_eq!(
            result.diagnostics.len(),
            1,
            "the tool's error is enough to explain the failure"
        );
        assert_eq!(result.diagnostics[0].severity, Severity::Error);
        assert_eq!(result.diagnostics[0].location.as_ref().unwrap().line, Some(10));
        assert_eq!(result.diagnostics[0].raw_line, "Error at line 10");
        assert_eq!(result.output, "Build Failed");
        assert_eq!(runner.released(), 1, "staging is released after a failure too");
    }

    #[test]
    fn leaves_another_program_out_of_the_build_and_says_so() {
        let root = TempDir::new("build-other-program");
        root.write("src/main.asm", ".CODE\nmain PROC\nmain ENDP\nEND main\n");
        root.write("src/extras.asm", ".CODE\nMAIN PROC FAR\nMAIN ENDP\nEND MAIN\n");
        root.write("src/video.asm", ".CODE\nPUBLIC Cls\nCls PROC\nCls ENDP\nEND\n");
        let repository = release_project();
        repository.update(|project| project.sources.modules = vec!["src/*.asm".into()]);
        let runner = FakeRunner::succeeding_every_step();

        let result = build_with(
            &repository,
            &FakeToolchain::borland(),
            &runner,
            root.path(),
            &CancellationToken::new(),
            &|_| {},
        );

        assert_eq!(result.status, BuildStatus::Succeeded);
        assert_eq!(runner.assembled(), ["src/main.asm", "src/video.asm"]);
        assert_eq!(result.diagnostics.len(), 1);
        assert_eq!(result.diagnostics[0].code, "build.module.other-program");
        assert_eq!(result.diagnostics[0].severity, Severity::Info);
    }

    #[test]
    fn honors_cancellation() {
        let cancellation = CancellationToken::new();
        cancellation.cancel();
        let runner = FakeRunner::new(|_| Ok(ToolRunResult::new(BuildStatus::Cancelled, vec![], None, "Cancelled")));

        let result = build_with(
            &release_project(),
            &FakeToolchain::borland(),
            &runner,
            Path::new("fake-root"),
            &cancellation,
            &|_| {},
        );

        assert_eq!(result.status, BuildStatus::Cancelled);
        assert_eq!(result.diagnostics[0].code, "task.cancelled");
        assert_eq!(result.diagnostics[0].severity, Severity::Info);
        assert_eq!(runner.runs(), 0, "a build cancelled before it starts runs no tool");
    }

    #[test]
    fn an_unresolved_include_stops_the_build_before_any_tool_runs() {
        let root = TempDir::new("build-missing-include");
        root.write("src/main.asm", "    INCLUDE manzana.inc\n");
        let runner = FakeRunner::succeeding_every_step();

        let result = build_with(
            &release_project(),
            &FakeToolchain::borland(),
            &runner,
            root.path(),
            &CancellationToken::new(),
            &|_| {},
        );

        assert_eq!(result.status, BuildStatus::Failed);
        assert_eq!(result.diagnostics[0].code, "build.include.missing");
        assert_eq!(runner.runs(), 0);
    }

    #[test]
    fn a_runner_that_reports_steps_the_plan_does_not_have_fails_the_build() {
        let runner = FakeRunner::new(|plan| {
            let step = ToolResult {
                invocation: plan.steps[1].clone(),
                exit_code: Some(0),
                output: String::new(),
            };
            Ok(ToolRunResult::new(BuildStatus::Succeeded, vec![step], None, ""))
        });

        let result = build_in_fake_root(&runner);

        assert_eq!(result.status, BuildStatus::Failed);
        assert_eq!(result.diagnostics[0].code, "build.protocol.invalid");
    }

    #[test]
    fn a_timed_out_or_incomplete_run_explains_itself() {
        let timed_out = FakeRunner::new(|_| Ok(ToolRunResult::new(BuildStatus::TimedOut, vec![], None, "")));
        let result = build_in_fake_root(&timed_out);
        assert_eq!(result.status, BuildStatus::TimedOut);
        assert_eq!(result.diagnostics[0].code, "build.timedOut");

        // A runner that claims success without running every step did not build anything.
        let incomplete = FakeRunner::new(|_| Ok(ToolRunResult::new(BuildStatus::Succeeded, vec![], None, "")));
        let result = build_in_fake_root(&incomplete);
        assert_eq!(result.status, BuildStatus::Failed);
        assert_eq!(result.diagnostics[0].code, "build.failed");
    }

    #[test]
    fn a_non_positive_timeout_is_refused() {
        let (repository, tools, workspace) = (release_project(), FakeRegistry::empty(), FakeWorkspace::default());
        let runner = FakeRunner::succeeding_every_step();
        assert!(BuildProject::new(&repository, &tools, vec![], &workspace, &runner, Duration::ZERO).is_err());
    }
}
