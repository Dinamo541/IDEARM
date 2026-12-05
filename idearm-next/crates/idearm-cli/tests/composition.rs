//! What the composition root wires, exercised without any external tool: every
//! port the use cases resolve at run time has its providers, the default DOS
//! debugger works end to end, and a run can never be staged inside the project.

use std::fs;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use idearm_cli::composition::Composition;
use idearm_domain::debug::{Breakpoint, DebugCapability, DebugEvent, DebugLaunchSpec, RegisterState};
use idearm_domain::execution::LaunchSpec;
use idearm_domain::model::{HostKind, ToolInstallation, target_profiles};
use idearm_domain::port::{DebugEnvironmentProvider, DebugEventSink};
use idearm_infrastructure::tools::DefaultToolRegistry;

/// The providers of this program, with no tools and a staging folder nothing is written to.
fn composition() -> Composition {
    Composition::new(DefaultToolRegistry::empty(), &staging_folder())
}

fn staging_folder() -> PathBuf {
    std::env::temp_dir().join("idearm-cli-composition-test")
}

#[test]
fn the_staging_folder_is_the_one_the_location_names() {
    assert_eq!(composition().staging_root, staging_folder());
}

#[test]
fn toolchains_are_wired() {
    let composition = composition();
    let ids: Vec<&str> = composition.toolchains().iter().map(|provider| provider.id()).collect();
    for expected in ["borland-tasm", "microsoft-masm", "nasm"] {
        assert_eq!(ids.iter().filter(|id| **id == expected).count(), 1, "{ids:?}");
    }
}

#[test]
fn execution_environments_are_wired() {
    let composition = composition();
    let ids: Vec<&str> = composition
        .execution_environments()
        .iter()
        .map(|provider| provider.id())
        .collect();
    assert!(ids.contains(&"dosbox"), "{ids:?}");
    assert!(ids.contains(&"host"), "{ids:?}");
}

#[test]
fn debug_environments_are_wired() {
    let composition = composition();
    let ids: Vec<&str> = composition
        .debug_environments()
        .iter()
        .map(|provider| provider.id())
        .collect();
    assert!(ids.contains(&"gdb"), "{ids:?}");
    assert!(ids.contains(&"emu8086"), "{ids:?}");
}

#[test]
fn dist_packagers_are_wired() {
    let composition = composition();
    let packagers = composition.dist_packagers();
    assert!(
        !packagers.is_empty(),
        "Packaging a project needs at least one packager."
    );
    let targets = [
        target_profiles::win_pe64_console(),
        target_profiles::win_pe32_console(),
        target_profiles::linux_elf64(),
        target_profiles::dos_exe_16(),
    ];
    for native in targets {
        assert!(
            packagers.iter().any(|packager| packager.supports(&native)),
            "{}",
            native.id
        );
    }
}

/// A .COM program, loaded at 0100h:
///
/// ```text
/// 0100  B8 34 12   MOV AX, 1234h
/// 0103  BB 78 56   MOV BX, 5678h
/// 0106  B8 00 4C   MOV AX, 4C00h
/// 0109  CD 21      INT 21h
/// ```
const PROGRAM: [u8; 11] = [0xB8, 0x34, 0x12, 0xBB, 0x78, 0x56, 0xB8, 0x00, 0x4C, 0xCD, 0x21];

/// A listing in TASM's layout, which is how the debugger learns which line each
/// instruction belongs to. TASM numbers a tiny-model listing from 0100h, where a
/// .COM program is loaded.
const LISTING: &str = concat!(
    "Turbo Assembler\t Version 4.1\t    09/14/26 22:51:55\t    Page 1\n",
    "main.asm\n",
    "\n",
    "      1\t\t\t\t     .MODEL tiny\n",
    "      2\t0000\t\t\t     .CODE\n",
    "      3\t0100\t\t\t     ORG 100h\n",
    "      4\t0100  B8 3412\t\t\t mov ax, 1234h\n",
    "      5\t0103  BB 7856\t\t\t mov bx, 5678h\n",
    "      6\t0106  B8 4C00\t\t\t mov ax, 4C00h\n",
    "      7\t0109  CD 21\t\t\t int 21h\n",
    "      8\t\t\t\t     END\n",
);

const SOURCE: &str = ".MODEL tiny\n.CODE\nORG 100h\nmov ax, 1234h\nmov bx, 5678h\nmov ax, 4C00h\nint 21h\nEND\n";

/// The source line of the first instruction.
const FIRST_LINE: u32 = 4;

/// Where the session stopped: the file, the line and the registers there.
type Pause = (String, u32, RegisterState);

fn pauses(events: &Mutex<Vec<DebugEvent>>) -> Vec<Pause> {
    let events = events.lock().unwrap();
    let paused = events.iter().filter_map(|event| match event {
        DebugEvent::Paused { file, line, registers } => Some((file.clone(), *line, registers.clone())),
        _ => None,
    });
    paused.collect()
}

/// Waits for the `expected`-th pause, because the emulator runs the program on its own thread.
fn await_pause(events: &Mutex<Vec<DebugEvent>>, expected: usize) -> Pause {
    let deadline = Instant::now() + Duration::from_secs(5);
    loop {
        let mut seen = pauses(events);
        if seen.len() >= expected {
            return seen.pop().unwrap();
        }
        assert!(
            Instant::now() < deadline,
            "Only {} pauses arrived, expected {expected}",
            seen.len()
        );
        thread::sleep(Duration::from_millis(5));
    }
}

