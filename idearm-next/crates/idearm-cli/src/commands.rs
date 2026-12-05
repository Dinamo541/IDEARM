//! One function per command: read its arguments, run the use case, print the outcome.

use std::env;
use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, PoisonError};
use std::thread;
use std::time::Duration;

use idearm_application::{
    BuildEvent, BuildResult, CleanProject, CreateProject, FolderSetup, ImportProject, ImportRequest, ProjectOptions,
    RunEvent, RunEventSink,
};
use idearm_domain::build::{BuildStatus, CancellationToken};
use idearm_domain::diagnostic::{Diagnostic, Severity};
use idearm_domain::execution::{ExecutionSession, SessionState};
use idearm_domain::files::absolute_normalized;
use idearm_domain::info;
use idearm_domain::model::HostKind;
use idearm_domain::port::ToolRegistry;
use idearm_infrastructure::persistence::TomlProjectRepository;
use idearm_infrastructure::tools::DefaultToolRegistry;
use idearm_infrastructure::workspace::FileBuildWorkspace;

use crate::composition::Composition;
use crate::json::{self, JsonObject};
use crate::{Keyboard, Stream, print, println};

const PROJECT_FILE: &str = "idearm.toml";

/// A build that goes past this is assumed to be a tool waiting for input (ADR-002).
const DEFAULT_BUILD_TIMEOUT: Duration = Duration::from_secs(60);

/// Raises or lowers the build timeout without a rebuild, for a slow machine or a large project.
const BUILD_TIMEOUT_VARIABLE: &str = "IDEARM_BUILD_TIMEOUT_SECONDS";

/// What `build` and `run` read from their arguments. Unknown options are ignored.
struct BuildOptions {
    project: PathBuf,
    configuration: String,
    json: bool,
}

impl BuildOptions {
    fn parse(args: &[String]) -> Self {
        let mut options = Self {
            project: PathBuf::from("."),
            configuration: "debug".into(),
            json: false,
        };
        let mut index = 0;
        while index < args.len() {
            let arg = args[index].as_str();
            if arg == "--json" {
                options.json = true;
            } else if arg == "--config" && index + 1 < args.len() {
                index += 1;
                options.configuration = args[index].clone();
            } else if arg == "--release" {
                options.configuration = "release".into();
            } else if arg == "--debug" {
                options.configuration = "debug".into();
            } else if !arg.starts_with('-') {
                options.project = PathBuf::from(arg);
            }
            index += 1;
        }
        options
    }
}

pub fn build(args: &[String], out: &Stream, err: &Stream) -> i32 {
    let options = BuildOptions::parse(args);
    if let Some(problem) = missing_project_file(&options.project) {
        if options.json {
            let diagnostic = JsonObject::new()
                .text("severity", "ERROR")
                .text("message", &problem)
                .finish();
            let failed = JsonObject::new()
                .text("status", "FAILED")
                .raw("diagnostics", &json::array([diagnostic]));
            println(out, &failed.finish());
        } else {
            println(err, &format!("Error: {problem}"));
        }
        return 2;
    }

    let services = Composition::system();
    let builder = services
        .build_project(build_timeout())
        .expect("the build timeout is positive");
    let result = builder.execute(
        &options.project,
        &options.configuration,
        &CancellationToken::new(),
        &|event| {
            if let BuildEvent::Output(text) = event
                && !options.json
            {
                print(out, &text);
            }
        },
    );

    if options.json {
        println(out, &build_json(&result));
    } else {
        print_build_result(&result, out, err);
    }
    if result.succeeded() { 0 } else { 1 }
}

