//! Ports `ProjectSymbolIndexTest`.

use idearm_language::index::{ProjectSymbolIndex, SymbolKind};

#[test]
fn indexes_single_file_symbols() {
    let mut index = ProjectSymbolIndex::default();
    index.update_file(
        "src/main.asm",
        ".code\nmain proc\nsaludo:\n    mov ax, 1\n    ret\nmain endp\n",
    );
    assert_eq!(index.file_count(), 1);

    let main = index.find_definition("main").expect("main is defined");
    assert_eq!(main.kind, SymbolKind::Procedure);
    assert_eq!(main.file_path, "src/main.asm");
    assert_eq!(main.line, 2);

    let label = index.find_definition("saludo").expect("saludo is defined");
    assert_eq!(label.kind, SymbolKind::Label);
    assert_eq!(label.line, 3);
}

#[test]
fn resolves_cross_file_symbols() {
    let mut index = ProjectSymbolIndex::default();
    index.update_file(
        "src/main.asm",
        ".code\nmain proc\n    call calculate\n    ret\nmain endp\n",
    );
    index.update_file(
        "src/extras.asm",
        ".code\ncalculate proc\n    add ax, 5\n    ret\ncalculate endp\n",
    );
    assert_eq!(index.file_count(), 2);

    let definition = index.find_definition("calculate").expect("calculate is defined");
    assert_eq!(definition.file_path, "src/extras.asm");
    assert_eq!(definition.line, 2);

    let references = index.find_references("calculate");
    assert!(references.iter().any(|reference| reference.file_path == "src/main.asm"));
}

#[test]
fn searches_prefix_for_completion() {
    let mut index = ProjectSymbolIndex::default();
    index.update_file(
        "src/vars.asm",
        ".data\ncounter_total dw 0\ncounter_curr  dw 0\ncalc_val      dw 10\n",
    );
    let matches = index.find_definitions_starting_with("count");
    assert_eq!(matches.len(), 2);
    assert!(matches.iter().all(|definition| definition.name.starts_with("counter_")));
}

#[test]
fn removes_file_from_index() {
    let mut index = ProjectSymbolIndex::default();
    index.update_file("temp.asm", "temp_lbl: nop");
    assert!(index.find_definition("temp_lbl").is_some());
    index.remove_file("temp.asm");
    assert!(index.find_definition("temp_lbl").is_none());
}

#[test]
fn indexes_macro_definition() {
    let mut index = ProjectSymbolIndex::default();
    index.update_file(
        "src/macros.inc",
        "MOV MACRO dest, src\n    push src\n    pop dest\nENDM\n",
    );
    let definition = index.find_definition("MOV").expect("the macro is defined");
    assert_eq!(definition.kind, SymbolKind::Macro);
}

// --- Not in the Java suite ---

#[test]
fn paths_are_normalized_and_a_blank_source_removes_the_file() {
    let mut index = ProjectSymbolIndex::default();
    index.update_file(r"src\main.asm", "inicio: nop");
    assert_eq!(index.definitions_for_file("src/main.asm").len(), 1);
    index.update_file("src/main.asm", "   \n");
    assert_eq!(index.file_count(), 0);
}

#[test]
fn a_line_belongs_to_the_nearest_procedure_or_label_above_it() {
    let mut index = ProjectSymbolIndex::default();
    index.update_file(
        "src/main.asm",
        "total DW 0\nstart:\n    mov ax, 1\nshow PROC\n    ret\nshow ENDP\nmsg DB 1\n    nop\n",
    );
    let name = |line| {
        index
            .code_symbol_at("src/main.asm", line)
            .map(|definition| definition.name.as_str())
    };
    // Nothing is code above the first label; a variable in between is not a place in the code.
    assert_eq!(
        [name(1), name(2), name(3), name(4), name(8)],
        [None, Some("start"), Some("start"), Some("show"), Some("show")]
    );
    assert_eq!(index.code_symbol_at("src/other.asm", 3), None);
}
