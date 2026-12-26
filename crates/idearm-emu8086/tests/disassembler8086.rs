mod common;

use idearm_emu8086::RealModeMemory;
use idearm_emu8086::disassembler::{decode, decode_at};

fn text_of(code: &[u8]) -> String {
    decode(code, 0).text
}

#[test]
fn reads_the_instructions_a_student_writes_first() {
    assert_eq!(text_of(&[0xB8, 0x00, 0x4C]), "MOV AX, 4C00h");
    assert_eq!(text_of(&[0x8E, 0xD8]), "MOV DS, AX");
    assert_eq!(text_of(&[0xB4, 0x09]), "MOV AH, 09h");
    assert_eq!(text_of(&[0xCD, 0x21]), "INT 21h");
    assert_eq!(text_of(&[0xC3]), "RET");
    assert_eq!(text_of(&[0x90]), "NOP");
    assert_eq!(text_of(&[0xF4]), "HLT");
}

/// Each prefix byte recursed once in the first Java version, so memory full of them overflowed
/// the stack.
#[test]
fn memory_full_of_prefixes_does_not_overflow_the_stack() {
    let mut memory = RealModeMemory::new();
    for offset in 0..=0xFFFF {
        memory.write8(0x1000, offset, 0x2E); // CS:
    }
    let instruction = decode_at(&memory, 0x1000, 0);
    assert!(instruction.text.starts_with("DB 2Eh"), "{}", instruction.text);
    assert!(instruction.length <= 15, "length {}", instruction.length);
    // Prefixes in front of a real instruction still read normally.
    assert_eq!(text_of(&[0xF3, 0xA4]), "REP MOVSB");
}

#[test]
fn reads_memory_operands_with_their_addressing_mode() {
    assert_eq!(text_of(&[0x8B, 0x00]), "MOV AX, [BX+SI]");
    // BP addresses the stack, which the operand text shows as written.
    assert_eq!(text_of(&[0x8B, 0x46, 0x04]), "MOV AX, [BP+04h]");
    assert_eq!(text_of(&[0x8B, 0x46, 0xFE]), "MOV AX, [BP-02h]");
    // Direct addressing.
    assert_eq!(text_of(&[0x8B, 0x06, 0x34, 0x12]), "MOV AX, [1234h]");
    // A value written to memory has to say how wide it is, or the line is ambiguous.
    assert_eq!(text_of(&[0xC6, 0x07, 0x05]), "MOV BYTE PTR [BX], 05h");
    assert_eq!(text_of(&[0xC7, 0x07, 0x05, 0x00]), "MOV WORD PTR [BX], 0005h");
    // A segment override belongs to the operand it addresses.
    assert_eq!(text_of(&[0x26, 0x8B, 0x07]), "MOV AX, [ES:BX]");
}

#[test]
fn reads_jumps_as_the_offset_they_land_on() {
    // A short jump counts from the end of the instruction: EB FE lands on itself.
    assert_eq!(text_of(&[0xEB, 0xFE]), "JMP 0000h");
    // The same jump one byte further on, after a NOP, goes back to that NOP.
    assert_eq!(decode(&[0x90, 0xEB, 0xFD], 1).text, "JMP 0000h");
    assert_eq!(text_of(&[0x74, 0x05]), "JZ 0007h");
    assert_eq!(text_of(&[0xE8, 0x00, 0x00]), "CALL 0003h");
    // A far jump carries its own segment, so it reads as segment:offset.
    assert_eq!(text_of(&[0xEA, 0x03, 0x00, 0x00, 0x10]), "JMP 1000:0003");
}

#[test]
fn reads_the_groups_that_share_an_opcode() {
    assert_eq!(text_of(&[0x3D, 0x05, 0x00]), "CMP AX, 0005h");
    assert_eq!(text_of(&[0x81, 0xC3, 0x10, 0x00]), "ADD BX, 0010h");
    assert_eq!(text_of(&[0x80, 0xE8, 0x01]), "SUB AL, 01h");
    assert_eq!(text_of(&[0xD1, 0xE0]), "SHL AX, 1");
    assert_eq!(text_of(&[0xD3, 0xF8]), "SAR AX, CL");
    assert_eq!(text_of(&[0xF6, 0xE3]), "MUL BL");
    assert_eq!(text_of(&[0xF7, 0xF1]), "DIV CX");
    assert_eq!(text_of(&[0xF7, 0xD8]), "NEG AX");
    assert_eq!(text_of(&[0xFF, 0x07]), "INC WORD PTR [BX]");
    assert_eq!(text_of(&[0xFF, 0x37]), "PUSH WORD PTR [BX]");
    assert_eq!(text_of(&[0xF3, 0xA4]), "REP MOVSB");
}

