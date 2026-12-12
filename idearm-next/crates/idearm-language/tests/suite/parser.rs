//! Ports `AssemblyParserTest`.

use idearm_language::model::Statement;
use idearm_language::parser::AssemblyParser;

fn parser() -> AssemblyParser {
    AssemblyParser::default()
}

/// The lexer reads a line as code, so it splits a file name on its dot and drops DOS backslashes; an INCLUDE
/// therefore has to keep the name as the line writes it, or nothing can resolve the file.
#[test]
fn parses_the_whole_file_name_of_an_include() {
    let code = r#".DATA
    INCLUDE manzana.inc
    INCLUDE inc\macros.inc      ; DOS folders use backslashes
    INCLUDE "sub/other.inc"
.CODE
"#;
    let ast = parser().parse(code);
    let paths: Vec<&str> = ast.includes.iter().map(|include| include.path.as_str()).collect();
    assert_eq!(paths, vec!["manzana.inc", r"inc\macros.inc", "sub/other.inc"]);
    assert_eq!(ast.includes[0].line, 2);
}

#[test]
fn parses_procedures_and_labels() {
    let code = "\
.model small
.code
main proc
inicio:
    mov ax, 1
    jmp fin
fin:
    ret
main endp
end main
";
    let ast = parser().parse(code);
    assert_eq!(ast.procedures.len(), 1);
    let procedure = &ast.procedures[0];
    assert_eq!(procedure.name, "main");
    assert_eq!(procedure.line, 3);
    assert_eq!(procedure.end_line, 9);

    let labels: Vec<&str> = ast.labels.iter().map(|label| label.name.as_str()).collect();
    assert_eq!(labels, vec!["inicio", "fin"]);
    assert_eq!(ast.instructions.len(), 3);
}

#[test]
fn parses_data_and_constants() {
    let ast = parser().parse(".data\nMAX_VAL EQU 100\nmsg db 'Hello', 0\nnums dw 1, 2, 3, 4\n");
    assert_eq!(ast.constants.len(), 1);
    assert_eq!(ast.constants[0].name, "MAX_VAL");
    assert_eq!(ast.constants[0].value, "100");

    assert_eq!(ast.data_definitions.len(), 2);
    assert_eq!(
        (
            ast.data_definitions[0].name.as_str(),
            ast.data_definitions[0].directive.as_str()
        ),
        ("msg", "DB")
    );
    assert_eq!(
        (
            ast.data_definitions[1].name.as_str(),
            ast.data_definitions[1].directive.as_str()
        ),
        ("nums", "DW")
    );
}

#[test]
fn parses_classical_segments() {
    let ast = parser().parse("CODE SEGMENT\nstart:\n    nop\nCODE ENDS\nEND start\n");
    assert_eq!(ast.segments.len(), 1);
    assert_eq!(ast.segments[0].name, "CODE");
    assert_eq!(ast.labels.len(), 1);
}

#[test]
fn records_a_macro_definition() {
    let ast = parser().parse("print_str macro texto\n  mov ah, 9\nendm\n");
    let macros: Vec<&str> = ast
        .statements
        .iter()
        .filter_map(|statement| match statement {
            Statement::Macro(definition) => Some(definition.name.as_str()),
            _ => None,
        })
        .collect();
    assert_eq!(macros, vec!["print_str"]);
}

#[test]
fn records_a_word_it_does_not_recognise_in_instruction_position() {
    // This line used to be dropped without a trace, which left no way for a rule to see the mistake.
    let ast = parser().parse("  MUV bx, 1\n");
    let unknown: Vec<_> = ast
        .statements
        .iter()
        .filter_map(|statement| match statement {
            Statement::Unknown(unknown) => Some(unknown),
            _ => None,
        })
        .collect();
    assert_eq!(unknown.len(), 1);
    assert_eq!(unknown[0].word, "MUV");
    assert_eq!((unknown[0].line, unknown[0].column, unknown[0].length), (1, 3, 3));
}

#[test]
fn records_nothing_unknown_for_lines_it_already_understood() {
    let code = "\
.model small
.data
msg db 'hola$'
count equ 10
buffer label byte
.code
main proc
start:
  mov ax, @data
  jmp start
main endp
end main
";
    let ast = parser().parse(code);
    assert!(
        !ast.statements
            .iter()
            .any(|statement| matches!(statement, Statement::Unknown(_)))
    );
}
