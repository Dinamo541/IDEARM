//! Staging, batch protocol and session lifetime shared by every DOS-hosted runner.
//!
//! Every rule here comes from the Phase 0 findings recorded in ADR-002: only
//! ASCII staging copies are mounted, redirections never sit inside an IF (DOSBox
//! opens them before evaluating the condition), success is decided by explicit
//! exit codes because TLINK writes its executable even when it fails, and long
//! command lines move into response files.

use std::collections::{BTreeMap, HashMap};
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

use idearm_domain::CodedError;
use idearm_domain::build::{
    BuildPhase, BuildPlan, BuildStatus, CancellationToken, ProcessRequest, ToolInvocation, ToolResult,
};
use idearm_domain::execution::dosbox;
use idearm_domain::files::absolute_normalized;
use idearm_domain::files::text_decoding::{Charset, decode_as};
use idearm_domain::model::{HostKind, ResolvedToolchain};
use idearm_domain::port::ProcessExecutor;

use crate::dialect::DosBoxDialect;
use crate::dos_arguments::is_safe_83;
use crate::support::{Failure, copy_new, is_directory, is_regular_file, resolve, unique_directory, walk_files};

pub(crate) const MARKER: &str = ".idearm-session";

/// A DOS program only receives 126 characters of command tail.
pub(crate) const MAX_COMMAND: usize = 126;

/// One planned invocation together with its position in the plan, which names its log files.
#[derive(Debug, Clone)]
pub(crate) struct Step {
    pub(crate) index: usize,
    pub(crate) invocation: ToolInvocation,
}

pub(crate) fn steps(plan: &BuildPlan) -> Vec<Step> {
    plan.steps
        .iter()
        .cloned()
        .enumerate()
        .map(|(index, invocation)| Step { index, invocation })
        .collect()
}

/// Every project file the staged drive must hold: the planned sources and the files they INCLUDE.
pub(crate) fn staged_files(plan: &BuildPlan) -> Vec<String> {
    let mut files = vec![plan.project.sources.entry.clone()];
    files.extend(plan.project.sources.modules.iter().cloned());
    files.extend(plan.dependencies.iter().cloned());
    files
}

pub(crate) fn step_name(index: usize) -> String {
    format!("S{:03}", index + 1)
}

// ---------------------------------------------------------------- session lifetime

pub(crate) fn require_mountable(root: &Path) -> Result<(), CodedError> {
    let shown = root.display().to_string();
    if dosbox::is_mountable(&shown) {
        return Ok(());
    }
    Err(CodedError::new(
        "build.non-ascii-staging",
        format!("Choose a staging root with ASCII characters and no spaces: {shown}"),
    )
    .with_arguments([shown]))
}

pub(crate) fn create_session(staging_root: &Path, prefix: &str, project_root: &Path) -> Result<PathBuf, Failure> {
    if staging_root.starts_with(project_root) {
        let shown = staging_root.display().to_string();
        return Err(CodedError::new(
            "build.unsafe-staging",
            format!("Tool staging must be outside the project: {shown}"),
        )
        .with_arguments([shown])
        .into());
    }
    fs::create_dir_all(staging_root)?;
    reject_links(staging_root)?;
    let session = unique_directory(staging_root, prefix)?;
    fs::write(session.join(MARKER), "IDEARM DOS build session\n")?;
    fs::create_dir(session.join("C"))?;
    fs::create_dir(session.join("S"))?;
    fs::create_dir(session.join("T"))?;
    fs::create_dir_all(session.join("C").join("LOG"))?;
    if fs::canonicalize(&session)?.starts_with(fs::canonicalize(project_root)?) {
        return Err(CodedError::new("build.unsafe-staging", "Tool staging resolves inside the project.").into());
    }
    Ok(session)
}

pub(crate) fn delete_session(staging_root: &Path, session: &Path) -> io::Result<()> {
    let absolute = absolute_normalized(session);
    let owned = absolute.parent() == Some(staging_root)
        && fs::symlink_metadata(&absolute).is_ok_and(|metadata| !metadata.file_type().is_symlink())
        && is_regular_file(&absolute.join(MARKER));
    if !owned {
        return Err(io::Error::other(format!(
            "Refusing to delete an unowned DOS session: {}",
            absolute.display()
        )));
    }
    fs::remove_dir_all(&absolute)
}