pub fn run(args: &[String], keyboard: Option<Keyboard>, out: &Stream, err: &Stream) -> i32 {
    let options = BuildOptions::parse(args);
    if let Some(problem) = missing_project_file(&options.project) {
        return fail_without_project(&problem, options.json, out, err);
    }

    let services = Composition::system();
    let builder = services
        .build_project(build_timeout())
        .expect("the build timeout is positive");
    let runner = services.run_project(&builder);

    let json = options.json;
    if !json {
        println(out, "[RUN] Preparing execution in isolated staging environment...");
    }
    let keyboard = Mutex::new(keyboard);
    let (program_out, program_err) = (Arc::clone(out), Arc::clone(err));
    let events: RunEventSink = Arc::new(move |event| match event {
        RunEvent::Started { environment, .. } if !json => {
            println(&program_out, &format!("[RUN] Launched {environment} session."));
        }
        // A program without a console window of its own (Linux) prints here and reads this terminal.
        RunEvent::ProgramOutput(text) => print(if json { &program_err } else { &program_out }, &text),
        RunEvent::SessionAttached(session) => {
            if let Some(keyboard) = keyboard.lock().unwrap_or_else(PoisonError::into_inner).take() {
                forward_keyboard(keyboard, session);
            }
        }
        _ => {}
    });
    let result = runner.execute(
        &options.project,
        &options.configuration,
        None,
        &CancellationToken::new(),
        &events,
    );

    let exited = if result.state == SessionState::Exited {
        result.exit_info.as_ref()
    } else {
        None
    };
    if json {
        let exit = result.exit_info.as_ref();
        let status = JsonObject::new()
            .text("status", session_state_name(result.state))
            .number("exitCode", exit.map_or(-1, |exit| exit.exit_code))
            .number("durationMs", exit.map_or(0, |exit| exit.duration.as_millis()))
            .finish();
        println(out, &status);
    } else if let Some(exit) = exited {
        let (code, millis) = (exit.exit_code, exit.duration.as_millis());
        println(
            out,
            &format!("[RUN] Program finished with exit code {code} after {millis} ms."),
        );
    } else {
        println(err, &format!("[RUN] Execution failed: {}", result.output));
        for diagnostic in &result.diagnostics {
            println(err, &format!("  {}", diagnostic.message));
        }
    }
    if exited.is_some_and(|exit| exit.exit_code == 0) {
        0
    } else {
        1
    }
}

pub fn dist(args: &[String], out: &Stream, err: &Stream) -> i32 {
    let (project, json) = project_and_json(args);
    if let Some(problem) = missing_project_file(&project) {
        return fail_without_project(&problem, json, out, err);
    }

    let services = Composition::system();
    let builder = services
        .build_project(build_timeout())
        .expect("the build timeout is positive");
    let result = match services
        .package_project(&builder)
        .execute(&project, &CancellationToken::new())
    {
        Ok(result) => result,
        Err(failure) => {
            if json {
                println(out, &json_error(&failure.message));
            } else {
                println(err, &format!("[DIST] Packaging failed: {}", failure.message));
            }
            return 1;
        }
    };

    if json {
        let packaged = JsonObject::new()
            .text("status", "PACKAGED")
            .text("distDir", &result.dist_directory.to_string_lossy())
            .text("executable", &result.main_executable.to_string_lossy())
            .number("files", result.packaged_files.len())
            .finish();
        println(out, &packaged);
        return 0;
    }
    println(out, "[DIST] Distribution packaged successfully!");
    println(
        out,
        &format!(
            "  Output directory: {}",
            absolute_normalized(&result.dist_directory).display()
        ),
    );
    println(
        out,
        &format!("  Executable:       {}", file_name(&result.main_executable)),
    );
    // Native programs start by themselves; only DOS distributions have a launcher script.
    if let Some(launcher) = &result.launcher_script {
        println(out, &format!("  Launcher:         {}", file_name(launcher)));
    }
    println(out, &format!("  Files ({}):", result.packaged_files.len()));
    for file in &result.packaged_files {
        println(out, &format!("    - {}", file_name(file)));
    }
    if !result.warnings.is_empty() {
        println(out, "  Warnings:");
        for warning in &result.warnings {
            println(out, &format!("    ! {warning}"));
        }
    }
    0
}

