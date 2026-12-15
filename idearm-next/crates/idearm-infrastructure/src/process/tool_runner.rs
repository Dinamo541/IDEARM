//! Runs build plans whose tools are native programs (NASM, GNU ld).
//!
//! Tools run from the project folder, so sources and include folders resolve as
//! written, but every output is redirected into a disposable session folder
//! outside the project. The workspace then publishes the finished artifacts into
//! `build/<configuration>`, exactly as it does for DOS builds: a failed or
//! cancelled build never leaves half-written files in the project.

use std::collections::HashSet;
use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::{Duration, SystemTime};

use idearm_domain::CodedError;
use idearm_domain::build::{
    BuildPhase, BuildPlan, BuildStatus, CancellationToken, ProcessRequest, ToolResult, ToolRunResult,
};
use idearm_domain::files::absolute_normalized;
use idearm_domain::model::{HostKind, ResolvedToolchain};
use idearm_domain::port::{ProcessExecutor, ToolRunner};

use super::service::ProcessService;
use crate::failure::Failure;

const MARKER: &str = ".idearm-native-session";
const STALE_SESSION_AGE: Duration = Duration::from_secs(6 * 60 * 60);

pub struct HostProcessToolRunner {
    processes: Box<dyn ProcessExecutor>,
    staging_root: PathBuf,
    /// The session folders whose results were handed out and not released yet.
    sessions: Mutex<HashSet<PathBuf>>,
}

impl Default for HostProcessToolRunner {
    fn default() -> Self {
        Self::new()
    }
}

impl HostProcessToolRunner {
    /// A runner that starts real processes and stages under the system temporary folder.
    pub fn new() -> Self {
        Self::with(Box::new(ProcessService::new()), &env::temp_dir().join("idearm-native"))
    }

    pub fn with(processes: Box<dyn ProcessExecutor>, staging_root: &Path) -> Self {
        let runner = Self {
            processes,
            staging_root: absolute_normalized(staging_root),
            sessions: Mutex::default(),
        };
        runner.sweep_stale_sessions();
        runner
    }

    /// Whether every step of a plan is a native program this runner can start directly.
    pub fn can_run(plan: &BuildPlan) -> bool {
        plan.steps.iter().all(|step| {
            matches!(
                step.host_kind,
                HostKind::Win64 | HostKind::Win32Console | HostKind::LinuxElf
            )
        })
    }

    fn run_steps(
        &self,
        plan: &BuildPlan,
        root: &Path,
        toolchain: &ResolvedToolchain,
        cancellation: &CancellationToken,
        timeout: Duration,
        session: &Path,
    ) -> Result<(BuildStatus, Vec<ToolResult>, String), Failure> {
        let mut log = String::new();
        let mut results = Vec::new();
        let mut assemble_failed = false;
        let mut status = BuildStatus::Succeeded;
        for invocation in &plan.steps {
            if cancellation.cancelled() {
                status = BuildStatus::Cancelled;
                break;
            }
            // Every source is assembled so all errors show at once; linking needs them all.
            if assemble_failed && invocation.phase == BuildPhase::Link {
                continue;
            }
            let tool = toolchain.tools.get(&invocation.tool_id).ok_or_else(|| {
                CodedError::new(
                    "toolchain.missing-tool",
                    format!("No tool installation registered for {}", invocation.tool_id),
                )
                .with_arguments([invocation.tool_id.as_str()])
            })?;
            for output in &invocation.outputs {
                if let Some(folder) = staged(session, output)?.parent() {
                    fs::create_dir_all(folder)?;
                }
            }

            let mut command = vec![tool.executable.to_string_lossy().into_owned()];
            for argument in &invocation.arguments {
                command.push(redirect(argument, &plan.outputs, session)?);
            }
            let phase = match invocation.phase {
                BuildPhase::Assemble => "ASSEMBLE",
                BuildPhase::Link => "LINK",
            };
            log.push_str(&format!("[{phase}] {}\n", command.join(" ")));

            let request = ProcessRequest::isolated(command, Some(root.to_path_buf()), timeout)
                .map_err(|invalid| CodedError::new("process.request.invalid", invalid.0))?;
            let process = self.processes.run(&request, cancellation)?;
            if !process.output.trim().is_empty() {
                log.push_str(process.output.trim_end());
                log.push('\n');
            }
            results.push(ToolResult {
                invocation: invocation.clone(),
                exit_code: Some(process.exit_code),
                output: process.output,
            });
            if process.cancelled {
                status = BuildStatus::Cancelled;
                break;
            }
            if process.timed_out {
                status = BuildStatus::TimedOut;
                break;
            }
            if process.exit_code != 0 {
                status = BuildStatus::Failed;
                assemble_failed |= invocation.phase == BuildPhase::Assemble;
            }
        }
        if status == BuildStatus::Succeeded {
            // A build only succeeds when every planned artifact was written.
            for output in &plan.outputs {
                if !is_file(&staged(session, output)?) {
                    log.push_str(&format!("Build failed: expected output is missing: {output}\n"));
                    status = BuildStatus::Failed;
                    break;
                }
            }
        }
        Ok((status, results, log))
    }

