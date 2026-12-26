//! Runs native 32-bit and 64-bit console programs.
//!
//! On Windows the program opens in its own console window, as a DOS program opens
//! in DOSBox: the IDE has no console to share, so without one a program's output
//! would simply vanish and it could not read the keyboard. A small generated
//! batch runs it, reports its exit code and, when asked, waits for a key before
//! the window closes. Elsewhere the program has no window: its output and
//! keyboard go through the IDE. Either way the whole process tree is owned, so
//! Stop, or the IDE closing, ends it.
//!
//! The program runs from a copy of its folder in the staging area, with the
//! declared resources next to it, so a run never writes into the project.

use std::collections::HashSet;
use std::env;
use std::fs;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use idearm_domain::CodedError;
use idearm_domain::build::ProcessRequest;
use idearm_domain::execution::{EnvCapability, ExecutionSession, ExitInfo, IsolationLevel, LaunchSpec, SessionState};
use idearm_domain::files::absolute_normalized;
use idearm_domain::model::TargetProfile;
use idearm_domain::port::{ExecutionEnvironmentProvider, LaunchedProcess, ProcessLauncher};

use super::launcher::JobProcessLauncher;
use super::text::Utf8Chunks;
use crate::failure::{Failure, reason};

/// A run has no deadline; the user stops it.
const NO_TIMEOUT: Duration = Duration::from_secs(365 * 24 * 60 * 60);
const MARKER: &str = ".idearm-native-run";
const EXIT_SENTINEL: &str = "exitcode.txt";
/// How long the end of a program waits for the rest of its output to be delivered.
const PUMP_TIMEOUT: Duration = Duration::from_secs(2);
const POLL: Duration = Duration::from_millis(20);

pub struct HostExecutionEnvironmentProvider {
    launcher: Box<dyn ProcessLauncher>,
}

impl Default for HostExecutionEnvironmentProvider {
    fn default() -> Self {
        Self::new()
    }
}

impl HostExecutionEnvironmentProvider {
    pub fn new() -> Self {
        Self::with(Box::new(JobProcessLauncher::new()))
    }

    pub fn with(launcher: Box<dyn ProcessLauncher>) -> Self {
        Self { launcher }
    }

    fn start(
        &self,
        spec: &LaunchSpec,
        executable: &Path,
        project_root: &Path,
        staging_root: &Path,
        created: &mut Option<PathBuf>,
    ) -> Result<HostExecutionSession, Failure> {
        fs::create_dir_all(staging_root)?;
        let session = tempfile::Builder::new()
            .prefix("native-run-")
            .tempdir_in(staging_root)?
            .keep();
        *created = Some(session.clone());
        fs::write(session.join(MARKER), "IDEARM native run\n")?;
        let folder = session.join("app");
        fs::create_dir_all(&folder)?;
        let name = executable
            .file_name()
            .ok_or_else(|| reason("The executable has no name."))?;
        let program = folder.join(name);
        fs::copy(executable, &program)?;
        copy_resources(project_root, &folder, &spec.resources)?;

        let command = if cfg!(windows) {
            console_window(&session, &program, spec)?
        } else {
            direct(&program, spec)
        };
        let started = Instant::now();
        let request = ProcessRequest::isolated(command, Some(folder), NO_TIMEOUT)
            .map_err(|invalid| CodedError::new("process.request.invalid", invalid.0))?;
        // Outside Windows the program has no console window: its output and keyboard go through the IDE.
        let request = if cfg!(windows) {
            request
        } else {
            request.as_interactive()
        };
        Ok(HostExecutionSession::new(
            self.launcher.start(&request)?,
            Some(session),
            started,
        ))
    }
}

impl ExecutionEnvironmentProvider for HostExecutionEnvironmentProvider {
    fn id(&self) -> &str {
        "host"
    }

    fn isolation(&self) -> IsolationLevel {
        IsolationLevel::Native
    }

    fn capabilities(&self) -> HashSet<EnvCapability> {
        HashSet::from([EnvCapability::Window])
    }

    fn supports(&self, profile: &TargetProfile) -> bool {
        runs_on_this_machine(profile)
    }