/// Removes sessions abandoned by an earlier run that died before releasing them.
/// Failures are ignored, because a sweep must never stop a build.
pub(crate) fn sweep_stale_sessions(staging_root: &Path, max_age: Duration) {
    if !is_directory(staging_root) {
        return;
    }
    let Some(deadline) = SystemTime::now().checked_sub(max_age) else {
        return;
    };
    let Ok(entries) = fs::read_dir(staging_root) else {
        return;
    };
    for candidate in entries.flatten().map(|entry| entry.path()) {
        if !is_directory(&candidate) || !is_regular_file(&candidate.join(MARKER)) {
            continue;
        }
        let modified = fs::symlink_metadata(&candidate).and_then(|metadata| metadata.modified());
        if modified.is_ok_and(|modified| modified < deadline) {
            // A session still owned by another IDE instance stays untouched.
            let _ = delete_session(staging_root, &candidate);
        }
    }
}

// ---------------------------------------------------------------- staging contents

pub(crate) fn copy_sources(project_root: &Path, drive_s: &Path, logical_sources: &[String]) -> Result<(), Failure> {
    for logical in logical_sources {
        let source = resolve(project_root, logical);
        let staged = safe_output(drive_s, logical)?;
        if !source.starts_with(project_root) || !is_regular_file(&source) {
            return Err(CodedError::new(
                "build.source-not-found",
                format!("Project source is not a regular file: {logical}"),
            )
            .with_arguments([logical])
            .into());
        }
        reject_links(&source)?;
        if !fs::canonicalize(&source)?.starts_with(fs::canonicalize(project_root)?) {
            return Err(CodedError::new(
                "build.source-outside-project",
                format!("Source resolves outside the project: {logical}"),
            )
            .with_arguments([logical])
            .into());
        }
        create_parent(&staged)?;
        copy_new(&source, &staged)?;
    }
    Ok(())
}

/// Include directories travel with the sources so INCLUDE directives resolve inside the emulated drive.
pub(crate) fn copy_includes(project_root: &Path, drive_s: &Path, include_dirs: &[String]) -> Result<(), Failure> {
    for logical in include_dirs {
        let directory = resolve(project_root, logical);
        if !directory.starts_with(project_root) || !is_directory(&directory) {
            return Err(CodedError::new(
                "build.include-not-found",
                format!("Include directory is missing: {logical}"),
            )
            .with_arguments([logical])
            .into());
        }
        reject_links(&directory)?;
        let staged_root = safe_output(drive_s, logical)?;
        fs::create_dir_all(&staged_root)?;
        for file in walk_files(&directory)? {
            reject_links(&file)?;
            let relative = file.strip_prefix(&directory).map_err(io::Error::other)?;
            let staged = safe_output(&staged_root, &relative.to_string_lossy())?;
            if fs::symlink_metadata(&staged).is_ok() {
                // include = ["src"] is common: those sources are already staged from the same files.
                continue;
            }
            create_parent(&staged)?;
            copy_new(&file, &staged)?;
        }
    }
    Ok(())
}

/// Copies the DOS-hosted tools and their companions; host-executed tools are left
/// to the caller. Returns the program name on drive T: of each tool.
pub(crate) fn copy_dos_tools(
    toolchain: &ResolvedToolchain,
    drive_t: &Path,
) -> Result<BTreeMap<String, String>, Failure> {
    let mut executables = BTreeMap::new();
    let mut copied = HashMap::new();
    for tool in toolchain.tools.values() {
        if !matches!(tool.host_kind, HostKind::DosReal | HostKind::DosDpmi) {
            continue;
        }
        let name = tool
            .executable
            .file_name()
            .map(|name| name.to_string_lossy().to_uppercase())
            .unwrap_or_default();
        copy_tool_file(&tool.executable, &name, drive_t, &mut copied)?;
        executables.insert(tool.tool_id.clone(), name);
        for (companion, file) in &tool.companions {
            copy_tool_file(file, &companion.to_uppercase(), drive_t, &mut copied)?;
        }
    }
    Ok(executables)
}

