//! The workflows end to end with the real tools of this machine: TASM and DOSBox
//! for a DOS project, NASM, GNU ld and GDB for a native one. They are skipped by
//! default, as the Java `local-tools` profile skips them:
//! `cargo test -p idearm-cli --test local_tools -- --ignored`.

// The native workflow is only checked on Windows and Linux, so its helpers are unused elsewhere.
#![cfg_attr(not(any(windows, target_os = "linux")), allow(dead_code, unused_imports))]

mod common;

use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;

use common::run;
use idearm_application::{CreateProject, ProjectOptions};
use idearm_domain::debug::{Breakpoint, DebugEvent, DebugLaunchSpec};
use idearm_domain::execution::{LaunchSpec, SessionState, dosbox};
use idearm_domain::port::{
    DebugEnvironmentProvider, DebugEventSink, DebugSession, ExecutionEnvironmentProvider, ProjectRepository,
    ToolRegistry,
};
use idearm_emu8086::{Emu8086Debugger, SourceMap, StopReason};
use idearm_infrastructure::persistence::TomlProjectRepository;
use idearm_infrastructure::process::{GdbDebugEnvironmentProvider, JobProcessLauncher};
use idearm_infrastructure::tools::DefaultToolRegistry;
use idearm_infrastructure::workspace::staging_location;
use idearm_toolchain_dos::execution::DosBoxExecutionEnvironmentProvider;

/// A copy of `examples/hello` of the repository, a TASM project, with the directory that holds
/// it. Each test builds in its own copy, so they can run in parallel and leave the example clean.
fn hello_copy() -> (tempfile::TempDir, PathBuf) {
    let hello = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../examples/hello");
    assert!(
        hello.join("idearm.toml").is_file(),
        "examples/hello/idearm.toml must exist at: {}",
        hello.display()
    );
    let parent = tempfile::tempdir().unwrap();
    let root = parent.path().join("hello");
    fs::create_dir_all(root.join("src")).unwrap();
    for file in ["idearm.toml", "src/main.asm"] {
        fs::copy(hello.join(file), root.join(file)).unwrap();
    }
    (parent, root)
}

/// The files under `directory`, relative to it, as they are spelled on disk.
fn files_under(directory: &Path) -> BTreeSet<String> {
    fn collect(root: &Path, directory: &Path, found: &mut BTreeSet<String>) {
        for entry in fs::read_dir(directory).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                collect(root, &path, found);
            } else {
                found.insert(path.strip_prefix(root).unwrap().to_string_lossy().replace('\\', "/"));
            }
        }
    }
    let mut found = BTreeSet::new();
    collect(directory, directory, &mut found);
    found
}

fn names(expected: &[&str]) -> BTreeSet<String> {
    expected.iter().map(|name| name.to_string()).collect()
}

#[test]
#[ignore = "needs TASM, TLINK and DOSBox on this machine"]
fn builds_and_cleans_hello_project_end_to_end() {
    let (_parent, hello) = hello_copy();
    let project = hello.to_str().unwrap();

    let built = run(&["build", project, "--config", "release"]);
    assert_eq!(built.code, 0, "Build must succeed with exit code 0. Err: {}", built.err);

    let release = hello.join("build").join("release");
    let executable = release.join("bin").join("main.exe");
    assert!(executable.is_file(), "Built binary main.exe must exist");
    assert!(
        fs::metadata(&executable).unwrap().len() > 0,
        "Built binary main.exe must not be empty"
    );
    // DOS writes MAIN.EXE inside the emulator; the project must receive the planned lower-case names.
    assert_eq!(
        files_under(&release),
        names(&["obj/main.obj", "lst/main.lst", "bin/main.exe", "map/main.map"])
    );

    assert_eq!(run(&["clean", project]).code, 0, "Clean must succeed with exit code 0");
    assert!(!executable.exists(), "Binary must be removed after clean");
}