pub fn clean(args: &[String], out: &Stream, err: &Stream) -> i32 {
    let (project, json) = project_and_json(args);
    let workspace = FileBuildWorkspace::new();
    if let Err(failure) = CleanProject::new(&workspace).execute(&project) {
        if json {
            println(out, &json_error(&failure.message));
        } else {
            println(err, &format!("Clean failed: {}", failure.message));
        }
        return 1;
    }
    if json {
        let cleaned = JsonObject::new()
            .text("status", "CLEANED")
            .text("project", &project.to_string_lossy())
            .finish();
        println(out, &cleaned);
    } else {
        println(
            out,
            &format!(
                "Successfully cleaned project at: {}",
                absolute_normalized(&project).display()
            ),
        );
    }
    0
}

pub fn import(args: &[String], out: &Stream, err: &Stream) -> i32 {
    let mut request = ImportRequest::new(".");
    let mut json = false;
    let mut index = 0;
    while index < args.len() {
        let arg = args[index].as_str();
        if arg == "--json" {
            json = true;
        } else if arg == "--toolchain" && index + 1 < args.len() {
            index += 1;
            request.preferred_toolchain = Some(args[index].clone());
        } else if !arg.starts_with('-') {
            request.directory = PathBuf::from(arg);
        }
        index += 1;
    }

    let repository = TomlProjectRepository::new();
    let services = Composition::system();
    let project = match ImportProject::new(&repository, services.toolchains()).execute(&request) {
        Ok(project) => project,
        Err(failure) => {
            if json {
                println(out, &json_error(&failure.message));
            } else {
                println(err, &format!("Import failed: {}", failure.message));
            }
            return 1;
        }
    };

    if json {
        let imported = JsonObject::new()
            .text("status", "IMPORTED")
            .text("project", &project.info.name)
            .text("toolchain", &project.toolchain.id)
            .finish();
        println(out, &imported);
        return 0;
    }
    println(out, &format!("Successfully imported project: {}", project.info.name));
    println(
        out,
        &format!("  Directory:  {}", absolute_normalized(&request.directory).display()),
    );
    println(out, &format!("  Entry:      {}", project.sources.entry));
    if !project.sources.modules.is_empty() {
        println(out, &format!("  Modules:    {}", bracketed(&project.sources.modules)));
    }
    println(
        out,
        &format!("  Toolchain:  {} {}", project.toolchain.id, project.toolchain.version),
    );
    0
}

pub fn new(args: &[String], out: &Stream, err: &Stream) -> i32 {
    let mut folder: Option<PathBuf> = None;
    let mut name: Option<String> = None;
    let mut options = ProjectOptions::default();
    let mut json = false;
    let mut index = 0;
    while index < args.len() {
        let arg = args[index].as_str();
        let value = args.get(index + 1);
        let option = match arg {
            "--name" => Some(&mut name),
            "--target" => Some(&mut options.target_profile),
            "--cpu" => Some(&mut options.cpu),
            "--toolchain" => Some(&mut options.toolchain_id),
            "--toolchain-version" => Some(&mut options.toolchain_version),
            "--debug" => Some(&mut options.debug_backend),
            _ => None,
        };
        if arg == "--json" {
            json = true;
        } else if let (Some(option), Some(value)) = (option, value) {
            *option = Some(value.clone());
            index += 1;
        } else if !arg.starts_with('-') && folder.is_none() {
            folder = Some(PathBuf::from(arg));
        }
        index += 1;
    }

    let Some(folder) = folder else {
        if json {
            println(out, &json_error("Project folder must be specified"));
        } else {
            println(
                err,
                "Error: Project folder must be specified. Usage: idearm new <folder> [options]",
            );
        }
        return 2;
    };

    let repository = TomlProjectRepository::new();
    let create = CreateProject::new(&repository);
    let project = match create.create_in_directory(&folder, name.as_deref(), &options, &FolderSetup::everything()) {
        Ok(project) => project.expect("the description is among everything"),
        Err(failure) => {
            if json {
                println(out, &json_error(&failure.message));
            } else {
                println(err, &format!("Error: {}", failure.message));
            }
            return 1;
        }
    };

    let root = absolute_normalized(&folder);
    if json {
        let created = JsonObject::new()
            .text("status", "CREATED")
            .text("project", &project.info.name)
            .text("directory", &root.to_string_lossy())
            .text("target", &project.target.profile)
            .text("cpu", &project.target.cpu)
            .text("toolchain", &project.toolchain.id)
            .text("toolchainVersion", &project.toolchain.version)
            .text("debugBackend", &project.debug.backend)
            .finish();
        println(out, &created);
        return 0;
    }
    println(out, &format!("Successfully created project: {}", project.info.name));
    println(out, &format!("  Directory:  {}", root.display()));
    println(
        out,
        &format!("  Target:     {} ({})", project.target.profile, project.target.cpu),
    );
    println(
        out,
        &format!("  Toolchain:  {} {}", project.toolchain.id, project.toolchain.version),
    );
    println(out, &format!("  Debugger:   {}", project.debug.backend));
    0
}

