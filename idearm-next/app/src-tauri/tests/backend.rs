//! The tests of the shell. They compile `src/backend` on their own, with its unit tests, instead of
//! linking the library: on Windows a test program that links Tauri's dialogs needs the manifest of the
//! application to start, and only the application itself is built with it.

// The commands use more of the backend than these tests do.
#[allow(dead_code)]
#[path = "../src/backend/mod.rs"]
mod backend;

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, mpsc};
use std::time::Duration;

use idearm_contract::{
    Deletion, DocumentRef, EntryKind, FolderSetup, LoadedProjectProperties, ProjectChoices, ProjectProperties,
    RecentKind, SessionDocument, SessionState, Severity, TargetFamily, TextPosition,
};
use idearm_domain::model::{HostKind, ToolInstallation, WindowPlacement};
use idearm_infrastructure::tools::DefaultToolRegistry;
use idearm_infrastructure::workspace::staging_location::SystemStagingLocation;

use backend::composition::Composition;
use backend::{Backend, wire};

const CONTRACT: &str = include_str!("../../../crates/idearm-contract/src/commands.rs");

#[test]
fn every_command_of_the_contract_is_registered_and_nothing_else() {
    let declared: BTreeSet<&str> = CONTRACT
        .lines()
        .filter_map(|line| line.strip_prefix("pub const ")?.split('"').nth(1))
        .collect();
    let shell = include_str!("../src/lib.rs");
    let handler = shell
        .split_once("generate_handler![")
        .and_then(|(_, rest)| rest.split_once("])"))
        .expect("handler");
    let registered: BTreeSet<&str> = handler
        .0
        .lines()
        .filter_map(|line| line.trim().strip_suffix(',')?.strip_prefix("commands::"))
        .collect();

    assert!(
        declared.contains("terminal_start") && declared.contains("hover"),
        "{declared:?}"
    );
    assert_eq!(registered, declared);
}

#[test]
fn every_command_the_frontend_invokes_is_in_the_contract() {
    let client = include_str!("../../src/contract/api.ts");
    let invoked: BTreeSet<&str> = client
        .split("invoke<")
        .skip(1)
        .filter_map(|call| call.split_once("(\"")?.1.split('"').next())
        .collect();

    assert!(invoked.len() > 30, "{invoked:?}");
    for command in invoked {
        assert!(
            CONTRACT.contains(&format!("\"{command}\"")),
            "{command} is not a command of the contract"
        );
    }
}

/// A project of its own under the system temporary folder, removed when dropped.
struct Sandbox(PathBuf);

impl Sandbox {
    fn new() -> Self {
        static NEXT: AtomicU32 = AtomicU32::new(0);
        let name = format!(
            "idearm-shell-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::SeqCst)
        );
        let folder = std::env::temp_dir().join(name);
        let example = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../examples/hello");
        fs::create_dir_all(folder.join("project/src")).unwrap();
        fs::create_dir_all(folder.join("settings")).unwrap();
        for file in ["idearm.toml", "src/main.asm"] {
            fs::copy(example.join(file), folder.join("project").join(file)).unwrap();
        }
        Self(folder)
    }

    fn project(&self) -> String {
        wire::path(&self.0.join("project"))
    }

    fn backend(&self) -> Backend {
        Backend::new(Composition::with(&self.0.join("settings"), Duration::from_secs(60)))
    }

    /// A backend whose only tools are the ones registered in the sandbox: it detects nothing on this
    /// machine and remembers its tools in a file of its own.
    fn backend_without_tools(&self) -> Backend {
        let tools = DefaultToolRegistry::with_config(false, Some(self.0.join("settings/tools.toml")));
        Backend::new(Composition::with_tools(
            &self.0.join("settings"),
            Duration::from_secs(60),
            tools,
            &SystemStagingLocation,
        ))
    }

    /// A folder with a file the detector takes for Turbo Assembler 4.1.
    fn tasm_folder(&self, name: &str) -> PathBuf {
        let folder = self.0.join(name);
        fs::create_dir_all(folder.join("bin")).unwrap();
        fs::write(folder.join("bin/TASM.EXE"), "MZ Turbo Assembler Version 4.1 ").unwrap();
        folder
    }

    fn document(&self, text: &str) -> DocumentRef {
        let project_root = Some(self.project());
        DocumentRef {
            project_root,
            path: Some("src/main.asm".into()),
            name: "main.asm".into(),
            text: text.into(),
        }
    }
}

