//! Launches an interactive DOSBox debugging session with Turbo Debugger or CodeView.

use std::fs;
use std::path::Path;
use std::sync::Arc;
use std::time::Duration;

use idearm_domain::CodedError;
use idearm_domain::build::ProcessRequest;
use idearm_domain::debug::DebugLaunchSpec;
use idearm_domain::execution::{ExitInfo, SessionState};
use idearm_domain::files::absolute_normalized;
use idearm_domain::model::TargetProfile;
use idearm_domain::port::{DebugEnvironmentProvider, DebugEventSink, DebugSession, ProcessLauncher};

use super::session::DosBoxSession;
use super::{NO_TIMEOUT, copy_resources, dos_name, exit_code_ladder, require_mountable, supports_dos_program};
use crate::dialect::DosBoxDialect;
use crate::support::{Failure, copy_new, delete_quietly, unique_directory, walk_files};

const DEBUG_BATCH: &str = "debug.bat";

pub struct DosBoxDebugEnvironmentProvider {
    launcher: Arc<dyn ProcessLauncher>,
}

impl DosBoxDebugEnvironmentProvider {
    pub fn new(launcher: Arc<dyn ProcessLauncher>) -> Self {
        Self { launcher }
    }

    fn launch_in(&self, session: &Path, project_root: &Path, spec: &DebugLaunchSpec) -> Result<DosBoxSession, Failure> {
        let drive_c = session.join("C");
        let drive_s = session.join("S");
        let drive_t = session.join("T");
        for drive in [&drive_c, &drive_s, &drive_t] {
            fs::create_dir_all(drive)?;
        }

        // The program and its runtime resources on drive C:.
        let executable_name = dos_name(&spec.executable);
        copy_new(&spec.executable, &drive_c.join(&executable_name))?;
        copy_resources(project_root, &drive_c, &spec.resources, |path| {
            path.to_string_lossy().to_uppercase()
        })?;
        // The sources on drive S:, so the debugger can show them.
        copy_sources(project_root, &drive_s)?;
        // The debugger on drive T:.
        copy_debugger_tools(spec, &drive_t)?;

        let dialect = DosBoxDialect::for_id(&spec.environment_installation.tool_id)?;
        fs::write(drive_c.join(DEBUG_BATCH), debug_batch(&executable_name, spec))?;
        let configuration = session.join("debug.conf");
        fs::write(
            &configuration,
            debug_configuration(&drive_c, &drive_s, &drive_t, dialect),
        )?;

        let command = dialect.session_command(
            &absolute_normalized(&spec.environment_installation.executable),
            &absolute_normalized(&configuration),
        );
        let request = ProcessRequest::isolated(command, Some(session.to_path_buf()), NO_TIMEOUT)?;
        let process = self.launcher.start(&request)?;
        Ok(DosBoxSession::new(process, session.to_path_buf(), drive_c))
    }
}

impl DebugEnvironmentProvider for DosBoxDebugEnvironmentProvider {
    fn id(&self) -> &str {
        "dosbox"
    }

    fn supports(&self, profile: &TargetProfile) -> bool {
        supports_dos_program(profile)
    }

    /// The debugger drives the program inside the DOSBox window and reports nothing back, so `events` is never called.
    fn launch_debug(
        &self,
        spec: DebugLaunchSpec,
        _events: DebugEventSink,
    ) -> Result<Arc<dyn DebugSession>, CodedError> {
        let staging_root = absolute_normalized(&spec.staging_directory);
        let project_root = absolute_normalized(&spec.project_root);
        require_mountable(
            &staging_root,
            "Staging directory must contain only ASCII characters without spaces",
        )?;
        let failed =
            |failure: Failure| failure.into_coded("debug.launch.failed", "Failed to launch DOSBox debug session");
        let session = fs::create_dir_all(&staging_root)
            .and_then(|()| unique_directory(&staging_root, "debug-"))
            .map_err(|error| failed(error.into()))?;
        match self.launch_in(&session, &project_root, &spec) {
            Ok(session) => Ok(Arc::new(DosBoxDebugSession(session))),
            Err(failure) => {
                delete_quietly(&session);
                Err(failed(failure))
            }
        }
    }
}