/// Registers the tools in a folder the user names, such as their own copy of TASM or MASM.
pub fn tools_add(folder: &str, out: &Stream, err: &Stream) -> i32 {
    let folder = Path::new(folder);
    match DefaultToolRegistry::system().register_folder(folder) {
        Ok(added) if added.is_empty() => {
            println(
                err,
                &format!("No known tools were found in {}", absolute_normalized(folder).display()),
            );
            1
        }
        Ok(added) => {
            for tool in added {
                println(
                    out,
                    &format!(
                        "Registered {} {}: {}",
                        tool.tool_id,
                        tool.version,
                        tool.executable.display()
                    ),
                );
            }
            0
        }
        Err(failure) => {
            println(err, &format!("Error: {}", failure.message));
            1
        }
    }
}

pub fn doctor(out: &Stream) -> i32 {
    println(out, &format!("{} Tool Doctor", info::NAME));
    println(out, "====================");
    let tools = DefaultToolRegistry::system().all();
    if tools.is_empty() {
        println(out, "No external tools detected.");
        println(out, "Register your own tools with: idearm tools add <folder>");
        return 1;
    }

    for (role, tool) in &tools {
        let version = if tool.version == "unknown" {
            "(version unknown)".to_string()
        } else {
            format!("v{}", tool.version)
        };
        let host = host_kind_name(tool.host_kind);
        println(
            out,
            &format!("[{}] {} {version} ({host})", role.to_uppercase(), tool.tool_id),
        );
        println(out, &format!("  Path: {}", tool.executable.display()));
        if !tool.companions.is_empty() {
            let roles: Vec<String> = tool.companions.keys().cloned().collect();
            println(out, &format!("  Companions: {}", bracketed(&roles)));
        }
        if let Some(sha256) = &tool.sha256 {
            println(out, &format!("  SHA-256: {sha256}"));
        }
    }
    0
}

/// Lines typed in this terminal go to the program, until it ends.
fn forward_keyboard(keyboard: Keyboard, session: Arc<dyn ExecutionSession>) {
    // Without the thread the program simply gets no input, as when there is no terminal to read from.
    let _ = thread::Builder::new()
        .name("idearm-cli-keyboard".into())
        .spawn(move || {
            let mut lines = BufReader::new(keyboard).lines();
            while session.wait_exit(Duration::ZERO).is_none() {
                let Some(Ok(line)) = lines.next() else { break };
                session.send_input(&format!("{line}\n"));
            }
        });
}