fn copy_tool_file(
    file: &Path,
    name: &str,
    drive_t: &Path,
    copied: &mut HashMap<String, PathBuf>,
) -> Result<(), Failure> {
    if name.contains(['/', '\\']) {
        return Err(CodedError::new(
            "toolchain.invalid-companion",
            format!("Tool files need plain DOS names: {name}"),
        )
        .with_arguments([name])
        .into());
    }
    let target = safe_output(drive_t, name)?;
    if !is_regular_file(file) {
        let shown = file.display().to_string();
        return Err(CodedError::new(
            "toolchain.missing-file",
            format!("A registered tool file is missing: {shown}"),
        )
        .with_arguments([shown])
        .into());
    }
    if let Some(previous) = copied.get(name) {
        if fs::read(previous)? != fs::read(file)? {
            return Err(CodedError::new(
                "toolchain.companion-conflict",
                format!("Two tools require different copies of {name}"),
            )
            .with_arguments([name])
            .into());
        }
        return Ok(());
    }
    copied.insert(name.to_string(), file.to_path_buf());
    copy_new(file, &target)?;
    Ok(())
}

pub(crate) fn prepare_outputs(plan: &BuildPlan, drive_c: &Path) -> Result<(), Failure> {
    for output in &plan.outputs {
        create_parent(&safe_output(drive_c, output)?)?;
    }
    Ok(())
}

/// TLINK leaves an executable behind after reporting failure; such outputs must never reach publication.
pub(crate) fn discard_outputs(plan: &BuildPlan, drive_c: &Path) -> Result<(), Failure> {
    for artifact in &plan.outputs {
        match fs::remove_file(safe_output(drive_c, artifact)?) {
            Err(error) if error.kind() != io::ErrorKind::NotFound => return Err(error.into()),
            _ => {}
        }
    }
    Ok(())
}

/// Copies the artifacts out of the emulated drive under the exact names the plan spells.
///
/// DOS upper-cases every name it creates, but the project receives them as
/// planned, with lower-case extensions; a case-sensitive file system would not
/// even find them under the planned spelling. The copy lives in the session, so
/// `delete_session` removes it with everything else.
pub(crate) fn export_artifacts(plan: &BuildPlan, session: &Path) -> Result<PathBuf, Failure> {
    let export = session.join("out");
    fs::create_dir(&export)?;
    for artifact in &plan.outputs {
        let staged = safe_output(&session.join("C"), artifact)?;
        let target = resolve(&export, artifact);
        if !target.starts_with(&export) || target == export {
            return Err(CodedError::new("build.unsafe-path", "A build artifact escaped its export folder.").into());
        }
        create_parent(&target)?;
        copy_new(&staged, &target)?;
    }
    Ok(export)
}

// ---------------------------------------------------------------- DOS session

/// Runs the given DOS steps in one DOSBox session and appends their results.
///
/// Returns the session status, without validating the plan artifacts, which the caller owns.
#[allow(clippy::too_many_arguments)]
pub(crate) fn run_dos_session(
    processes: &dyn ProcessExecutor,
    session: &Path,
    dos_steps: &[Step],
    tools: &ResolvedToolchain,
    cancellation: &CancellationToken,
    timeout: Duration,
    log: &mut String,
    results: &mut Vec<ToolResult>,
) -> Result<BuildStatus, Failure> {
    let environment = tools.environment.as_ref().ok_or_else(|| {
        CodedError::new(
            "toolchain.not-found",
            "Register your own dosbox installation before building.",
        )
        .with_arguments([dosbox::AUTO])
    })?;
    let drive_c = session.join("C");
    let executables = copy_dos_tools(tools, &session.join("T"))?;
    write_batch(dos_steps, &drive_c, &executables, log)?;
    let dialect = DosBoxDialect::for_id(&environment.tool_id)?;
    if !dialect.read_only_mounts() {
        log.push_str(
            "Warning: this DOSBox build ignores read-only mounts; only disposable tool and source copies are exposed.\n",
        );
    }
    let configuration = write_configuration(session, dialect)?;
    let command = dialect.command(&environment.executable, &configuration);
    log.push_str(&format!("DOSBox: [{}]\n", command.join(", ")));
    let request = ProcessRequest::isolated(command, Some(session.to_path_buf()), timeout)?
        .with_environment(dialect.build_environment());
    let process = processes.run(&request, cancellation)?;
    if !process.output.trim().is_empty() {
        log.push_str(&process.output);
        log.push('\n');
    }
    results.extend(read_steps(dos_steps, &drive_c, log)?);
    if process.cancelled || cancellation.cancelled() {
        return Ok(BuildStatus::Cancelled);
    }
    if process.timed_out {
        return Ok(BuildStatus::TimedOut);
    }
    let sentinel = drive_c.join("LOG").join("DONE.TXT");
    let done = is_regular_file(&sentinel) && String::from_utf8_lossy(&fs::read(&sentinel)?).trim() == "DONE";
    if process.exit_code != 0 || !done {
        log.push_str("Build protocol failed: DOSBox did not finish with a valid completion sentinel.\n");
        return Ok(BuildStatus::Failed);
    }
    Ok(BuildStatus::Succeeded)
}

