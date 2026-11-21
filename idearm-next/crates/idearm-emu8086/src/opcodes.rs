//! The mnemonics the built-in emulator executes, for tools that warn before a program reaches
//! an instruction it cannot run.

/// Canonical upper-case mnemonics [`crate::cpu::Cpu8086`] executes.
const IMPLEMENTED_MNEMONICS: &[&str] = &[
    // Data transfer
    "MOV", "XCHG", "LEA", "LDS", "LES", "XLAT", "XLATB",
    // Arithmetic
    "ADD", "ADC", "SUB", "SBB", "INC", "DEC", "NEG", "CMP",
    "MUL", "IMUL", "DIV", "IDIV", "CBW", "CWD",
    "DAA", "DAS", "AAA", "AAS", "AAM", "AAD",
    // Logic and shifts
    "AND", "OR", "XOR", "NOT", "TEST",
    "SHL", "SAL", "SHR", "SAR", "ROL", "ROR", "RCL", "RCR",
    // Control and jumps
    "JMP", "CALL", "RET", "RETF", "RETN",
    "JA", "JAE", "JB", "JBE", "JC", "JCXZ", "JE", "JG", "JGE", "JL", "JLE",
    "JNA", "JNAE", "JNB", "JNBE", "JNC", "JNE", "JNG", "JNGE", "JNL", "JNLE",
    "JNO", "JNP", "JNS", "JNZ", "JO", "JP", "JPE", "JPO", "JS", "JZ",
    "LOOP", "LOOPE", "LOOPZ", "LOOPNE", "LOOPNZ",
    // Strings
    "MOVSB", "MOVSW", "CMPSB", "CMPSW", "SCASB", "SCASW", "LODSB", "LODSW", "STOSB", "STOSW",
    // Stack and procedures
    "PUSH", "POP", "PUSHF", "POPF",
    // System and interrupts
    "INT", "INTO", "IRET",
    // Flags and CPU control
    "CLC", "STC", "CMC", "CLD", "STD", "CLI", "STI", "LAHF", "SAHF", "NOP", "HLT",
];

/// 80186+ instructions students meet in course material that the emulator does not execute.
const UNIMPLEMENTED_MNEMONICS_186: &[&str] = &[
    "PUSHA", "POPA", "PUSHAD", "POPAD",
    "ENTER", "LEAVE",
    "BOUND",
    "INS", "INSB", "INSW", "OUTS", "OUTSB", "OUTSW",
];

/// The canonical upper-case mnemonics the emulator executes.
pub fn implemented_mnemonics() -> &'static [&'static str] {
    IMPLEMENTED_MNEMONICS
}

/// Whether the emulator executes `mnemonic`; case and surrounding blanks do not matter.
pub fn is_implemented(mnemonic: &str) -> bool {
    contains(IMPLEMENTED_MNEMONICS, mnemonic)
}

/// Whether `mnemonic` is an 80186+ instruction known to be missing from the emulator.
pub fn is_unimplemented_186(mnemonic: &str) -> bool {
    contains(UNIMPLEMENTED_MNEMONICS_186, mnemonic)
}

fn contains(mnemonics: &[&str], mnemonic: &str) -> bool {
    let wanted = mnemonic.trim();
    mnemonics.iter().any(|known| known.eq_ignore_ascii_case(wanted))
}
