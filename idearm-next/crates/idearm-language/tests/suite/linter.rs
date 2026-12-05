//! Ports `AssemblyLinterTest`, `AddressingModeRuleTest`, `CpuBaselineRuleTest`, `DosNonAsciiStringRuleTest`,
//! `UnknownInstructionFalsePositiveTest` and `UnknownInstructionRuleTest`.

use idearm_domain::diagnostic::{Diagnostic, Severity};
use idearm_language::catalog::CpuLevel;
use idearm_language::index::ProjectSymbolIndex;
use idearm_language::knowledge::{AddressingMode, CpuGeneration, Dialect};
use idearm_language::linter::{
    AddressingModeRule, AssemblyLinter, DosNonAsciiStringRule, LintContext, LintRule, SourceEncoding,
    UnknownInstructionRule,
};
use idearm_language::parser::AssemblyParser;

/// Lints with every built-in rule, an empty project index and the given target CPU.
fn lint(code: &str, target_cpu: &str) -> Vec<Diagnostic> {
    let index = ProjectSymbolIndex::default();
    AssemblyLinter::default().lint(
        code,
        &LintContext::new("main.asm")
            .with_target_cpu(target_cpu)
            .with_index(&index),
    )
}

fn has_code(diagnostics: &[Diagnostic], code: &str) -> bool {
    diagnostics.iter().any(|d| d.code == code)
}

fn location(diagnostic: &Diagnostic) -> (Option<u32>, Option<u32>, Option<u32>) {
    let location = diagnostic.location.as_ref().expect("a lint diagnostic has a location");
    (location.line, location.column, location.length)
}

// --- AssemblyLinterTest ---

#[test]
fn warns_on_missing_program_termination() {
    let code = ".model small\n.code\nmain proc\n    mov ax, 1\n    mov bx, 2\nmain endp\nend main\n";
    assert!(has_code(&lint(code, "8086"), "lint.missing-exit"));
}

#[test]
fn accepts_clean_dos_exit() {
    let code = "\
.model small
.code
main proc
    mov ax, @data
    mov ds, ax
    mov ax, 4C00h
    int 21h
main endp
end main
";
    assert!(!has_code(&lint(code, "8086"), "lint.missing-exit"));
}

#[test]
fn warns_on_cpu_baseline_violations() {
    let code = "\
.model small
.code
main proc
    pusha
    shl ax, 3
    mov ah, 4ch
    int 21h
main endp
end main
";
    let diagnostics = lint(code, "8086");
    assert!(has_code(&diagnostics, "lint.cpu-baseline"));
    assert!(has_code(&diagnostics, "lint.cpu-baseline-shift"));
}

#[test]
fn warns_on_undefined_jump_target() {
    let code = "\
.model small
.code
main proc
    jmp non_existent_label
    mov ah, 4ch
    int 21h
main endp
end main
";
    assert!(has_code(&lint(code, "8086"), "lint.undefined-target"));
}

#[test]
fn warns_on_32_bit_registers_and_386_instructions_on_8086() {
    let code = "\
.model small
.code
main proc
    mov eax, 10
    movzx bx, al
    mov ah, 4ch
    int 21h
main endp
end main
";
    let diagnostics = lint(code, "8086");
    assert!(
        has_code(&diagnostics, "lint.cpu-baseline-register32"),
        "EAX on an 8086 target"
    );
    assert!(has_code(&diagnostics, "lint.cpu-baseline"), "MOVZX requires an 80386");
}

/// .EXIT is a directive; the rule never saw it and told students their program did not end.
#[test]
fn dot_exit_ends_the_program() {
    let code = "\
.model small
.stack 100h
.code
main proc
    .startup
    mov ax, 1
    .exit
main endp
end main
";
    assert!(!has_code(&lint(code, "8086"), "lint.missing-exit"));
}

/// "JMP SHORT fin" used to report "short fin" as an undefined label.
#[test]
fn distance_keywords_are_not_part_of_the_label() {
    let code = "\
.code
main proc
    jmp short fin
    call near ptr rutina
    jmp word ptr [bx]
    jmp es:[di]
    jmp $+2
fin:
    mov ax, 4C00h
    int 21h
main endp
rutina proc
    ret
rutina endp
";
    let diagnostics = lint(code, "8086");
    assert!(!has_code(&diagnostics, "lint.undefined-target"), "{diagnostics:?}");
}