pub(crate) fn write_batch(
    steps: &[Step],
    drive_c: &Path,
    executables: &BTreeMap<String, String>,
    log: &mut String,
) -> Result<(), Failure> {
    let mut batch: Vec<String> = ["@echo off", "set PATH=T:\\", "set FAILED=0", "C:", "cd \\"]
        .map(String::from)
        .to_vec();
    for step in steps {
        let invocation = &step.invocation;
        let name = step_name(step.index);
        let executable = executables.get(&invocation.tool_id).ok_or_else(|| {
            CodedError::new(
                "toolchain.missing-tool",
                format!("No installation for build step {}", invocation.tool_id),
            )
            .with_arguments([&invocation.tool_id])
        })?;
        let mut arguments = invocation.arguments.clone();
        if let Some(response_file_name) = &invocation.response_file_name {
            let declared = format!("@C:\\{response_file_name}");
            // Files the IDE writes use lower-case extensions; DOS matches names case-insensitively.
            let response_file = format!("{}.rsp", name.to_lowercase());
            let actual = format!("@C:\\{response_file}");
            if !arguments.contains(&declared) {
                return Err(CodedError::new(
                    "build.invalid-response-file",
                    "The invocation does not reference its declared response file.",
                )
                .into());
            }
            for argument in &mut arguments {
                if *argument == declared {
                    argument.clone_from(&actual);
                }
            }
            let contents = invocation.response_file_contents.as_deref();
            require_safe_text(contents)?;
            let contents = contents.unwrap_or_default();
            fs::write(drive_c.join(&response_file), format!("{contents}\r\n"))?;
            log.push_str(&format!("{actual} = {contents}\n"));
        }
        let command = format!("T:\\{executable} {}", arguments.join(" "));
        require_safe_text(Some(&command))?;
        let redirected = format!("{command} > C:\\LOG\\{name}.LOG");
        if redirected.len() > MAX_COMMAND {
            return Err(CodedError::new(
                "build.command-too-long",
                format!("DOS commands longer than {MAX_COMMAND} characters require a response file."),
            )
            .with_arguments([MAX_COMMAND.to_string()])
            .into());
        }
        log.push_str(&command);
        log.push('\n');
        // Linking is pointless once a source failed, but every source is assembled so all errors surface at once.
        if invocation.phase == BuildPhase::Link {
            batch.push("if not \"%FAILED%\"==\"0\" goto end".to_string());
        }
        batch.push(redirected);
        batch.push("set RC=0".to_string());
        // An ascending ladder preserves the exact DOS status, including uncommon fatal codes.
        for level in 1..=255 {
            batch.push(format!("if errorlevel {level} set RC={level}"));
        }
        // DOSBox opens a redirection before evaluating IF, so one must never sit inside a condition (ADR-002).
        batch.push(format!("echo RC=%RC%>C:\\LOG\\{name}.RC"));
        batch.push("if not \"%RC%\"==\"0\" set FAILED=1".to_string());
    }
    batch.extend([":end", "echo DONE>C:\\LOG\\DONE.TXT", "exit"].map(String::from));
    fs::write(drive_c.join("build.bat"), batch.join("\r\n") + "\r\n")?;
    Ok(())
}