impl Drop for Sandbox {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

#[test]
fn a_project_file_is_read_and_written_and_a_path_outside_it_is_refused() {
    let sandbox = Sandbox::new();
    let backend = sandbox.backend();
    let root = sandbox.project();
    fs::write(sandbox.0.join("outside.txt"), "private").unwrap();

    let opened = backend.open_project(root.clone()).unwrap();
    let entry = backend.read_file(Some(&root), opened.entry.clone(), None).unwrap();
    assert!(entry.text.contains("END main"));
    backend
        .write_file(Some(&root), "src/extra.inc", "; extra\n", "utf-8")
        .unwrap();
    assert_eq!(
        backend
            .read_file(Some(&root), "src/extra.inc".into(), None)
            .unwrap()
            .text,
        "; extra\n"
    );
    let listed = backend.list_directory(&root, "src").unwrap();
    assert_eq!(
        listed.iter().map(|entry| entry.path.as_str()).collect::<Vec<_>>(),
        ["src/extra.inc", "src/main.asm"]
    );

    let read = backend
        .read_file(Some(&root), "../outside.txt".into(), None)
        .unwrap_err();
    assert_eq!(read.code, "file.outside-project");
    let written = backend
        .write_file(Some(&root), "../outside.txt", "changed", "utf-8")
        .unwrap_err();
    assert_eq!(written.code, "file.outside-project");
    assert_eq!(fs::read_to_string(sandbox.0.join("outside.txt")).unwrap(), "private");
    // Windows finds the project under any letter case, so the check must too.
    if cfg!(windows) {
        let shouted = backend
            .read_file(Some(&root.to_uppercase()), "SRC/MAIN.ASM".into(), None)
            .unwrap();
        assert_eq!(shouted.text, entry.text);
    }
    // A file opened on its own is named by its absolute path.
    let alone = wire::path(&sandbox.0.join("outside.txt"));
    assert_eq!(backend.read_file(None, alone, None).unwrap().text, "private");
}

#[test]
fn the_session_is_empty_the_first_time_and_is_kept_for_the_next_backend() {
    let sandbox = Sandbox::new();
    assert_eq!(sandbox.backend().load_session(), SessionState::default());

    let document = |project_root: Option<&str>, path: &str, line| SessionDocument {
        project_root: project_root.map(str::to_string),
        path: path.into(),
        caret: TextPosition { line, column: 3 },
    };
    let session = SessionState {
        folder: Some(sandbox.project()),
        documents: vec![
            document(Some(&sandbox.project()), "src/main.asm", 9),
            document(None, "C:/x/alone.asm", 1),
        ],
        active: Some(1),
    };
    sandbox.backend().save_session(session.clone()).unwrap();
    assert_eq!(sandbox.backend().load_session(), session);

    // A file nobody can read as a session does not stop the start.
    fs::write(sandbox.0.join("settings/session.json"), "{ not json").unwrap();
    assert_eq!(sandbox.backend().load_session(), SessionState::default());

    assert_eq!(sandbox.backend().window_placement(), None);
    let placement = WindowPlacement {
        x: -900,
        y: 20,
        width: 1000,
        height: 700,
        maximized: true,
    };
    sandbox.backend().save_window_placement(&placement);
    assert_eq!(sandbox.backend().window_placement(), Some(placement));
}

#[test]
fn a_file_tells_its_line_ending_and_is_reopened_and_checked_in_a_chosen_encoding() {
    let sandbox = Sandbox::new();
    let backend = sandbox.backend();
    let root = sandbox.project();
    // The word for "year" in Spanish, as CP437 writes its second letter.
    fs::write(
        sandbox.0.join("project/src/dos.asm"),
        b".DATA\r\nyear DB 'a\xA4o', 36\r\n",
    )
    .unwrap();
    let read = |encoding| backend.read_file(Some(&root), "src/dos.asm".into(), encoding);

    let guessed = read(None).unwrap();
    assert_eq!(
        (guessed.encoding.as_str(), guessed.line_ending.as_str()),
        ("Windows-1252", "CRLF")
    );
    let reopened = read(Some("CP437")).unwrap();
    assert_eq!(
        (reopened.encoding.as_str(), reopened.line_ending.as_str()),
        ("CP437", "CRLF")
    );
    assert!(reopened.text.contains("a\u{f1}o"), "{}", reopened.text);
    assert_eq!(read(Some("klingon")).unwrap_err().code, "file.encoding.unknown");

    // The same text is a problem for DOS as UTF-8 and none as CP437.
    let mut document = sandbox.document(&reopened.text);
    document.path = Some("src/dos.asm".into());
    let warned = |encoding| {
        backend
            .lint_document(&document, encoding)
            .iter()
            .any(|warning| warning.code == "lint.dos-non-ascii-string")
    };
    assert!(warned(None));
    assert!(warned(Some("UTF-8")));
    assert!(!warned(Some("CP437")));
}

#[test]
fn the_editor_queries_answer_for_the_unsaved_text_of_a_project_document() {
    let sandbox = Sandbox::new();
    let backend = sandbox.backend();
    fs::write(
        sandbox.0.join("project/src/tools.inc"),
        "show PROC\n    ret\nshow ENDP\n",
    )
    .unwrap();
    let text = "\
.MODEL small
.DATA
total DW 0
.CODE
main PROC
    mov ax, total
    call show
    sho
main ENDP
END main
";
    let document = sandbox.document(text);
    let at = |line, column| TextPosition { line, column };

    let warnings = backend.lint_document(&document, None);
    assert!(
        warnings.iter().any(|warning| warning.code == "lint.missing-exit"),
        "{warnings:?}"
    );
    assert_eq!(warnings[0].location.as_ref().unwrap().path, "src/main.asm");
    let outline = backend.outline(&document);
    assert!(
        outline
            .iter()
            .any(|item| item.name == "main" && item.kind == "procedure"),
        "{outline:?}"
    );

    let english = backend.hover(&document, at(6, 6), "en").unwrap();
    let spanish = backend.hover(&document, at(6, 6), "es").unwrap();
    assert!(english.title.starts_with("MOV") && english.knowledge_id.is_some());
    assert_ne!(english.description, spanish.description);
    // The link of the hover opens the entry it names.
    let entry = backend
        .knowledge_entry(english.knowledge_id.as_deref().unwrap(), "es", None)
        .unwrap();
    assert_eq!((entry.title.as_str(), entry.kind.as_str()), ("MOV", "instruction"));

    // A symbol of another source of the project is known without that file being open.
    let completions = backend.complete(&document, at(8, 8), "en");
    assert!(completions.iter().any(|item| item.label == "show"), "{completions:?}");
    let defined = backend.definition(&document, at(7, 11)).unwrap();
    assert_eq!((defined.path.as_str(), defined.line), ("src/tools.inc", Some(1)));
    // The unsaved text is what is searched: `total` is not in the file on disk.
    let references = backend.references(&document, at(3, 1));
    assert!(
        references
            .iter()
            .any(|found| found.path == "src/main.asm" && found.line == Some(6)),
        "{references:?}"
    );
}

/// The hover of a variable shows its value while the project is debugged: the build, the emulator
/// session, its data offsets and the hover, end to end on `examples/hello`.
#[test]
#[ignore = "needs TASM, TLINK and DOSBox on this machine"]
fn a_variable_shows_its_value_in_the_hover_while_its_project_is_debugged() {
    use idearm_contract::MemoryAddressing;
    use idearm_contract::events::DebugEvent;

    let sandbox = Sandbox::new();
    let backend = std::sync::Arc::new(sandbox.backend());
    let source = fs::read_to_string(sandbox.0.join("project/src/main.asm")).unwrap();
    let document = sandbox.document(&source);
    let load = source
        .lines()
        .position(|line| line.trim() == "mov dx, OFFSET message")
        .unwrap();
    let column = source.lines().nth(load).unwrap().find("message").unwrap() as u32 + 2;
    let live = |backend: &Backend| {
        let on_message = TextPosition {
            line: load as u32 + 1,
            column,
        };
        backend
            .hover(&document, on_message, "en")
            .unwrap()
            .symbol
            .unwrap()
            .live_value
    };
    assert_eq!(live(&backend), None, "nothing is debugged yet");

    let (sender, events) = std::sync::mpsc::channel();
    let sender = std::sync::Mutex::new(sender);
    let task = backend.debug_start(sandbox.project(), "debug".into(), move |event| {
        let _ = sender.lock().unwrap().send(event.event);
    });
    let task = task.expect("no other program runs");
    let next = |wanted: fn(&DebugEvent) -> bool| loop {
        match events
            .recv_timeout(Duration::from_secs(120))
            .expect("the session goes on")
        {
            DebugEvent::Failed { message, diagnostics } => panic!("{message} {diagnostics:?}"),
            event if wanted(&event) => break,
            _ => {}
        }
    };
    let next_pause = || next(|event| matches!(event, DebugEvent::Paused { .. }));
    // The emulator stops on the first line while it is launched; the commands answer once it is attached.
    next(|event| matches!(event, DebugEvent::Attached));

    // The value is read through DS, as the program itself would read it, so it is the variable's
    // once the program has loaded its data segment: after `mov ax, @DATA` and `mov ds, ax`.
    for _ in 0..2 {
        backend.debug_step_into(task).unwrap();
        next_pause();
    }
    // `message` is a DB: its first byte, the H of "Hello".
    assert_eq!(live(&backend).as_deref(), Some("48"));
    assert_eq!(
        backend.debug_memory_addressing(task).unwrap(),
        MemoryAddressing::Segmented
    );
    // The emulator has no symbols: the frame is named after the procedure its line is in.
    let frames = backend.debug_call_stack(task).unwrap();
    assert_eq!(
        (frames[0].function.as_str(), frames[0].file.as_str()),
        ("main", "src/main.asm")
    );
    backend.stop_task(task).unwrap();
}

#[test]
fn the_knowledge_base_is_searched_in_the_language_asked_for() {
    let backend = Sandbox::new().backend();

    let english = backend.search_knowledge("mov", 5, "en", None);
    let spanish = backend.search_knowledge("mov", 5, "es", None);

    assert!(
        english.len() <= 5 && english[0].title == "MOV" && english[0].kind == "instruction",
        "{english:?}"
    );
    assert_ne!(english[0].summary, spanish[0].summary);
    assert!(backend.knowledge_entry("no_such_thing", "en", None).is_none());
}

#[test]
fn recent_items_are_kept_in_the_settings_folder_of_the_user() {
    let sandbox = Sandbox::new();
    let root = sandbox.project();

    let added = sandbox.backend().add_recent_item(RecentKind::Project, &root).unwrap();
    assert_eq!(
        (added.len(), added[0].kind, added[0].name.as_str()),
        (1, RecentKind::Project, "project")
    );
    assert!(sandbox.0.join("settings/recent.json").is_file());

    // Another session reads what the first one wrote.
    let later = sandbox.backend();
    assert_eq!(later.list_recent_items().unwrap(), added);
    // One item is forgotten by itself; the folder it names stays.
    let file = wire::path(&sandbox.0.join("project/src/main.asm"));
    assert_eq!(later.add_recent_item(RecentKind::File, &file).unwrap().len(), 2);
    assert_eq!(later.remove_recent_item(RecentKind::Project, &root).unwrap().len(), 1);
    assert_eq!(later.list_recent_items().unwrap()[0].kind, RecentKind::File);
    assert!(Path::new(&root).is_dir());
    later.clear_recent_items().unwrap();
    assert_eq!(later.list_recent_items().unwrap(), []);
}

#[test]
fn a_file_the_user_opens_becomes_a_recent_item_and_a_file_that_is_only_read_does_not() {
    let sandbox = Sandbox::new();
    let backend = sandbox.backend();
    let root = sandbox.project();
    fs::write(sandbox.0.join("loose.asm"), "; loose\n").unwrap();

    backend.read_file(Some(&root), "idearm.toml".into(), None).unwrap();
    assert_eq!(backend.list_recent_items().unwrap(), []);
    backend.remember_opened_file(Some(&root), "src/main.asm").unwrap();
    backend
        .remember_opened_file(None, &wire::path(&sandbox.0.join("loose.asm")))
        .unwrap();

    let recent = backend.list_recent_items().unwrap();
    let names: Vec<&str> = recent.iter().map(|item| item.name.as_str()).collect();
    assert_eq!(names, ["loose.asm", "main.asm"]);
    assert!(recent.iter().all(|item| item.kind == RecentKind::File));
    // The file of the project is kept by its place on disk, so it opens again without the project.
    assert!(
        Path::new(&recent[1].path).is_absolute() && recent[1].path.replace('\\', "/").ends_with("project/src/main.asm")
    );

    // Hand check N11: a file that was deleted is no longer offered, now or later.
    fs::remove_file(sandbox.0.join("loose.asm")).unwrap();
    let names = |backend: &Backend| -> Vec<String> {
        backend
            .list_recent_items()
            .unwrap()
            .into_iter()
            .map(|item| item.name)
            .collect()
    };
    assert_eq!(names(&backend), ["main.asm"]);
    assert_eq!(names(&sandbox.backend()), ["main.asm"]);
}

#[test]
fn packaging_is_refused_when_the_release_build_cannot_be_made() {
    let sandbox = Sandbox::new();

    let refused = sandbox
        .backend_without_tools()
        .package_project(&sandbox.project())
        .unwrap_err();

    assert_eq!(refused.code, "dist.build.failed");
    assert!(!sandbox.0.join("project/dist").exists());
}

#[test]
#[ignore = "needs TASM, TLINK and DOSBox on this machine"]
fn packaging_a_project_writes_its_distribution_into_dist() {
    let sandbox = Sandbox::new();

    let packaged = sandbox.backend().package_project(&sandbox.project()).unwrap();

    let distribution = sandbox.0.join("project/dist");
    assert_eq!(Path::new(&packaged.directory), distribution);
    assert!(packaged.executable.eq_ignore_ascii_case("main.exe"), "{packaged:?}");
    assert_eq!(packaged.launcher.as_deref(), Some("run.bat"));
    assert!(distribution.join(&packaged.executable).is_file() && distribution.join("run.bat").is_file());
    assert!(packaged.files >= 3, "{packaged:?}");
}

#[test]
fn a_symbol_written_by_another_program_is_found_once_the_watch_reports_it() {
    let sandbox = Sandbox::new();
    let backend = Arc::new(sandbox.backend());
    let document = sandbox.document(".MODEL small\n.CODE\nmain PROC\n    call helper\nmain ENDP\nEND main\n");
    let at = || TextPosition { line: 4, column: 11 };
    // The sources are read now, and nothing in them is called helper.
    assert_eq!(backend.definition(&document, at()), None);

    let (sender, changes) = mpsc::channel();
    let report = move || {
        let _ = sender.send(());
    };
    backend
        .watch_project(Some(&sandbox.project()), Box::new(report))
        .unwrap();
    fs::write(
        sandbox.0.join("project/src/extra.inc"),
        "helper PROC\n    ret\nhelper ENDP\n",
    )
    .unwrap();
    changes
        .recv_timeout(Duration::from_secs(10))
        .expect("a change on disk must be reported");

    let defined = backend.definition(&document, at()).expect("the new file is read");
    assert_eq!((defined.path.as_str(), defined.line), ("src/extra.inc", Some(1)));
}

#[test]
fn a_build_adds_the_warnings_of_every_source_to_its_own_problems() {
    use idearm_contract::events::BuildEvent;

    let sandbox = Sandbox::new();
    // A module nobody has open, with a program that never returns to DOS.
    let source = ".MODEL small\n.CODE\nmain PROC\n    mov ax, 1\nmain ENDP\nEND main\n";
    fs::write(sandbox.0.join("project/src/main.asm"), source).unwrap();
    let backend = Arc::new(sandbox.backend_without_tools());
    let (sender, events) = mpsc::channel();

    backend.build_project(sandbox.project(), "debug".into(), move |message| {
        let _ = sender.send(message.event);
    });
    let result = loop {
        if let BuildEvent::Finished { result } = events.recv_timeout(Duration::from_secs(60)).expect("the build ends") {
            break result;
        }
    };

    // Without tools the build fails with its own problem; the warning follows it.
    let codes: Vec<&str> = result
        .diagnostics
        .iter()
        .map(|diagnostic| diagnostic.code.as_str())
        .collect();
    assert!(
        codes.len() >= 2 && codes.last() == Some(&"lint.missing-exit"),
        "{codes:?}"
    );

    // How it ended can still be read after the window is gone: one dated line in the session log.
    let log = fs::read_to_string(sandbox.0.join("settings/logs/session.log")).unwrap();
    let line = log.lines().last().unwrap();
    assert!(
        line.contains("build debug of ") && line.contains(": failed with 1 error(s); first: ["),
        "{log}"
    );
}

#[test]
fn cleaning_a_project_removes_what_a_build_generated() {
    let sandbox = Sandbox::new();
    let backend = sandbox.backend();
    let generated = sandbox.0.join("project/build");
    fs::create_dir_all(generated.join("debug/bin")).unwrap();
    fs::write(
        generated.join(".idearm-generated"),
        "IDEARM generated directory\nschema=1\n",
    )
    .unwrap();
    fs::write(generated.join("debug/bin/main.exe"), "MZ").unwrap();

    backend.clean_project(&sandbox.project()).unwrap();

    assert!(!generated.join("debug/bin/main.exe").exists());
    assert!(sandbox.0.join("project/src/main.asm").is_file());
}

#[test]
fn the_explorer_checks_a_name_while_it_is_typed_and_creates_the_entry() {
    let sandbox = Sandbox::new();
    let backend = sandbox.backend();
    let root = sandbox.project();
    let check = |name: &str| {
        backend
            .check_entry_name(&root, "src", name, EntryKind::File, None)
            .unwrap()
    };

    assert_eq!(check("io.asm"), None);
    let taken = check("MAIN.asm").expect("the name is taken");
    assert_eq!(
        (taken.severity, taken.code.as_str()),
        (Severity::Error, "explorer.name.exists")
    );
    // The sample project builds for DOS, whose tools only see 8.3 names.
    assert_eq!(check("functions.asm").expect("a warning").severity, Severity::Warning);
    let renaming = backend
        .check_entry_name(&root, "src", "Main.asm", EntryKind::File, Some("src/main.asm"))
        .unwrap();
    assert_eq!(
        renaming, None,
        "changing the letter case of the entry itself is a rename"
    );

    let file = backend
        .create_entry(&root, "src", "Video.ASM", EntryKind::File)
        .unwrap();
    assert_eq!(
        (file.name.as_str(), file.path.as_str(), file.directory),
        ("Video.asm", "src/Video.asm", false)
    );
    let folder = backend.create_entry(&root, "", "assets", EntryKind::Folder).unwrap();
    assert_eq!((folder.path.as_str(), folder.directory), ("assets", true));
    assert!(sandbox.0.join("project/src/Video.asm").is_file() && sandbox.0.join("project/assets").is_dir());

    let again = backend
        .create_entry(&root, "src", "video.asm", EntryKind::File)
        .unwrap_err();
    assert_eq!(again.code, "explorer.name.exists");
    let outside = backend
        .create_entry(&root, "..", "stray.asm", EntryKind::File)
        .unwrap_err();
    assert_eq!(outside.code, "explorer.path.outside");
}

#[test]
fn renaming_the_entry_source_takes_idearm_toml_and_the_breakpoints_along() {
    let sandbox = Sandbox::new();
    let backend = sandbox.backend();
    let root = sandbox.project();
    backend.toggle_breakpoint(&root, "src/main.asm", 11).unwrap();
    backend.write_file(Some(&root), "src/notes.txt", "x", "utf-8").unwrap();

    let plain = backend.rename_entry(&root, "src/notes.txt", "todo.txt").unwrap();
    assert_eq!((plain.entry.path.as_str(), plain.project), ("src/todo.txt", None));

    let renamed = backend.rename_entry(&root, "src/main.asm", "game.asm").unwrap();
    assert_eq!(
        (renamed.entry.name.as_str(), renamed.entry.path.as_str()),
        ("game.asm", "src/game.asm")
    );
    assert_eq!(
        renamed.project.expect("idearm.toml named the file").entry,
        "src/game.asm"
    );
    assert_eq!(backend.open_project(root.clone()).unwrap().entry, "src/game.asm");
    let breakpoints = backend.list_breakpoints(&root).unwrap();
    assert_eq!(
        (breakpoints[0].path.as_str(), breakpoints[0].line),
        ("src/game.asm", 11)
    );

    // A folder above the entry source moves it too.
    let folder = backend.rename_entry(&root, "src", "code").unwrap();
    assert!(folder.entry.directory);
    assert_eq!(folder.project.unwrap().entry, "code/game.asm");
    assert_eq!(backend.list_breakpoints(&root).unwrap()[0].path, "code/game.asm");
    assert!(sandbox.0.join("project/code/game.asm").is_file());

    let refused = backend.rename_entry(&root, "code/game.asm", "todo.txt").unwrap_err();
    assert_eq!(refused.code, "explorer.name.exists");
}

#[test]
fn a_breakpoint_is_disabled_in_place_and_all_of_them_are_cleared_at_once() {
    let sandbox = Sandbox::new();
    let backend = sandbox.backend();
    let root = sandbox.project();
    backend.toggle_breakpoint(&root, "src/main.asm", 11).unwrap();
    backend.toggle_breakpoint(&root, "src/main.asm", 14).unwrap();

    let disabled = backend
        .set_breakpoint_enabled(&root, "src/main.asm", 11, false)
        .unwrap();
    let flags: Vec<(u32, bool)> = disabled
        .iter()
        .map(|breakpoint| (breakpoint.line, breakpoint.enabled))
        .collect();
    assert_eq!(flags, [(11, false), (14, true)]);
    // It is still there when the project is opened again.
    assert!(!backend.list_breakpoints(&root).unwrap()[0].enabled);
    assert!(backend.set_breakpoint_enabled(&root, "src/main.asm", 11, true).unwrap()[0].enabled);

    assert_eq!(backend.clear_breakpoints(&root).unwrap(), []);
    assert_eq!(backend.list_breakpoints(&root).unwrap(), []);
}

#[test]
fn deleting_an_entry_drops_its_breakpoints() {
    let sandbox = Sandbox::new();
    let backend = sandbox.backend();
    let root = sandbox.project();
    backend.create_entry(&root, "", "lib/io.asm", EntryKind::File).unwrap();
    backend.toggle_breakpoint(&root, "lib/io.asm", 1).unwrap();

    if !backend.trash_available() {
        let refused = backend.delete_entry(&root, "lib", false).unwrap_err();
        assert_eq!(refused.code, "explorer.trash.unavailable");
    }
    assert_eq!(
        backend.delete_entry(&root, "lib", true).unwrap(),
        Deletion::DeletedPermanently
    );

    assert!(!sandbox.0.join("project/lib").exists());
    assert_eq!(backend.list_breakpoints(&root).unwrap(), []);
    assert_eq!(
        backend.delete_entry(&root, "lib", true).unwrap_err().code,
        "explorer.entry.missing"
    );
    // The project folder itself is not an entry of the explorer.
    assert_eq!(
        backend.delete_entry(&root, "", true).unwrap_err().code,
        "explorer.path.outside"
    );
}

#[test]
fn a_watched_project_reports_what_changes_on_disk_until_the_watch_stops() {
    let sandbox = Sandbox::new();
    let backend = Arc::new(sandbox.backend());
    let (sender, changes) = mpsc::channel();
    let report = move || {
        let _ = sender.send(());
    };

    backend
        .watch_project(Some(&sandbox.project()), Box::new(report))
        .unwrap();
    fs::write(sandbox.0.join("project/src/new.asm"), "; new\n").unwrap();
    assert!(
        changes.recv_timeout(Duration::from_secs(10)).is_ok(),
        "a change on disk must be reported"
    );

    backend.watch_project(None, Box::new(|| ())).unwrap();
    while changes.try_recv().is_ok() {}
    fs::write(sandbox.0.join("project/src/later.asm"), "; later\n").unwrap();
    // The stopped watch drops its sender, so nothing arrives and the channel closes.
    assert!(changes.recv_timeout(Duration::from_secs(2)).is_err());
}

/// Every file under the folder with what it holds, by its path with forward slashes.
fn snapshot(folder: &Path) -> BTreeMap<String, Vec<u8>> {
    fn visit(root: &Path, folder: &Path, files: &mut BTreeMap<String, Vec<u8>>) {
        for entry in fs::read_dir(folder).unwrap().map(Result::unwrap) {
            if entry.file_type().unwrap().is_dir() {
                visit(root, &entry.path(), files);
            } else {
                let relative = entry
                    .path()
                    .strip_prefix(root)
                    .unwrap()
                    .to_string_lossy()
                    .replace('\\', "/");
                files.insert(relative, fs::read(entry.path()).unwrap());
            }
        }
    }
    let mut files = BTreeMap::new();
    visit(folder, folder, &mut files);
    files
}

const STUDENT_PROGRAM: &str = ".model small\r\n.code\r\nmain proc\r\n    ret\r\nmain endp\r\nend main\r\n";

impl Sandbox {
    /// A folder a student already works in: sources at its root, one in a folder, and a `.gitignore`.
    fn student_folder(&self) -> PathBuf {
        let folder = self.0.join("mis tareas");
        fs::create_dir_all(folder.join("lib")).unwrap();
        fs::write(folder.join("TAREA1.ASM"), STUDENT_PROGRAM).unwrap();
        fs::write(folder.join("util.asm"), "; helpers\n").unwrap();
        fs::write(folder.join("lib/io.asm"), "; io\n").unwrap();
        fs::write(folder.join(".gitignore"), "*.bak\n").unwrap();
        folder
    }
}

#[test]
fn the_project_options_list_every_target_with_what_this_machine_has_for_it() {
    let sandbox = Sandbox::new();
    let options = sandbox.backend_without_tools().project_options();

    let profiles: Vec<&str> = options.targets.iter().map(|target| target.profile.as_str()).collect();
    assert_eq!(
        profiles,
        ["dos-exe-16", "win-pe64-console", "win-pe32-console", "linux-elf64"]
    );
    // The dialogs start on the profile of this system: Linux has its own, the others the usual one.
    let usual = if cfg!(target_os = "linux") {
        "linux-elf64"
    } else {
        "dos-exe-16"
    };
    assert_eq!(options.default_target, usual);

    let dos = &options.targets[0];
    assert_eq!(
        (dos.family, dos.platform.as_str(), dos.bits),
        (TargetFamily::Dos, "DOS", 16)
    );
    assert_eq!((dos.default_cpu.as_str(), dos.cpus.len()), ("8086", 4));
    let toolchains: Vec<&str> = dos.toolchains.iter().map(|toolchain| toolchain.id.as_str()).collect();
    assert_eq!(toolchains, ["borland-tasm", "microsoft-masm"]);
    // The sandbox has no tool at all: everything is offered, and nothing but the emulator is installed.
    assert!(dos.toolchains.iter().all(|toolchain| !toolchain.installed));
    assert_eq!(
        (dos.default_toolchain.as_str(), dos.default_debugger.as_str()),
        ("borland-tasm", "emu8086")
    );
    let debuggers: Vec<(&str, Option<&str>, bool)> = dos.toolchains[0]
        .debuggers
        .iter()
        .map(|debugger| (debugger.id.as_str(), debugger.name.as_deref(), debugger.installed))
        .collect();
    assert_eq!(
        debuggers,
        [("emu8086", None, true), ("external", Some("Turbo Debugger"), false)]
    );
    assert_eq!(dos.run_environments, ["dosbox"]);

    let native = &options.targets[1];
    assert_eq!(
        (native.family, native.bits, native.default_cpu.as_str()),
        (TargetFamily::Native, 64, "x86-64")
    );
    assert_eq!(
        (native.default_toolchain.as_str(), native.default_debugger.as_str()),
        ("nasm", "gdb")
    );
    assert_eq!(native.run_environments, ["host"]);
    assert!(
        native
            .toolchains
            .iter()
            .all(|toolchain| toolchain.debuggers.iter().all(|debugger| debugger.id == "gdb"))
    );
}

#[test]
fn an_example_becomes_a_project_of_its_own_next_to_the_open_one() {
    let sandbox = Sandbox::new();
    let backend = sandbox.backend_without_tools();

    let first = backend
        .open_example(Some(&sandbox.project()), "example mov", "mov ax, 5")
        .unwrap();
    let second = backend
        .open_example(Some(&sandbox.project()), "example mov", "mov ax, 6")
        .unwrap();

    // Beside the project, never inside it, and the second one does not write over the first.
    let root = Path::new(&first.project.root);
    assert_eq!(root.parent(), Some(sandbox.0.as_path()));
    assert_ne!(first.project.root, second.project.root);
    assert_eq!(first.project.target_profile, "dos-exe-16");
    let source = fs::read_to_string(root.join(&first.starter)).unwrap();
    assert!(
        source.contains("mov ax, 5") && source.to_ascii_lowercase().contains("end"),
        "{source}"
    );
    assert_eq!(
        backend.open_project(first.project.root.clone()).unwrap().name,
        first.project.name
    );
}

#[test]
fn a_project_is_created_with_its_starter_and_opens() {
    let sandbox = Sandbox::new();
    let backend = sandbox.backend_without_tools();
    let parent = wire::path(&sandbox.0);
    let choices = ProjectChoices {
        target_profile: Some("win-pe64-console".into()),
        ..ProjectChoices::default()
    };

    let created = backend.create_project(&parent, " Hola64 ", &choices).unwrap();

    let root = sandbox.0.join("Hola64");
    assert_eq!(created.starter, "src/main.asm");
    assert_eq!(
        (created.project.name.as_str(), created.project.toolchain.as_str()),
        ("Hola64", "nasm")
    );
    assert_eq!(Path::new(&created.project.root), root);
    assert!(root.join("idearm.toml").is_file() && root.join(".gitignore").is_file());
    assert!(
        fs::read_to_string(root.join("src/main.asm"))
            .unwrap()
            .contains("ExitProcess")
    );
    assert_eq!(
        backend.open_project(created.project.root.clone()).unwrap(),
        created.project
    );

    // The defaults of the target, when nothing is chosen.
    let dos = backend
        .create_project(&parent, "HolaDos", &ProjectChoices::default())
        .unwrap()
        .project;
    assert_eq!(
        (dos.target_profile.as_str(), dos.toolchain.as_str()),
        ("dos-exe-16", "borland-tasm")
    );
    assert_eq!(dos.cpu, "8086");
    let properties = backend.get_project_properties(&dos.root).unwrap().properties;
    assert_eq!(
        (properties.debugger.as_str(), properties.run_environment.as_str()),
        ("emu8086", "dosbox")
    );

    let code = |name: &str, parent: &str| backend.create_project(parent, name, &choices).unwrap_err().code;
    assert_eq!(code("Hola64", &parent), "project.already.exists");
    assert_eq!(code("mi proyecto", &parent), "project.name.invalid");
    assert_eq!(
        code("Otro", &wire::path(&sandbox.0.join("nowhere"))),
        "project.parent.invalid"
    );
    let unknown = ProjectChoices {
        target_profile: Some("amiga-68k".into()),
        ..ProjectChoices::default()
    };
    assert_eq!(
        backend.create_project(&parent, "Otro", &unknown).unwrap_err().code,
        "target.profile.unsupported"
    );
    assert!(!sandbox.0.join("Otro").exists());
}

#[test]
fn a_folder_is_surveyed_without_writing_into_it() {
    let sandbox = Sandbox::new();
    let backend = sandbox.backend_without_tools();
    let folder = sandbox.student_folder();
    let before = snapshot(&folder);

    let survey = backend.survey_folder(&wire::path(&folder)).unwrap();

    assert_eq!(snapshot(&folder), before);
    assert_eq!(
        (survey.has_description, survey.has_gitignore, survey.name.as_str()),
        (false, true, "mis_tareas")
    );
    assert_eq!(survey.sources, ["TAREA1.ASM", "lib/io.asm", "util.asm"]);
    assert_eq!(survey.main_file.as_deref(), Some("TAREA1.ASM"));
    assert_eq!(survey.target_profile.as_deref(), Some("dos-exe-16"));
    assert_eq!(survey.toolchain.as_deref(), Some("borland-tasm"));

    // A project is surveyed too: Project Properties lists its sources.
    let project = backend.survey_folder(&sandbox.project()).unwrap();
    assert_eq!((project.has_description, project.has_gitignore), (true, false));
    assert_eq!(project.sources, ["src/main.asm"]);
    assert_eq!(project.main_file.as_deref(), Some("src/main.asm"));
    // A folder inside the project names it: Open Project can tell `src` was chosen instead of the project.
    assert_eq!((survey.enclosing_project, project.enclosing_project), (None, None));
    let inside = backend
        .survey_folder(&wire::path(&sandbox.0.join("project/src")))
        .unwrap();
    assert!(!inside.has_description);
    assert_eq!(
        inside.enclosing_project.map(PathBuf::from),
        Some(sandbox.0.join("project"))
    );
    let missing = backend
        .survey_folder(&wire::path(&sandbox.0.join("nowhere")))
        .unwrap_err();
    assert_eq!(missing.code, "project.folder.invalid");
}

#[test]
fn setting_up_a_folder_leaves_every_file_it_had_untouched() {
    let sandbox = Sandbox::new();
    let backend = sandbox.backend_without_tools();
    let folder = sandbox.student_folder();
    let root = wire::path(&folder);
    let before = snapshot(&folder);
    let choices = ProjectChoices {
        toolchain: Some("microsoft-masm".into()),
        ..ProjectChoices::default()
    };

    // Without the description nothing makes the folder a project, and here nothing else is left to write.
    let plain = FolderSetup {
        gitignore: true,
        entry: Some("TAREA1.ASM".into()),
        ..FolderSetup::default()
    };
    assert_eq!(backend.set_up_folder(&root, None, &plain, &choices).unwrap(), None);
    assert_eq!(snapshot(&folder), before);

    let setup = FolderSetup {
        description: true,
        gitignore: true,
        starter: true,
        entry: Some("TAREA1.ASM".into()),
    };
    let project = backend
        .set_up_folder(&root, None, &setup, &choices)
        .unwrap()
        .expect("the description was asked for");

    let mut after = snapshot(&folder);
    assert!(after.remove("idearm.toml").is_some());
    assert_eq!(
        after, before,
        "every file is where it was, byte for byte, and only the description is new"
    );
    assert_eq!(
        (project.name.as_str(), project.entry.as_str()),
        ("mis_tareas", "TAREA1.ASM")
    );
    assert_eq!(
        (project.toolchain.as_str(), project.root.as_str()),
        ("microsoft-masm", root.as_str())
    );
    assert_eq!(backend.open_project(root.clone()).unwrap(), project);
    let described = fs::read_to_string(folder.join("idearm.toml")).unwrap();
    assert!(
        described.contains("modules = [\"lib/io.asm\", \"util.asm\"]"),
        "{described}"
    );

    assert_eq!(
        backend.set_up_folder(&root, None, &setup, &choices).unwrap_err().code,
        "project.already.exists"
    );
}

#[test]
fn an_empty_folder_is_set_up_with_a_starter_and_a_main_file_must_exist() {
    let sandbox = Sandbox::new();
    let backend = sandbox.backend_without_tools();
    let folder = sandbox.0.join("vacia");
    fs::create_dir_all(&folder).unwrap();
    let root = wire::path(&folder);

    let gone = FolderSetup {
        description: true,
        entry: Some("gone.asm".into()),
        ..FolderSetup::default()
    };
    let refused = backend
        .set_up_folder(&root, None, &gone, &ProjectChoices::default())
        .unwrap_err();
    assert_eq!(
        (refused.code.as_str(), refused.arguments),
        ("project.entry.missing", vec!["gone.asm".to_string()])
    );
    assert_eq!(snapshot(&folder), BTreeMap::new());

    let everything = FolderSetup {
        description: true,
        gitignore: true,
        starter: true,
        entry: None,
    };
    let set_up = backend.set_up_folder(&root, Some("Primero"), &everything, &ProjectChoices::default());
    let project = set_up.unwrap().expect("the description was asked for");
    assert_eq!(
        (project.name.as_str(), project.entry.as_str()),
        ("Primero", "src/main.asm")
    );
    let files: Vec<String> = snapshot(&folder).into_keys().collect();
    assert_eq!(files, [".gitignore", "idearm.toml", "src/main.asm"]);
}

#[test]
fn the_properties_of_a_project_are_read_checked_and_saved() {
    let sandbox = Sandbox::new();
    let backend = sandbox.backend_without_tools();
    let root = sandbox.project();
    let description = sandbox.0.join("project/idearm.toml");
    fs::create_dir_all(sandbox.0.join("project/inc")).unwrap();
    fs::write(sandbox.0.join("project/src/other.asm"), "; another\n").unwrap();

    let loaded = backend.get_project_properties(&root).unwrap();
    let opened = backend.open_project(root.clone()).unwrap();
    assert!(!loaded.recovered);
    let read = loaded.properties;
    assert_eq!((&read.target_profile, &read.cpu), (&opened.target_profile, &opened.cpu));
    assert_eq!(
        (read.toolchain.as_str(), read.entry.as_str()),
        (opened.toolchain.as_str(), opened.entry.as_str())
    );

    // Each check names its field, and a refused change writes nothing.
    let before = fs::read(&description).unwrap();
    let refused = |change: fn(&mut ProjectProperties)| {
        let mut changed = read.clone();
        change(&mut changed);
        let failure = backend.save_project_properties(&root, &changed).unwrap_err();
        assert_eq!(fs::read(&description).unwrap(), before, "{}", failure.code);
        (failure.code, failure.arguments)
    };
    let one = |argument: &str| vec![argument.to_string()];
    let unknown = refused(|p| p.target_profile = "amiga-68k".into());
    assert_eq!(unknown, ("properties.profile.unknown".into(), one("amiga-68k")));
    assert_eq!(
        refused(|p| p.toolchain = "gas".into()),
        ("properties.toolchain.unknown".into(), one("gas"))
    );
    assert_eq!(
        refused(|p| p.toolchain = "nasm".into()).0,
        "properties.toolchain.unsupported"
    );
    assert_eq!(
        refused(|p| p.entry = "src/gone.asm".into()),
        ("properties.entry.missing".into(), one("src/gone.asm"))
    );
    assert_eq!(refused(|p| p.entry = "../x.asm".into()).0, "properties.entry.invalid");
    assert_eq!(
        refused(|p| p.include = vec!["gone".into()]),
        ("properties.include.missing".into(), one("gone"))
    );

    let changed = ProjectProperties {
        cpu: "80286".into(),
        toolchain: "microsoft-masm".into(),
        debugger: "external".into(),
        entry: "src/other.asm".into(),
        include: vec!["inc".into()],
        ..read.clone()
    };
    let saved = backend.save_project_properties(&root, &changed).unwrap();

    assert_eq!(
        (saved.cpu.as_str(), saved.toolchain.as_str()),
        ("80286", "microsoft-masm")
    );
    assert_eq!(saved.entry, "src/other.asm");
    assert_eq!(
        (saved.name.as_str(), saved.root.as_str()),
        (opened.name.as_str(), root.as_str())
    );
    // Another session reads what this one wrote.
    let later = sandbox.backend_without_tools();
    assert_eq!(later.open_project(root.clone()).unwrap(), saved);
    let reread = later.get_project_properties(&root).unwrap();
    assert_eq!(
        reread,
        LoadedProjectProperties {
            properties: changed,
            recovered: false
        }
    );
}

#[test]
fn a_description_broken_by_hand_names_its_line_and_is_written_again_from_the_properties_last_read() {
    let sandbox = Sandbox::new();
    let backend = sandbox.backend_without_tools();
    let root = sandbox.project();
    let description = sandbox.0.join("project/idearm.toml");
    let opened = backend.open_project(root.clone()).unwrap();
    let read = backend.get_project_properties(&root).unwrap().properties;

    // The second line stops being TOML.
    let text = fs::read_to_string(&description).unwrap();
    let mut lines: Vec<&str> = text.lines().collect();
    lines.insert(1, "cpu = = oops");
    fs::write(&description, lines.join("\n")).unwrap();

    let broken = backend.open_project(root.clone()).unwrap_err();
    assert_eq!(broken.code, "project.toml.invalid");
    assert_eq!(
        broken.arguments[1..],
        [wire::path(&Path::new(&root).join("idearm.toml")), "2".to_string()]
    );
    assert!(broken.message.contains("line 2"), "{}", broken.message);
    // A session that never read the project has nothing to offer but the file.
    let fresh = sandbox.backend_without_tools();
    assert_eq!(fresh.get_project_properties(&root).unwrap_err(), broken);
    assert_eq!(fresh.save_project_properties(&root, &read).unwrap_err(), broken);

    let recovered = backend.get_project_properties(&root).unwrap();
    assert_eq!(
        recovered,
        LoadedProjectProperties {
            properties: read.clone(),
            recovered: true
        }
    );
    // A check still refuses, and leaves the broken file as it is.
    let wrong = ProjectProperties {
        entry: "src/gone.asm".into(),
        ..read.clone()
    };
    assert_eq!(
        backend.save_project_properties(&root, &wrong).unwrap_err().code,
        "properties.entry.missing"
    );
    assert!(fs::read_to_string(&description).unwrap().contains("= oops"));

    let changed = ProjectProperties {
        cpu: "80186".into(),
        ..read
    };
    let saved = backend.save_project_properties(&root, &changed).unwrap();

    assert_eq!(
        saved,
        idearm_contract::ProjectSummary {
            cpu: "80186".into(),
            ..opened
        }
    );
    assert_eq!(fresh.open_project(root.clone()).unwrap(), saved);
    let reread = fresh.get_project_properties(&root).unwrap();
    assert_eq!(
        reread,
        LoadedProjectProperties {
            properties: changed,
            recovered: false
        }
    );
}

#[test]
fn a_tools_folder_is_registered_remembered_and_listed_as_ready() {
    let sandbox = Sandbox::new();
    let backend = sandbox.backend_without_tools();
    let folder = sandbox.tasm_folder("tasm");
    assert_eq!(backend.list_tools(), []);

    let added = backend.add_tools_folder(&wire::path(&folder)).unwrap();

    assert_eq!(added.len(), 1, "{added:?}");
    assert_eq!((added[0].tool_id.as_str(), added[0].version.as_str()), ("tasm", "4.1"));
    let listed = backend.list_tools();
    let tasm = listed.iter().find(|tool| tool.role == "tasm").expect("tasm is listed");
    assert_eq!(
        (tasm.tool_id.as_str(), tasm.host_kind.as_str(), tasm.ready),
        ("tasm", "DOS_REAL", true)
    );
    assert!(Path::new(&tasm.path).ends_with("bin/TASM.EXE"), "{}", tasm.path);
    assert!(sandbox.0.join("settings/tools.toml").is_file());
    // Another session finds it again.
    assert_eq!(sandbox.backend_without_tools().rescan_tools(), listed);
}

#[test]
fn a_folder_without_tools_registers_nothing_and_a_missing_one_is_refused() {
    let sandbox = Sandbox::new();
    let backend = sandbox.backend_without_tools();

    assert_eq!(backend.add_tools_folder(&sandbox.project()).unwrap(), []);
    let refused = backend
        .add_tools_folder(&wire::path(&sandbox.0.join("nowhere")))
        .unwrap_err();

    assert_eq!(refused.code, "tools.folder.missing");
    assert_eq!(backend.list_tools(), []);
    assert!(!sandbox.0.join("settings/tools.toml").exists());
}

#[test]
fn a_rescan_reloads_the_registered_tools_and_a_tool_whose_files_went_missing_is_not_ready() {
    let sandbox = Sandbox::new();
    let backend = sandbox.backend_without_tools();
    let folder = sandbox.tasm_folder("tasm");
    // Registered behind the back of this backend, as the command line does.
    sandbox
        .backend_without_tools()
        .add_tools_folder(&wire::path(&folder))
        .unwrap();
    assert_eq!(backend.list_tools(), []);

    let rescanned = backend.rescan_tools();
    assert!(
        rescanned.iter().any(|tool| tool.role == "tasm" && tool.ready),
        "{rescanned:?}"
    );

    fs::remove_file(folder.join("bin/TASM.EXE")).unwrap();
    let listed = backend.list_tools();
    assert!(
        listed.iter().any(|tool| tool.role == "tasm" && !tool.ready),
        "{listed:?}"
    );
}

#[test]
fn a_tool_is_not_ready_without_the_files_it_needs_beside_it() {
    let sandbox = Sandbox::new();
    let program = sandbox.tasm_folder("tlink").join("bin/TASM.EXE");
    let mut tool = ToolInstallation::registered("tlink", "7.1", &program, HostKind::DosDpmi);
    assert!(wire::tool_status("tlink", &tool).ready);

    tool.companions
        .insert("rtm".into(), sandbox.0.join("tlink/bin/RTM.EXE"));
    let status = wire::tool_status("tlink", &tool);

    assert!(!status.ready);
    assert_eq!((status.role.as_str(), status.host_kind.as_str()), ("tlink", "DOS_DPMI"));
}
