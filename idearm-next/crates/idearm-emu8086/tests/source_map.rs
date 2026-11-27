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
const EXPECTED: [(u32, u16); 7] =
    [(10, 0x0000), (11, 0x0003), (12, 0x0005), (13, 0x0008), (14, 0x000A), (15, 0x000C), (16, 0x000F)];

const ASSEMBLERS: [&str; 3] = ["tasm-3.2", "tasm-4.1", "ml-6.11"];

fn listing(assembler: &str) -> String {
    read_latin1(&listing_fixture(assembler, "HELLO.LST"))
}

#[test]
fn maps_every_instruction_to_its_source_line() {
    for assembler in ASSEMBLERS {
        let map = SourceMap::parse_listing_with_source("src/hello.asm", &listing(assembler), &HELLO);

        for (line, offset) in EXPECTED {
            assert_eq!(map.find_offset("src/hello.asm", line), Some(offset), "{assembler} line {line}");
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
        assert_eq!(map.find_offset("src/hello.asm", 9), None, "{assembler}: main PROC generates no code");
        assert_eq!(map.find_offset("src/hello.asm", 8), None, "{assembler}: .CODE generates no code");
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