/// The build session's configuration. The last `[autoexec]` lines lock the
/// drives: after `config -securemode` no program can mount a host folder (S7),
/// and the build batch still runs.
pub(crate) fn write_configuration(session: &Path, dialect: DosBoxDialect) -> io::Result<PathBuf> {
    let mut lines: Vec<String> = [
        "[sdl]",
        "fullscreen=false",
        "[dosbox]",
        "memsize=16",
        "[cpu]",
        "core=auto",
        "cycles=max",
        "[mixer]",
        "nosound=true",
        "[serial]",
        "serial1=disabled",
        "serial2=disabled",
        "serial3=disabled",
        "serial4=disabled",
        "[ipx]",
        "ipx=false",
    ]
    .map(String::from)
    .to_vec();
    if dialect == DosBoxDialect::DosBoxX {
        lines.extend(
            [
                "[dos]",
                "lfn=true",
                "automount=false",
                "automountall=false",
                "automount drive directories=false",
                "dos clipboard device enable=false",
                "dos clipboard api=false",
                "[ne2000]",
                "ne2000=false",
                "[parallel]",
                "parallel1=disabled",
                "parallel2=disabled",
                "parallel3=disabled",
                "[printer]",
                "printer=false",
            ]
            .map(String::from),
        );
    }
    let read_only = if dialect.read_only_mounts() { " -ro" } else { "" };
    lines.extend([
        "[autoexec]".to_string(),
        format!("mount T \"{}\"{read_only}", session.join("T").display()),
        format!("mount S \"{}\"{read_only}", session.join("S").display()),
        format!("mount C \"{}\"", session.join("C").display()),
        "C:".to_string(),
        DosBoxDialect::SECURE_MODE.to_string(),
        "build.bat".to_string(),
    ]);
    let configuration = session.join("build.conf");
    fs::write(&configuration, lines.join("\r\n") + "\r\n")?;
    Ok(configuration)
}

/// The results of the steps that ran, up to the first one that did not.
pub(crate) fn read_steps(steps: &[Step], drive_c: &Path, log: &mut String) -> io::Result<Vec<ToolResult>> {
    let mut results = Vec::new();
    for step in steps {
        match read_step(step, drive_c, log)? {
            Some(result) => results.push(result),
            None => break,
        }
    }
    Ok(results)
}

/// `None` when the step never ran, for example a link skipped after a failed source.
fn read_step(step: &Step, drive_c: &Path, log: &mut String) -> io::Result<Option<ToolResult>> {
    let name = step_name(step.index);
    let log_file = drive_c.join("LOG").join(format!("{name}.LOG"));
    let exit_file = drive_c.join("LOG").join(format!("{name}.RC"));
    if fs::symlink_metadata(&log_file).is_err() && fs::symlink_metadata(&exit_file).is_err() {
        return Ok(None);
    }
    let text = if is_regular_file(&log_file) {
        decode_as(&fs::read(&log_file)?, Charset::Cp437).text
    } else {
        String::new()
    };
    let mut exit_code = None;
    if is_regular_file(&exit_file) {
        let content = String::from_utf8_lossy(&fs::read(&exit_file)?).trim().to_string();
        if let Some(digits) = content.strip_prefix("RC=")
            && (1..=3).contains(&digits.len())
            && digits.bytes().all(|digit| digit.is_ascii_digit())
        {
            exit_code = digits.parse::<i32>().ok().filter(|code| *code <= 255);
        }
    }
    let shown = exit_code.map_or_else(|| "null".to_string(), |code| code.to_string());
    log.push_str(&format!("[{name} exit={shown}]\n{text}\n"));
    Ok(Some(ToolResult {
        invocation: step.invocation.clone(),
        exit_code,
        output: text,
    }))
}

/// A build only succeeds when every planned step reported zero and every planned artifact exists.
pub(crate) fn validate_artifacts(
    plan: &BuildPlan,
    drive_c: &Path,
    steps: &[ToolResult],
    log: &mut String,
) -> Result<BuildStatus, Failure> {
    if steps.len() != plan.steps.len() || steps.iter().any(|step| step.exit_code != Some(0)) {
        log.push_str("Build failed: every required step must report an explicit zero exit code.\n");
        return Ok(BuildStatus::Failed);
    }
    for artifact in &plan.outputs {
        if !is_regular_file(&safe_output(drive_c, artifact)?) {
            log.push_str(&format!("Build failed: expected output is missing: {artifact}\n"));
            return Ok(BuildStatus::Failed);
        }
    }
    Ok(BuildStatus::Succeeded)
}

// ---------------------------------------------------------------- safety