/// Every `.asm` and `.inc` file of the project, under its own folder and in upper case as DOS names are.
fn copy_sources(project_root: &Path, drive_s: &Path) -> Result<(), Failure> {
    for file in walk_files(project_root)? {
        let name = dos_name(&file);
        if name.ends_with(".ASM") || name.ends_with(".INC") {
            let relative = file.strip_prefix(project_root).map_err(std::io::Error::other)?;
            let target = drive_s.join(relative.to_string_lossy().to_uppercase());
            if let Some(parent) = target.parent() {
                fs::create_dir_all(parent)?;
            }
            copy_new(&file, &target)?;
        }
    }
    Ok(())
}

/// The runtime a protected-mode debugger loads from its own folder. Turbo Debugger ends at once, showing
/// nothing, without it, and a registration made before this was known does not list it (hand check D20).
const DPMI_RUNTIME: [&str; 2] = ["RTM.EXE", "DPMI16BI.OVL"];

fn copy_debugger_tools(spec: &DebugLaunchSpec, drive_t: &Path) -> Result<(), Failure> {
    let debugger = &spec.debugger_installation;
    let beside = debugger.executable.parent().unwrap_or(Path::new(""));
    let runtime: Vec<_> = DPMI_RUNTIME.iter().map(|name| beside.join(name)).collect();
    for file in std::iter::once(&debugger.executable)
        .chain(debugger.companions.values())
        .chain(&runtime)
    {
        let target = drive_t.join(dos_name(file));
        if file.is_file() && !target.exists() {
            copy_new(file, &target)?;
        }
    }
    Ok(())
}

/// The batch that starts the debugger on the program, telling it where the sources are.
fn debug_batch(executable_name: &str, spec: &DebugLaunchSpec) -> String {
    let mut lines = vec!["@echo off".to_string(), "PATH T:\\;%PATH%".to_string()];
    let kind = spec.debugger_kind.to_lowercase();
    if kind.contains("cv") || kind.contains("codeview") {
        lines.push(format!("T:\\CV.EXE /S:S:\\ C:\\{executable_name}"));
    } else {
        // Turbo Debugger is the default.
        lines.push(format!("T:\\TD.EXE -sdS:\\;S:\\SRC C:\\{executable_name}"));
    }
    lines.extend(exit_code_ladder());
    lines.push("exit".to_string());
    lines.join("\r\n") + "\r\n"
}

