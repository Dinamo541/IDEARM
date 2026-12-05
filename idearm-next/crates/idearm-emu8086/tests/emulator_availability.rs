use idearm_emu8086::opcodes::{implemented_mnemonics, is_implemented, is_unimplemented_186};

#[test]
fn core_8086_mnemonics_are_implemented() {
    let core = [
        "MOV", "XCHG", "LEA", "LDS", "LES", "XLAT", "ADD", "ADC", "SUB", "SBB", "INC", "DEC", "NEG", "CMP", "MUL",
        "IMUL", "DIV", "IDIV", "AND", "OR", "XOR", "NOT", "TEST", "SHL", "SHR", "ROL", "ROR", "JMP", "CALL", "RET",
        "JE", "JNE", "LOOP", "PUSH", "POP", "INT", "IRET", "NOP", "HLT",
    ];
    for mnemonic in core {
        assert!(is_implemented(mnemonic), "{mnemonic} should be implemented");
        assert!(
            is_implemented(&mnemonic.to_lowercase()),
            "case should not matter for {mnemonic}"
        );
    }
}

#[test]
fn unimplemented_186_mnemonics() {
    for mnemonic in [
        "PUSHA", "POPA", "PUSHAD", "POPAD", "ENTER", "LEAVE", "BOUND", "INS", "OUTS",
    ] {
        assert!(
            is_unimplemented_186(mnemonic),
            "{mnemonic} should be known as a missing 186 instruction"
        );
        assert!(!is_implemented(mnemonic), "{mnemonic} should not be implemented");
    }
}

#[test]
fn implemented_and_unimplemented_are_disjoint() {
    for mnemonic in implemented_mnemonics() {
        assert!(!is_unimplemented_186(mnemonic), "{mnemonic} cannot be both");
    }
}

#[test]
fn blank_handling() {
    assert!(!is_implemented(""));
    assert!(!is_implemented("   "));
    assert!(!is_unimplemented_186(""));
    assert!(!is_unimplemented_186("   "));
}