/// The upper-case place of a logical path on a staged drive. Every segment must
/// be a safe 8.3 name, so the result can never leave `root`.
pub(crate) fn safe_output(root: &Path, logical: &str) -> Result<PathBuf, CodedError> {
    let mut result = root.to_path_buf();
    for part in logical.split(['/', '\\']) {
        if !is_safe_83(part) {
            return Err(CodedError::new(
                "build.invalid-dos-path",
                format!("DOS staging requires safe 8.3 path names: {logical}"),
            )
            .with_arguments([logical]));
        }
        result.push(part.to_ascii_uppercase());
    }
    Ok(result)
}

pub(crate) fn require_safe_text(text: Option<&str>) -> Result<(), CodedError> {
    let safe = text.is_some_and(|text| text.chars().all(|c| (' '..='~').contains(&c) && !"&|<>%\"".contains(c)));
    if safe {
        return Ok(());
    }
    Err(CodedError::new(
        "build.unsafe-command",
        "DOS commands and response files must contain safe ASCII arguments.",
    ))
}

/// Fails when the path or any folder above it is a link or a special file.
pub(crate) fn reject_links(file: &Path) -> Result<(), Failure> {
    for part in file.ancestors().filter(|part| !part.as_os_str().is_empty()) {
        let kind = fs::symlink_metadata(part)?.file_type();
        if kind.is_symlink() || !(kind.is_file() || kind.is_dir()) {
            let shown = part.display().to_string();
            return Err(CodedError::new(
                "build.linked-path",
                format!("DOS staging and source paths cannot pass through links: {shown}"),
            )
            .with_arguments([shown])
            .into());
        }
    }
    Ok(())
}

