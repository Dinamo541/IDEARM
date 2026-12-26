//! Executes build plans whose tools do not share a single host.
//!
//! MASM 6.11 is the motivating case: ML is a Win32 console binary that runs
//! natively on the host, while its 16-bit LINK only runs inside DOSBox. Host
//! steps run first and write their objects straight into the staged output
//! drive, then the remaining DOS steps run in one DOSBox session. Plans made
//! entirely of DOS steps are delegated to `DosBoxToolRunner`.
//!
//! As in the pure DOS runner, every source is assembled even after one fails, so
//! the user sees all errors at once, and linking is skipped as soon as any
//! source failed.

use std::collections::{BTreeMap, HashMap};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use idearm_domain::CodedError;
use idearm_domain::build::{
    BuildPhase, BuildPlan, BuildStatus, CancellationToken, ProcessRequest, ToolInvocation, ToolResult, ToolRunResult,
};
use idearm_domain::files::absolute_normalized;
use idearm_domain::model::{HostKind, ResolvedToolchain};
use idearm_domain::port::{ProcessExecutor, ToolRunner};

use crate::dosbox_runner::DosBoxToolRunner;
use crate::path_mapper::PathMapper;
use crate::staging::{self, Step};
use crate::support::Failure;

pub struct HybridToolRunner {
    processes: Arc<dyn ProcessExecutor>,
    staging_root: PathBuf,
    dos_runner: DosBoxToolRunner,
    /// The session that owns each output folder handed out and not yet released.
    sessions: Mutex<HashMap<PathBuf, PathBuf>>,
}

