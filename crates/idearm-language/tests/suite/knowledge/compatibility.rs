//! Ports `ArchitectureBitnessTest`, `AcceptanceCases3And8Test`, `CompatibilityMatrixTest` and
//! `DialectSyntaxTest`.

use idearm_language::knowledge::{
    ArchitectureBitness, Availability, CompatibilityContext, CpuGeneration, Dialect, Feature, InstructionForm,
    Privilege, ProcessorMode, Requirement, SyntaxClass, SyntaxForm, resolve_form, resolve_instruction,
};
use idearm_language::lexer::{AssemblyLexer, TokenType};

use super::{contains_all, contains_any, corpus, instruction};

fn availability(mnemonic: &str, context: &CompatibilityContext) -> Availability {
    resolve_instruction(instruction(mnemonic), context).availability
}

/// A context with a known, empty set of CPU extensions.
fn context(generation: CpuGeneration, mode: ProcessorMode, dialect: Dialect, backend: &str) -> CompatibilityContext {
    CompatibilityContext::of(generation, mode, Some(Vec::new()), dialect, Some(backend))
}

const INVALID_IN_LONG_MODE: [&str; 13] = [
    "AAA", "AAD", "AAM", "AAS", "DAA", "DAS", "PUSHA", "POPA", "INTO", "BOUND", "LDS", "LES", "ARPL",
];

// --- ArchitectureBitnessTest ---

fn supported_bitness(mnemonic: &str) -> [bool; 3] {
    let entry = instruction(mnemonic);
    [
        ArchitectureBitness::Bits16,
        ArchitectureBitness::Bits32,
        ArchitectureBitness::Bits64,
    ]
    .map(|bitness| bitness.supports_instruction(entry))
}

#[test]
fn mov_is_universal() {
    assert!(ArchitectureBitness::All.supports_instruction(instruction("MOV")));
    assert_eq!(supported_bitness("MOV"), [true, true, true]);
}

#[test]
fn bcd_instructions_and_pusha_are_excluded_from_64_bit() {
    for mnemonic in ["AAA", "DAA", "PUSHA"] {
        assert_eq!(
            supported_bitness(mnemonic),
            [true, true, false],
            "{mnemonic} is invalid in long mode"
        );
    }
}

#[test]
fn instructions_introduced_at_32_bit_are_excluded_from_16_bit() {
    assert_eq!(supported_bitness("BSF"), [false, true, true], "BSF requires an 80386");
}

#[test]
fn instructions_introduced_at_64_bit_are_excluded_from_16_and_32_bit() {
    for mnemonic in ["CQO", "SYSCALL"] {
        assert_eq!(
            supported_bitness(mnemonic),
            [false, false, true],
            "{mnemonic} is 64-bit only"
        );
    }
}

#[test]
fn registers_are_filtered_by_bitness() {
    for (name, expected) in [
        ("AX", [true, false, false]),
        ("EAX", [false, true, false]),
        ("RAX", [false, false, true]),
    ] {
        let register = corpus().find_register(name).expect(name);
        let supported = [
            ArchitectureBitness::Bits16,
            ArchitectureBitness::Bits32,
            ArchitectureBitness::Bits64,
        ]
        .map(|bitness| bitness.supports_register(register));
        assert_eq!(supported, expected, "{name}");
    }
}

#[test]
fn from_bits() {
    assert_eq!(ArchitectureBitness::from_bits(16), ArchitectureBitness::Bits16);
    assert_eq!(ArchitectureBitness::from_bits(32), ArchitectureBitness::Bits32);
    assert_eq!(ArchitectureBitness::from_bits(64), ArchitectureBitness::Bits64);
    assert_eq!(ArchitectureBitness::from_bits(0), ArchitectureBitness::All);
    assert_eq!(ArchitectureBitness::from_bits(128), ArchitectureBitness::All);
}

// --- AcceptanceCases3And8Test ---