    fn create_session(&self, project_root: &Path) -> Result<PathBuf, CodedError> {
        let staging_root = self.staging_root.display().to_string();
        if self.staging_root.starts_with(project_root) {
            return Err(CodedError::new(
                "build.unsafe-staging",
                format!("Build staging must be outside the project: {staging_root}"),
            )
            .with_arguments([staging_root]));
        }
        let create = || -> std::io::Result<PathBuf> {
            fs::create_dir_all(&self.staging_root)?;
            let session = tempfile::Builder::new()
                .prefix("native-")
                .tempdir_in(&self.staging_root)?
                .keep();
            fs::write(session.join(MARKER), "IDEARM native build session\n")?;
            Ok(session)
        };
        create().map_err(|cause| {
            CodedError::new(
                "build.staging-failed",
                format!("Cannot create the native build folder in {staging_root}: {cause}"),
            )
            .with_arguments([cause.to_string(), staging_root])
        })
    }

    /// Removes sessions left behind by an IDE that stopped before releasing them.
    fn sweep_stale_sessions(&self) {
        let Ok(entries) = fs::read_dir(&self.staging_root) else {
            return;
        };
        for candidate in entries.flatten().map(|entry| entry.path()) {
            let age = fs::symlink_metadata(&candidate)
                .and_then(|metadata| metadata.modified())
                .map(|modified| SystemTime::now().duration_since(modified).unwrap_or_default());
            // A session another IDE instance still uses stays untouched.
            if age.is_ok_and(|age| age > STALE_SESSION_AGE) {
                delete_quietly(&candidate);
            }
        }
    }
}

impl ToolRunner for HostProcessToolRunner {
    fn run(
        &self,
        plan: &BuildPlan,
        project_root: &Path,
        toolchain: &ResolvedToolchain,
        cancellation: &CancellationToken,
        timeout: Duration,
    ) -> Result<ToolRunResult, CodedError> {
        let root = absolute_normalized(project_root);
        if cancellation.cancelled() {
            return Ok(ToolRunResult::new(
                BuildStatus::Cancelled,
                Vec::new(),
                None,
                "Build cancelled.",
            ));
        }
        let session = self.create_session(&root)?;
        match self.run_steps(plan, &root, toolchain, cancellation, timeout, &session) {
            Ok((status, results, log)) => {
                self.sessions
                    .lock()
                    .unwrap_or_else(|poisoned| poisoned.into_inner())
                    .insert(session.clone());
                Ok(ToolRunResult::new(status, results, Some(session), log))
            }
            Err(failure) => {
                delete_quietly(&session);
                Err(failure.coded_or(|cause| {
                    CodedError::new(
                        "build.staging-failed",
                        format!("Cannot prepare the native build folder: {cause}"),
                    )
                    .with_arguments([cause.to_string()])
                }))
            }
        }
    }

    fn release(&self, result: &ToolRunResult) {
        let Some(session) = &result.output_directory else {
            return;
        };
        if self
            .sessions
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .remove(session)
        {
            delete_quietly(session);
        }
    }
}

/// Output paths, and linker options that name one (`-Map=...`), point into the session.
fn redirect(argument: &str, outputs: &[String], session: &Path) -> Result<String, CodedError> {
    let is_output = |path: &str| outputs.iter().any(|output| output == path);
    if is_output(argument) {
        return Ok(staged(session, argument)?.to_string_lossy().into_owned());
    }
    match argument.split_once('=') {
        Some((option, path)) if option.starts_with('-') && is_output(path) => {
            Ok(format!("{option}={}", staged(session, path)?.to_string_lossy()))
        }
        _ => Ok(argument.to_string()),
    }
}