impl HybridToolRunner {
    pub fn new(processes: Arc<dyn ProcessExecutor>, staging_root: &Path) -> Self {
        Self {
            dos_runner: DosBoxToolRunner::new(Arc::clone(&processes), staging_root),
            processes,
            staging_root: absolute_normalized(staging_root),
            sessions: Mutex::new(HashMap::new()),
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn run_in(
        &self,
        session: &Path,
        plan: &BuildPlan,
        steps: Vec<Step>,
        root: &Path,
        staged: &[String],
        tools: &ResolvedToolchain,
        cancellation: &CancellationToken,
        timeout: Duration,
    ) -> Result<ToolRunResult, Failure> {
        let drive_c = session.join("C");
        let drive_s = session.join("S");
        staging::copy_sources(root, &drive_s, staged)?;
        staging::copy_includes(root, &drive_s, &plan.project.sources.include)?;
        staging::prepare_outputs(plan, &drive_c)?;

        let mut log = String::new();
        let mut by_index: BTreeMap<usize, ToolResult> = BTreeMap::new();
        let mut failed = false;
        let mut cancelled_during_host_steps = false;
        let planned_steps = steps.len();

        let mut dos_steps = Vec::new();
        for step in steps {
            if !runs_on_host(&step.invocation) {
                dos_steps.push(step);
                continue;
            }
            if cancellation.cancelled() {
                cancelled_during_host_steps = true;
                break;
            }
            if failed && step.invocation.phase == BuildPhase::Link {
                continue;
            }
            let result = self.run_host_step(&step, tools, &drive_c, &drive_s, timeout, cancellation, &mut log)?;
            failed |= result.exit_code != Some(0);
            by_index.insert(step.index, result);
        }

        // A host failure is invisible to the DOS batch, so skip linking here instead.
        if failed {
            dos_steps.retain(|step| step.invocation.phase != BuildPhase::Link);
        }

        let mut status = if cancelled_during_host_steps {
            BuildStatus::Cancelled
        } else if dos_steps.is_empty() {
            BuildStatus::Succeeded
        } else {
            let mut dos_results = Vec::new();
            let status = staging::run_dos_session(
                self.processes.as_ref(),
                session,
                &dos_steps,
                tools,
                cancellation,
                timeout,
                &mut log,
                &mut dos_results,
            )?;
            for (step, result) in dos_steps.iter().zip(dos_results) {
                by_index.insert(step.index, result);
            }
            status
        };

        let results = in_plan_order(by_index, planned_steps);
        if status == BuildStatus::Succeeded {
            status = staging::validate_artifacts(plan, &drive_c, &results, &mut log)?;
        }
        let output_directory = if status == BuildStatus::Succeeded {
            staging::export_artifacts(plan, session)?
        } else {
            staging::discard_outputs(plan, &drive_c)?;
            drive_c
        };
        Ok(ToolRunResult {
            status,
            steps: results,
            output_directory: Some(output_directory),
            output: log,
            source_paths: PathMapper::new(root, staged, Some(&drive_s)).into_source_paths(),
        })
    }

    #[allow(clippy::too_many_arguments)]
    fn run_host_step(
        &self,
        step: &Step,
        tools: &ResolvedToolchain,
        drive_c: &Path,
        drive_s: &Path,
        timeout: Duration,
        cancellation: &CancellationToken,
        log: &mut String,
    ) -> Result<ToolResult, Failure> {
        let invocation = &step.invocation;
        let tool = tools.tools.get(&invocation.tool_id).ok_or_else(|| {
            CodedError::new(
                "toolchain.missing-tool",
                format!("No tool installation registered for {}", invocation.tool_id),
            )
            .with_arguments([&invocation.tool_id])
        })?;
        let mut command = vec![tool.executable.to_string_lossy().into_owned()];
        for argument in &invocation.arguments {
            command.push(translate(argument, drive_c, drive_s)?);
        }
        log.push_str(&format!(
            "[{} host command]: [{}]\n",
            staging::step_name(step.index),
            command.join(", ")
        ));
        let request = ProcessRequest::isolated(command, Some(drive_c.to_path_buf()), timeout)?;
        let process = self.processes.run(&request, cancellation)?;
        log.push_str(&process.output);
        log.push('\n');
        Ok(ToolResult {
            invocation: invocation.clone(),
            exit_code: Some(process.exit_code),
            output: process.output,
        })
    }
}

impl ToolRunner for HybridToolRunner {
    fn run(
        &self,
        plan: &BuildPlan,
        project_root: &Path,
        toolchain: &ResolvedToolchain,
        cancellation: &CancellationToken,
        timeout: Duration,
    ) -> Result<ToolRunResult, CodedError> {
        staging::require_mountable(&self.staging_root)?;
        let steps = staging::steps(plan);
        if !steps.iter().any(|step| runs_on_host(&step.invocation)) {
            return self
                .dos_runner
                .run(plan, project_root, toolchain, cancellation, timeout);
        }

        let root = absolute_normalized(project_root);
        // Included files are staged and mapped like sources, so a diagnostic inside one opens the real file.
        let staged = staging::staged_files(plan);
        if cancellation.cancelled() {
            return Ok(ToolRunResult {
                source_paths: PathMapper::new(&root, &staged, None).into_source_paths(),
                ..ToolRunResult::new(BuildStatus::Cancelled, Vec::new(), None, "Build cancelled.")
            });
        }

        let failed =
            |failure: Failure| failure.into_coded("build.staging-failed", "Cannot stage or execute the hybrid build");
        let session = staging::create_session(&self.staging_root, "H", &root).map_err(failed)?;
        match self.run_in(&session, plan, steps, &root, &staged, toolchain, cancellation, timeout) {
            Ok(result) => {
                if let Some(output_directory) = &result.output_directory {
                    self.sessions.lock().unwrap().insert(output_directory.clone(), session);
                }
                Ok(result)
            }
            Err(failure) => {
                let _ = staging::delete_session(&self.staging_root, &session);
                Err(failed(failure))
            }
        }
    }

    fn release(&self, result: &ToolRunResult) {
        let Some(output_directory) = &result.output_directory else {
            return;
        };
        match self.sessions.lock().unwrap().remove(output_directory) {
            // What cannot be removed now is swept as a stale session later.
            Some(session) => {
                let _ = staging::delete_session(&self.staging_root, &session);
            }
            None => self.dos_runner.release(result),
        }
    }
}

fn runs_on_host(invocation: &ToolInvocation) -> bool {
    matches!(invocation.host_kind, HostKind::Win32Console | HostKind::Win64)
}

/// Results must reach the application in plan order and without gaps, so it can match steps by position.
fn in_plan_order(mut by_index: BTreeMap<usize, ToolResult>, planned_steps: usize) -> Vec<ToolResult> {
    let mut ordered = Vec::new();
    for index in 0..planned_steps {
        match by_index.remove(&index) {
            Some(result) => ordered.push(result),
            None => break,
        }
    }
    ordered
}

/// Host tools receive real paths: outputs land in the staged output drive and
/// inputs come from the staged source drive, so the tool still never sees the
/// project directory.
fn translate(argument: &str, drive_c: &Path, drive_s: &Path) -> Result<String, CodedError> {
    let shown = |path: PathBuf| path.to_string_lossy().into_owned();
    if argument.starts_with("/Fo") || argument.starts_with("/Fl") {
        let (switch, file) = argument.split_at(3);
        return Ok(format!("{switch}{}", shown(staging::safe_output(drive_c, file)?)));
    }
    if let Some(folder) = argument.strip_prefix("/I") {
        // The project root is spelled "." on the search path and is the staged drive itself, which
        // safe_output has no 8.3 name for.
        let directory = if folder == "." {
            drive_s.to_path_buf()
        } else {
            staging::safe_output(drive_s, folder)?
        };
        return Ok(format!("/I{}", shown(directory)));
    }
    if argument.to_uppercase().ends_with(".ASM") {
        return Ok(shown(staging::safe_output(drive_s, argument)?));
    }
    Ok(argument.to_string())
}

#[cfg(test)]
mod tests {
    use std::fs;

    use super::*;
    use crate::testing::{FakeExecutor, finished, installation, project, touch};
    use idearm_domain::model::{Sources, target_profiles};

    fn strings(values: &[&str]) -> Vec<String> {
        values.iter().map(|value| value.to_string()).collect()
    }

    fn invocation(
        tool_id: &str,
        phase: BuildPhase,
        host_kind: HostKind,
        arguments: &[&str],
        response_file: Option<(&str, &str)>,
        output: &str,
    ) -> ToolInvocation {
        ToolInvocation {
            tool_id: tool_id.into(),
            phase,
            host_kind,
            arguments: strings(arguments),
            response_file_name: response_file.map(|(name, _)| name.to_string()),
            response_file_contents: response_file.map(|(_, contents)| contents.to_string()),
            outputs: strings(&[output]),
        }
    }

    fn plan(toolchain: &str, steps: Vec<ToolInvocation>, outputs: &[&str], dependencies: &[&str]) -> BuildPlan {
        BuildPlan {
            project: project(toolchain, "*", "dosbox"),
            configuration: "release".into(),
            target: target_profiles::dos_exe_16(),
            steps,
            executable: outputs.last().unwrap().to_string(),
            outputs: strings(outputs),
            listings: Vec::new(),
            dependencies: strings(dependencies),
        }
    }

    /// A project folder with `src/MAIN.ASM`, next to an empty staging folder.
    fn workspace(temp: &Path, source: &str) -> (PathBuf, PathBuf) {
        let project_root = temp.join("proj");
        fs::create_dir_all(project_root.join("src")).unwrap();
        fs::write(project_root.join("src").join("MAIN.ASM"), source).unwrap();
        let staging_root = temp.join("staging");
        fs::create_dir(&staging_root).unwrap();
        (project_root, staging_root)
    }

    fn resolved(
        provider: &str,
        tools: Vec<idearm_domain::model::ToolInstallation>,
        dosbox: &Path,
    ) -> ResolvedToolchain {
        ResolvedToolchain {
            provider_id: provider.into(),
            tools: tools.into_iter().map(|tool| (tool.tool_id.clone(), tool)).collect(),
            environment: Some(installation("dosbox", "0.74-3", dosbox, HostKind::Win64)),
        }
    }

    const TIMEOUT: Duration = Duration::from_secs(5);

    #[test]
    fn executes_pure_dos_build_by_delegation() {
        let temp = tempfile::tempdir().unwrap();
        let (project_root, staging_root) = workspace(temp.path(), "; test");
        let tasm = touch(temp.path().join("TASM.EXE"));
        let tlink = touch(temp.path().join("TLINK.EXE"));
        let dosbox = touch(temp.path().join("DOSBOX.EXE"));

        // Emulate DOSBox running build.bat and producing sentinel and logs.
        let processes = FakeExecutor::new(|request| {
            let drive_c = request.working_directory().unwrap().join("C");
            fs::write(drive_c.join("LOG/DONE.TXT"), "DONE\n").unwrap();
            fs::write(drive_c.join("LOG/S001.RC"), "RC=0\n").unwrap();
            fs::write(drive_c.join("LOG/S001.LOG"), "Assembled.\n").unwrap();
            fs::write(drive_c.join("LOG/S002.RC"), "RC=0\n").unwrap();
            fs::write(drive_c.join("LOG/S002.LOG"), "Linked.\n").unwrap();
            fs::create_dir_all(drive_c.join("BIN")).unwrap();
            fs::create_dir_all(drive_c.join("OBJ")).unwrap();
            fs::write(drive_c.join("OBJ/MAIN.OBJ"), "obj").unwrap();
            fs::write(drive_c.join("BIN/MAIN.EXE"), "exe").unwrap();
            finished("DOSBox finished")
        });
        let runner = HybridToolRunner::new(processes, &staging_root);
        let plan = plan(
            "borland-tasm",
            vec![
                invocation(
                    "tasm",
                    BuildPhase::Assemble,
                    HostKind::DosReal,
                    &["S:\\src\\MAIN.ASM"],
                    None,
                    "obj/MAIN.obj",
                ),
                invocation(
                    "tlink",
                    BuildPhase::Link,
                    HostKind::DosReal,
                    &["C:\\OBJ\\MAIN.OBJ"],
                    None,
                    "bin/MAIN.exe",
                ),
            ],
            &["obj/MAIN.obj", "bin/MAIN.exe"],
            &[],
        );
        let tools = resolved(
            "borland-tasm",
            vec![
                installation("tasm", "4.1", &tasm, HostKind::DosReal),
                installation("tlink", "7.1", &tlink, HostKind::DosReal),
            ],
            &dosbox,
        );

        let result = runner
            .run(&plan, &project_root, &tools, &CancellationToken::new(), TIMEOUT)
            .unwrap();

        assert_eq!(result.status, BuildStatus::Succeeded, "{}", result.output);
        assert_eq!(result.steps.len(), 2);
        let output_directory = result.output_directory.clone().unwrap();
        // Artifacts leave the emulated drive under the names the plan spells.
        let published: Vec<String> = fs::read_dir(output_directory.join("bin"))
            .unwrap()
            .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
            .collect();
        assert_eq!(published, ["MAIN.exe"]);
        runner.release(&result);
        assert!(
            !output_directory.exists(),
            "Staging directory must be cleaned up on release"
        );
    }

    #[test]
    fn executes_hybrid_build_host_and_dos_steps() {
        let temp = tempfile::tempdir().unwrap();
        let (project_root, staging_root) = workspace(temp.path(), "; test");
        let ml = touch(temp.path().join("ML.EXE"));
        let link = touch(temp.path().join("LINK.EXE"));
        let dosbox = touch(temp.path().join("DOSBOX.EXE"));

        let processes = FakeExecutor::new(|request| {
            let working_directory = request.working_directory().unwrap();
            if request.command()[0].contains("ML.EXE") {
                // Host step
                fs::create_dir_all(working_directory.join("OBJ")).unwrap();
                fs::write(working_directory.join("OBJ/MAIN.OBJ"), "ml_obj").unwrap();
                finished("Assembled on host")
            } else {
                // DOSBox step
                let drive_c = working_directory.join("C");
                fs::write(drive_c.join("LOG/DONE.TXT"), "DONE\n").unwrap();
                fs::write(drive_c.join("LOG/S002.RC"), "RC=0\n").unwrap();
                fs::write(drive_c.join("LOG/S002.LOG"), "Linked in DOSBox.\n").unwrap();
                fs::create_dir_all(drive_c.join("BIN")).unwrap();
                fs::write(drive_c.join("BIN/MAIN.EXE"), "link_exe").unwrap();
                finished("DOSBox finished")
            }
        });
        let runner = HybridToolRunner::new(processes, &staging_root);
        let plan = plan(
            "microsoft-masm",
            vec![
                invocation(
                    "ml",
                    BuildPhase::Assemble,
                    HostKind::Win32Console,
                    &["/c", "/FoOBJ/MAIN.OBJ", "src/MAIN.ASM"],
                    None,
                    "OBJ/MAIN.OBJ",
                ),
                invocation(
                    "link",
                    BuildPhase::Link,
                    HostKind::DosReal,
                    &["@C:\\LINK.RSP"],
                    Some(("LINK.RSP", "C:\\OBJ\\MAIN.OBJ,C:\\BIN\\MAIN.EXE;")),
                    "BIN/MAIN.EXE",
                ),
            ],
            &["OBJ/MAIN.OBJ", "BIN/MAIN.EXE"],
            &[],
        );
        let tools = resolved(
            "microsoft-masm",
            vec![
                installation("ml", "6.11", &ml, HostKind::Win32Console),
                installation("link", "5.31", &link, HostKind::DosReal),
            ],
            &dosbox,
        );

        let result = runner
            .run(&plan, &project_root, &tools, &CancellationToken::new(), TIMEOUT)
            .unwrap();

        assert_eq!(result.status, BuildStatus::Succeeded, "{}", result.output);
        assert_eq!(result.steps.len(), 2);
        assert_eq!(result.steps[0].exit_code, Some(0));
        assert_eq!(result.steps[1].exit_code, Some(0));
        let output_directory = result.output_directory.clone().unwrap();
        runner.release(&result);
        assert!(!output_directory.exists());
    }

    /// A file an INCLUDE pulls in must reach the staged drive under its own folder, and the folders the
    /// assembler searches must be rewritten onto that same drive, or ML opens nothing. The project root is
    /// spelled "." and is the drive itself.
    #[test]
    fn stages_included_files_and_points_the_host_assembler_at_the_staged_drive() {
        let temp = tempfile::tempdir().unwrap();
        let (project_root, staging_root) = workspace(temp.path(), "INCLUDE MANZANA.INC");
        fs::create_dir(project_root.join("SPRITE")).unwrap();
        fs::write(project_root.join("SPRITE").join("MANZANA.INC"), "MANZANA DB 'x'").unwrap();
        let ml = touch(temp.path().join("ML.EXE"));
        let dosbox = touch(temp.path().join("DOSBOX.EXE"));

        let host_command = Arc::new(Mutex::new(Vec::new()));
        let seen = Arc::clone(&host_command);
        let processes = FakeExecutor::new(move |request| {
            seen.lock().unwrap().extend(request.command().iter().cloned());
            let working_directory = request.working_directory().unwrap();
            fs::create_dir_all(working_directory.join("OBJ")).unwrap();
            fs::write(working_directory.join("OBJ/MAIN.OBJ"), "ml_obj").unwrap();
            finished("Assembled on host")
        });
        let runner = HybridToolRunner::new(processes, &staging_root);
        let plan = plan(
            "microsoft-masm",
            vec![invocation(
                "ml",
                BuildPhase::Assemble,
                HostKind::Win32Console,
                &["/c", "/I.", "/ISPRITE", "/FoOBJ/MAIN.OBJ", "src/MAIN.ASM"],
                None,
                "OBJ/MAIN.OBJ",
            )],
            &["OBJ/MAIN.OBJ"],
            &["SPRITE/MANZANA.INC"],
        );
        let tools = resolved(
            "microsoft-masm",
            vec![installation("ml", "6.11", &ml, HostKind::Win32Console)],
            &dosbox,
        );

        let result = runner
            .run(&plan, &project_root, &tools, &CancellationToken::new(), TIMEOUT)
            .unwrap();

        assert_eq!(result.status, BuildStatus::Succeeded, "{}", result.output);
        let host_command = host_command.lock().unwrap().clone();
        let drive_s = PathBuf::from(&host_command.iter().find(|argument| argument.starts_with("/I")).unwrap()[2..]);
        assert!(
            drive_s.join("SPRITE").join("MANZANA.INC").is_file(),
            "the included file must be staged: {drive_s:?}"
        );
        assert!(
            drive_s.starts_with(absolute_normalized(&staging_root)),
            "{host_command:?}"
        );
        let sprite = format!("/I{}", drive_s.join("SPRITE").display());
        assert!(host_command.contains(&sprite), "{host_command:?}");
        // A diagnostic reported inside the staged copy has to name the file the editor can open.
        let included = absolute_normalized(&project_root).join("SPRITE").join("MANZANA.INC");
        assert_eq!(
            (result.source_paths)("S:\\SPRITE\\MANZANA.INC"),
            included.to_string_lossy()
        );
        runner.release(&result);
    }

    /// A user folder such as "Juan Perez" used to stop the IDE from starting, because the runner threw at
    /// creation.
    #[test]
    fn an_unmountable_staging_root_only_fails_the_dos_build() {
        let temp = tempfile::tempdir().unwrap();
        let (project_root, _) = workspace(temp.path(), "; test");
        let unmountable = temp.path().join("Juan Perez").join("staging");
        let processes = FakeExecutor::new(|_| panic!("No DOSBox session may start from an unmountable folder"));
        let runner = HybridToolRunner::new(processes, &unmountable);
        let plan = plan(
            "borland-tasm",
            vec![invocation(
                "tasm",
                BuildPhase::Assemble,
                HostKind::DosReal,
                &["S:\\SRC\\MAIN.ASM"],
                None,
                "OBJ/MAIN.OBJ",
            )],
            &["OBJ/MAIN.OBJ"],
            &[],
        );
        let tools = ResolvedToolchain {
            provider_id: "borland-tasm".into(),
            tools: BTreeMap::new(),
            environment: None,
        };

        let failure = runner
            .run(&plan, &project_root, &tools, &CancellationToken::new(), TIMEOUT)
            .unwrap_err();

        assert_eq!(failure.code, "build.non-ascii-staging");
    }

    #[test]
    fn a_failed_host_assembly_skips_the_dos_link() {
        let temp = tempfile::tempdir().unwrap();
        let (project_root, staging_root) = workspace(temp.path(), "; test");
        let ml = touch(temp.path().join("ML.EXE"));
        let link = touch(temp.path().join("LINK.EXE"));
        let dosbox = touch(temp.path().join("DOSBOX.EXE"));
        let processes = FakeExecutor::new(|request| {
            assert!(
                request.command()[0].contains("ML.EXE"),
                "No DOSBox session may start after a failed source"
            );
            idearm_domain::build::ProcessResult {
                exit_code: 1,
                output: "MAIN.ASM(1): error A2008: syntax error".into(),
                cancelled: false,
                timed_out: false,
            }
        });
        let runner = HybridToolRunner::new(processes, &staging_root);
        let plan = plan(
            "microsoft-masm",
            vec![
                invocation(
                    "ml",
                    BuildPhase::Assemble,
                    HostKind::Win32Console,
                    &["/c", "/FoOBJ/MAIN.OBJ", "src/MAIN.ASM"],
                    None,
                    "OBJ/MAIN.OBJ",
                ),
                invocation(
                    "link",
                    BuildPhase::Link,
                    HostKind::DosReal,
                    &["@C:\\link.rsp"],
                    Some(("link.rsp", "C:\\OBJ\\MAIN.OBJ,C:\\BIN\\MAIN.EXE;")),
                    "BIN/MAIN.EXE",
                ),
            ],
            &["OBJ/MAIN.OBJ", "BIN/MAIN.EXE"],
            &[],
        );
        let tools = resolved(
            "microsoft-masm",
            vec![
                installation("ml", "6.11", &ml, HostKind::Win32Console),
                installation("link", "5.31", &link, HostKind::DosReal),
            ],
            &dosbox,
        );

        let result = runner
            .run(&plan, &project_root, &tools, &CancellationToken::new(), TIMEOUT)
            .unwrap();

        assert_eq!(result.status, BuildStatus::Failed);
        assert_eq!(result.steps.len(), 1);
        assert_eq!(result.steps[0].exit_code, Some(1));
        runner.release(&result);
    }

    #[test]
    fn only_the_entry_and_its_modules_are_sources() {
        let mut plan = plan("borland-tasm", Vec::new(), &["obj/MAIN.obj"], &["inc/mac.inc"]);
        plan.project.sources = Sources {
            modules: strings(&["src/UTIL.ASM"]),
            ..Sources::entry_only("src/MAIN.ASM")
        };
        assert_eq!(
            staging::staged_files(&plan),
            ["src/MAIN.ASM", "src/UTIL.ASM", "inc/mac.inc"]
        );
    }
}