/// Acceptance case 3: @data is a predefined symbol, offered in MASM and TASM but not in NASM, and its text says
/// why loading it takes two instructions.
#[test]
fn acceptance_case_3_at_data() {
    let at_data = corpus()
        .find_syntax_item("@DATA")
        .expect("@DATA must be in the knowledge base");
    assert_eq!(at_data.syntax_class, SyntaxClass::PredefinedSymbol);
    assert!(at_data.supports_dialect(Dialect::Masm));
    assert!(at_data.supports_dialect(Dialect::Tasm));
    assert!(!at_data.supports_dialect(Dialect::Nasm), "NASM uses raw section labels");

    let spanish = at_data.description_es.to_lowercase();
    let english = at_data.description_en.to_lowercase();
    assert!(contains_all(&spanish, &["segmento", "inmediato"]));
    assert!(contains_all(&english, &["segment", "immediate"]));
    assert!(
        spanish.contains("ax") && english.contains("ax"),
        "the intermediate register step must be shown"
    );
}

/// Acceptance case 8: switching the project profile between DOS 8086, Win32 and 64-bit changes what is available.
#[test]
fn acceptance_case_8_project_target_switching() {
    let dos_8086 = context(CpuGeneration::I8086, ProcessorMode::Real, Dialect::Masm, "emu8086");
    let win32 = context(CpuGeneration::P6, ProcessorMode::Protected32, Dialect::Masm, "external");
    let long64 = context(CpuGeneration::X86_64, ProcessorMode::Long, Dialect::Nasm, "gdb");
    use Availability::{Available, Unavailable};

    let expectations = [
        ("MOV", [Available, Available, Available]),
        ("PUSHA", [Unavailable, Available, Unavailable]),
        ("BSWAP", [Unavailable, Available, Available]),
        ("SYSCALL", [Unavailable, Unavailable, Available]),
    ];
    for (mnemonic, expected) in expectations {
        let actual = [&dos_8086, &win32, &long64].map(|context| availability(mnemonic, context));
        assert_eq!(actual, expected, "{mnemonic} on DOS 8086, Win32 and 64-bit");
    }
    for mnemonic in INVALID_IN_LONG_MODE {
        assert_eq!(
            availability(mnemonic, &long64),
            Unavailable,
            "{mnemonic} in 64-bit long mode"
        );
    }
}

// --- CompatibilityMatrixTest ---

#[test]
fn the_8086_excludes_later_generations() {
    let context = context(CpuGeneration::I8086, ProcessorMode::Real, Dialect::Masm, "emu8086");
    assert_eq!(availability("MOV", &context), Availability::Available);
    assert_eq!(availability("PUSHA", &context), Availability::Unavailable);
}

#[test]
fn long_mode_excludes_the_invalid_instructions_and_says_why() {
    let context = context(CpuGeneration::X86_64, ProcessorMode::Long, Dialect::Nasm, "gdb");
    for mnemonic in INVALID_IN_LONG_MODE {
        let result = resolve_instruction(instruction(mnemonic), &context);
        assert_eq!(result.availability, Availability::Unavailable, "{mnemonic}");
        assert!(
            result
                .reason()
                .is_some_and(|reason| reason.to_lowercase().contains("modo")),
            "the reason for {mnemonic} should mention the mode: {:?}",
            result.reasons
        );
    }
}

#[test]
fn an_unknown_cpu_yields_unknown_availability_without_false_diagnostics() {
    let unknown = CompatibilityContext::of(
        CpuGeneration::Unknown,
        ProcessorMode::Unknown,
        None,
        Dialect::Common,
        Some("none"),
    );
    assert_eq!(
        availability("BSWAP", &unknown),
        Availability::Unknown,
        "BSWAP on an unknown CPU generation must be unknown, not unavailable"
    );
    assert_eq!(
        corpus().for_cpu("x86").len(),
        corpus().instructions().len(),
        "a generic 'x86' CPU must return every instruction"
    );
}

#[test]
fn unspecified_features_yield_an_unknown_state() {
    let form = InstructionForm {
        id: "test.form".to_owned(),
        syntax: vec![SyntaxForm {
            dialect: Dialect::Common,
            version: None,
            text: "test".to_owned(),
        }],
        operands: Vec::new(),
        implicit_operands: Vec::new(),
        requirement: Requirement {
            features: vec![Feature::Sse2],
            privilege: Privilege::Any,
            ..Requirement::for_generation(CpuGeneration::P6)
        },
        flags: Vec::new(),
        other_state: Vec::new(),
        operation: "test".to_owned(),
        operation_plain: "test".to_owned(),
        exceptions: Vec::new(),
        availability: Vec::new(),
        sources: Vec::new(),
    };
    let known_features = context(CpuGeneration::P6, ProcessorMode::Protected32, Dialect::Nasm, "gdb");
    assert_eq!(
        resolve_form(&form, &known_features).availability,
        Availability::Unavailable
    );

    let unspecified = CompatibilityContext {
        features: None,
        ..known_features
    };
    assert_eq!(resolve_form(&form, &unspecified).availability, Availability::Unknown);
}