    fn launch(&self, spec: LaunchSpec) -> Result<Arc<dyn ExecutionSession>, CodedError> {
        let executable = absolute_normalized(&spec.executable);
        if !executable.is_file() {
            let executable = executable.display().to_string();
            return Err(
                CodedError::new("run.executable.missing", format!("Executable not found: {executable}"))
                    .with_arguments([executable]),
            );
        }
        let project_root = absolute_normalized(&spec.project_root);
        let staging_root = absolute_normalized(&spec.staging_directory);
        if staging_root.starts_with(&project_root) {
            let staging_root = staging_root.display().to_string();
            return Err(CodedError::new(
                "execution.staging.insideProject",
                format!("Execution staging directory must be outside the project root: {staging_root}"),
            )
            .with_arguments([staging_root]));
        }

        let mut created = None;
        match self.start(&spec, &executable, &project_root, &staging_root, &mut created) {
            Ok(session) => Ok(Arc::new(session)),
            Err(failure) => {
                if let Some(session) = created {
                    delete_session(&session);
                }
                Err(failure.coded_or(|cause| {
                    CodedError::new(
                        "execution.launch.failed",
                        format!("Failed to start the program: {cause}"),
                    )
                    .with_arguments([cause.to_string()])
                }))
            }
        }
    }
}

/// Whether a 32-bit or 64-bit program for this target runs on the machine the IDE
/// runs on: Windows programs on Windows, Linux programs elsewhere.
pub(crate) fn runs_on_this_machine(profile: &TargetProfile) -> bool {
    let platform = if cfg!(windows) { "Windows" } else { "Linux" };
    matches!(profile.code_mode, 32 | 64) && profile.platform.eq_ignore_ascii_case(platform)
}

/// `cmd /c start "" /wait cmd /c run.cmd`: start opens a new console window and
/// /wait returns when it closes; the batch leaves the program's exit code in the
/// sentinel file.
fn console_window(session: &Path, program: &Path, spec: &LaunchSpec) -> Result<Vec<String>, Failure> {
    let name = program
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_default();
    let mut call = format!("\"{}\"", program.display());
    for argument in &spec.args {
        call.push(' ');
        call.push_str(safe(argument)?);
    }
    let mut lines = vec![
        "@echo off".to_string(),
        // The batch is UTF-8, so a program or folder name with accents still resolves.
        "chcp 65001 > nul".to_string(),
        format!("title {}", safe(&name)?),
        call,
        "set IDEARM_EXIT=%ERRORLEVEL%".to_string(),
        // start does not pass the exit code on, so it is left in a file; the redirection comes first
        // because "echo 5>file" would redirect stream 5 instead.
        format!(">\"%~dp0{EXIT_SENTINEL}\" echo %IDEARM_EXIT%"),
    ];
    if spec.keep_open {
        lines.push("echo.".to_string());
        let finished = "echo Program finished with exit code %IDEARM_EXIT%. Press any key to close this window.";
        lines.push(finished.to_string());
        lines.push("pause > nul".to_string());
    }
    lines.push("exit /b %IDEARM_EXIT%".to_string());
    let batch = session.join("run.cmd");
    fs::write(&batch, lines.join("\r\n") + "\r\n")?;

    let system_root = env::var("SystemRoot").unwrap_or_else(|_| "C:\\Windows".into());
    let shell = Path::new(&system_root)
        .join("System32")
        .join("cmd.exe")
        .to_string_lossy()
        .into_owned();
    // The empty title is passed as "", which start needs so it does not take the program for a title.
    let batch = batch.to_string_lossy().into_owned();
    Ok(vec![
        shell.clone(),
        "/c".into(),
        "start".into(),
        String::new(),
        "/wait".into(),
        shell,
        "/c".into(),
        batch,
    ])
}

fn direct(program: &Path, spec: &LaunchSpec) -> Vec<String> {
    let mut command = vec![program.to_string_lossy().into_owned()];
    command.extend(spec.args.iter().cloned());
    command
}

