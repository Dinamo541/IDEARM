//! The tests of the shell. They compile `src/backend` on their own, with its unit tests, instead of
//! linking the library: on Windows a test program that links Tauri's dialogs needs the manifest of the
//! application to start, and only the application itself is built with it.

// The commands use more of the backend than these tests do.
#[allow(dead_code)]
#[path = "../src/backend/mod.rs"]
mod backend;

use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::Duration;

use idearm_contract::{DocumentRef, RecentKind, TextPosition};

use backend::composition::Composition;
use backend::{Backend, wire};

const CONTRACT: &str = include_str!("../../../crates/idearm-contract/src/commands.rs");

#[test]
fn every_command_of_the_contract_is_registered_and_nothing_else() {
    let declared: BTreeSet<&str> =
        CONTRACT.lines().filter_map(|line| line.strip_prefix("pub const ")?.split('"').nth(1)).collect();
    let shell = include_str!("../src/lib.rs");
    let handler = shell.split_once("generate_handler![").and_then(|(_, rest)| rest.split_once("])")).expect("handler");
    let registered: BTreeSet<&str> =
        handler.0.lines().filter_map(|line| line.trim().strip_suffix(',')?.strip_prefix("commands::")).collect();

    assert!(declared.contains("terminal_start") && declared.contains("hover"), "{declared:?}");
    assert_eq!(registered, declared);
}

#[test]
fn every_command_the_frontend_invokes_is_in_the_contract() {
    let client = include_str!("../../src/contract/api.ts");
    let invoked: BTreeSet<&str> =
        client.split("invoke<").skip(1).filter_map(|call| call.split_once("(\"")?.1.split('"').next()).collect();

    assert!(invoked.len() > 30, "{invoked:?}");
    for command in invoked {
        assert!(CONTRACT.contains(&format!("\"{command}\"")), "{command} is not a command of the contract");
    }
}

/// A project of its own under the system temporary folder, removed when dropped.
struct Sandbox(PathBuf);