/// The path the workbench takes when a new DOS project is debugged, so it is the
/// one that must work: stop on the first line, step, read the registers, see the
/// machine code, and stop on a breakpoint.
#[test]
fn a_student_can_step_through_a_dos_program_and_read_its_registers() {
    let project = tempfile::tempdir().unwrap();
    let executable = project.path().join("main.com");
    fs::write(&executable, PROGRAM).unwrap();
    fs::write(project.path().join("main.asm"), SOURCE).unwrap();
    fs::write(project.path().join("main.lst"), LISTING).unwrap();

    let emulator_tool = ToolInstallation::registered("emu8086", "1.0", "emu8086", HostKind::Win32Console);
    let spec = DebugLaunchSpec {
        executable,
        project_root: project.path().to_path_buf(),
        resources: Vec::new(),
        args: Vec::new(),
        environment_installation: emulator_tool.clone(),
        debugger_installation: emulator_tool,
        breakpoints: vec![Breakpoint::new("main.asm", FIRST_LINE + 2, true).unwrap()],
        staging_directory: project.path().join("staging"),
        debugger_kind: "emu8086".into(),
        listings: vec![("main.asm".into(), project.path().join("main.lst"))],
    };

    let composition = composition();
    let environments = composition.debug_environments();
    let emulator: &dyn DebugEnvironmentProvider = *environments
        .iter()
        .find(|provider| provider.id().eq_ignore_ascii_case("emu8086"))
        .expect("The built-in emulator is not wired as a debug environment provider.");

    let events = Arc::new(Mutex::new(Vec::new()));
    let sink: DebugEventSink = {
        let events = Arc::clone(&events);
        Arc::new(move |event| events.lock().unwrap().push(event))
    };
    let session = emulator.launch_debug(spec, sink).unwrap();

    // Everything the panels need is declared, so the workbench offers it.
    let capabilities = session.capabilities();
    for needed in [
        DebugCapability::Step,
        DebugCapability::Registers,
        DebugCapability::Memory,
        DebugCapability::Disassembly,
        DebugCapability::Pause,
    ] {
        assert!(capabilities.contains(&needed), "{needed:?}");
    }

    // It stops on the program's first line before running anything.
    let (file, line, registers) = await_pause(&events, 1);
    assert_eq!((file.as_str(), line, registers.ax), ("main.asm", FIRST_LINE, 0x0000));

    // The machine code of that line, which is what the listing said it would be.
    let instructions = session.disassemble(2);
    assert_eq!(instructions[0].text, "MOV AX, 1234h");
    assert_eq!(instructions[0].bytes, "B8 34 12");
    assert!(instructions[0].current);
    assert_eq!(instructions[1].text, "MOV BX, 5678h");

    // One step: the next line, with the register the first line wrote.
    session.step_into();
    let (_, line, registers) = await_pause(&events, 2);
    assert_eq!((line, registers.ax), (FIRST_LINE + 1, 0x1234));

    // Continue: it stops on the breakpoint, not at the end.
    session.resume();
    let (_, line, registers) = await_pause(&events, 3);
    assert_eq!((line, registers.bx), (FIRST_LINE + 2, 0x5678));

    // And from there it runs to the DOS exit call.
    session.resume();
    let exit = session
        .wait_exit(Duration::from_secs(5))
        .expect("the program ends")
        .unwrap();
    assert_eq!(exit.exit_code, 0, "{}", exit.message);
    session.close().unwrap();
}

/// Security and isolation (ADR-002): a program running in execution staging can
/// never touch or delete files of the project's source tree, so staging inside
/// the project is refused before anything is started.
#[test]
fn project_source_tree_remains_intact_during_isolated_execution() {
    let workspace = tempfile::tempdir().unwrap();
    let project_root = workspace.path().join("sandbox-test-project");
    let source_directory = project_root.join("src");
    fs::create_dir_all(&source_directory).unwrap();
    let source_file = source_directory.join("main.asm");
    let original = "; Sensitive source file that must never be deleted\nMOV AX, 4C00h\nINT 21h\n";
    fs::write(&source_file, original).unwrap();

    let binaries = project_root.join("build").join("debug").join("bin");
    fs::create_dir_all(&binaries).unwrap();
    let executable = binaries.join("main.exe");
    fs::write(&executable, "MOCK_EXECUTABLE").unwrap();

    let rogue = LaunchSpec {
        executable,
        project_root: project_root.clone(),
        resources: Vec::new(),
        args: Vec::new(),
        keep_open: false,
        cycles: "auto".into(),
        memsize: 16,
        // Trying to stage directly inside src.
        staging_directory: source_directory.clone(),
        environment_installation: ToolInstallation::registered("dosbox", "0.74", "dosbox.exe", HostKind::Win64),
    };

    let composition = composition();
    let environments = composition.execution_environments();
    let dosbox = environments
        .iter()
        .find(|provider| provider.id() == "dosbox")
        .expect("DOSBox is wired");
    let refusal = match dosbox.launch(rogue) {
        Ok(_) => panic!("Launching staging inside the project root must be rejected!"),
        Err(refusal) => refusal,
    };
    assert_eq!(refusal.code, "execution.staging.insideProject");

    let left_behind: Vec<PathBuf> = fs::read_dir(&source_directory)
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .collect();
    assert_eq!(left_behind, std::slice::from_ref(&source_file));
    assert_eq!(fs::read_to_string(&source_file).unwrap(), original);
}