/// Batch metacharacters would turn an argument into a command; they are refused instead.
fn safe(text: &str) -> Result<&str, CodedError> {
    if text.chars().any(|c| c < ' ' || "&|<>^%\"".contains(c)) {
        return Err(CodedError::new(
            "run.argument.unsafe",
            format!("Program arguments cannot contain & | < > ^ % or quotes: {text}"),
        )
        .with_arguments([text]));
    }
    Ok(text)
}

fn copy_resources(project_root: &Path, folder: &Path, resources: &[PathBuf]) -> Result<(), Failure> {
    for resource in resources {
        let absolute = absolute_normalized(resource);
        let Ok(relative) = absolute.strip_prefix(project_root) else {
            let resource = resource.display().to_string();
            return Err(CodedError::new(
                "run.resource.traversal",
                format!("Runtime resources must live inside the project: {resource}"),
            )
            .with_arguments([resource])
            .into());
        };
        copy_tree(&absolute, &folder.join(relative))?;
    }
    Ok(())
}

/// Copies a file, or the regular files of a folder tree; links are neither followed nor copied.
fn copy_tree(source: &Path, destination: &Path) -> std::io::Result<()> {
    let kind = fs::symlink_metadata(source)?.file_type();
    if kind.is_dir() {
        for entry in fs::read_dir(source)? {
            let entry = entry?;
            copy_tree(&entry.path(), &destination.join(entry.file_name()))?;
        }
    } else if kind.is_file() {
        if let Some(parent) = destination.parent() {
            fs::create_dir_all(parent)?;
        }
        fs::copy(source, destination)?;
    }
    Ok(())
}

/// Deletes a run folder this provider created, identified by its marker.
fn delete_session(session: &Path) {
    if fs::symlink_metadata(session.join(MARKER)).is_ok_and(|metadata| metadata.is_file()) {
        // Windows may still hold a handle; what is left stays harmless in the staging area.
        let _ = fs::remove_dir_all(session);
    }
}

type Listener = Box<dyn Fn(String) + Send + Sync>;

#[derive(Default)]
struct ProgramOutput {
    listeners: Vec<Listener>,
    /// Output written before anyone listened, delivered to the first listener.
    early: String,
}

fn locked<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
}

/// A native program run: it reports how the program ended and removes the staging copy afterwards.
///
/// On Windows the program has a console window of its own. Elsewhere the launcher
/// keeps its pipes, and this session passes the program's output to the IDE and
/// the IDE's keyboard to the program.
pub struct HostExecutionSession {
    process: Mutex<Option<Box<dyn LaunchedProcess>>>,
    input: Mutex<Option<Box<dyn Write + Send>>>,
    session: Option<PathBuf>,
    started: Instant,
    stopped: AtomicBool,
    released: AtomicBool,
    exit: Mutex<Option<ExitInfo>>,
    output: Arc<Mutex<ProgramOutput>>,
    pump: Option<JoinHandle<()>>,
}

impl HostExecutionSession {
    /// Wraps a started process; `session` is the staging folder to remove when the run is closed.
    pub fn new(mut process: Box<dyn LaunchedProcess>, session: Option<PathBuf>, started: Instant) -> Self {
        let output = Arc::new(Mutex::new(ProgramOutput::default()));
        let pump = process.take_output().map(|stream| {
            let output = Arc::clone(&output);
            thread::spawn(move || pump(stream, &output))
        });
        Self {
            input: Mutex::new(process.take_input()),
            process: Mutex::new(Some(process)),
            session,
            started,
            stopped: AtomicBool::new(false),
            released: AtomicBool::new(false),
            exit: Mutex::new(None),
            output,
            pump,
        }
    }

    fn alive(&self) -> bool {
        locked(&self.process).as_ref().is_some_and(|process| process.alive())
    }

    /// Records how the program ended, once; a stop that came first is what stays.
    fn finish(&self, exit: ExitInfo) {
        locked(&self.exit).get_or_insert(exit);
    }

    /// The code the generated batch recorded; a program started directly has none.
    fn recorded_exit_code(&self) -> Option<i32> {
        let sentinel = self.session.as_ref()?.join(EXIT_SENTINEL);
        fs::read_to_string(sentinel).ok()?.trim().parse().ok()
    }
}

