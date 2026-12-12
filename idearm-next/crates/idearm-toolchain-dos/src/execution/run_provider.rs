//! Runs assembled DOS programs inside an isolated DOSBox session.
//!
//! Only an ASCII staging directory is mounted, holding a copy of the executable
//! and of the declared runtime resources, so a program can neither read nor
//! damage the project sources. The session is started through `ProcessLauncher`,
//! which owns the emulator's process tree: if the IDE dies, DOSBox dies with it
//! instead of being left behind (ADR-002).

use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use idearm_domain::CodedError;
use idearm_domain::build::ProcessRequest;
use idearm_domain::execution::{EnvCapability, ExecutionSession, ExitInfo, IsolationLevel, LaunchSpec, SessionState};
use idearm_domain::files::absolute_normalized;
use idearm_domain::model::TargetProfile;
use idearm_domain::port::{ExecutionEnvironmentProvider, ProcessLauncher};

use super::session::DosBoxSession;
use super::{NO_TIMEOUT, copy_resources, dos_name, exit_code_ladder, require_mountable, supports_dos_program};
use crate::dialect::DosBoxDialect;
use crate::support::{Failure, copy_new, delete_quietly, unique_directory};

/// 8.3 name of the generated batch that runs the program inside the emulator.
const RUN_BATCH: &str = "run.bat";

pub struct DosBoxExecutionEnvironmentProvider {
    launcher: Arc<dyn ProcessLauncher>,
}

impl DosBoxExecutionEnvironmentProvider {
    pub fn new(launcher: Arc<dyn ProcessLauncher>) -> Self {
        Self { launcher }
    }

    fn launch_in(&self, session: &Path, project_root: &Path, spec: &LaunchSpec) -> Result<DosBoxSession, Failure> {
        let drive_c = session.join("C");
        fs::create_dir_all(&drive_c)?;
        let executable_name = dos_name(&spec.executable);
        copy_new(&spec.executable, &drive_c.join(&executable_name))?;
        copy_resources(project_root, &drive_c, &spec.resources, |path| {
            path.to_string_lossy().into_owned()
        })?;

        let dialect = DosBoxDialect::for_id(&spec.environment_installation.tool_id)?;
        fs::write(drive_c.join(RUN_BATCH), batch(&executable_name, spec))?;
        let configuration = session.join("run.conf");
        fs::write(&configuration, self::configuration(&drive_c, spec, dialect))?;

        let command = dialect.session_command(&spec.environment_installation.executable, &configuration);
        let request = ProcessRequest::isolated(command, Some(session.to_path_buf()), NO_TIMEOUT)?;
        let process = self.launcher.start(&request)?;
        Ok(DosBoxSession::new(process, session.to_path_buf(), drive_c))
    }
}

impl ExecutionEnvironmentProvider for DosBoxExecutionEnvironmentProvider {
    fn id(&self) -> &str {
        "dosbox"
    }

    fn isolation(&self) -> IsolationLevel {
        IsolationLevel::Emulated
    }

    fn capabilities(&self) -> HashSet<EnvCapability> {
        HashSet::from([
            EnvCapability::Window,
            EnvCapability::ExternalDebugger,
            EnvCapability::Shell,
        ])
    }

    fn supports(&self, profile: &TargetProfile) -> bool {
        supports_dos_program(profile)
    }

    fn launch(&self, spec: LaunchSpec) -> Result<Arc<dyn ExecutionSession>, CodedError> {
        let staging_root = absolute_normalized(&spec.staging_directory);
        let project_root = absolute_normalized(&spec.project_root);
        if staging_root.starts_with(&project_root) {
            let shown = staging_root.display().to_string();
            return Err(CodedError::new(
                "execution.staging.insideProject",
                format!("Execution staging directory must be outside the project root: {shown}"),
            )
            .with_arguments([shown]));
        }
        require_mountable(
            &staging_root,
            "Choose a staging root with ASCII characters and no spaces",
        )?;
        let failed =
            |failure: Failure| failure.into_coded("execution.launch.failed", "Failed to launch the DOSBox session");
        let session = fs::create_dir_all(&staging_root)
            .and_then(|()| unique_directory(&staging_root, "run-"))
            .map_err(|error| failed(error.into()))?;
        match self.launch_in(&session, &project_root, &spec) {
            Ok(session) => Ok(Arc::new(DosBoxExecutionSession(session))),
            Err(failure) => {
                delete_quietly(&session);
                Err(failed(failure))
            }
        }
    }
}