#[test]
fn a_call_to_a_procedure_declared_extrn_is_not_reported() {
    let code = ".MODEL small\nEXTRN finish:NEAR, total:WORD\n.CODE\nsecond PROC\n    call finish\n    call finsh\nsecond ENDP\nEND second\n";
    let diagnostics = lint(code, "8086");
    let undefined: Vec<_> = diagnostics
        .iter()
        .filter(|d| d.code == "lint.undefined-target")
        .collect();
    assert_eq!(undefined.len(), 1, "{diagnostics:?}");
    assert_eq!(undefined[0].arguments, vec!["finsh"]);
    let nasm = lint(
        "extern printf\nsection .text\nmain:\n    call printf\n    ret\n",
        "x86-64",
    );
    assert!(!has_code(&nasm, "lint.undefined-target"), "{nasm:?}");
    let masm = lint(
        ".MODEL small\nEXTERNDEF finish:PROC\n.CODE\nmain PROC\n    call finish\nmain ENDP\nEND main\n",
        "8086",
    );
    assert!(!has_code(&masm, "lint.undefined-target"), "{masm:?}");
}

/// Hand check C14: the two programs of the one-click sample call `finish`, which SHARED.ASM defines.
#[test]
fn the_two_programs_sample_calls_its_shared_module_without_a_warning() {
    for name in ["FIRST.ASM", "SECOND.ASM"] {
        let path = format!(
            "{}/../../../examples/one-click/two-programs/{name}",
            env!("CARGO_MANIFEST_DIR")
        );
        let diagnostics = lint(&std::fs::read_to_string(&path).expect(&path), "8086");
        assert!(
            !has_code(&diagnostics, "lint.undefined-target"),
            "{name}: {diagnostics:?}"
        );
    }
}

#[test]
fn a_misspelled_label_behind_short_is_still_reported() {
    let code = ".code\nmain proc\n    jmp short fni\nfin:\n    mov ax, 4C00h\n    int 21h\nmain endp\n";
    let diagnostics = lint(code, "8086");
    let undefined: Vec<_> = diagnostics
        .iter()
        .filter(|d| d.code == "lint.undefined-target")
        .collect();
    assert_eq!(undefined.len(), 1);
    assert_eq!(undefined[0].arguments, vec!["fni"]);
}

// --- AddressingModeRuleTest (AA-P4-03) ---

fn check_addressing(code: &str, target_cpu: &str) -> Vec<Diagnostic> {
    let ast = AssemblyParser::default().parse(code);
    AddressingModeRule.check(&ast, &LintContext::new("test.asm").with_target_cpu(target_cpu))
}

#[test]
fn rejects_two_bases_with_explicit_reason() {
    let diagnostics = check_addressing(".code\nmov ax, [bx+bp]\n", "8086");
    let first = diagnostics.first().expect("a diagnostic for [bx+bp]");
    assert_eq!(first.code, "lint.addressing.invalid");
    assert!(
        first.arguments[1].to_lowercase().contains("dos registros base"),
        "{:?}",
        first.arguments
    );
    assert!(
        first.message.contains("Two base registers"),
        "the message is English, was: {}",
        first.message
    );
}

#[test]
fn the_catalog_lists_the_16_bit_and_the_32_and_64_bit_modes() {
    let modes_16 = AddressingMode::MODES_16_BIT;
    for combination in ["BX + SI", "BX + DI", "BP + SI", "BP + DI"] {
        assert!(
            modes_16.iter().any(|mode| mode.pattern.contains(combination)),
            "{combination}"
        );
    }
    let wide = AddressingMode::MODES_32_64_BIT;
    assert!(wide.iter().any(|mode| mode.address_size == 32));
    assert!(wide.iter().any(|mode| mode.address_size == 64));
}

#[test]
fn accepts_scaled_index_in_32_bit_without_false_positives() {
    let diagnostics = check_addressing(".code\nmov edx, [eax*4+d]\n", "80386");
    assert!(diagnostics.is_empty(), "{diagnostics:?}");
}

#[test]
fn rejects_ax_as_base_in_16_bit() {
    let diagnostics = check_addressing(".code\nmov bx, [ax]\n", "8086");
    let first = diagnostics.first().expect("a diagnostic for [ax]");
    assert!(first.arguments[1].contains("AX no puede ser"));
    assert!(first.message.contains("AX cannot be used"));
}