/// Fails until the DOS distribution packager is ported: the composition only has the native one.
#[test]
#[ignore = "needs TASM, TLINK and DOSBox on this machine"]
fn packages_hello_world_project_successfully() {
    let (_parent, hello) = hello_copy();
    let project = hello.to_str().unwrap();

    let packaged = run(&["dist", project]);
    assert_eq!(
        packaged.code, 0,
        "Packaging hello should exit with 0. Out: {} Err: {}",
        packaged.out, packaged.err
    );

    let distribution = hello.join("dist");
    assert!(distribution.is_dir(), "dist/ directory must be generated");
    // Compared as stored on disk: Windows would find MAIN.EXE under any spelling.
    assert_eq!(
        files_under(&distribution),
        names(&[".idearm-generated", "main.exe", "dosbox.conf", "run.bat", "readme.txt"])
    );

    run(&["clean", project]);
    assert!(!distribution.exists(), "Clean must remove dist/ directory");
    assert!(!hello.join("build").exists(), "Clean must remove build/ directory");
}

/// The owner's hand check 4 on the real program: a copy of `examples/hello` is built with the
/// tools of this machine and stepped in the built-in emulator. After `mov dx, OFFSET message`
/// DX points at the text, whatever offset the linker gave it.
#[test]
#[ignore = "needs TASM, TLINK and DOSBox on this machine"]
fn dx_points_at_the_message_after_it_is_loaded_in_a_built_copy_of_hello() {
    let (_parent, root) = hello_copy();
    let built = run(&["build", root.to_str().unwrap(), "--config", "debug"]);
    assert_eq!(built.code, 0, "Build failed.\n{}{}", built.out, built.err);

    let source = fs::read_to_string(root.join("src/main.asm")).unwrap();
    let listing: String = fs::read(root.join("build/debug/lst/main.lst"))
        .unwrap()
        .into_iter()
        .map(char::from)
        .collect();
    let map = SourceMap::parse_listing_with_source("src/main.asm", &listing, &source.lines().collect::<Vec<_>>());
    let message_line = line_of(&root, "message DB 'Hello from IDEARM!', 13, 10, '$'");
    let message_offset = map
        .find_data_offset("src/main.asm", message_line)
        .expect("the listing places message");
    let program = root.join("build/debug/bin/main.exe");
    let mut debugger = Emu8086Debugger::launch_file(&program, &[], map, &[], |_| {}).unwrap();

    let load = line_of(&root, "mov dx, OFFSET message");
    while debugger.location().map(|location| location.line) != Some(load) {
        assert_eq!(debugger.step_into(), StopReason::Paused);
    }
    // DX starts at 0, which is also the offset expected: a value of its own shows the write.
    debugger.cpu_mut().registers.dx = 0xFFFF;
    assert_eq!(debugger.step_into(), StopReason::Paused);

    let registers = debugger.registers();
    assert_eq!(
        debugger.location().map(|location| location.line),
        Some(line_of(&root, "mov ah, 09h"))
    );
    assert_eq!(registers.dx, message_offset);
    assert_eq!(debugger.read_memory(registers.ds, registers.dx, 5).bytes, b"Hello");
    assert_eq!(
        debugger.evaluate_variable("src/main.asm", message_line, 1),
        Some(u64::from(b'H'))
    );
    // With this source and TASM/TLINK that offset is 0000h: message opens the data segment.
    assert_eq!(registers.dx, 0x0000);
}