/// How long one build may take before its session is killed.
fn build_timeout() -> Duration {
    env::var(BUILD_TIMEOUT_VARIABLE)
        .ok()
        .and_then(|configured| configured.trim().parse::<u64>().ok())
        .filter(|seconds| *seconds > 0)
        .map_or(DEFAULT_BUILD_TIMEOUT, Duration::from_secs)
}

/// The project folder and whether `--json` was asked for, which is all `dist` and `clean` read.
fn project_and_json(args: &[String]) -> (PathBuf, bool) {
    let mut project = PathBuf::from(".");
    let mut json = false;
    for arg in args {
        if arg == "--json" {
            json = true;
        } else if !arg.starts_with('-') {
            project = PathBuf::from(arg);
        }
    }
    (project, json)
}

/// The complaint about a folder that holds no project, or `None` when it holds one.
fn missing_project_file(project: &Path) -> Option<String> {
    if project.join(PROJECT_FILE).exists() {
        return None;
    }
    Some(format!(
        "No {PROJECT_FILE} found at {}",
        absolute_normalized(project).display()
    ))
}

fn fail_without_project(problem: &str, json: bool, out: &Stream, err: &Stream) -> i32 {
    if json {
        println(out, &json_error(problem));
    } else {
        println(err, &format!("Error: {problem}"));
    }
    2
}

fn print_build_result(result: &BuildResult, out: &Stream, err: &Stream) {
    println(out, "");
    if result.succeeded() {
        println(out, &format!("BUILD SUCCEEDED [{}]", result.configuration));
        for artifact in &result.artifacts {
            println(out, &format!("  -> {}", artifact.display()));
        }
    } else {
        println(
            err,
            &format!("BUILD {} [{}]", build_status_name(result.status), result.configuration),
        );
    }

    if result.diagnostics.is_empty() {
        return;
    }
    println(out, "");
    println(out, &format!("Problems ({}):", result.diagnostics.len()));
    for diagnostic in &result.diagnostics {
        let (prefix, target) = match diagnostic.severity {
            Severity::Error | Severity::Fatal => ("[ERROR]", err),
            Severity::Warning => ("[WARN]", out),
            Severity::Info => ("[INFO]", out),
        };
        println(
            target,
            &format!("  {prefix} {}: {}", describe(diagnostic), diagnostic.message),
        );
    }
}

/// Editors and humans both read file:line:column.
fn describe(diagnostic: &Diagnostic) -> String {
    let Some(location) = &diagnostic.location else {
        return diagnostic.tool.clone();
    };
    let mut text = location.path.clone();
    if let Some(line) = location.line {
        text.push_str(&format!(":{line}"));
        if let Some(column) = location.column {
            text.push_str(&format!(":{column}"));
        }
    }
    text
}

fn build_json(result: &BuildResult) -> String {
    let artifacts = result
        .artifacts
        .iter()
        .map(|artifact| json::quoted(&artifact.to_string_lossy()));
    let diagnostics = result.diagnostics.iter().map(|diagnostic| {
        let mut node = JsonObject::new()
            .text("severity", severity_name(diagnostic.severity))
            .text("message", &diagnostic.message)
            .text("tool", &diagnostic.tool);
        if let Some(location) = &diagnostic.location {
            node = node.text("file", &location.path);
            if let Some(line) = location.line {
                node = node.number("line", line);
            }
        }
        node.finish()
    });
    JsonObject::new()
        .text("status", build_status_name(result.status))
        .text("configuration", &result.configuration)
        .raw("artifacts", &json::array(artifacts))
        .raw("diagnostics", &json::array(diagnostics))
        .finish()
}

fn json_error(error: &str) -> String {
    JsonObject::new().text("status", "FAILED").text("error", error).finish()
}

fn file_name(path: &Path) -> String {
    path.file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_default()
}

/// A list as `[first, second]`.
fn bracketed(items: &[String]) -> String {
    format!("[{}]", items.join(", "))
}

// The names below are part of the output format scripts read, so they are spelled out here.