#[test]
fn rejects_esp_as_index_in_sib() {
    let diagnostics = check_addressing(".code\nmov eax, [ebx+esp*4]\n", "80386");
    let first = diagnostics.first().expect("a diagnostic for esp*4");
    assert!(first.message.to_lowercase().contains("esp"));
}

#[test]
fn accepts_the_stack_pointer_as_base() {
    let code = ".code\nmov eax, [esp+4]\nmov eax, [eax+esp]\nmov eax, [esp+eax*2+8]\n";
    let diagnostics = check_addressing(code, "80386");
    assert!(
        diagnostics.is_empty(),
        "ESP may always be the base register, got: {diagnostics:?}"
    );
}

#[test]
fn rejects_16_bit_mistakes_on_a_386() {
    let code = ".code\nmov bx, [ax]\nmov ax, [bx+bp]\nmov ax, [bx+si+4]\n";
    let diagnostics = check_addressing(code, "80386");
    assert_eq!(
        diagnostics.len(),
        2,
        "[ax] and [bx+bp] are invalid, [bx+si+4] is fine: {diagnostics:?}"
    );
}

// --- CpuBaselineRuleTest ---

fn mentions(diagnostics: &[Diagnostic], code: &str, word: &str) -> bool {
    diagnostics.iter().any(|d| d.code == code && d.message.contains(word))
}

#[test]
fn imul_with_three_operands_warns_on_8086_and_passes_on_80186() {
    let code = ".code\nimul ax, bx, 3\n";
    assert!(mentions(&lint(code, "8086"), "lint.cpu-baseline", "IMUL"));
    assert!(!mentions(&lint(code, "80186"), "lint.cpu-baseline", "IMUL"));
}

#[test]
fn iretd_warns_on_8086() {
    assert!(mentions(&lint(".code\niretd\n", "8086"), "lint.cpu-baseline", "IRETD"));
}

#[test]
fn shl_with_an_equ_constant_of_one_does_not_warn_on_8086() {
    let diagnostics = lint("CUENTA EQU 1\n.code\nshl ax, CUENTA\n", "8086");
    assert!(!mentions(&diagnostics, "lint.cpu-baseline", "SHL"));
    assert!(!has_code(&diagnostics, "lint.cpu-baseline-shift"), "{diagnostics:?}");
}

#[test]
fn push_offset_warns_on_8086_as_immediate() {
    let diagnostics = lint(".data\nmsg db 'hi', 0\n.code\npush offset msg\n", "8086");
    assert!(
        diagnostics
            .iter()
            .any(|d| d.code.starts_with("lint.cpu-baseline") && d.message.contains("immediate")),
        "{diagnostics:?}"
    );
}

#[test]
fn fs_and_gs_are_diagnosed_as_segment_registers_not_32_bit_registers() {
    let diagnostics = lint(".code\nmov ax, fs\n", "8086");
    assert!(diagnostics.iter().any(|d| {
        d.code.starts_with("lint.cpu-baseline")
            && d.message.contains("Segment register 'FS'")
            && !d.message.contains("32-bit register")
    }));
}

#[test]
fn long_mode_detects_invalid_instructions() {
    let diagnostics = lint(".code\npusha\naaa\n", "x86-64");
    for mnemonic in ["PUSHA", "AAA"] {
        assert!(
            diagnostics.iter().any(|d| d.code == "lint.long-mode-invalid"
                && d.message.contains(mnemonic)
                && d.message.contains("64-bit")),
            "{mnemonic} must be detected as invalid in 64-bit long mode"
        );
    }
}

/// The first "EQU" in FREQUENCY EQU 1 is inside the name, so the count read as "ENCY EQU 1".
#[test]
fn a_constant_whose_name_contains_equ_resolves_its_value() {
    let mut other_file = ProjectSymbolIndex::default();
    other_file.update_file("consts.asm", "FREQUENCY EQU 1\n");
    let context = LintContext::new("test.asm")
        .with_target_cpu("8086")
        .with_index(&other_file);
    let diagnostics = AssemblyLinter::default().lint(".code\nshl ax, FREQUENCY\n", &context);
    assert!(!has_code(&diagnostics, "lint.cpu-baseline-shift"), "{diagnostics:?}");
}