/// A DOS program runs in the DOSBox the IDE picks by itself (0.74-3 first) and its
/// exit code comes back. No assembler is needed: the program is five bytes.
#[test]
#[ignore = "needs DOSBox on this machine; it opens the emulator window"]
fn a_dos_program_ends_with_its_exit_code_in_the_automatic_dosbox() {
    /// `MOV AX,4C07h / INT 21h`: ends with exit code 7.
    const EXIT_7: [u8; 5] = [0xB8, 0x07, 0x4C, 0xCD, 0x21];

    let emulator = DefaultToolRegistry::system()
        .find(dosbox::AUTO)
        .expect("No DOSBox is installed or registered.");
    let project = tempfile::tempdir().unwrap();
    let program = project.path().join("exit7.com");
    fs::write(&program, EXIT_7).unwrap();
    let spec = LaunchSpec {
        executable: program,
        project_root: project.path().to_path_buf(),
        resources: Vec::new(),
        args: Vec::new(),
        keep_open: false,
        cycles: "auto".into(),
        memsize: 16,
        staging_directory: staging_location::resolve(),
        environment_installation: emulator.clone(),
    };

    let session = DosBoxExecutionEnvironmentProvider::new(Arc::new(JobProcessLauncher::new()))
        .launch(spec)
        .unwrap();
    let exit = session
        .wait_exit(Duration::from_secs(60))
        .expect("the program ends within a minute");
    session.close();
    assert_eq!(
        exit.exit_code,
        7,
        "{} ({} {})",
        exit.message,
        emulator.tool_id,
        emulator.executable.display()
    );
}

/// What a program prints is on the emulated screen, at its top: the session clears the emulator's
/// banner and mount messages first. The program proves it itself, by copying the text screen to a file.
#[test]
#[ignore = "needs DOSBox on this machine; it opens the emulator window"]
fn what_a_dos_program_prints_is_at_the_top_of_the_emulated_screen() {
    /// Prints "On screen" (INT 21h, AH=09h), writes the 4000 bytes of the text screen at B800:0000 to
    /// SCREEN.BIN (AH=3Ch, 40h, 3Eh) and ends with exit code 0.
    #[rustfmt::skip]
    const PRINT_AND_COPY_THE_SCREEN: &[u8] = &[
        0xB4, 0x09, 0xBA, 0x29, 0x01, 0xCD, 0x21,             // mov ah,09h / mov dx,message / int 21h
        0xB4, 0x3C, 0x31, 0xC9, 0xBA, 0x33, 0x01, 0xCD, 0x21, // mov ah,3Ch / xor cx,cx / mov dx,name / int 21h
        0x89, 0xC3, 0xB8, 0x00, 0xB8, 0x8E, 0xD8,             // mov bx,ax / mov ax,0B800h / mov ds,ax
        0x31, 0xD2, 0xB9, 0xA0, 0x0F, 0xB4, 0x40, 0xCD, 0x21, // xor dx,dx / mov cx,4000 / mov ah,40h / int 21h
        0xB4, 0x3E, 0xCD, 0x21, 0xB8, 0x00, 0x4C, 0xCD, 0x21, // mov ah,3Eh / int 21h / mov ax,4C00h / int 21h
        b'O', b'n', b' ', b's', b'c', b'r', b'e', b'e', b'n', b'$',
        b'S', b'C', b'R', b'E', b'E', b'N', b'.', b'B', b'I', b'N', 0,
    ];

    let emulator = DefaultToolRegistry::system()
        .find(dosbox::AUTO)
        .expect("No DOSBox is installed or registered.");
    let project = tempfile::tempdir().unwrap();
    let program = project.path().join("screen.com");
    fs::write(&program, PRINT_AND_COPY_THE_SCREEN).unwrap();
    let spec = LaunchSpec {
        executable: program,
        project_root: project.path().to_path_buf(),
        resources: Vec::new(),
        args: Vec::new(),
        keep_open: false,
        cycles: "auto".into(),
        memsize: 16,
        staging_directory: staging_location::resolve(),
        environment_installation: emulator,
    };

    let session = DosBoxExecutionEnvironmentProvider::new(Arc::new(JobProcessLauncher::new()))
        .launch(spec)
        .unwrap();
    let exit = session
        .wait_exit(Duration::from_secs(60))
        .expect("the program ends within a minute");
    let cells = fs::read(session.staging_directory().join("SCREEN.BIN"));
    session.close();
    assert_eq!(exit.exit_code, 0, "{}", exit.message);

    // A text cell is a character and its colour: the characters are the even bytes, 80 to a row.
    let characters: Vec<u8> = cells
        .expect("the program copied the screen")
        .into_iter()
        .step_by(2)
        .collect();
    let rows: Vec<String> = characters
        .chunks(80)
        .map(|row| String::from_utf8_lossy(row).trim_end().to_string())
        .collect();
    assert_eq!(rows.len(), 25, "{rows:?}");
    assert_eq!(rows[0], "On screen", "{rows:?}");
    assert!(
        rows[1..].iter().all(String::is_empty),
        "nothing else is on the screen: {rows:?}"
    );
}