/// Where an output of the plan is written inside the session; it may not leave it.
fn staged(session: &Path, output: &str) -> Result<PathBuf, CodedError> {
    let mut target = session.to_path_buf();
    for segment in output.split(['/', '\\']) {
        match segment {
            "" | "." => {}
            ".." => {
                target.pop();
            }
            name => target.push(name),
        }
    }
    if !target.starts_with(session) || target == session {
        return Err(CodedError::new(
            "build.unsafe-path",
            format!("A build output escaped its build folder: {output}"),
        )
        .with_arguments([output]));
    }
    Ok(target)
}

fn is_file(path: &Path) -> bool {
    fs::symlink_metadata(path).is_ok_and(|metadata| metadata.is_file())
}

/// Deletes a session folder this runner created, identified by its marker.
fn delete_quietly(session: &Path) {
    if is_file(&session.join(MARKER)) {
        // The next sweep removes what is left.
        let _ = fs::remove_dir_all(session);
    }
}

/// Sends a build plan to the host runner when all its steps are native programs,
/// and otherwise to a fallback runner (the one that builds inside DOSBox).
pub struct CompositeToolRunner {
    host: HostProcessToolRunner,
    fallback: Box<dyn ToolRunner>,
}

impl CompositeToolRunner {
    pub fn new(host: HostProcessToolRunner, fallback: Box<dyn ToolRunner>) -> Self {
        Self { host, fallback }
    }
}

impl ToolRunner for CompositeToolRunner {
    fn run(
        &self,
        plan: &BuildPlan,
        project_root: &Path,
        toolchain: &ResolvedToolchain,
        cancellation: &CancellationToken,
        timeout: Duration,
    ) -> Result<ToolRunResult, CodedError> {
        if HostProcessToolRunner::can_run(plan) {
            self.host.run(plan, project_root, toolchain, cancellation, timeout)
        } else {
            self.fallback.run(plan, project_root, toolchain, cancellation, timeout)
        }
    }