#[test]
fn pushing_a_negative_immediate_warns_on_8086() {
    let diagnostics = lint(".code\npush -1\n", "8086");
    assert!(has_code(&diagnostics, "lint.cpu-baseline-push"), "{diagnostics:?}");
}

#[test]
fn cpu_names_with_an_i_are_recognised() {
    assert_eq!(CpuLevel::parse_level("Pentium Pro"), 6);
    assert_eq!(CpuLevel::parse_level("Pentium II"), 6);
    assert_eq!(CpuLevel::parse_level("pentium"), 5);
    assert_eq!(CpuLevel::parse_level("i386"), 3);
    assert_eq!(CpuGeneration::parse("Pentium II"), CpuGeneration::P6);
}

#[test]
fn a_64_bit_register_warns_below_x86_64_and_passes_on_it() {
    let code = ".code\nmov rax, rbx\n";
    assert!(mentions(&lint(code, "8086"), "lint.cpu-baseline-register64", "RAX"));
    assert!(mentions(&lint(code, "386"), "lint.cpu-baseline-register64", "RAX"));
    assert!(!has_code(&lint(code, "x86-64"), "lint.cpu-baseline-register64"));
}

// --- DosNonAsciiStringRuleTest ---

fn check_strings(rule: &DosNonAsciiStringRule, code: &str, encoding: Option<SourceEncoding>) -> Vec<Diagnostic> {
    let ast = AssemblyParser::default().parse(code);
    let context = LintContext {
        encoding,
        ..LintContext::new("main.asm").with_target_cpu("8086")
    };
    rule.check(&ast, &context)
}

#[test]
fn warns_on_non_ascii_in_a_string_literal_data_definition() {
    let diagnostics = check_strings(&DosNonAsciiStringRule::default(), ".DATA\nmsg DB 'Hola año$'\n", None);
    assert_eq!(diagnostics.len(), 1);
    let diagnostic = &diagnostics[0];
    assert_eq!(diagnostic.code, DosNonAsciiStringRule::CODE);
    assert_eq!(diagnostic.severity, Severity::Warning);
    assert_eq!(diagnostic.raw_line, "'Hola año$'");
    assert_eq!(location(diagnostic).0, Some(2));
}

#[test]
fn warns_on_non_ascii_in_a_double_quoted_string_literal() {
    let diagnostics = check_strings(
        &DosNonAsciiStringRule::default(),
        ".DATA\nmsg DB \"¿Cómo estás?$\"\n",
        None,
    );
    assert_eq!(diagnostics.len(), 1);
    assert_eq!(diagnostics[0].raw_line, "\"¿Cómo estás?$\"");
}

#[test]
fn warns_on_non_ascii_in_an_instruction_operand() {
    let diagnostics = check_strings(&DosNonAsciiStringRule::default(), ".CODE\nMOV AL, 'ñ'\n", None);
    assert_eq!(diagnostics.len(), 1);
    assert_eq!(diagnostics[0].raw_line, "'ñ'");
    assert_eq!(location(&diagnostics[0]).0, Some(2));
}

#[test]
fn warns_on_non_ascii_in_a_constant_definition() {
    let diagnostics = check_strings(&DosNonAsciiStringRule::default(), "LETRA EQU 'á'\n", None);
    assert_eq!(diagnostics.len(), 1);
    assert_eq!(diagnostics[0].raw_line, "'á'");
}

#[test]
fn no_warning_on_pure_ascii_strings() {
    let code = ".DATA\nmsg DB 'Hello world$', 13, 10\n.CODE\nMOV AL, 'A'\n";
    assert!(check_strings(&DosNonAsciiStringRule::default(), code, None).is_empty());
}

#[test]
fn no_warning_on_accents_in_comments() {
    let code = "; Cálculo del año en español: año 2026\n.DATA\nmsg DB 'Hello$'\n.CODE\n; Fin del código\n";
    assert!(check_strings(&DosNonAsciiStringRule::default(), code, None).is_empty());
}

#[test]
fn no_warning_when_the_file_is_not_utf8() {
    // CP437 and CP850 in Java; the rule only distinguishes UTF-8 from everything else.
    let code = ".DATA\nmsg DB 'Hola año$'\n";
    assert!(check_strings(&DosNonAsciiStringRule::default(), code, Some(SourceEncoding::Other)).is_empty());
}