fn debug_configuration(drive_c: &Path, drive_s: &Path, drive_t: &Path, dialect: DosBoxDialect) -> String {
    let mut lines: Vec<String> = [
        "[sdl]",
        "fullscreen=false",
        "autolock=false",
        "[dosbox]",
        "memsize=16",
        "[cpu]",
        "core=auto",
        "cycles=3000",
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
    let mounted = |drive: &Path| absolute_normalized(drive).to_string_lossy().replace('\\', "/");
    let read_only = if dialect.read_only_mounts() { " -ro" } else { "" };
    lines.extend([
        "[autoexec]".to_string(),
        format!("mount C \"{}\"", mounted(drive_c)),
        format!("mount S \"{}\"{read_only}", mounted(drive_s)),
        format!("mount T \"{}\"{read_only}", mounted(drive_t)),
        "C:".to_string(),
        DosBoxDialect::SECURE_MODE.to_string(),
        format!("call {DEBUG_BATCH}"),
        "exit".to_string(),
    ]);
    lines.join("\r\n") + "\r\n"
}

/// An active DOSBox debugging session wrapping an external debugger (Turbo Debugger or CodeView).
///
/// It declares no capabilities: the debugger drives the program inside the
/// DOSBox window and reports nothing back, so the IDE cannot step, read
/// registers or honour its own breakpoints here. The workbench then says so and
/// hides those controls instead of showing buttons that would do nothing.
struct DosBoxDebugSession(DosBoxSession);

impl DebugSession for DosBoxDebugSession {
    fn wait_exit(&self, timeout: Duration) -> Option<Result<ExitInfo, CodedError>> {
        let exit = self.0.wait_exit(timeout, &|process_exit_code, duration| {
            self.0.natural_exit(process_exit_code, duration, "Debug session")
        });
        exit.map(Ok)
    }

    fn state(&self) -> SessionState {
        self.0.state()
    }

    fn stop(&self) {
        self.0.stop();
    }

    fn close(&self) -> Result<(), CodedError> {
        self.0.stop();
        self.0.release();
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;
    use std::path::PathBuf;

    use super::*;
    use crate::testing::{CapturingLauncher, installation};
    use idearm_domain::debug::Breakpoint;
    use idearm_domain::model::{HostKind, ToolInstallation, target_profiles};

    fn provider(launcher: &Arc<CapturingLauncher>) -> DosBoxDebugEnvironmentProvider {
        DosBoxDebugEnvironmentProvider::new(Arc::clone(launcher) as Arc<dyn ProcessLauncher>)
    }

    fn no_events() -> DebugEventSink {
        Arc::new(|event| panic!("An external debugger reports nothing: {event:?}"))
    }

    /// A built project, Turbo Debugger with its help file, and where the session is staged.
    fn spec(temp: &Path, debugger_kind: &str) -> DebugLaunchSpec {
        let project_root = temp.join("project");
        fs::create_dir_all(project_root.join("src")).unwrap();
        fs::write(
            project_root.join("src").join("MAIN.ASM"),
            "code segment\nmain proc\nmain endp\ncode ends\nend main",
        )
        .unwrap();
        fs::write(project_root.join("notes.txt"), "not a source").unwrap();
        let executable = temp.join("bin").join("MAIN.EXE");
        fs::create_dir_all(executable.parent().unwrap()).unwrap();
        fs::write(&executable, "MZfake").unwrap();
        let tools = temp.join("tools");
        fs::create_dir_all(&tools).unwrap();
        fs::write(tools.join("TD.EXE"), "MZtd").unwrap();
        fs::write(tools.join("TDHELP.TDH"), "help").unwrap();
        // The DPMI runtime is beside the debugger, and the registration does not name it.
        fs::write(tools.join("RTM.EXE"), "MZrtm").unwrap();
        fs::write(tools.join("DPMI16BI.OVL"), "dpmi").unwrap();
        let dosbox = installation(
            "dosbox-x",
            "2026.08.31",
            &temp.join("dosbox-x.exe"),
            HostKind::Win32Console,
        );
        let debugger = ToolInstallation {
            companions: BTreeMap::from([("TDHELP.TDH".to_string(), tools.join("TDHELP.TDH"))]),
            ..installation("td", "3.1", &tools.join("TD.EXE"), HostKind::DosReal)
        };
        DebugLaunchSpec {
            executable,
            project_root,
            resources: Vec::new(),
            args: Vec::new(),
            environment_installation: dosbox,
            debugger_installation: debugger,
            breakpoints: vec![Breakpoint::new("src/MAIN.ASM", 3, true).unwrap()],
            staging_directory: temp.join("staging"),
            debugger_kind: debugger_kind.into(),
            listings: Vec::new(),
        }
    }

    fn only_session(staging: &Path) -> PathBuf {
        fs::read_dir(staging).unwrap().next().unwrap().unwrap().path()
    }

    #[test]
    fn supports_dos_mz_and_com_profiles() {
        let provider = provider(&Arc::new(CapturingLauncher::default()));
        assert_eq!(provider.id(), "dosbox");
        assert!(provider.supports(&target_profiles::dos_exe_16()));
        let com = TargetProfile {
            id: "dos-com-16".into(),
            executable_format: "COM".into(),
            memory_model: "tiny".into(),
            object_format: "BIN".into(),
            ..target_profiles::dos_exe_16()
        };
        assert!(provider.supports(&com));
        assert!(!provider.supports(&target_profiles::win_pe32_console()));
    }

    #[test]
    fn stages_debug_session_with_turbo_debugger() {
        let temp = tempfile::tempdir().unwrap();
        let launcher = Arc::new(CapturingLauncher::default());
        let spec = spec(temp.path(), "td");
        let staging = spec.staging_directory.clone();

        let session = provider(&launcher).launch_debug(spec, no_events()).unwrap();

        let session_directory = only_session(&staging);
        let (drive_c, drive_s, drive_t) = (
            session_directory.join("C"),
            session_directory.join("S"),
            session_directory.join("T"),
        );
        assert!(drive_c.join("MAIN.EXE").exists());
        assert!(drive_s.join("SRC").join("MAIN.ASM").exists());
        assert!(
            !drive_s.join("NOTES.TXT").exists(),
            "Only sources travel to the debugger"
        );
        assert!(drive_t.join("TD.EXE").exists());
        assert!(drive_t.join("TDHELP.TDH").exists());
        assert!(
            drive_t.join("RTM.EXE").exists() && drive_t.join("DPMI16BI.OVL").exists(),
            "Turbo Debugger does not start without its DPMI runtime"
        );
        let batch = fs::read_to_string(drive_c.join("debug.bat")).unwrap();
        assert!(batch.contains("T:\\TD.EXE -sdS:\\;S:\\SRC C:\\MAIN.EXE"), "{batch}");
        assert!(batch.contains("echo RC=%RC%>C:\\EXITCODE.TXT"), "{batch}");

        let configuration = fs::read_to_string(session_directory.join("debug.conf")).unwrap();
        let last_mount = configuration.rfind("mount T").unwrap();
        let secure = configuration.find("config -securemode").unwrap();
        assert!(
            secure > last_mount && secure < configuration.find("call debug.bat").unwrap(),
            "{configuration}"
        );
        // DOSBox-X mounts the sources and the debugger read-only.
        assert!(configuration.contains("/S\" -ro\r\n"), "{configuration}");

        assert!(
            session.capabilities().is_empty(),
            "The debugging happens in the DOSBox window"
        );
        assert_eq!(session.state(), SessionState::Running);
        session.close().unwrap();
        assert_eq!(session.state(), SessionState::Stopped);
        assert!(
            !session_directory.exists(),
            "Closing a session removes its staging copy"
        );
    }

    #[test]
    fn codeview_is_started_for_masm_programs() {
        let temp = tempfile::tempdir().unwrap();
        let launcher = Arc::new(CapturingLauncher::default());
        let spec = spec(temp.path(), "cv");
        let staging = spec.staging_directory.clone();

        let session = provider(&launcher).launch_debug(spec, no_events()).unwrap();

        let batch = fs::read_to_string(only_session(&staging).join("C").join("debug.bat")).unwrap();
        assert!(batch.contains("T:\\CV.EXE /S:S:\\ C:\\MAIN.EXE"), "{batch}");
        session.close().unwrap();
    }

    #[test]
    fn the_debugger_status_comes_from_the_sentinel() {
        let temp = tempfile::tempdir().unwrap();
        let launcher = Arc::new(CapturingLauncher::default());
        let session = provider(&launcher)
            .launch_debug(spec(temp.path(), "td"), no_events())
            .unwrap();
        assert!(session.wait_exit(Duration::ZERO).is_none());

        fs::write(launcher.working_directory().join("C").join("EXITCODE.TXT"), "RC=3\r\n").unwrap();
        *launcher.exit.lock().unwrap() = Some(0);

        let exit = session.wait_exit(Duration::from_secs(5)).unwrap().unwrap();
        assert_eq!(exit.exit_code, 3);
        assert_eq!(exit.message, "Debug session terminated with exit code 3");
        session.close().unwrap();
    }

    #[test]
    fn a_staging_folder_dosbox_cannot_mount_is_rejected() {
        let temp = tempfile::tempdir().unwrap();
        let mut spec = spec(temp.path(), "td");
        spec.staging_directory = temp.path().join("Juan Perez").join("staging");

        let failure = provider(&Arc::new(CapturingLauncher::default()))
            .launch_debug(spec, no_events())
            .err()
            .unwrap();

        assert_eq!(failure.code, "execution.staging.nonAscii");
    }
}