fn build_status_name(status: BuildStatus) -> &'static str {
    match status {
        BuildStatus::Succeeded => "SUCCEEDED",
        BuildStatus::Failed => "FAILED",
        BuildStatus::Cancelled => "CANCELLED",
        BuildStatus::TimedOut => "TIMED_OUT",
    }
}

fn session_state_name(state: SessionState) -> &'static str {
    match state {
        SessionState::Starting => "STARTING",
        SessionState::Running => "RUNNING",
        SessionState::Exited => "EXITED",
        SessionState::Stopped => "STOPPED",
        SessionState::Failed => "FAILED",
    }
}

fn severity_name(severity: Severity) -> &'static str {
    match severity {
        Severity::Info => "INFO",
        Severity::Warning => "WARNING",
        Severity::Error => "ERROR",
        Severity::Fatal => "FATAL",
    }
}

fn host_kind_name(host: HostKind) -> &'static str {
    match host {
        HostKind::DosReal => "DOS_REAL",
        HostKind::DosDpmi => "DOS_DPMI",
        HostKind::Win32Console => "WIN32_CONSOLE",
        HostKind::Win64 => "WIN64",
        HostKind::LinuxElf => "LINUX_ELF",
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use idearm_domain::diagnostic::Location;

    fn args(values: &[&str]) -> Vec<String> {
        values.iter().map(|value| value.to_string()).collect()
    }

    #[test]
    fn a_build_reads_its_folder_configuration_and_format() {
        let options = BuildOptions::parse(&args(&["--json", "app", "--config", "fast", "--unknown"]));
        assert_eq!(
            (options.project, options.configuration.as_str(), options.json),
            ("app".into(), "fast", true)
        );

        let defaults = BuildOptions::parse(&[]);
        assert_eq!(
            (defaults.project, defaults.configuration.as_str(), defaults.json),
            (".".into(), "debug", false)
        );

        // The last of the configuration options wins, and `--config` without a name is ignored.
        assert_eq!(
            BuildOptions::parse(&args(&["--release", "--debug"])).configuration,
            "debug"
        );
        assert_eq!(
            BuildOptions::parse(&args(&["--release", "--config"])).configuration,
            "release"
        );
    }

    #[test]
    fn a_problem_is_located_by_file_line_and_column_or_by_its_tool() {
        let problem = |location| Diagnostic::new(Severity::Error, "code", "message", location, "tasm", "");
        assert_eq!(describe(&problem(None)), "tasm");
        assert_eq!(
            describe(&problem(Some(Location::new("src/main.asm", None, Some(3))))),
            "src/main.asm"
        );
        assert_eq!(
            describe(&problem(Some(Location::new("src/main.asm", Some(7), None)))),
            "src/main.asm:7"
        );
        assert_eq!(
            describe(&problem(Some(Location::new("src/main.asm", Some(7), Some(3))))),
            "src/main.asm:7:3"
        );
    }

    #[test]
    fn a_build_result_as_json_lists_artifacts_and_located_problems() {
        let located = Some(Location::new("a.asm", Some(2), Some(1)));
        let result = BuildResult {
            status: BuildStatus::TimedOut,
            configuration: "release".into(),
            diagnostics: vec![
                Diagnostic::new(Severity::Fatal, "code", "Too slow", None, "idearm", ""),
                Diagnostic::new(Severity::Warning, "code", "Odd", located, "tasm", ""),
            ],
            artifacts: vec![PathBuf::from("main.exe")],
            output: String::new(),
        };
        assert_eq!(
            build_json(&result),
            concat!(
                r#"{"status":"TIMED_OUT","configuration":"release","artifacts":["main.exe"],"diagnostics":["#,
                r#"{"severity":"FATAL","message":"Too slow","tool":"idearm"},"#,
                r#"{"severity":"WARNING","message":"Odd","tool":"tasm","file":"a.asm","line":2}]}"#,
            )
        );
    }
}