fn pump(mut stream: Box<dyn Read + Send>, output: &Mutex<ProgramOutput>) {
    let mut decoder = Utf8Chunks::default();
    let mut buffer = [0u8; 1024];
    // The pipe closes when the program ends or is stopped.
    while let Ok(count @ 1..) = stream.read(&mut buffer) {
        deliver(output, decoder.push(&buffer[..count]));
    }
    deliver(output, decoder.finish());
}

fn deliver(output: &Mutex<ProgramOutput>, text: String) {
    if text.is_empty() {
        return;
    }
    let mut output = locked(output);
    if output.listeners.is_empty() {
        output.early.push_str(&text);
        return;
    }
    for listener in &output.listeners {
        listener(text.clone());
    }
}

impl ExecutionSession for HostExecutionSession {
    fn state(&self) -> SessionState {
        if self.stopped.load(Ordering::SeqCst) {
            SessionState::Stopped
        } else if self.alive() {
            SessionState::Running
        } else {
            SessionState::Exited
        }
    }

    fn wait_exit(&self, timeout: Duration) -> Option<ExitInfo> {
        let deadline = Instant::now() + timeout;
        loop {
            if let Some(exit) = locked(&self.exit).clone() {
                return Some(exit);
            }
            let remaining = deadline.saturating_duration_since(Instant::now());
            // The process is only held for a moment at a time, so Stop is never kept waiting.
            let code = locked(&self.process)
                .as_ref()
                .and_then(|process| process.wait(remaining.min(POLL)));
            match code {
                Some(code) if !self.stopped.load(Ordering::SeqCst) => {
                    // Everything the program printed is delivered before its end is reported.
                    let delivered = Instant::now() + PUMP_TIMEOUT;
                    while self.pump.as_ref().is_some_and(|pump| !pump.is_finished()) && Instant::now() < delivered {
                        thread::sleep(Duration::from_millis(2));
                    }
                    let status = self.recorded_exit_code().unwrap_or(code);
                    let message = format!("Program terminated with exit code {status}");
                    self.finish(ExitInfo::error(status, self.started.elapsed(), message));
                }
                _ if remaining.is_zero() => return locked(&self.exit).clone(),
                // A stop is recording its own ending, or the session was closed.
                Some(_) => thread::sleep(Duration::from_millis(2)),
                None if locked(&self.process).is_none() => thread::sleep(remaining.min(POLL)),
                None => {}
            }
        }
    }

    fn stop(&self) {
        if !self.stopped.swap(true, Ordering::SeqCst) {
            if let Some(process) = locked(&self.process).as_ref() {
                process.stop();
            }
            self.finish(ExitInfo::stopped(self.started.elapsed()));
        }
    }

    fn staging_directory(&self) -> PathBuf {
        self.session.clone().unwrap_or_default()
    }

    fn interactive(&self) -> bool {
        self.pump.is_some()
    }

    fn on_output(&self, listener: Box<dyn Fn(String) + Send + Sync>) {
        // Under the same lock as the delivery, so the early text reaches the listener before anything newer.
        let mut output = locked(&self.output);
        if !output.early.is_empty() {
            listener(std::mem::take(&mut output.early));
        }
        output.listeners.push(listener);
    }

    fn send_input(&self, text: &str) {
        if text.is_empty() {
            return;
        }
        // The Enter key is a carriage return. No terminal stands between the IDE and this pipe to turn it into
        // the line feed that ends a line.
        let text = text.replace('\r', "\n");
        if let Some(input) = locked(&self.input).as_mut() {
            // A program that ended or closed its input has nobody to type to.
            let _ = input.write_all(text.as_bytes()).and_then(|()| input.flush());
        }
    }

    /// Ends the run: a program still running is stopped, and the staging copy is removed.
    fn close(&self) {
        // A program that already ended keeps the ending it had.
        let _ = self.wait_exit(Duration::ZERO);
        if self.alive() {
            self.stop();
        }
        drop(locked(&self.process).take());
        drop(locked(&self.input).take());
        if !self.released.swap(true, Ordering::SeqCst)
            && let Some(session) = &self.session
        {
            delete_session(session);
        }
    }
}

#[cfg(test)]
mod tests {
    use std::io::{self, PipeReader, PipeWriter};