#[test]
fn a_custom_predicate_controls_utf8_detection() {
    let code = ".DATA\nmsg DB 'Hola año$'\n";
    assert!(check_strings(&DosNonAsciiStringRule::new(|_| false), code, None).is_empty());

    // Not in the Java suite: the provider form, and the context's encoding winning over the predicate.
    let by_extension =
        DosNonAsciiStringRule::for_encoding_provider(|path| path.ends_with(".asm").then_some(SourceEncoding::Other));
    assert!(check_strings(&by_extension, code, None).is_empty());
    assert_eq!(check_strings(&by_extension, code, Some(SourceEncoding::Utf8)).len(), 1);
}

#[test]
fn the_default_rules_of_the_linter_include_it() {
    let code = "\
.MODEL small
.STACK 100h
.DATA
msg DB 'Año nuevo$'
.CODE
main PROC
    MOV AX, @DATA
    MOV DS, AX
    MOV AH, 4Ch
    INT 21h
main ENDP
END main
";
    let linter = AssemblyLinter::default();
    let context = LintContext::new("main.asm").with_target_cpu("8086");
    let utf8 = linter.lint(code, &context.with_encoding(SourceEncoding::Utf8));
    assert!(has_code(&utf8, DosNonAsciiStringRule::CODE));
    let cp437 = linter.lint(code, &context.with_encoding(SourceEncoding::Other));
    assert!(!has_code(&cp437, DosNonAsciiStringRule::CODE));
    // Not in the Java suite: a caller that does not state the encoding gets the UTF-8 behaviour.
    assert!(has_code(&linter.lint(code, &context), DosNonAsciiStringRule::CODE));
}

// --- UnknownInstructionFalsePositiveTest (AA-P1-04) ---

fn unknown_instruction_diagnostics(dialect: Dialect, code: &str, target_cpu: &str) -> Vec<Diagnostic> {
    AssemblyLinter::new(dialect)
        .lint(code, &LintContext::new("test.asm").with_target_cpu(target_cpu))
        .into_iter()
        .filter(|d| d.code.starts_with("lint.unknown-instruction"))
        .collect()
}

#[test]
fn real_instructions_in_nasm_do_not_produce_unknown_instruction_diagnostics() {
    let code = "section .text\nmovaps xmm0, xmm1\npaddb mm0, mm1\nfsin\nlgdt [rax]\nmovsq\n";
    let unknown = unknown_instruction_diagnostics(Dialect::Nasm, code, "x86_64");
    assert!(unknown.is_empty(), "{unknown:?}");
}

#[test]
fn genuine_typos_produce_error_diagnostics_with_suggestions() {
    let unknown = unknown_instruction_diagnostics(Dialect::Nasm, "section .text\nmuv ax, 1\naddd bx, 2\n", "8086");
    assert_eq!(unknown.len(), 2, "both typos should be reported");
    for (typo, suggestion) in [("muv", "MOV"), ("addd", "ADD")] {
        let diagnostic = unknown
            .iter()
            .find(|d| d.raw_line.eq_ignore_ascii_case(typo))
            .expect(typo);
        assert_eq!(diagnostic.severity, Severity::Error);
        assert!(diagnostic.message.contains(suggestion), "{}", diagnostic.message);
    }
}

#[test]
fn real_assembler_mnemonics_cover_tasm_masm_and_nasm_without_false_positives() {
    for dialect in [Dialect::Tasm, Dialect::Masm, Dialect::Nasm] {
        let code = "bswap eax\npopcnt eax, ebx\nclflush [rax]\nrdseed eax\n";
        let unknown = unknown_instruction_diagnostics(dialect, code, "x86_64");
        assert!(
            unknown.is_empty(),
            "dialect {dialect:?} produced false unknown instruction errors: {unknown:?}"
        );
    }
}

// --- UnknownInstructionRuleTest ---

fn lint_unknown(source: &str, index: &ProjectSymbolIndex) -> Vec<Diagnostic> {
    let rules: Vec<Box<dyn LintRule>> = vec![Box::new(UnknownInstructionRule::default())];
    AssemblyLinter::with_rules(rules, Dialect::Unknown).lint(
        source,
        &LintContext::new("main.asm").with_target_cpu("8086").with_index(index),
    )
}

fn unknown(source: &str) -> Vec<Diagnostic> {
    lint_unknown(source, &ProjectSymbolIndex::default())
}

