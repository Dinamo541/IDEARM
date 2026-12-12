//! Ports `OperandParserTest` (AA-P4-01: structured operands and memory expressions).

use idearm_language::Language;
use idearm_language::model::{MemoryExpression, MemoryOperand, ParsedOperand};
use idearm_language::parser::AssemblyParser;
use idearm_language::parser::operands::{parse_numeric_literal, parse_operand};

fn memory(text: &str) -> MemoryOperand {
    match parse_operand(text, 1, 10) {
        ParsedOperand::Memory(memory) => *memory,
        other => panic!("{text} should be a memory operand, got {other:?}"),
    }
}

fn register_name(component: &Option<idearm_language::model::OperandComponent>) -> String {
    component.as_ref().expect("the register is present").text.to_uppercase()
}

#[test]
fn parses_base_index_displacement() {
    let mem = memory("[bx+si+4]");
    assert_eq!(mem.segment_override, None);
    assert_eq!(mem.size_prefix, None);

    let expr: &MemoryExpression = &mem.expression;
    assert_eq!(register_name(&expr.base), "BX");
    assert_eq!(register_name(&expr.index), "SI");
    assert_eq!(expr.scale, 1);
    assert!(expr.displacement.is_some());
    assert_eq!(expr.displacement_value, Some(4));
    assert_eq!(expr.address_size(), 16);
    assert_eq!(expr.default_segment(), "DS");
    assert_eq!(mem.effective_segment(), "DS");
    assert_eq!(expr.effective_address_formula(), "BX + SI + 4");
    assert_eq!(expr.physical_address_formula(None), "DS * 16 + (BX + SI + 4)");
    assert!(expr.is_valid_16_bit());
    assert_eq!(expr.invalid_16_bit_reason(Language::Spanish), None);
}

#[test]
fn parses_segment_override_and_index() {
    let mem = memory("ES:[di]");
    assert_eq!(mem.segment_override.as_deref(), Some("ES"));
    assert!(mem.segment_component.is_some());
    assert_eq!(mem.effective_segment(), "ES");

    let expr = &mem.expression;
    assert!(expr.base.is_none());
    assert_eq!(register_name(&expr.index), "DI");
    assert_eq!(expr.effective_address_formula(), "DI");
    assert_eq!(
        expr.physical_address_formula(mem.segment_override.as_deref()),
        "ES * 16 + (DI)"
    );
    assert!(expr.is_valid_16_bit());
}

#[test]
fn parses_size_prefix_and_bp_base() {
    let mem = memory("word ptr [bp-2]");
    assert_eq!(mem.size_prefix.as_deref(), Some("WORD PTR"));
    assert!(mem.size_component.is_some());
    assert_eq!(mem.segment_override, None);

    let expr = &mem.expression;
    assert_eq!(register_name(&expr.base), "BP");
    assert!(expr.index.is_none());
    assert_eq!(expr.displacement_value, Some(-2));
    assert_eq!(expr.default_segment(), "SS");
    assert_eq!(mem.effective_segment(), "SS");
    assert_eq!(expr.effective_address_formula(), "BP - 2");
    assert_eq!(expr.physical_address_formula(None), "SS * 16 + (BP - 2)");
    assert!(expr.is_valid_16_bit());
}

#[test]
fn parses_scale_and_symbol_displacement() {
    let mem = memory("[eax*4+tabla]");
    let expr = &mem.expression;
    assert_eq!(register_name(&expr.index), "EAX");
    assert_eq!(expr.scale, 4);
    assert_eq!(expr.displacement_symbol.as_deref(), Some("tabla"));
    assert_eq!(expr.address_size(), 32);

    // In 16-bit real mode, scale and 32-bit registers are invalid.
    assert!(!expr.is_valid_16_bit());
    let reason = expr.invalid_16_bit_reason(Language::Spanish).expect("a reason");
    assert!(reason.contains("80386+"), "{reason}");
}