#[test]
fn an_unknown_opcode_is_one_byte_of_data_so_the_rest_stays_aligned() {
    // 64h is not an 8086 opcode at all.
    let instruction = decode(&[0x64], 0);
    assert_eq!(instruction.text, "DB 64h");
    assert_eq!(instruction.length, 1);
}

#[test]
fn reads_from_real_mode_memory_at_a_segment_and_offset() {
    let mut memory = RealModeMemory::new();
    memory.write8(0x1000, 0x0100, 0xB8);
    memory.write8(0x1000, 0x0101, 0x34);
    memory.write8(0x1000, 0x0102, 0x12);

    let instruction = decode_at(&memory, 0x1000, 0x0100);

    assert_eq!(instruction.text, "MOV AX, 1234h");
    assert_eq!(instruction.length, 3);
}

/// The real oracle: TASM's own listing says what each instruction is and how many bytes it took.
/// Disassembling those bytes must give the same mnemonic and the same length, or the panel would
/// show a program that is not the one being debugged.
#[test]
fn agrees_with_a_real_tasm_listing() {
    let listing = common::read_latin1(&common::listing_fixture("tasm-4.1", "HELLO.LST"));
    let mut checked = Vec::new();

    for line in listing.lines().filter_map(code_line) {
        let instruction = decode(&line.bytes, 0);
        assert_eq!(
            first_word(&instruction.text),
            line.mnemonic,
            "listing line \"{}\"",
            line.source
        );
        assert_eq!(instruction.length, line.bytes.len(), "length of \"{}\"", line.source);
        checked.push(line.mnemonic);
    }

    // HELLO.ASM is five MOVs and two INTs; if the listing stopped parsing, this catches it.
    assert_eq!(checked.len(), 7, "checked instructions: {checked:?}");
    assert!(checked.iter().any(|mnemonic| mnemonic == "INT"));
    assert!(checked.iter().any(|mnemonic| mnemonic == "MOV"));
}

/// One instruction of a listing: its machine code and the mnemonic the source wrote.
struct ListingLine {
    bytes: Vec<u8>,
    mnemonic: String,
    source: String,
}

/// The mnemonics HELLO.ASM uses; anything else on a listing line is a directive or data.
const INSTRUCTIONS: [&str; 20] = [
    "MOV", "INT", "RET", "PUSH", "POP", "ADD", "SUB", "CMP", "JMP", "CALL", "INC", "DEC", "SHL", "SHR", "XOR", "AND",
    "OR", "LEA", "NOP", "HLT",
];

/// Reads an instruction line of a TASM listing: line number, offset, two blanks, machine code,
/// tabs, then the source. A relocation marker (`s` or `r` after a value) is dropped, since it
/// only says the linker will patch those bytes.
fn code_line(raw: &str) -> Option<ListingLine> {
    let rest = raw.trim_start();
    let rest = rest
        .strip_prefix(|c: char| c.is_ascii_digit())?
        .trim_start_matches(|c: char| c.is_ascii_digit());
    let rest = rest.strip_prefix(char::is_whitespace)?.trim_start();
    let (offset, rest) = rest.split_at_checked(4)?;
    if !offset.bytes().all(|byte| byte.is_ascii_hexdigit()) {
        return None;
    }
    let (machine_code, source) = rest.strip_prefix("  ")?.split_once('\t')?;
    let source = source.trim();
    let mnemonic = first_word(source);
    if !INSTRUCTIONS.contains(&mnemonic.as_str()) {
        return None;
    }

    let mut bytes = Vec::new();
    for group in machine_code.split_whitespace() {
        let digits = group.trim_end_matches(['s', 'r']);
        for index in (0..digits.len().saturating_sub(1)).step_by(2) {
            bytes.push(u8::from_str_radix(&digits[index..index + 2], 16).ok()?);
        }
    }
    (!bytes.is_empty()).then(|| ListingLine {
        bytes,
        mnemonic,
        source: source.to_string(),
    })
}

fn first_word(text: &str) -> String {
    text.split([' ', '\t']).next().unwrap_or("").to_uppercase()
}