#[cfg(windows)]
#[test]
#[ignore = "needs NASM, GNU ld and GDB on this machine; the program opens a console window"]
fn a_new_windows_project_builds_runs_and_debugs() {
    for (profile, cpu, call_line) in [
        ("win-pe64-console", "x86-64", "call WriteFile"),
        ("win-pe32-console", "80386", "call _WriteFile@20"),
    ] {
        build_run_and_debug(profile, cpu, call_line, "main.exe");
    }
}

#[cfg(target_os = "linux")]
#[test]
#[ignore = "needs NASM, GNU ld and GDB on this machine"]
fn a_new_linux_project_builds_runs_and_debugs() {
    let out = build_run_and_debug("linux-elf64", "x86-64", "syscall", "main");
    // Without a console window of its own, the program prints where it was started.
    assert!(out.contains("Hello from 64-bit Linux Assembly!"), "{out}");
}

/// On Linux the debugged program would share GDB's input, which carries the IDE's
/// commands; a program reading the keyboard must get an empty input instead of
/// swallowing them and hanging the session.
#[cfg(target_os = "linux")]
#[test]
#[ignore = "needs NASM, GNU ld and GDB on this machine"]
fn a_linux_program_reading_the_keyboard_under_gdb_reaches_its_breakpoint() {
    const AFTER_READ: &str = "mov edi, eax                ; after the read: exit with the number of bytes read";

    let parent = tempfile::tempdir().unwrap();
    let staging = tempfile::tempdir().unwrap();
    let root = create(parent.path(), "reader", "linux-elf64", "x86-64");
    let source = [
        "global main",
        "section .bss",
        "    buffer resb 16",
        "section .text",
        "main:",
        "    xor eax, eax                ; sys_read from stdin",
        "    xor edi, edi",
        "    lea rsi, [rel buffer]",
        "    mov edx, 16",
        "    syscall",
        &format!("    {AFTER_READ}"),
        "    mov eax, 60",
        "    syscall",
        "",
    ];
    fs::write(root.join("src/main.asm"), source.join("\n")).unwrap();

    let built = run(&["build", root.to_str().unwrap(), "--config", "debug"]);
    assert_eq!(built.code, 0, "{}{}", built.out, built.err);
    let after_read = line_of(&root, AFTER_READ);

    let (session, paused) = debug(&root, &root.join("build/debug/bin/main"), after_read, staging.path());
    assert_eq!(
        first_pause(&paused, "The program never got past its read").1,
        after_read
    );

    session.resume();
    let exit = session
        .wait_exit(Duration::from_secs(30))
        .expect("the program ends")
        .unwrap();
    assert_eq!(exit.exit_code, 0, "An empty input reads 0 bytes");
    session.close().unwrap();
}

/// A new NASM project in `parent`, as the workbench would create it.
fn create(parent: &Path, name: &str, profile: &str, cpu: &str) -> PathBuf {
    let options = ProjectOptions {
        target_profile: Some(profile.into()),
        cpu: Some(cpu.into()),
        toolchain_id: Some("nasm".into()),
        ..ProjectOptions::default()
    };
    CreateProject::new(&TomlProjectRepository::new())
        .create_in_parent(parent, name, &options)
        .unwrap();
    parent.join(name)
}

/// The 1-based line of `src/main.asm` that reads `text` once its indentation is dropped.
fn line_of(root: &Path, text: &str) -> u32 {
    let source = fs::read_to_string(root.join("src/main.asm")).unwrap();
    let index = source.lines().position(|line| line.trim() == text);
    index.unwrap_or_else(|| panic!("The source contains {text}")) as u32 + 1
}

type Pauses = Arc<Mutex<Vec<(String, u32)>>>;