#[test]
fn reports_a_mistyped_mnemonic_and_suggests_the_real_one() {
    let diagnostics = unknown(".code\nmain proc\n  MUV bx, 1\nmain endp\nend main\n");
    assert_eq!(diagnostics.len(), 1);
    let diagnostic = &diagnostics[0];
    assert_eq!(diagnostic.code, "lint.unknown-instruction-suggestion");
    assert_eq!(diagnostic.arguments, vec!["MUV", "MOV"]);
    assert_eq!(
        diagnostic.severity,
        Severity::Error,
        "no assembler accepts the word, so the file will not build; this is what marks it red"
    );
}

#[test]
fn marks_exactly_the_mistyped_word() {
    let diagnostics = unknown("  ADDD cx, 2\n");
    assert_eq!(diagnostics.len(), 1);
    assert_eq!(location(&diagnostics[0]), (Some(1), Some(3), Some(4)));
}

#[test]
fn reports_a_word_nothing_is_close_to() {
    let diagnostics = unknown("  printmsg ax\n");
    assert_eq!(diagnostics.len(), 1);
    assert_eq!(diagnostics[0].code, "lint.unknown-instruction");
    assert_eq!(diagnostics[0].arguments, vec!["PRINTMSG"]);
}

#[test]
fn accepts_every_instruction_the_catalog_knows() {
    // BSWAP, SAL, RETF, MOVS and the REP prefix are all real mnemonics that used to fall outside the lexer list.
    let code = "\
  mov ax, bx
  bswap eax
  sal ax, 1
  rep movsb
  movs byte ptr es:[di], byte ptr ds:[si]
  retf
";
    assert!(unknown(code).is_empty());
}

#[test]
fn accepts_the_floating_point_and_conditional_families() {
    // The catalog describes x87, SETcc and CMOVcc, so their members are recognised instead of being skipped.
    let code = "\
  fadd st(1)
  fstp qword ptr [x]
  fldpi
  fstsw ax
  setz al
  setnbe bl
  cmova ax, bx
  cmovnle cx, dx
";
    assert!(unknown(code).is_empty());
}

#[test]
fn reports_a_typo_inside_those_families_now_that_they_are_described() {
    // A misspelling that merely looks like an x87 or a conditional mnemonic is a typo like any other.
    let floating = unknown("  FADDD st(1)\n");
    assert_eq!(floating.len(), 1);
    assert_eq!(floating[0].code, "lint.unknown-instruction-suggestion");
    assert_eq!(floating[0].arguments, vec!["FADDD", "FADD"]);

    let conditional = unknown("  SETZZ al\n");
    assert_eq!(conditional.len(), 1);
    assert_eq!(conditional[0].code, "lint.unknown-instruction-suggestion");
    assert!(
        conditional[0].arguments[1].starts_with("SET"),
        "{:?}",
        conditional[0].arguments
    );
}

#[test]
fn does_not_report_a_macro_defined_in_the_same_file() {
    assert!(unknown("showmsg macro\n  int 21h\nendm\n.code\n  showmsg\n").is_empty());
}

#[test]
fn does_not_report_labels_constants_data_or_declarations() {
    let code = "\
.data
msg db 'hola$'
count equ 10
buffer label byte
total = 0
.code
main proc
start:
  jmp start
main endp
end main
";
    assert!(unknown(code).is_empty());
}

#[test]
fn does_not_report_a_word_that_looks_like_an_identifier() {
    // An underscore, an @@ local label or a dot is how course code names its own things, never a mnemonic.
    assert!(unknown("  helper_routine\n  @@again\n").is_empty());
}

#[test]
fn does_not_report_a_symbol_defined_elsewhere_in_the_project() {
    let mut project = ProjectSymbolIndex::default();
    project.update_file("util.asm", ".code\ncleanup proc\n  ret\ncleanup endp\n");
    assert!(lint_unknown("  cleanup\n", &project).is_empty());
}

#[test]
fn finds_a_typo_after_a_label_on_the_same_line() {
    let diagnostics = unknown("start: MVO dx, 3\n");
    assert_eq!(diagnostics.len(), 1);
    assert_eq!(location(&diagnostics[0]).1, Some(8));
    assert_eq!(diagnostics[0].arguments, vec!["MVO", "MOV"]);
}

#[test]
fn reports_nothing_for_an_empty_document() {
    assert!(unknown("").is_empty());
    assert!(unknown("; only a comment\n").is_empty());
}