impl Sandbox {
    fn new() -> Self {
        static NEXT: AtomicU32 = AtomicU32::new(0);
        let name = format!("idearm-shell-{}-{}", std::process::id(), NEXT.fetch_add(1, Ordering::SeqCst));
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

    fn document(&self, text: &str) -> DocumentRef {
        let project_root = Some(self.project());
        DocumentRef { project_root, path: Some("src/main.asm".into()), name: "main.asm".into(), text: text.into() }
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
    let entry = backend.read_file(Some(&root), opened.entry.clone()).unwrap();
    assert!(entry.text.contains("END main"));
    backend.write_file(Some(&root), "src/extra.inc", "; extra\n", "utf-8").unwrap();
    assert_eq!(backend.read_file(Some(&root), "src/extra.inc".into()).unwrap().text, "; extra\n");
    let listed = backend.list_directory(&root, "src").unwrap();
    assert_eq!(listed.iter().map(|entry| entry.path.as_str()).collect::<Vec<_>>(), ["src/extra.inc", "src/main.asm"]);

    let read = backend.read_file(Some(&root), "../outside.txt".into()).unwrap_err();
    assert_eq!(read.code, "file.outside-project");
    let written = backend.write_file(Some(&root), "../outside.txt", "changed", "utf-8").unwrap_err();
    assert_eq!(written.code, "file.outside-project");
    assert_eq!(fs::read_to_string(sandbox.0.join("outside.txt")).unwrap(), "private");
    // Windows finds the project under any letter case, so the check must too.
    if cfg!(windows) {
        let shouted = backend.read_file(Some(&root.to_uppercase()), "SRC/MAIN.ASM".into()).unwrap();
        assert_eq!(shouted.text, entry.text);
    }
    // A file opened on its own is named by its absolute path.
    let alone = wire::path(&sandbox.0.join("outside.txt"));
    assert_eq!(backend.read_file(None, alone).unwrap().text, "private");
}

#[test]
fn the_editor_queries_answer_for_the_unsaved_text_of_a_project_document() {
    let sandbox = Sandbox::new();
    let backend = sandbox.backend();
    fs::write(sandbox.0.join("project/src/tools.inc"), "show PROC\n    ret\nshow ENDP\n").unwrap();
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

    let warnings = backend.lint_document(&document);
    assert!(warnings.iter().any(|warning| warning.code == "lint.missing-exit"), "{warnings:?}");
    assert_eq!(warnings[0].location.as_ref().unwrap().path, "src/main.asm");
    let outline = backend.outline(&document);
    assert!(outline.iter().any(|item| item.name == "main" && item.kind == "procedure"), "{outline:?}");

    let english = backend.hover(&document, at(6, 6), "en").unwrap();
    let spanish = backend.hover(&document, at(6, 6), "es").unwrap();
    assert!(english.title.starts_with("MOV") && english.knowledge_id.is_some());
    assert_ne!(english.description, spanish.description);
    // The link of the hover opens the entry it names.
    let entry = backend.knowledge_entry(english.knowledge_id.as_deref().unwrap(), "es", None).unwrap();
    assert_eq!((entry.title.as_str(), entry.kind.as_str()), ("MOV", "instruction"));

    // A symbol of another source of the project is known without that file being open.
    let completions = backend.complete(&document, at(8, 8), "en");
    assert!(completions.iter().any(|item| item.label == "show"), "{completions:?}");
    let defined = backend.definition(&document, at(7, 11)).unwrap();
    assert_eq!((defined.path.as_str(), defined.line), ("src/tools.inc", Some(1)));
    // The unsaved text is what is searched: `total` is not in the file on disk.
    let references = backend.references(&document, at(3, 1));
    assert!(references.iter().any(|found| found.path == "src/main.asm" && found.line == Some(6)), "{references:?}");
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
    let load = source.lines().position(|line| line.trim() == "mov dx, OFFSET message").unwrap();
    let column = source.lines().nth(load).unwrap().find("message").unwrap() as u32 + 2;
    let live = |backend: &Backend| {
        let on_message = TextPosition { line: load as u32 + 1, column };
        backend.hover(&document, on_message, "en").unwrap().symbol.unwrap().live_value
    };
    assert_eq!(live(&backend), None, "nothing is debugged yet");

    let (sender, events) = std::sync::mpsc::channel();
    let sender = std::sync::Mutex::new(sender);
    let task = backend.debug_start(sandbox.project(), "debug".into(), move |event| {
        let _ = sender.lock().unwrap().send(event.event);
    });
    let task = task.expect("no other program runs");
    let next = |wanted: fn(&DebugEvent) -> bool| loop {
        match events.recv_timeout(Duration::from_secs(120)).expect("the session goes on") {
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
    assert_eq!(backend.debug_memory_addressing(task).unwrap(), MemoryAddressing::Segmented);
    backend.stop_task(task).unwrap();
}

#[test]
fn the_knowledge_base_is_searched_in_the_language_asked_for() {
    let backend = Sandbox::new().backend();

    let english = backend.search_knowledge("mov", 5, "en", None);
    let spanish = backend.search_knowledge("mov", 5, "es", None);

    assert!(english.len() <= 5 && english[0].title == "MOV" && english[0].kind == "instruction", "{english:?}");
    assert_ne!(english[0].summary, spanish[0].summary);
    assert!(backend.knowledge_entry("no_such_thing", "en", None).is_none());
}

#[test]
fn recent_items_are_kept_in_the_settings_folder_of_the_user() {
    let sandbox = Sandbox::new();
    let root = sandbox.project();

    let added = sandbox.backend().add_recent_item(RecentKind::Project, &root).unwrap();
    assert_eq!((added.len(), added[0].kind, added[0].name.as_str()), (1, RecentKind::Project, "project"));
    assert!(sandbox.0.join("settings/recent.json").is_file());

    // Another session reads what the first one wrote.
    let later = sandbox.backend();
    assert_eq!(later.list_recent_items().unwrap(), added);
    later.clear_recent_items().unwrap();
    assert_eq!(later.list_recent_items().unwrap(), []);
}

#[test]
fn a_file_the_user_opens_becomes_a_recent_item_and_a_file_that_is_only_read_does_not() {
    let sandbox = Sandbox::new();
    let backend = sandbox.backend();
    let root = sandbox.project();
    fs::write(sandbox.0.join("loose.asm"), "; loose\n").unwrap();

    backend.read_file(Some(&root), "idearm.toml".into()).unwrap();
    assert_eq!(backend.list_recent_items().unwrap(), []);
    backend.remember_opened_file(Some(&root), "src/main.asm").unwrap();
    backend.remember_opened_file(None, &wire::path(&sandbox.0.join("loose.asm"))).unwrap();

    let recent = backend.list_recent_items().unwrap();
    let names: Vec<&str> = recent.iter().map(|item| item.name.as_str()).collect();
    assert_eq!(names, ["loose.asm", "main.asm"]);
    assert!(recent.iter().all(|item| item.kind == RecentKind::File));
    // The file of the project is kept by its place on disk, so it opens again without the project.
    assert!(Path::new(&recent[1].path).is_absolute() && recent[1].path.replace('\\', "/").ends_with("project/src/main.asm"));
}

#[test]
fn cleaning_a_project_removes_what_a_build_generated() {
    let sandbox = Sandbox::new();
    let backend = sandbox.backend();
    let generated = sandbox.0.join("project/build");
    fs::create_dir_all(generated.join("debug/bin")).unwrap();
    fs::write(generated.join(".idearm-generated"), "IDEARM generated directory\nschema=1\n").unwrap();
    fs::write(generated.join("debug/bin/main.exe"), "MZ").unwrap();

    backend.clean_project(&sandbox.project()).unwrap();

    assert!(!generated.join("debug/bin/main.exe").exists());
    assert!(sandbox.0.join("project/src/main.asm").is_file());
}