// --- DialectSyntaxTest ---

fn first_token_kind(dialect: Dialect, line: &str) -> TokenType {
    AssemblyLexer::new(dialect).tokenize_line(line, 1)[0].kind
}

#[test]
fn the_section_directive_depends_on_the_dialect() {
    assert_eq!(
        first_token_kind(Dialect::Tasm, "section .text"),
        TokenType::Identifier,
        "in TASM and MASM 'section' is not a directive"
    );
    assert_eq!(first_token_kind(Dialect::Nasm, "section .text"), TokenType::Directive);
}

#[test]
fn a_nasm_macro_is_a_preprocessor_directive() {
    let tokens = AssemblyLexer::new(Dialect::Nasm).tokenize_line("%macro imprime 1", 1);
    assert_eq!((tokens[0].kind, tokens[0].text), (TokenType::Directive, "%macro"));
}

#[test]
fn the_offset_operator_is_documented() {
    let offset = corpus()
        .find_syntax_item("syntax.masm.op.offset")
        .expect("syntax.masm.op.offset");
    assert_eq!(offset.token, "OFFSET");
    assert_eq!(offset.syntax_class, SyntaxClass::Operator);
    assert!(offset.assemblable);
    assert!(!offset.notation);
    for (dialect, version) in [(Dialect::Masm, "6.11"), (Dialect::Tasm, "4.1")] {
        assert!(
            offset
                .dialects
                .iter()
                .any(|d| d.dialect == dialect && d.version.as_deref() == Some(version)),
            "{dialect:?} {version}"
        );
    }
    for description in [&offset.description_en, &offset.description_es] {
        assert!(
            contains_all(description, &["LENGTH", "SIZE"]),
            "the legacy operators should be mentioned"
        );
    }
}

#[test]
fn the_meanings_of_the_colon_are_kept_apart() {
    let colons = corpus().find_syntax_items_by_token(":");
    assert!(colons.len() >= 4, "expected at least 4 syntax items for ':'");
    let has = |word: &str, assemblable: bool, notation: bool| {
        colons
            .iter()
            .any(|c| c.id.contains(word) && c.assemblable == assemblable && c.notation == notation)
    };
    assert!(has("label", true, false), "the label definition is assemblable");
    assert!(colons.iter().any(|c| c.id.contains("segoverride") && c.assemblable));
    assert!(has("logicaladdress", false, true), "a logical address is notation");
    assert!(has("registerpair", false, true), "a register pair is notation");
}

#[test]
fn struc_and_endstruc_directives() {
    assert_eq!(first_token_kind(Dialect::Nasm, "endstruc"), TokenType::Directive);
    assert_ne!(
        first_token_kind(Dialect::Tasm, "endstruc"),
        TokenType::Directive,
        "not a directive in TASM"
    );
}

// --- Not in the Java suite: the reason codes of ADR-014 that the frontend maps to text ---

#[test]
fn reason_codes_are_stable() {
    let old_cpu = CompatibilityContext::for_cpu(CpuGeneration::I8086);
    let reason = resolve_instruction(instruction("PUSHA"), &old_cpu).reasons.join(";");
    assert!(reason.starts_with("gen-insuficiente (8086 < 80186)"), "{reason}");

    let emu8086 = CompatibilityContext::dos_real_mode(CpuGeneration::I80486, Dialect::Tasm, Some("emu8086"));
    let fsqrt = resolve_form(&instruction("FSQRT").forms[0], &emu8086);
    assert!(
        contains_any(
            &fsqrt.reasons.join(";"),
            &["extension-desconocida (X87)", "backend-no-soporta"]
        ),
        "{fsqrt:?}"
    );
}