    use idearm_domain::model::{HostKind, ToolInstallation, target_profiles};

    use super::*;
    use crate::testing::{TempDir, shell};

    /// What a test holds of a fake program: its screen, its ending and what was typed into it.
    #[derive(Default)]
    struct Program {
        screen: Mutex<Option<PipeWriter>>,
        exit: Mutex<Option<i32>>,
        typed: Arc<Mutex<Vec<u8>>>,
    }

    impl Program {
        fn print(&self, text: &str) {
            let mut screen = self.screen.lock().unwrap();
            screen.as_mut().unwrap().write_all(text.as_bytes()).unwrap();
        }

        fn end(&self, code: i32) {
            self.screen.lock().unwrap().take();
            self.exit.lock().unwrap().get_or_insert(code);
        }

        fn typed(&self) -> String {
            String::from_utf8(self.typed.lock().unwrap().clone()).unwrap()
        }
    }

    struct Typed(Arc<Mutex<Vec<u8>>>);

    impl Write for Typed {
        fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
            self.0.lock().unwrap().extend_from_slice(bytes);
            Ok(bytes.len())
        }

        fn flush(&mut self) -> io::Result<()> {
            Ok(())
        }
    }

    struct FakeProcess {
        program: Arc<Program>,
        screen: Option<PipeReader>,
    }

    /// A fake program, with a screen the session reads unless it has a console of its own.
    fn fake(own_console: bool) -> (Box<dyn LaunchedProcess>, Arc<Program>) {
        let program = Arc::new(Program::default());
        let mut screen = None;
        if !own_console {
            let (reader, writer) = io::pipe().unwrap();
            *program.screen.lock().unwrap() = Some(writer);
            screen = Some(reader);
        }
        (
            Box::new(FakeProcess {
                program: Arc::clone(&program),
                screen,
            }),
            program,
        )
    }

    impl LaunchedProcess for FakeProcess {
        fn pid(&self) -> u32 {
            1
        }

        fn alive(&self) -> bool {
            self.program.exit.lock().unwrap().is_none()
        }

        fn wait(&self, timeout: Duration) -> Option<i32> {
            let deadline = Instant::now() + timeout;
            loop {
                let exit = *self.program.exit.lock().unwrap();
                if exit.is_some() || Instant::now() >= deadline {
                    return exit;
                }
                thread::sleep(Duration::from_millis(1));
            }
        }

        fn stop(&self) {
            self.program.end(-1);
        }

        fn take_output(&mut self) -> Option<Box<dyn Read + Send>> {
            self.screen
                .take()
                .map(|screen| Box::new(screen) as Box<dyn Read + Send>)
        }

        fn take_input(&mut self) -> Option<Box<dyn Write + Send>> {
            Some(Box::new(Typed(Arc::clone(&self.program.typed))))
        }
    }

    /// A listener that collects everything shown.
    fn collector() -> (Listener, Arc<Mutex<String>>) {
        let shown = Arc::new(Mutex::new(String::new()));
        let sink = Arc::clone(&shown);
        (
            Box::new(move |text: String| sink.lock().unwrap().push_str(&text)),
            shown,
        )
    }

    const WAIT: Duration = Duration::from_secs(10);
    /// A shell line that reads a name and greets it.
    const GREETER: &str = if cfg!(windows) {
        "set /p NAME=& call echo Hello, %NAME%!"
    } else {
        "read NAME; echo \"Hello, $NAME!\""
    };

    #[test]
    fn everything_the_program_printed_arrives_in_order_before_its_end() {
        let (process, program) = fake(false);
        let session = HostExecutionSession::new(process, None, Instant::now());
        program.print("What is your name? ");
        // Text written before anyone listened is not lost.
        thread::sleep(Duration::from_millis(100));

        let (listener, shown) = collector();
        session.on_output(listener);
        program.print("Hello, Ana!\n");
        assert_eq!(session.state(), SessionState::Running);
        assert_eq!(session.wait_exit(Duration::from_millis(30)), None);
        program.end(0);

        assert_eq!(session.wait_exit(WAIT).unwrap().exit_code, 0);
        assert_eq!(*shown.lock().unwrap(), "What is your name? Hello, Ana!\n");
        assert!(session.interactive());
        assert_eq!(session.state(), SessionState::Exited);
    }

    #[test]
    fn typed_text_reaches_the_program_as_utf8() {
        let (process, program) = fake(false);
        let session = HostExecutionSession::new(process, None, Instant::now());

        session.send_input("Jos\u{e9}\n");

        assert_eq!(program.typed(), "Jos\u{e9}\n");
        program.end(0);
        assert!(session.wait_exit(WAIT).is_some());
    }

    #[test]
    fn the_enter_key_reaches_the_program_as_the_end_of_a_line() {
        let (process, program) = fake(false);
        let session = HostExecutionSession::new(process, None, Instant::now());

        session.send_input("Ana\r");

        assert_eq!(program.typed(), "Ana\n");
        program.end(0);
        assert!(session.wait_exit(WAIT).is_some());
    }

    #[test]
    fn a_program_with_its_own_console_is_not_interactive() {
        let (process, program) = fake(true);
        let session = HostExecutionSession::new(process, None, Instant::now());

        assert!(!session.interactive());
        program.end(3);
        let exit = session.wait_exit(WAIT).unwrap();
        assert_eq!((exit.exit_code, exit.was_stopped), (3, false));
    }

    #[test]
    fn stopping_ends_the_run_as_stopped_and_closing_keeps_that_ending() {
        let (process, program) = fake(false);
        let session = HostExecutionSession::new(process, None, Instant::now());

        session.stop();

        assert_eq!(
            *program.exit.lock().unwrap(),
            Some(-1),
            "the process itself was stopped"
        );
        assert!(session.wait_exit(WAIT).unwrap().was_stopped);
        assert_eq!(session.state(), SessionState::Stopped);
        session.close();
        assert!(session.wait_exit(Duration::ZERO).unwrap().was_stopped);
    }

    #[test]
    fn a_real_program_reads_a_line_and_answers() {
        let process = JobProcessLauncher::new()
            .start(&shell(GREETER, Duration::from_secs(30)).as_interactive())
            .unwrap();
        let session = HostExecutionSession::new(process, None, Instant::now());
        let (listener, shown) = collector();
        session.on_output(listener);

        // As the IDE's input field sends it.
        session.send_input("Ana\r");

        assert_eq!(session.wait_exit(Duration::from_secs(30)).unwrap().exit_code, 0);
        assert_eq!(shown.lock().unwrap().trim(), "Hello, Ana!");
        session.close();
    }

    /// A launcher that starts nothing and remembers what it was asked to start.
    struct FakeLauncher {
        requests: Arc<Mutex<Vec<ProcessRequest>>>,
        program: Arc<Mutex<Option<Arc<Program>>>>,
    }

    impl ProcessLauncher for FakeLauncher {
        fn start(&self, request: &ProcessRequest) -> Result<Box<dyn LaunchedProcess>, CodedError> {
            self.requests.lock().unwrap().push(request.clone());
            let (process, program) = fake(cfg!(windows));
            *self.program.lock().unwrap() = Some(program);
            Ok(process)
        }
    }

    struct Launch {
        project: TempDir,
        staging: TempDir,
        requests: Arc<Mutex<Vec<ProcessRequest>>>,
        program: Arc<Mutex<Option<Arc<Program>>>>,
        provider: HostExecutionEnvironmentProvider,
    }

    impl Launch {
        fn new() -> Self {
            let (requests, program) = (Arc::default(), Arc::default());
            let launcher = FakeLauncher {
                requests: Arc::clone(&requests),
                program: Arc::clone(&program),
            };
            let provider = HostExecutionEnvironmentProvider::with(Box::new(launcher));
            let project = TempDir::new();
            project.write("build/debug/bin/main.exe", "MZ");
            Self {
                project,
                staging: TempDir::new(),
                requests,
                program,
                provider,
            }
        }

        fn spec(&self, args: &[&str], resources: &[&str]) -> LaunchSpec {
            LaunchSpec {
                executable: self.project.file("build/debug/bin/main.exe"),
                project_root: self.project.path().to_path_buf(),
                resources: resources.iter().map(|resource| self.project.file(resource)).collect(),
                args: args.iter().map(|argument| argument.to_string()).collect(),
                keep_open: true,
                cycles: "auto".into(),
                memsize: LaunchSpec::DEFAULT_MEMSIZE,
                staging_directory: self.staging.path().to_path_buf(),
                environment_installation: ToolInstallation::registered("host", "1", "host", HostKind::Win64),
            }
        }
    }

    #[test]
    fn supports_the_native_targets_of_this_machine() {
        let provider = HostExecutionEnvironmentProvider::new();
        assert_eq!(provider.id(), "host");
        assert_eq!(provider.isolation(), IsolationLevel::Native);
        assert_eq!(provider.supports(&target_profiles::win_pe64_console()), cfg!(windows));
        assert_eq!(provider.supports(&target_profiles::win_pe32_console()), cfg!(windows));
        assert_eq!(provider.supports(&target_profiles::linux_elf64()), !cfg!(windows));
        assert!(!provider.supports(&target_profiles::dos_exe_16()));
    }

    #[test]
    fn the_program_runs_from_a_staged_copy_with_its_resources_beside_it() {
        let launch = Launch::new();
        launch.project.write("data/levels/one.txt", "1");
        launch.project.write("font.bin", "f");

        let session = launch
            .provider
            .launch(launch.spec(&["one", "two"], &["data", "font.bin"]))
            .unwrap();

        let folder = session.staging_directory().join("app");
        assert!(
            session
                .staging_directory()
                .starts_with(absolute_normalized(launch.staging.path()))
        );
        assert_eq!(fs::read_to_string(folder.join("main.exe")).unwrap(), "MZ");
        assert!(folder.join("data").join("levels").join("one.txt").is_file() && folder.join("font.bin").is_file());
        let request = launch.requests.lock().unwrap()[0].clone();
        assert_eq!(request.working_directory(), Some(&folder));
        assert_eq!(request.interactive(), !cfg!(windows));
        if cfg!(windows) {
            let batch = fs::read_to_string(session.staging_directory().join("run.cmd")).unwrap();
            let call = format!("\r\n\"{}\" one two\r\n", folder.join("main.exe").display());
            assert!(batch.contains(&call), "{batch}");
            assert!(
                batch.contains("pause > nul\r\n"),
                "the window stays open when asked: {batch}"
            );
            assert_eq!(request.command()[1..5], ["/c", "start", "", "/wait"]);

            // The exit code the batch recorded wins over the one of the window that hosted it.
            fs::write(session.staging_directory().join(EXIT_SENTINEL), "5 \r\n").unwrap();
            launch.program.lock().unwrap().as_ref().unwrap().end(0);
            assert_eq!(session.wait_exit(WAIT).unwrap().exit_code, 5);
        } else {
            let program = folder.join("main.exe").to_string_lossy().into_owned();
            assert_eq!(request.command(), [program, "one".into(), "two".into()]);
        }

        session.close();
        assert!(
            !session.staging_directory().exists(),
            "closing the run removes its staging copy"
        );
    }

    #[test]
    fn a_launch_that_cannot_be_safe_starts_nothing() {
        let launch = Launch::new();
        let code = |spec: LaunchSpec| launch.provider.launch(spec).err().unwrap().code;

        let mut missing = launch.spec(&[], &[]);
        missing.executable = launch.project.file("build/debug/bin/other.exe");
        assert_eq!(code(missing), "run.executable.missing");

        let mut inside = launch.spec(&[], &[]);
        inside.staging_directory = launch.project.file("staging");
        assert_eq!(code(inside), "execution.staging.insideProject");

        let mut outside = launch.spec(&[], &[]);
        outside.resources = vec![launch.staging.path().join("secret.txt")];
        assert_eq!(code(outside), "run.resource.traversal");

        if cfg!(windows) {
            assert_eq!(code(launch.spec(&["a & del x"], &[])), "run.argument.unsafe");
        }
        assert!(launch.requests.lock().unwrap().is_empty());
        assert_eq!(
            fs::read_dir(launch.staging.path()).unwrap().count(),
            0,
            "a failed launch leaves no staging behind"
        );
    }
}