/// Starts `executable` under GDB with one breakpoint in `src/main.asm`.
fn debug(root: &Path, executable: &Path, line: u32, staging: &Path) -> (Arc<dyn DebugSession>, Pauses) {
    let gdb = DefaultToolRegistry::system()
        .find("gdb")
        .expect("GDB is not installed on this machine");
    let paused = Pauses::default();
    let sink: DebugEventSink = {
        let paused = Arc::clone(&paused);
        Arc::new(move |event| {
            if let DebugEvent::Paused { file, line, .. } = event {
                paused.lock().unwrap().push((file, line));
            }
        })
    };
    let spec = DebugLaunchSpec {
        executable: executable.to_path_buf(),
        project_root: root.to_path_buf(),
        resources: Vec::new(),
        args: Vec::new(),
        environment_installation: gdb.clone(),
        debugger_installation: gdb,
        breakpoints: vec![Breakpoint::new("src/main.asm", line, true).unwrap()],
        staging_directory: staging.to_path_buf(),
        debugger_kind: "gdb".into(),
        listings: Vec::new(),
    };
    (
        GdbDebugEnvironmentProvider::new().launch_debug(spec, sink).unwrap(),
        paused,
    )
}

/// The first place the session stopped, waiting up to ten seconds for it.
fn first_pause(paused: &Pauses, otherwise: &str) -> (String, u32) {
    for _ in 0..100 {
        if let Some(first) = paused.lock().unwrap().first() {
            return first.clone();
        }
        thread::sleep(Duration::from_millis(100));
    }
    panic!("{otherwise}");
}

/// A new project builds, runs with the right exit code (in its console window on
/// Windows, through this console on Linux), stops on a source line under GDB,
/// and is packaged and cleaned. Returns what the build and the run printed.
#[cfg(any(windows, target_os = "linux"))]
fn build_run_and_debug(profile: &str, cpu: &str, call_line: &str, program: &str) -> String {
    let parent = tempfile::tempdir().unwrap();
    let staging = tempfile::tempdir().unwrap();
    let root = create(parent.path(), "hello", profile, cpu);
    let project = root.to_str().unwrap();
    // No key press is needed to close the program's window.
    let repository = TomlProjectRepository::new();
    let mut created = repository.load(&root).unwrap();
    created.run.keep_open = false;
    repository.save(&root, &created).unwrap();

    let built = run(&["build", project, "--config", "debug"]);
    assert_eq!(built.code, 0, "Build failed.\n{}{}", built.out, built.err);
    let executable = root.join("build/debug/bin").join(program);
    assert!(executable.is_file());
    assert!(!root.join("obj").exists(), "Outputs never land in the project root");
    assert!(!root.join("bin").exists(), "Outputs never land in the project root");

    let ran = run(&["run", project]);
    assert_eq!(ran.code, 0, "Run failed.\n{}{}", ran.out, ran.err);

    let line = line_of(&root, call_line);
    let (session, paused) = debug(&root, &executable, line, staging.path());
    let (file, stopped_at) = first_pause(&paused, "GDB never stopped at the breakpoint");
    assert!(file.replace('\\', "/").ends_with("main.asm"), "{file}");
    assert_eq!(stopped_at, line);

    session.resume();
    let exit = session
        .wait_exit(Duration::from_secs(30))
        .expect("the program ends")
        .unwrap();
    assert_eq!(exit.exit_code, 0);
    assert_eq!(session.state(), SessionState::Exited);
    session.close().unwrap();

    // A native distribution has no launcher script; printing its name used to fail a successful package.
    let packaged = run(&["dist", project]);
    assert_eq!(packaged.code, 0, "Dist failed.\n{}{}", packaged.out, packaged.err);
    assert!(packaged.out.contains("packaged successfully"), "{}", packaged.out);
    assert!(!packaged.out.contains("Launcher:"), "{}", packaged.out);

    assert_eq!(run(&["clean", project]).code, 0);
    assert!(!executable.exists());
    built.out + &ran.out
}
