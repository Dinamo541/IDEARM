mod common;

use common::{listing_fixture, read_latin1};
use idearm_emu8086::{SourceLocation, SourceMap};

#[test]
fn parses_a_tasm_listing() {
    let listing = concat!(
        " 1                                  .model small\n",
        " 2                                  .stack 100h\n",
        " 3                                  .data\n",
        " 4 0000  48 65 6C 6C 6F 24         msg db 'Hello$'\n",
        " 5                                  .code\n",
        " 6 0000                             main proc\n",
        " 7 0000  B8 ---- R                 mov ax, @data\n",
        " 8 0003  8E D8                      mov ds, ax\n",
        " 9 0005  BA 0000 R                 mov dx, offset msg\n",
        "10 0008  B4 09                      mov ah, 09h\n",
        "11 000A  CD 21                      int 21h\n",
        "12 000C  B4 4C                      mov ah, 4Ch\n",
        "13 000E  CD 21                      int 21h\n",
        "14 0010                             main endp\n",
        "15                                  end main\n",
    );

    let map = SourceMap::parse_listing("MAIN.ASM", listing);

    assert_eq!(map.find_offset("MAIN.ASM", 7), Some(0x0000));
    assert_eq!(map.find_offset("MAIN.ASM", 8), Some(0x0003));
    // A longer path to the same file matches.
    assert_eq!(map.find_offset("src/MAIN.ASM", 8), Some(0x0003));
    assert_eq!(map.find_offset("MAIN.ASM", 11), Some(0x000A));

    assert_eq!(map.find_location(0x0000), Some(&SourceLocation::new("MAIN.ASM", 7)));
    assert_eq!(map.find_location(0x0003), Some(&SourceLocation::new("MAIN.ASM", 8)));
    // An offset inside an instruction belongs to that instruction's line.
    assert_eq!(map.find_location(0x0004), Some(&SourceLocation::new("MAIN.ASM", 8)));
    // Code far past the last listed instruction is another module's and has no line here.
    assert_eq!(map.find_location(0x001E), Some(&SourceLocation::new("MAIN.ASM", 13)));
    assert_eq!(map.find_location(0x001F), None);
}

#[test]
fn data_definitions_keep_their_offset_in_the_data_segment() {
    let listing = concat!(
        "Turbo Assembler\t Version 3.2\t    11/27/26 18:02:07\t    Page 1\n",
        "      1\t0000\t\t\t     .MODEL small\n",
        "      2\t0000\t\t\t     .DATA\n",
        "      3\t0000  48 65 6C 6C 6F 20\t66+  message DB\t'Hello from IDEARM!', 13, 10, '$'\n",
        "      4\t      72 6F 6D 20 49 44\t45+\n",
        "      5\t      41 52 4D 21 0D 0A\t24\n",
        "      6\t0015  1234\t\t\t     total DW 1234h\n",
        "      7\t0017\t\t\t     .CODE\n",
        "      8\t0000  B8 0000s\t\t\t mov ax, @DATA\n",
        "      9\t\t\t\t     END\n",
    );
    let source = [
        ".MODEL small",
        ".DATA",
        "message DB 'Hello from IDEARM!', 13, 10, '$'",
        "total DW 1234h",
        ".CODE",
        "mov ax, @DATA",
        "END",
    ];

    let map = SourceMap::parse_listing_with_source("src/main.asm", listing, &source);

    // The listing wraps the string over three lines; the source line keeps its first offset.
    assert_eq!(map.find_data_offset("src/main.asm", 3), Some(0x0000));
    assert_eq!(map.find_data_offset("src/main.asm", 4), Some(0x0015));
    // Case, the kind of slash and a longer path do not matter, as for code.
    assert_eq!(map.find_data_offset("C:\\work\\hello\\SRC\\MAIN.ASM", 4), Some(0x0015));
    // A variable is also found by its name, with the size of what it is made of.
    assert_eq!(map.find_data_name("MESSAGE"), Some((0x0000, false)));
    assert_eq!(map.find_data_name("total"), Some((0x0015, true)));
    assert_eq!(map.find_data_name("mov"), None);
    // An instruction is not data, and data is not an instruction.
    assert_eq!(map.find_data_offset("src/main.asm", 6), None);
    assert_eq!(map.find_offset("src/main.asm", 6), Some(0x0000));
    assert_eq!(map.find_offset("src/main.asm", 3), None);
    assert_eq!(map.find_data_offset("src/other.asm", 3), None);
    // The numbers the listing prints are used when the source is not at hand.
    assert_eq!(
        SourceMap::parse_listing("src/main.asm", listing).find_data_offset("src/main.asm", 6),
        Some(0x0015)
    );
}