/// The generated session configuration.
///
/// The autoexec section only mounts the drive and calls the batch: DOSBox copies
/// autoexec into a 4 KiB AUTOEXEC.BAT and aborts with "Autoexec.bat file
/// overflow" if it grows, which the exit-code ladder does.
fn configuration(drive_c: &Path, spec: &LaunchSpec, dialect: DosBoxDialect) -> String {
    let mut lines = vec![
        "[sdl]".to_string(),
        "fullscreen=false".to_string(),
        "autolock=false".to_string(),
        "[dosbox]".to_string(),
        format!("memsize={}", spec.memsize),
        "[cpu]".to_string(),
        format!("cycles={}", spec.cycles),
    ];
    lines.extend(
        [
            "[serial]",
            "serial1=disabled",
            "serial2=disabled",
            "serial3=disabled",
            "serial4=disabled",
            "[ipx]",
            "ipx=false",
        ]
        .map(String::from),
    );
    if dialect == DosBoxDialect::DosBoxX {
        // Long file names let a program open resources such as inv_bottom.spr (Phase 0, S4).
        lines.extend(
            [
                "[dos]",
                "lfn=true",
                "automount=false",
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
    // CALL, because a batch started without it never returns: the exit below would never run and the
    // emulator would sit at a DOS prompt after the program ended. Secure mode, after the mount, stops the
    // program from mounting a host folder of its own (S7).
    lines.extend([
        "[autoexec]".to_string(),
        "@echo off".to_string(),
        format!("mount C \"{}\"", drive_c.display()),
        "C:".to_string(),
        DosBoxDialect::SECURE_MODE.to_string(),
        format!("call {RUN_BATCH}"),
        "exit".to_string(),
    ]);
    lines.join("\r\n") + "\r\n"
}

/// The batch that runs the program and records how it ended.
fn batch(executable_name: &str, spec: &LaunchSpec) -> String {
    let arguments = spec.args.join(" ");
    // CLS, so the program starts on an empty screen: the emulator's banner and the mount messages are
    // not the program's output, and they would leave it fewer rows before its first lines scroll away.
    let mut lines = vec!["@echo off".to_string(), "cls".to_string()];
    lines.push(if arguments.trim().is_empty() {
        executable_name.to_string()
    } else {
        format!("{executable_name} {arguments}")
    });
    lines.extend(exit_code_ladder());
    if spec.keep_open {
        lines.extend(
            [
                "echo.",
                "echo ========================================================",
                "echo Program finished with exit code %RC%.",
                "echo Press any key to close DOSBox...",
                "pause > nul",
            ]
            .map(String::from),
        );
    }
    // The batch closes the emulator itself, so a run always ends even if the shell returns here.
    lines.push("exit".to_string());
    lines.join("\r\n") + "\r\n"
}

/// An active DOSBox run: it watches the emulator, reads the exit sentinel the
/// generated batch leaves behind, and removes the disposable staging folder
/// afterwards.
struct DosBoxExecutionSession(DosBoxSession);

impl ExecutionSession for DosBoxExecutionSession {
    fn state(&self) -> SessionState {
        self.0.state()
    }

    fn wait_exit(&self, timeout: Duration) -> Option<ExitInfo> {
        self.0.wait_exit(timeout, &|process_exit_code, duration| {
            self.0.natural_exit(process_exit_code, duration, "Program")
        })
    }

    fn stop(&self) {
        self.0.stop();
    }

    fn staging_directory(&self) -> PathBuf {
        self.0.drive_c().to_path_buf()
    }

    /// Ends the session. A program that already finished keeps its exit status:
    /// only a session still running is stopped, and the staging copy is always
    /// removed.
    fn close(&self) {
        if self.0.alive() {
            self.0.stop();
        }
        self.0.release();
    }
}

#[cfg(test)]
mod tests {
    //! The generated run session, checked without an emulator.
    //!
    //! DOSBox copies the autoexec section into a 4 KiB AUTOEXEC.BAT and aborts
    //! with "Autoexec.bat file overflow" when it does not fit, which is what the
    //! 255-step exit-code ladder does; it therefore lives in a batch file that
    //! autoexec calls.

    use super::*;
    use crate::testing::{CapturingLauncher, installation};
    use idearm_domain::model::{HostKind, ToolInstallation, target_profiles};

    const AUTOEXEC_LIMIT: usize = 4096;

    fn dosbox() -> ToolInstallation {
        installation("dosbox-x", "2026.08.31", Path::new("dosbox-x.exe"), HostKind::Win64)
    }

    fn spec(executable: PathBuf, project_root: PathBuf, staging_directory: PathBuf, keep_open: bool) -> LaunchSpec {
        LaunchSpec {
            executable,
            project_root,
            resources: Vec::new(),
            args: Vec::new(),
            keep_open,
            cycles: "auto".into(),
            memsize: 16,
            staging_directory,
            environment_installation: dosbox(),
        }
    }

    fn launch(temp: &Path, launcher: &Arc<CapturingLauncher>, keep_open: bool) -> Arc<dyn ExecutionSession> {
        let project_root = temp.join("project");
        fs::create_dir_all(&project_root).unwrap();
        let executable = project_root.join("MAIN.EXE");
        fs::write(&executable, "MZ").unwrap();
        let staging_root = temp.join("staging");
        DosBoxExecutionEnvironmentProvider::new(Arc::clone(launcher) as Arc<dyn ProcessLauncher>)
            .launch(spec(executable, project_root, staging_root, keep_open))
            .unwrap()
    }

    /// The lines of one configuration section, up to the next one.
    fn section<'a>(configuration: &'a str, header: &str) -> &'a str {
        let start = configuration
            .find(header)
            .unwrap_or_else(|| panic!("Missing section {header}"));
        match configuration[start + header.len()..].find("\n[") {
            Some(next) => &configuration[start..start + header.len() + next],
            None => &configuration[start..],
        }
    }

    #[test]
    fn supports_dos_programs_only() {
        let provider = DosBoxExecutionEnvironmentProvider::new(Arc::new(CapturingLauncher::default()));
        assert_eq!(provider.id(), "dosbox");
        assert_eq!(provider.isolation(), IsolationLevel::Emulated);
        assert!(provider.supports(&target_profiles::dos_exe_16()));
        assert!(!provider.supports(&target_profiles::win_pe64_console()));
    }

    #[test]
    fn autoexec_only_mounts_and_calls_the_batch() {
        let temp = tempfile::tempdir().unwrap();
        let launcher = Arc::new(CapturingLauncher::default());
        launch(temp.path(), &launcher, false);

        let configuration = fs::read_to_string(launcher.working_directory().join("run.conf")).unwrap();
        let autoexec = section(&configuration, "[autoexec]");

        assert!(
            autoexec.len() < AUTOEXEC_LIMIT,
            "DOSBox aborts when its autoexec does not fit in 4 KiB: {} characters",
            autoexec.len()
        );
        assert!(
            autoexec.contains("call run.bat"),
            "A batch started without CALL never returns, so the emulator would stay open: {autoexec}"
        );
        assert!(autoexec.trim().ends_with("exit"), "{autoexec}");
        let mount = autoexec.find("mount C").unwrap();
        let secure = autoexec.find("config -securemode").unwrap();
        assert!(
            secure > mount && secure < autoexec.find("call run.bat").unwrap(),
            "The program must not be able to mount a host folder after the IDE's own mount: {autoexec}"
        );
    }

    #[test]
    fn the_batch_records_the_exact_exit_code_and_closes_the_emulator() {
        let temp = tempfile::tempdir().unwrap();
        let launcher = Arc::new(CapturingLauncher::default());
        launch(temp.path(), &launcher, false);

        let batch = fs::read_to_string(launcher.working_directory().join("C").join("run.bat")).unwrap();

        assert!(
            batch.starts_with("@echo off\r\ncls\r\nMAIN.EXE\r\n"),
            "The program starts on a cleared screen, and nothing clears it after the program printed: {batch}"
        );
        assert_eq!(batch.matches("cls").count(), 1, "{batch}");
        assert!(batch.contains("if errorlevel 1 set RC=1"), "{batch}");
        assert!(
            batch.contains("if errorlevel 255 set RC=255"),
            "DOS errorlevel is a >= test, so every step up to 255 is needed"
        );
        assert!(batch.contains("echo RC=%RC%>C:\\EXITCODE.TXT"), "{batch}");
        assert!(!batch.contains("pause"), "This run did not ask to keep the window open");
        assert!(batch.trim().ends_with("exit"), "{batch}");
    }

    #[test]
    fn keep_open_waits_for_a_key_before_closing() {
        let temp = tempfile::tempdir().unwrap();
        let launcher = Arc::new(CapturingLauncher::default());
        launch(temp.path(), &launcher, true);

        let batch = fs::read_to_string(launcher.working_directory().join("C").join("run.bat")).unwrap();

        assert!(batch.contains("pause > nul"), "{batch}");
    }

    #[test]
    fn the_program_status_comes_from_the_sentinel_not_from_the_emulator() {
        let temp = tempfile::tempdir().unwrap();
        let launcher = Arc::new(CapturingLauncher::default());
        let session = launch(temp.path(), &launcher, false);
        assert_eq!(session.state(), SessionState::Running);
        assert_eq!(session.wait_exit(Duration::ZERO), None);

        fs::write(launcher.working_directory().join("C").join("EXITCODE.TXT"), "RC=7\r\n").unwrap();
        *launcher.exit.lock().unwrap() = Some(0);

        let exit = session.wait_exit(Duration::from_secs(5)).unwrap();
        assert_eq!(exit.exit_code, 7);
        assert!(!exit.was_stopped && !exit.interrupted);
        assert_eq!(session.state(), SessionState::Exited);
        session.close();
        assert_eq!(
            session.state(),
            SessionState::Exited,
            "A program that already finished keeps its status"
        );
        assert!(
            !launcher.working_directory().exists(),
            "Closing a session removes its staging copy"
        );
    }

    /// Hand check C22: closing DOSBox with its X ends its process with 0, and ending it from the Task
    /// Manager with 1. Neither is the program's status, which only the batch records.
    #[test]
    fn an_emulator_closed_before_the_program_ended_is_not_reported_as_an_exit_code_of_the_program() {
        for process_exit_code in [0, 1] {
            let temp = tempfile::tempdir().unwrap();
            let launcher = Arc::new(CapturingLauncher::default());
            let session = launch(temp.path(), &launcher, true);

            *launcher.exit.lock().unwrap() = Some(process_exit_code);

            let exit = session.wait_exit(Duration::from_secs(5)).unwrap();
            assert!(exit.interrupted && !exit.was_stopped);
            assert_eq!(exit.exit_code, process_exit_code);
            assert!(
                exit.message.contains("closed before the program finished"),
                "{}",
                exit.message
            );
            session.close();
        }
    }

    /// A status that is not a number DOS can return is no status: the file was cut short.
    #[test]
    fn a_status_file_cut_short_counts_as_no_status() {
        let temp = tempfile::tempdir().unwrap();
        let launcher = Arc::new(CapturingLauncher::default());
        let session = launch(temp.path(), &launcher, false);

        fs::write(launcher.working_directory().join("C").join("EXITCODE.TXT"), "RC=").unwrap();
        *launcher.exit.lock().unwrap() = Some(0);

        assert!(session.wait_exit(Duration::from_secs(5)).unwrap().interrupted);
        session.close();
    }

    #[test]
    fn a_stopped_session_reports_that_it_was_stopped() {
        let temp = tempfile::tempdir().unwrap();
        let launcher = Arc::new(CapturingLauncher::default());
        let session = launch(temp.path(), &launcher, false);

        session.stop();

        assert_eq!(session.state(), SessionState::Stopped);
        assert!(session.wait_exit(Duration::ZERO).unwrap().was_stopped);
        session.close();
        assert!(!launcher.working_directory().exists());
    }

    #[test]
    fn staging_inside_the_project_is_rejected() {
        let temp = tempfile::tempdir().unwrap();
        let provider = DosBoxExecutionEnvironmentProvider::new(Arc::new(CapturingLauncher::default()));
        let project_root = temp.path().join("project");
        let spec = spec(
            temp.path().join("MAIN.EXE"),
            project_root.clone(),
            project_root.join("staging"),
            false,
        );

        // A program that can reach the project could delete the sources it was built from.
        let failure = provider.launch(spec).err().unwrap();

        assert_eq!(failure.code, "execution.staging.insideProject");
    }

    #[test]
    fn resources_keep_their_place_next_to_the_program() {
        let temp = tempfile::tempdir().unwrap();
        let project_root = temp.path().join("project");
        fs::create_dir_all(project_root.join("data").join("maps")).unwrap();
        fs::write(project_root.join("MAIN.EXE"), "MZ").unwrap();
        fs::write(project_root.join("data").join("maps").join("level1.map"), "map").unwrap();
        fs::write(project_root.join("inv_bottom.spr"), "sprite").unwrap();
        let launcher = Arc::new(CapturingLauncher::default());
        let mut spec = spec(
            project_root.join("MAIN.EXE"),
            project_root.clone(),
            temp.path().join("staging"),
            false,
        );
        spec.resources = vec![project_root.join("data"), project_root.join("inv_bottom.spr")];
        spec.args = vec!["/fast".into(), "level1".into()];

        let session = DosBoxExecutionEnvironmentProvider::new(Arc::clone(&launcher) as Arc<dyn ProcessLauncher>)
            .launch(spec)
            .unwrap();

        let drive_c = session.staging_directory();
        assert!(drive_c.join("data").join("maps").join("level1.map").is_file());
        assert!(drive_c.join("inv_bottom.spr").is_file());
        assert!(
            fs::read_to_string(drive_c.join("run.bat"))
                .unwrap()
                .contains("MAIN.EXE /fast level1\r\n")
        );
        session.close();
    }

    #[test]
    fn a_resource_outside_the_project_is_rejected_and_nothing_is_left_behind() {
        let temp = tempfile::tempdir().unwrap();
        let project_root = temp.path().join("project");
        fs::create_dir_all(&project_root).unwrap();
        fs::write(project_root.join("MAIN.EXE"), "MZ").unwrap();
        fs::write(temp.path().join("secret.txt"), "secret").unwrap();
        let staging_root = temp.path().join("staging");
        let mut spec = spec(project_root.join("MAIN.EXE"), project_root, staging_root.clone(), false);
        spec.resources = vec![temp.path().join("secret.txt")];

        let failure = DosBoxExecutionEnvironmentProvider::new(Arc::new(CapturingLauncher::default()))
            .launch(spec)
            .err()
            .unwrap();

        assert_eq!(failure.code, "run.resource.traversal");
        assert_eq!(fs::read_dir(&staging_root).unwrap().count(), 0);
    }
}
