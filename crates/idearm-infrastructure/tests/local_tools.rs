//! Checks against the native tools installed on this machine (gcc, GDB), and one
//! that opens a real console window. They are skipped by default, as the Java
//! `local-tools` profile skips them:
//! `cargo test -p idearm-infrastructure --test local_tools -- --ignored`.

use std::fs;
use std::process::Command;
use std::sync::mpsc;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use idearm_domain::debug::{Breakpoint, DebugEvent, DebugLaunchSpec};
use idearm_domain::execution::SessionState;
use idearm_domain::model::{HostKind, ToolInstallation};
use idearm_domain::port::{DebugEnvironmentProvider, DebugEventSink};
use idearm_infrastructure::process::GdbDebugEnvironmentProvider;
use idearm_infrastructure::tools::detector;

const PROGRAM: &str = "#include <stdio.h>
int main(void) {
    int total = 0;
    for (int i = 1; i <= 3; i++) total += i;
    printf(\"%d\\n\", total);
    return total;
}
";

fn tool(role: &str) -> ToolInstallation {
    let detected = detector::detect_all();
    detected
        .first(role)
        .unwrap_or_else(|| panic!("{role} is not installed on this machine"))
        .clone()
}

#[test]
#[ignore = "needs gcc and GDB on this machine"]
fn native_tools_are_detected_with_their_versions() {
    for role in ["gcc", "gdb"] {
        let found = tool(role);
        assert!(found.executable.is_file(), "{found:?}");
        assert!(
            found.version.chars().next().is_some_and(|c| c.is_ascii_digit()),
            "{found:?}"
        );
        assert!(matches!(
            found.host_kind,
            HostKind::Win64 | HostKind::Win32Console | HostKind::LinuxElf
        ));
        assert_eq!(found.source, "detected");
    }
}

#[test]
#[ignore = "needs gcc and GDB on this machine; the debugged program opens a console window"]
fn gdb_stops_at_a_breakpoint_inspects_the_program_and_reports_its_exit_code() {
    let project = tempfile::tempdir().unwrap();
    let executable = project.path().join(if cfg!(windows) { "main.exe" } else { "main" });
    fs::write(project.path().join("main.c"), PROGRAM).unwrap();
    let gcc = tool("gcc");
    let compiled = Command::new(&gcc.executable)
        .args(["-g", "-O0", "-o"])
        .arg(&executable)
        .arg("main.c")
        .current_dir(project.path())
        .env("PATH", gcc.executable.parent().unwrap())
        .output()
        .unwrap();
    assert!(
        compiled.status.success(),
        "{}",
        String::from_utf8_lossy(&compiled.stderr)
    );

    let (sender, events) = mpsc::channel();
    let sender = Mutex::new(sender);
    let sink: DebugEventSink = Arc::new(move |event| {
        let _ = sender.lock().unwrap().send(event);
    });
    let gdb = tool("gdb");
    let spec = DebugLaunchSpec {
        executable,
        project_root: project.path().to_path_buf(),
        resources: Vec::new(),
        args: Vec::new(),
        environment_installation: gdb.clone(),
        debugger_installation: gdb,
        breakpoints: vec![Breakpoint::new("main.c", 4, true).unwrap()],
        staging_directory: project.path().to_path_buf(),
        debugger_kind: "gdb".into(),
        listings: Vec::new(),
    };

    let session = GdbDebugEnvironmentProvider::new().launch_debug(spec, sink).unwrap();
    let (file, line, registers) = loop {
        match events
            .recv_timeout(Duration::from_secs(60))
            .expect("the program never reached the breakpoint")
        {
            DebugEvent::Paused { file, line, registers } => break (file, line, registers),
            DebugEvent::Exited(exit) => panic!("the program ended before the breakpoint: {exit:?}"),
            _ => {}
        }
    };
    assert!(file.replace('\\', "/").ends_with("/main.c"), "{file}");
    assert_eq!(line, 4);
    let stack_pointer = registers
        .extended_value("RSP")
        .or(registers.extended_value("ESP"))
        .expect("a stack pointer");
    assert!(
        registers
            .extended_value("RIP")
            .or(registers.extended_value("EIP"))
            .is_some(),
        "{registers:?}"
    );

    assert_eq!(session.call_stack(5)[0].function, "main");
    assert_eq!(session.evaluate_expression("(int)total").as_deref(), Some("0 (0x0)"));
    assert_eq!(session.evaluate_expression("1 + 1").as_deref(), Some("2 (0x2)"));
    let disassembly = session.disassemble(3);
    assert_eq!(disassembly.len(), 3, "{disassembly:?}");
    assert!(disassembly[0].current && !disassembly[0].text.is_empty());
    assert_eq!(session.read_flat_memory(stack_pointer, 8).len(), 8);
    assert!(
        session.read_flat_memory(0, 8).is_empty(),
        "unmapped memory reads as nothing"
    );

    session.set_breakpoints(&[]);
    session.resume();
    let exit = session
        .wait_exit(Duration::from_secs(60))
        .expect("the program never ended")
        .unwrap();
    assert_eq!((exit.exit_code, exit.was_stopped), (6, false));
    assert_eq!(session.state(), SessionState::Exited);
    session.close().unwrap();
}

#[test]
#[ignore = "needs gcc and GDB on this machine; the debugged program opens a console window"]
fn gdb_pauses_and_stops_a_program_that_never_ends() {
    let project = tempfile::tempdir().unwrap();
    let executable = project.path().join(if cfg!(windows) { "spin.exe" } else { "spin" });
    let source = "volatile int go = 1;\nint main(void) {\n    while (go) { }\n    return 0;\n}\n";
    fs::write(project.path().join("spin.c"), source).unwrap();
    let gcc = tool("gcc");
    let compiled = Command::new(&gcc.executable)
        .args(["-g", "-O0", "-o"])
        .arg(&executable)
        .arg("spin.c")
        .current_dir(project.path())
        .env("PATH", gcc.executable.parent().unwrap())
        .output()
        .unwrap();
    assert!(
        compiled.status.success(),
        "{}",
        String::from_utf8_lossy(&compiled.stderr)
    );

    let (sender, events) = mpsc::channel();
    let sender = Mutex::new(sender);
    let sink: DebugEventSink = Arc::new(move |event| {
        let _ = sender.lock().unwrap().send(event);
    });
    let gdb = tool("gdb");
    let spec = DebugLaunchSpec {
        executable,
        project_root: project.path().to_path_buf(),
        resources: Vec::new(),
        args: Vec::new(),
        environment_installation: gdb.clone(),
        debugger_installation: gdb,
        breakpoints: Vec::new(),
        staging_directory: project.path().to_path_buf(),
        debugger_kind: "gdb".into(),
        listings: Vec::new(),
    };
    let next_pause = || loop {
        match events
            .recv_timeout(Duration::from_secs(60))
            .expect("the program never paused")
        {
            DebugEvent::Paused { file, line, .. } => break (file, line),
            DebugEvent::Exited(exit) => panic!("the program ended: {exit:?}"),
            _ => {}
        }
    };

    // Without breakpoints the session stops at the entry of main.
    let session = GdbDebugEnvironmentProvider::new().launch_debug(spec, sink).unwrap();
    assert!(next_pause().0.replace('\\', "/").ends_with("/spin.c"));

    session.resume();
    std::thread::sleep(Duration::from_millis(500));
    session.pause();
    let (file, line) = next_pause();
    assert!(
        file.replace('\\', "/").ends_with("/spin.c"),
        "the program's own thread is reported: {file}:{line}"
    );
    assert_eq!(line, 3);

    session.stop();
    let exit = session
        .wait_exit(Duration::from_secs(30))
        .expect("the session never ended")
        .unwrap();
    assert!(exit.was_stopped);
    assert_eq!(session.state(), SessionState::Stopped);
}

/// GDB stays alive after refusing the file, so only the launch can say that nothing started.
#[test]
#[ignore = "needs GDB on this machine"]
fn gdb_refuses_a_file_that_is_not_a_program() {
    let project = tempfile::tempdir().unwrap();
    let executable = project.path().join("main.exe");
    fs::write(&executable, "this is not a program").unwrap();
    let gdb = tool("gdb");
    let spec = DebugLaunchSpec {
        executable,
        project_root: project.path().to_path_buf(),
        resources: Vec::new(),
        args: Vec::new(),
        environment_installation: gdb.clone(),
        debugger_installation: gdb,
        breakpoints: Vec::new(),
        staging_directory: project.path().to_path_buf(),
        debugger_kind: "gdb".into(),
        listings: Vec::new(),
    };

    let launched = GdbDebugEnvironmentProvider::new().launch_debug(spec, Arc::new(|_| {}));

    let failure = launched.err().expect("the launch fails");
    assert_eq!(failure.code, "debug.gdb.start-failed");
    assert!(failure.message.contains("not in executable format"), "{failure:?}");
}

/// The real path of a Windows run: `start` opens a console window for the generated batch, which
/// runs the program and leaves its exit code where the session reads it.
#[test]
#[cfg(windows)]
#[ignore = "opens a console window"]
fn a_native_program_runs_in_its_own_console_window_and_reports_its_exit_code() {
    use idearm_domain::execution::LaunchSpec;
    use idearm_domain::port::ExecutionEnvironmentProvider;
    use idearm_infrastructure::process::HostExecutionEnvironmentProvider;

    let (project, staging) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    // The command interpreter stands in for the user's program: it ends with the code it is told to.
    let shell = std::path::Path::new(&std::env::var("SystemRoot").unwrap())
        .join("System32")
        .join("cmd.exe");
    let executable = project.path().join("main.exe");
    fs::copy(shell, &executable).unwrap();
    let spec = LaunchSpec {
        executable,
        project_root: project.path().to_path_buf(),
        resources: Vec::new(),
        args: ["/c", "exit", "7"].map(str::to_string).to_vec(),
        keep_open: false,
        cycles: "auto".into(),
        memsize: LaunchSpec::DEFAULT_MEMSIZE,
        staging_directory: staging.path().to_path_buf(),
        environment_installation: ToolInstallation::registered("host", "1", "host", HostKind::Win64),
    };

    let session = HostExecutionEnvironmentProvider::new().launch(spec).unwrap();
    assert_eq!(session.state(), SessionState::Running);
    assert!(!session.interactive());
    let exit = session
        .wait_exit(Duration::from_secs(60))
        .expect("the program never ended");
    assert_eq!((exit.exit_code, exit.was_stopped), (7, false));

    session.close();
    assert!(
        !session.staging_directory().exists(),
        "closing the run removes its staging copy"
    );
}