#[test]
fn rejects_two_bases_in_16_bit() {
    let expr = memory("[bx+bp]").expression;
    assert!(!expr.is_valid_16_bit());
    let spanish = expr.invalid_16_bit_reason(Language::Spanish).expect("a reason");
    assert!(spanish.to_lowercase().contains("dos registros base"), "{spanish}");
    let english = expr.invalid_16_bit_reason(Language::English).expect("a reason");
    assert!(english.to_lowercase().contains("two base registers"), "{english}");
}

#[test]
fn rejects_ax_in_16_bit() {
    let expr = memory("[ax]").expression;
    assert!(!expr.is_valid_16_bit());
    let reason = expr.invalid_16_bit_reason(Language::Spanish).expect("a reason");
    assert!(reason.contains("AX no puede ser"), "{reason}");
}

#[test]
fn parses_basic_operands() {
    match parse_operand("ax", 1, 1) {
        ParsedOperand::Register(register) => {
            assert_eq!(register.register_name, "AX");
            assert_eq!(register.bit_size, 16);
        }
        other => panic!("expected a register, got {other:?}"),
    }
    match parse_operand("10h", 1, 1) {
        ParsedOperand::Immediate(immediate) => assert_eq!(immediate.numeric_value, Some(16)),
        other => panic!("expected an immediate, got {other:?}"),
    }
    match parse_operand("@data", 1, 1) {
        ParsedOperand::Symbol(symbol) => assert_eq!(symbol.symbol_name, "@data"),
        other => panic!("expected a symbol, got {other:?}"),
    }
}

#[test]
fn falls_back_to_unknown_without_failing() {
    assert!(matches!(parse_operand("", 1, 1), ParsedOperand::Unknown(_)));
    assert!(matches!(parse_operand("???###+++", 1, 1), ParsedOperand::Unknown(_)));
}

#[test]
fn assembly_parser_attaches_parsed_operands() {
    let ast = AssemblyParser::default().parse("mov ax, [bx+si+4]\n");
    assert_eq!(ast.instructions.len(), 1);
    let instruction = &ast.instructions[0];
    assert_eq!(instruction.mnemonic, "MOV");
    assert_eq!(instruction.operands, vec!["ax", "[bx+si+4]"]);
    assert_eq!(instruction.parsed_operands.len(), 2);
    assert!(matches!(instruction.parsed_operands[0], ParsedOperand::Register(_)));
    let ParsedOperand::Memory(mem) = &instruction.parsed_operands[1] else {
        panic!("the second operand should be memory");
    };
    assert_eq!(register_name(&mem.expression.base), "BX");
    assert_eq!(register_name(&mem.expression.index), "SI");
    assert_eq!(mem.expression.displacement_value, Some(4));
    // Not asserted in Java: the columns are those of the source line, with an exclusive end.
    assert_eq!((mem.line, mem.start_column, mem.end_column), (1, 9, 18));
}

#[test]
fn a_hex_looking_label_is_a_symbol() {
    for label in ["beach", "fah", "each"] {
        let expr = memory(&format!("[bx+{label}]")).expression;
        assert_eq!(expr.displacement_symbol.as_deref(), Some(label));
        assert_eq!(expr.displacement_value, None, "{label}");
    }
}

#[test]
fn the_stack_pointer_is_the_base() {
    let first = memory("[esp+4]").expression;
    assert_eq!(register_name(&first.base), "ESP");
    assert!(first.index.is_none());

    let second = memory("[eax+esp]").expression;
    assert_eq!(register_name(&second.base), "ESP");
    assert_eq!(register_name(&second.index), "EAX");
}

#[test]
fn numeric_literal_forms() {
    assert_eq!(parse_numeric_literal("10d"), Some(10));
    assert_eq!(parse_numeric_literal("17q"), Some(15));
    assert_eq!(parse_numeric_literal("0b101"), Some(5));
    assert_eq!(parse_numeric_literal("-10h"), Some(-16));
    assert_eq!(parse_numeric_literal("'A'"), Some(65));
    assert_eq!(parse_numeric_literal("beach"), None);
}