    fn release(&self, result: &ToolRunResult) {
        self.host.release(result);
        self.fallback.release(result);
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;
    use std::sync::atomic::{AtomicBool, Ordering};

    use idearm_domain::build::{ProcessResult, ToolInvocation};
    use idearm_domain::model::{Project, ToolInstallation, target_profiles};

    use super::*;
    use crate::testing::TempDir;

    fn step(
        tool: &str,
        phase: BuildPhase,
        host_kind: HostKind,
        arguments: &[&str],
        outputs: &[&str],
    ) -> ToolInvocation {
        ToolInvocation {
            tool_id: tool.into(),
            phase,
            host_kind,
            arguments: arguments.iter().map(|argument| argument.to_string()).collect(),
            response_file_name: None,
            response_file_contents: None,
            outputs: outputs.iter().map(|output| output.to_string()).collect(),
        }
    }

    fn plan_of(steps: Vec<ToolInvocation>, outputs: &[&str]) -> BuildPlan {
        BuildPlan {
            project: Project::hello("demo"),
            configuration: "debug".into(),
            target: target_profiles::win_pe64_console(),
            steps,
            executable: "bin/main.exe".into(),
            outputs: outputs.iter().map(|output| output.to_string()).collect(),
            listings: Vec::new(),
            dependencies: Vec::new(),
        }
    }

    fn plan() -> BuildPlan {
        let assemble = step(
            "nasm",
            BuildPhase::Assemble,
            HostKind::Win64,
            &["-f", "win64", "-o", "obj/main.obj", "src/main.asm"],
            &["obj/main.obj"],
        );
        let link = step(
            "ld",
            BuildPhase::Link,
            HostKind::Win64,
            &["-o", "bin/main.exe", "-Map=bin/main.map", "obj/main.obj"],
            &["bin/main.exe", "bin/main.map"],
        );
        plan_of(vec![assemble, link], &["obj/main.obj", "bin/main.exe", "bin/main.map"])
    }

    fn dos_plan() -> BuildPlan {
        plan_of(
            vec![step("tasm", BuildPhase::Assemble, HostKind::DosReal, &[], &[])],
            &[],
        )
    }

    fn tools(project: &TempDir) -> ResolvedToolchain {
        let tool = |id: &str, version: &str| {
            let executable = project.file(&format!("{id}.exe"));
            (
                id.to_string(),
                ToolInstallation::registered(id, version, executable, HostKind::Win64),
            )
        };
        ResolvedToolchain {
            provider_id: "nasm".into(),
            tools: [tool("nasm", "3.01"), tool("ld", "2.46")].into(),
            environment: None,
        }
    }

    /// A fake tool: it records every request and answers with what `behaviour` decides.
    struct FakeProcesses {
        seen: Arc<Mutex<Vec<ProcessRequest>>>,
        behaviour: fn(&ProcessRequest) -> ProcessResult,
    }

    impl ProcessExecutor for FakeProcesses {
        fn run(&self, request: &ProcessRequest, _: &CancellationToken) -> Result<ProcessResult, CodedError> {
            self.seen.lock().unwrap().push(request.clone());
            Ok((self.behaviour)(request))
        }
    }

    fn result(exit_code: i32, output: &str) -> ProcessResult {
        ProcessResult {
            exit_code,
            output: output.into(),
            cancelled: false,
            timed_out: false,
        }
    }

    /// Writes every file the tool was told to produce, as NASM and ld do.
    fn writing_outputs(request: &ProcessRequest) -> ProcessResult {
        let command = request.command();
        let named = command
            .iter()
            .zip(&command[1..])
            .filter(|(flag, _)| *flag == "-o")
            .map(|(_, path)| path.as_str());
        let maps = command.iter().filter_map(|argument| argument.strip_prefix("-Map="));
        for file in named.chain(maps) {
            fs::create_dir_all(Path::new(file).parent().unwrap()).unwrap();
            fs::write(file, "x").unwrap();
        }
        result(0, "ok")
    }

    type Seen = Arc<Mutex<Vec<ProcessRequest>>>;

    fn runner(staging: &Path, behaviour: fn(&ProcessRequest) -> ProcessResult) -> (HostProcessToolRunner, Seen) {
        let seen = Seen::default();
        let processes = FakeProcesses {
            seen: Arc::clone(&seen),
            behaviour,
        };
        (HostProcessToolRunner::with(Box::new(processes), staging), seen)
    }

    const TIMEOUT: Duration = Duration::from_secs(10);

    #[test]
    fn can_run_identifies_host_invocations() {
        assert!(HostProcessToolRunner::can_run(&plan()));
        assert!(!HostProcessToolRunner::can_run(&dos_plan()));
    }

    #[test]
    fn runs_steps_from_the_project_and_writes_outputs_outside_it() {
        let (project, staging) = (TempDir::new(), TempDir::new());
        let (runner, seen) = runner(staging.path(), writing_outputs);

        let result = runner
            .run(
                &plan(),
                project.path(),
                &tools(&project),
                &CancellationToken::new(),
                TIMEOUT,
            )
            .unwrap();

        assert_eq!(result.status, BuildStatus::Succeeded, "{}", result.output);
        assert_eq!(result.steps.len(), 2);
        let session = result.output_directory.clone().unwrap();
        assert!(session.starts_with(absolute_normalized(staging.path())));
        for output in ["obj/main.obj", "bin/main.exe", "bin/main.map"] {
            assert!(staged(&session, output).unwrap().is_file(), "{output}");
        }
        // Sources resolve from the project; outputs never land in it.
        let seen = seen.lock().unwrap();
        assert_eq!(seen[0].working_directory(), Some(&absolute_normalized(project.path())));
        assert!(seen[0].command().contains(&"src/main.asm".to_string()));
        assert!(!project.file("obj").exists() && !project.file("bin").exists());
        let session_text = session.to_string_lossy();
        assert!(
            seen[1]
                .command()
                .iter()
                .any(|a| a.starts_with("-Map=") && a.contains(session_text.as_ref()))
        );
        assert!(result.output.starts_with("[ASSEMBLE] "), "{}", result.output);

        runner.release(&result);
        assert!(!session.exists(), "Release deletes the session");
    }

    #[test]
    fn failed_assembly_skips_the_link_step() {
        let (project, staging) = (TempDir::new(), TempDir::new());
        let (runner, seen) = runner(staging.path(), |_| {
            result(1, "src/main.asm:3: error: parser: instruction expected")
        });

        let result = runner
            .run(
                &plan(),
                project.path(),
                &tools(&project),
                &CancellationToken::new(),
                TIMEOUT,
            )
            .unwrap();

        assert_eq!(result.status, BuildStatus::Failed);
        assert_eq!(seen.lock().unwrap().len(), 1, "ld must not run after NASM failed");
        assert!(result.output.contains("instruction expected"));
        runner.release(&result);
    }

    #[test]
    fn a_tool_that_reports_success_without_its_output_fails_the_build() {
        let (project, staging) = (TempDir::new(), TempDir::new());
        let (runner, _) = runner(staging.path(), |_| result(0, ""));

        let result = runner
            .run(
                &plan(),
                project.path(),
                &tools(&project),
                &CancellationToken::new(),
                TIMEOUT,
            )
            .unwrap();

        assert_eq!(result.status, BuildStatus::Failed);
        assert!(result.output.contains("expected output is missing"));
        runner.release(&result);
    }

    #[test]
    fn cancellation_before_the_first_step_runs_nothing() {
        let (project, staging) = (TempDir::new(), TempDir::new());
        let (runner, seen) = runner(staging.path(), writing_outputs);
        let cancellation = CancellationToken::new();
        cancellation.cancel();

        let result = runner
            .run(&plan(), project.path(), &tools(&project), &cancellation, TIMEOUT)
            .unwrap();

        assert_eq!(result.status, BuildStatus::Cancelled);
        assert!(seen.lock().unwrap().is_empty());
        assert_eq!(result.output_directory, None);
    }

    #[test]
    fn staging_inside_the_project_is_refused() {
        let project = TempDir::new();
        let (runner, _) = runner(&project.file("tmp"), writing_outputs);

        let error = runner
            .run(
                &plan(),
                project.path(),
                &tools(&project),
                &CancellationToken::new(),
                TIMEOUT,
            )
            .unwrap_err();
        assert_eq!(error.code, "build.unsafe-staging");
    }

    #[test]
    fn a_missing_tool_and_an_escaping_output_leave_no_session_behind() {
        let (project, staging) = (TempDir::new(), TempDir::new());
        let (runner, _) = runner(staging.path(), writing_outputs);
        let no_tools = ResolvedToolchain {
            provider_id: "nasm".into(),
            tools: [].into(),
            environment: None,
        };

        let error = runner
            .run(&plan(), project.path(), &no_tools, &CancellationToken::new(), TIMEOUT)
            .unwrap_err();
        assert_eq!(error.code, "toolchain.missing-tool");

        let escaping = step(
            "nasm",
            BuildPhase::Assemble,
            HostKind::Win64,
            &["-o", "../main.obj"],
            &["../main.obj"],
        );
        let escaping = plan_of(vec![escaping], &["../main.obj"]);
        let error = runner
            .run(
                &escaping,
                project.path(),
                &tools(&project),
                &CancellationToken::new(),
                TIMEOUT,
            )
            .unwrap_err();
        assert_eq!(error.code, "build.unsafe-path");
        assert_eq!(fs::read_dir(staging.path()).unwrap().count(), 0);
    }

    #[test]
    fn the_composite_runner_dispatches_by_the_host_of_the_steps() {
        struct Fallback(Arc<AtomicBool>);
        impl ToolRunner for Fallback {
            fn run(
                &self,
                _: &BuildPlan,
                _: &Path,
                _: &ResolvedToolchain,
                _: &CancellationToken,
                _: Duration,
            ) -> Result<ToolRunResult, CodedError> {
                self.0.store(true, Ordering::SeqCst);
                Ok(ToolRunResult::new(BuildStatus::Succeeded, Vec::new(), None, "fallback"))
            }
        }
        let (project, staging) = (TempDir::new(), TempDir::new());
        let (host, _) = runner(staging.path(), writing_outputs);
        let fallback_called = Arc::new(AtomicBool::new(false));
        let composite = CompositeToolRunner::new(host, Box::new(Fallback(Arc::clone(&fallback_called))));
        let cancellation = CancellationToken::new();

        let host_result = composite
            .run(&plan(), project.path(), &tools(&project), &cancellation, TIMEOUT)
            .unwrap();
        assert!(!fallback_called.load(Ordering::SeqCst));
        composite.release(&host_result);
        assert!(!host_result.output_directory.unwrap().exists());

        composite
            .run(&dos_plan(), project.path(), &tools(&project), &cancellation, TIMEOUT)
            .unwrap();
        assert!(fallback_called.load(Ordering::SeqCst));
    }
}