fn create_parent(path: &Path) -> io::Result<()> {
    match path.parent() {
        Some(parent) => fs::create_dir_all(parent),
        None => Ok(()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn strings(values: &[&str]) -> Vec<String> {
        values.iter().map(|value| value.to_string()).collect()
    }

    #[test]
    fn build_sessions_lock_the_drives_after_mounting_them() {
        let session = tempfile::tempdir().unwrap();
        for dialect in DosBoxDialect::ALL {
            let conf = fs::read_to_string(write_configuration(session.path(), dialect).unwrap()).unwrap();
            let last_mount = conf.rfind("mount C").unwrap();
            let secure = conf.find(DosBoxDialect::SECURE_MODE).unwrap();
            assert!(
                secure > last_mount && secure < conf.find("build.bat").unwrap(),
                "{dialect:?}: {conf}"
            );
            assert!(
                conf.contains("nosound=true"),
                "{dialect:?}: a build needs no sound device"
            );
        }
    }

    #[test]
    fn an_include_folder_may_be_the_source_folder() {
        let temp = tempfile::tempdir().unwrap();
        let project = temp.path().join("project");
        fs::create_dir_all(project.join("src")).unwrap();
        fs::write(project.join("src/main.asm"), "INCLUDE common.inc").unwrap();
        fs::write(project.join("src/common.inc"), "DOS_EXIT EQU 4Ch").unwrap();
        let drive_s = temp.path().join("staging").join("S");
        fs::create_dir_all(&drive_s).unwrap();

        copy_sources(&project, &drive_s, &strings(&["src/main.asm"])).unwrap();
        copy_includes(&project, &drive_s, &strings(&["src"])).unwrap();

        // DOS sees upper-case names inside the emulator; the staging copy follows that convention.
        assert!(drive_s.join("SRC").join("MAIN.ASM").is_file());
        assert_eq!(
            fs::read_to_string(drive_s.join("SRC").join("COMMON.INC")).unwrap(),
            "DOS_EXIT EQU 4Ch"
        );
    }

    /// A resolved INCLUDE is staged as one more source file, under the folder it has in the project, so the /i
    /// the assembler receives points at the same place the IDE resolved the file from.
    #[test]
    fn included_files_are_staged_under_their_own_project_folder() {
        let temp = tempfile::tempdir().unwrap();
        let project = temp.path().join("project");
        fs::create_dir_all(project.join("src")).unwrap();
        fs::create_dir_all(project.join("sprite")).unwrap();
        fs::write(project.join("src/main.asm"), "INCLUDE manzana.inc").unwrap();
        fs::write(project.join("sprite/manzana.inc"), "MANZANA DB 'x'").unwrap();
        let drive_s = temp.path().join("staging").join("S");
        fs::create_dir_all(&drive_s).unwrap();

        copy_sources(&project, &drive_s, &strings(&["src/main.asm", "sprite/manzana.inc"])).unwrap();

        assert!(drive_s.join("SRC").join("MAIN.ASM").is_file());
        assert_eq!(
            fs::read_to_string(drive_s.join("SPRITE").join("MANZANA.INC")).unwrap(),
            "MANZANA DB 'x'"
        );
    }

    #[test]
    fn a_missing_source_is_named() {
        let temp = tempfile::tempdir().unwrap();
        let project = temp.path().join("project");
        fs::create_dir_all(&project).unwrap();
        let failure = copy_sources(&project, &temp.path().join("S"), &strings(&["src/main.asm"])).unwrap_err();
        let Failure::Coded(failure) = failure else {
            panic!("{failure:?}")
        };
        assert_eq!(failure.code, "build.source-not-found");
        assert_eq!(failure.arguments, ["src/main.asm"]);
    }

    #[test]
    fn staged_paths_never_leave_their_drive() {
        let root = Path::new("drive");
        assert_eq!(
            safe_output(root, "obj/Main.obj").unwrap(),
            root.join("OBJ").join("MAIN.OBJ")
        );
        for unsafe_path in ["../x.asm", "a//b.asm", "", "long_file_name.asm", "C:/x.asm"] {
            assert_eq!(
                safe_output(root, unsafe_path).unwrap_err().code,
                "build.invalid-dos-path",
                "{unsafe_path}"
            );
        }
    }

    #[test]
    fn commands_with_shell_characters_or_line_breaks_are_rejected() {
        assert!(require_safe_text(Some("T:\\TASM.EXE @C:\\s001.rsp")).is_ok());
        for text in ["a & b", "a\r\nb", "a > b", "50%", "caf\u{e9}"] {
            assert_eq!(
                require_safe_text(Some(text)).unwrap_err().code,
                "build.unsafe-command",
                "{text:?}"
            );
        }
        assert!(require_safe_text(None).is_err());
    }

    #[test]
    fn only_sessions_this_ide_created_are_deleted() {
        let temp = tempfile::tempdir().unwrap();
        let root = absolute_normalized(&temp.path().join("staging"));
        let project = temp.path().join("project");
        fs::create_dir_all(&project).unwrap();
        let session = create_session(&root, "S", &project).unwrap();
        assert!(session.join("C").join("LOG").is_dir() && session.join(MARKER).is_file());

        let foreign = root.join("foreign");
        fs::create_dir(&foreign).unwrap();
        assert!(delete_session(&root, &foreign).is_err());
        assert!(foreign.is_dir());

        delete_session(&root, &session).unwrap();
        assert!(!session.exists());
    }

    #[test]
    fn staging_inside_the_project_is_rejected() {
        let temp = tempfile::tempdir().unwrap();
        let project = temp.path().join("project");
        fs::create_dir_all(&project).unwrap();
        let failure = create_session(&project.join("staging"), "S", &project).unwrap_err();
        let Failure::Coded(failure) = failure else {
            panic!("{failure:?}")
        };
        assert_eq!(failure.code, "build.unsafe-staging");
    }

    #[test]
    fn a_step_that_never_ran_ends_the_results() {
        let temp = tempfile::tempdir().unwrap();
        let log_folder = temp.path().join("LOG");
        fs::create_dir_all(&log_folder).unwrap();
        fs::write(log_folder.join("S001.LOG"), b"**Error** caf\x82\r\n").unwrap();
        fs::write(log_folder.join("S001.RC"), "RC=1\r\n").unwrap();
        fs::write(log_folder.join("S003.RC"), "RC=0\r\n").unwrap();
        let invocation = ToolInvocation {
            tool_id: "tasm".into(),
            phase: BuildPhase::Assemble,
            host_kind: HostKind::DosReal,
            arguments: vec![],
            response_file_name: None,
            response_file_contents: None,
            outputs: vec![],
        };
        let steps: Vec<Step> = (0..3)
            .map(|index| Step {
                index,
                invocation: invocation.clone(),
            })
            .collect();

        let mut log = String::new();
        let results = read_steps(&steps, temp.path(), &mut log).unwrap();

        assert_eq!(results.len(), 1);
        assert_eq!(results[0].exit_code, Some(1));
        // Tool output is CP437: 0x82 is e with an acute accent.
        assert!(results[0].output.contains("caf\u{e9}"), "{}", results[0].output);
        assert!(log.starts_with("[S001 exit=1]"));
    }
}