#[test]
fn a_listing_line_is_matched_at_most_64_source_lines_ahead() {
    // A macro expands to `inc ax` on line 2; the source itself says `inc ax` far below.
    let listing = concat!(
        "Turbo Assembler\t Version 3.2\t    11/27/26 18:02:07\t    Page 1\n",
        "      1\t0000\t\t\t     .CODE\n",
        "      2\t0000  40\t\t\t     inc ax\n",
        "      3\t0001  43\t\t\t     inc bx\n",
    );
    let source_with = |gap: usize| {
        let mut source = vec![".CODE".to_string(), "bump".to_string(), "inc bx".to_string()];
        source.extend(std::iter::repeat_n("nop".to_string(), gap));
        source.push("inc ax".to_string());
        source
    };

    // `inc ax` is source line 66, the 65th line after `.CODE`: out of reach, so the expansion
    // has no line and `inc bx` keeps line 3.
    let far = SourceMap::parse_listing_with_source("main.asm", listing, &source_with(62));
    assert_eq!(far.find_offset("main.asm", 66), None);
    assert_eq!(far.find_offset("main.asm", 3), Some(0x0001));

    // One line closer it is the 64th line ahead, the last one looked at.
    let near = SourceMap::parse_listing_with_source("main.asm", listing, &source_with(61));
    assert_eq!(near.find_offset("main.asm", 65), Some(0x0000));
    assert_eq!(near.find_offset("main.asm", 3), None);
}

// Data of every shape a listing gives it (`fixtures/listings/*/DATA.LST`, assembled on 2026-11-27
// with TASM 3.2 and MASM 6.11): repeated, nested, without a value, a word and a string.

/// The source of `DATA.LST`.
const DATA: [&str; 28] = [
    "; DATA.ASM - data definitions of every listing shape",
    ".MODEL small",
    ".STACK 100h",
    "",
    ".DATA",
    "buffer  DB 10 DUP(0)",
    "words   DW 4 DUP(?)",
    "flag    DB ?",
    "count   DW 1234h",
    "grid    DB 2 DUP(3 DUP(7))",
    "pair    DB 2 DUP(1, 2)",
    "wide    DW 3 DUP(0ABCDh)",
    "text    DB 'Data shapes', 13, 10, '$'",
    "",
    ".CODE",
    "main PROC",
    "    mov ax, @DATA",
    "    mov ds, ax",
    "    mov al, flag",
    "    mov bx, count",
    "    mov dx, OFFSET text",
    "    mov ah, 09h",
    "    int 21h",
    "    mov ax, 4C00h",
    "    int 21h",
    "main ENDP",
    "END main",
    "",
];

/// Source line to data offset. The instructions that load `flag`, `count` and `text` name the
/// same offsets in both listings (`A0 0012`, `8B 1E 0013`, `BA 0025`).
const DATA_OFFSETS: [(u32, u16); 8] = [
    (6, 0x0000),
    (7, 0x000A),
    (8, 0x0012),
    (9, 0x0013),
    (10, 0x0015),
    (11, 0x001B),
    (12, 0x001F),
    (13, 0x0025),
];

const DATA_CODE: [(u32, u16); 9] = [
    (17, 0x0000),
    (18, 0x0003),
    (19, 0x0005),
    (20, 0x0008),
    (21, 0x000C),
    (22, 0x000F),
    (23, 0x0011),
    (24, 0x0013),
    (25, 0x0016),
];

#[test]
fn every_shape_of_data_definition_has_its_offset() {
    for assembler in ["tasm-3.2", "ml-6.11"] {
        let listing = read_latin1(&listing_fixture(assembler, "DATA.LST"));
        let map = SourceMap::parse_listing_with_source("src/data.asm", &listing, &DATA);

        for (line, offset) in DATA_OFFSETS {
            assert_eq!(
                map.find_data_offset("src/data.asm", line),
                Some(offset),
                "{assembler} line {line}"
            );
            assert_eq!(
                map.find_offset("src/data.asm", line),
                None,
                "{assembler}: line {line} is not code"
            );
        }
        // The instructions, and nothing else, are code: no directive and no data line among them.
        for line in 1..=DATA.len() as u32 {
            let expected = DATA_CODE
                .iter()
                .find(|(code_line, _)| *code_line == line)
                .map(|&(_, offset)| offset);
            assert_eq!(
                map.find_offset("src/data.asm", line),
                expected,
                "{assembler} line {line}"
            );
            if expected.is_some() {
                assert_eq!(
                    map.find_data_offset("src/data.asm", line),
                    None,
                    "{assembler} line {line}"
                );
            }
        }
    }
}

// Source maps built from the listings real assemblers produced (`fixtures/listings`).
//
// TASM prints listing line numbers, which drift from the source once the string in `.DATA` wraps
// onto a second listing line; MASM prints none. Both must still point every instruction at its
// source line.

/// The source these listings were assembled from, as MASM echoes it.
const HELLO: [&str; 18] = [
    "; HELLO.ASM - valid reference program",
    ".MODEL small",
    ".STACK 100h",
    "",
    ".DATA",
    "message DB 'Hello World', 13, 10, '$'",
    "",
    ".CODE",
    "main PROC",
    "    mov ax, @DATA",
    "    mov ds, ax",
    "    mov dx, OFFSET message",
    "    mov ah, 09h",
    "    int 21h",
    "    mov ax, 4C00h",
    "    int 21h",
    "main ENDP",
    "END main",
];

/// Source line to code offset, identical for every assembler.
const EXPECTED: [(u32, u16); 7] = [
    (10, 0x0000),
    (11, 0x0003),
    (12, 0x0005),
    (13, 0x0008),
    (14, 0x000A),
    (15, 0x000C),
    (16, 0x000F),
];

const ASSEMBLERS: [&str; 3] = ["tasm-3.2", "tasm-4.1", "ml-6.11"];

fn listing(assembler: &str) -> String {
    read_latin1(&listing_fixture(assembler, "HELLO.LST"))
}

#[test]
fn maps_every_instruction_to_its_source_line() {
    for assembler in ASSEMBLERS {
        let map = SourceMap::parse_listing_with_source("src/hello.asm", &listing(assembler), &HELLO);

        for (line, offset) in EXPECTED {
            assert_eq!(
                map.find_offset("src/hello.asm", line),
                Some(offset),
                "{assembler} line {line}"
            );
            assert_eq!(
                map.find_location(offset),
                Some(&SourceLocation::new("src/hello.asm", line)),
                "{assembler} offset {offset}"
            );
        }
    }
}

#[test]
fn never_maps_data_or_directives() {
    for assembler in ASSEMBLERS {
        let map = SourceMap::parse_listing_with_source("src/hello.asm", &listing(assembler), &HELLO);

        // The string sits at offset 0000 of the data segment, like the first instruction of the
        // code segment.
        assert_eq!(map.find_offset("src/hello.asm", 6), None, "{assembler}: data line");
        assert_eq!(
            map.find_offset("src/hello.asm", 9),
            None,
            "{assembler}: main PROC generates no code"
        );
        assert_eq!(
            map.find_offset("src/hello.asm", 8),
            None,
            "{assembler}: .CODE generates no code"
        );
    }
}

#[test]
fn tasm_line_numbers_alone_are_off_by_the_wrapped_data_line() {
    for assembler in ["tasm-3.2", "tasm-4.1"] {
        let map = SourceMap::parse_listing("src/hello.asm", &listing(assembler));

        // Without the source, "mov ax, @DATA" is reported on listing line 11 although it is
        // source line 10.
        assert_eq!(map.find_offset("src/hello.asm", 11), Some(0x0000), "{assembler}");
        assert!(!map.is_empty());
    }
}
