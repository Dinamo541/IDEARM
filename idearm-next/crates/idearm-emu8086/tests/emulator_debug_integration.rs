//! The default debugger of a DOS project, end to end: a real program image, a TASM-style
//! listing, and the path a student walks — stop on the first line, step, read the registers,
//! see the machine code, and stop on a breakpoint.

mod common;

use common::{breakpoint, line};
use idearm_emu8086::{Emu8086Debugger, SourceMap, StopReason};

/// A .COM program, loaded at 0100h:
///
/// ```text
/// 0100  B8 34 12   MOV AX, 1234h
/// 0103  BB 78 56   MOV BX, 5678h
/// 0106  B8 00 4C   MOV AX, 4C00h
/// 0109  CD 21      INT 21h
/// ```
const PROGRAM: [u8; 11] = [0xB8, 0x34, 0x12, 0xBB, 0x78, 0x56, 0xB8, 0x00, 0x4C, 0xCD, 0x21];

/// TASM numbers a tiny-model listing from 0100h, where a .COM program is loaded.
const LISTING: &str = concat!(
    "Turbo Assembler\t Version 4.1\t    09/14/26 22:51:55\t    Page 1\n",
    "main.asm\n",
    "\n",
    "      1\t\t\t\t     .MODEL tiny\n",
    "      2\t0000\t\t\t     .CODE\n",
    "      3\t0100\t\t\t     ORG 100h\n",
    "      4\t0100  B8 3412\t\t\t mov ax, 1234h\n",
    "      5\t0103  BB 7856\t\t\t mov bx, 5678h\n",
    "      6\t0106  B8 4C00\t\t\t mov ax, 4C00h\n",
    "      7\t0109  CD 21\t\t\t int 21h\n",
    "      8\t\t\t\t     END\n",
);

const SOURCE: [&str; 8] = [
    ".MODEL tiny",
    ".CODE",
    "ORG 100h",
    "mov ax, 1234h",
    "mov bx, 5678h",
    "mov ax, 4C00h",
    "int 21h",
    "END",
];

/// The source line of the first instruction.
const FIRST_LINE: u32 = 4;

#[test]
fn a_student_can_step_through_a_dos_program_and_read_its_registers() {
    let map = SourceMap::parse_listing_with_source("main.asm", LISTING, &SOURCE);
    let breakpoints = [breakpoint("main.asm", FIRST_LINE + 2, true)];
    let mut session = Emu8086Debugger::launch(&PROGRAM, &[], map, &breakpoints, |_| {});

    // It is stopped on the program's first line, having run nothing.
    let entry = session.location().expect("the entry point has a source line");
    assert_eq!(entry.file, "main.asm");
    assert_eq!(entry.line, FIRST_LINE);
    assert_eq!(session.registers().ax, 0x0000);
    assert_eq!(session.registers().ip, 0x0100);

    // The machine code of that line, which is what the listing said it would be.
    let instructions = session.disassemble(2);
    assert_eq!(instructions[0].text, "MOV AX, 1234h");
    assert_eq!(instructions[0].bytes, "B8 34 12");
    assert!(instructions[0].current);
    assert_eq!(instructions[1].text, "MOV BX, 5678h");

    // One step: the next line, with the register the first line wrote.
    assert_eq!(session.step_into(), StopReason::Paused);
    assert_eq!(line(&session), FIRST_LINE + 1);
    assert_eq!(session.registers().ax, 0x1234);

    // Continue: it stops on the breakpoint, not at the end.
    assert_eq!(session.resume(), StopReason::Paused);
    assert_eq!(line(&session), FIRST_LINE + 2);
    assert_eq!(session.registers().bx, 0x5678);

    // And from there it runs to the DOS exit call.
    assert!(matches!(session.resume(), StopReason::Exited { exit_code: 0, .. }));
    assert_eq!(session.exit_code(), Some(0));
}

/// `examples/hello` as TASM 3.2 and TLINK 3.01 built it on 2026-11-27 (`idearm build --config
/// debug`), without the debug information TLINK appends after the image. The link map reads:
///
/// ```text
///  00000H 00010H 00011H _TEXT              CODE
///  00020H 00034H 00015H _DATA              DATA
///  00040H 0013FH 00100H STACK              STACK
/// ```
fn hello_executable() -> Vec<u8> {
    let mut image = vec![0; 0x340];
    // 0140h bytes in the last of 2 pages, 1 relocation, a header of 20h paragraphs, SS:SP =
    // 0004:0100, CS:IP = 0000:0000, the relocation table at 3Eh.
    let header = [
        0x4D, 0x5A, 0x40, 0x01, 0x02, 0x00, 0x01, 0x00, 0x20, 0x00, 0x00, 0x00, 0xFF, 0xFF, 0x04, 0x00, 0x00, 0x01,
        0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x3E, 0x00, 0x00, 0x00,
    ];
    image[..header.len()].copy_from_slice(&header);
    // The one relocation: the segment in `mov ax, @DATA`, at 0000:0001.
    image[0x3E] = 0x01;
    // _TEXT. `mov ax, @DATA` holds 0002h: _DATA starts two paragraphs into the image.
    let code = [
        0xB8, 0x02, 0x00, 0x8E, 0xD8, 0xBA, 0x00, 0x00, 0xB4, 0x09, 0xCD, 0x21, 0xB8, 0x00, 0x4C, 0xCD, 0x21,
    ];
    image[0x200..0x200 + code.len()].copy_from_slice(&code);
    // _DATA, on the next paragraph boundary.
    let message = b"Hello from IDEARM!\r\n$";
    image[0x220..0x220 + message.len()].copy_from_slice(message);
    image
}

/// The program part of the listing TASM wrote for it.
const HELLO_LISTING: &str = concat!(
    "Turbo Assembler\t Version 3.2\t    11/27/26 18:02:07\t    Page 1\n",
    "S:\\SRC\\MAIN.ASM\n",
    "\n",
    "      1\t\t\t\t     ; main.asm\t- a minimal 8086 DOS project for the IDEARM headless core.\n",
    "      2\t\t\t\t     .8086\n",
    "      3\t0000\t\t\t     .MODEL small\n",
    "      4\t0000\t\t\t     .STACK 100h\n",
    "      5\n",
    "      6\t0000\t\t\t     .DATA\n",
    "      7\t0000  48 65 6C 6C 6F 20\t66+  message DB\t'Hello from IDEARM!', 13, 10, '$'\n",
    "      8\t      72 6F 6D 20 49 44\t45+\n",
    "      9\t      41 52 4D 21 0D 0A\t24\n",
    "     10\n",
    "     11\t0015\t\t\t     .CODE\n",
    "     12\t0000\t\t\t     main PROC\n",
    "     13\t0000  B8 0000s\t\t\t mov ax, @DATA\n",
    "     14\t0003  8E D8\t\t\t mov ds, ax\n",
    "     15\t0005  BA 0000r\t\t\t mov dx, OFFSET\tmessage\n",
    "     16\t0008  B4 09\t\t\t mov ah, 09h\n",
    "     17\t000A  CD 21\t\t\t int 21h\n",
    "     18\t000C  B8 4C00\t\t\t mov ax, 4C00h\n",
    "     19\t000F  CD 21\t\t\t int 21h\n",
    "     20\t0011\t\t\t     main ENDP\n",
    "     21\t\t\t\t     END main\n",
);

/// The owner's hand check 4: after `mov dx, OFFSET message` DX holds 0000h, and that is right.
///
/// `message` is the first thing in `.DATA`, and the linker starts `_DATA` on a paragraph
/// boundary (00020H in the map), so the segment `@DATA` names begins exactly at `message` and
/// its offset is 0. DOS programs also start with DX = 0 here, so the instruction writes the
/// value DX already had: nothing changes on screen, and nothing is wrong. The test puts FFFFh
/// in DX first, so it fails if the instruction does not write it.
#[test]
fn dx_holds_the_offset_of_message_in_the_hello_example() {
    let source: Vec<&str> = include_str!("../../../../examples/hello/src/main.asm")
        .lines()
        .collect();
    let line_of = |text: &str| source.iter().position(|line| line.trim() == text).unwrap() as u32 + 1;
    let map = SourceMap::parse_listing_with_source("src/main.asm", HELLO_LISTING, &source);
    let mut session = Emu8086Debugger::launch(&hello_executable(), &[], map, &[], |_| {});

    assert_eq!(line(&session), line_of("mov ax, @DATA"));
    assert_eq!(session.step_into(), StopReason::Paused);
    assert_eq!(session.step_into(), StopReason::Paused);
    assert_eq!(line(&session), line_of("mov dx, OFFSET message"));
    assert_eq!(session.registers().dx, 0x0000, "DX is 0 when the program starts");
    session.cpu_mut().registers.dx = 0xFFFF;

    assert_eq!(session.step_into(), StopReason::Paused);

    let after = session.registers();
    assert_eq!(line(&session), line_of("mov ah, 09h"));
    assert_eq!(after.dx, 0x0000);
    assert_eq!(after.ip, 0x0008, "the instruction did run");
    // DS:DX is where the text is, which is what makes 0000h the right value.
    assert_eq!(session.read_memory(after.ds, after.dx, 5).bytes, b"Hello");
    assert_eq!(
        after.ds,
        session.program().program_segment + 2,
        "@DATA is two paragraphs into the image"
    );
    // The variable's own line reads the same byte.
    let message_line = line_of("message DB 'Hello from IDEARM!', 13, 10, '$'");
    assert_eq!(
        session.evaluate_variable("src/main.asm", message_line, 1),
        Some(u64::from(b'H'))
    );
}

/// The engine runs on a worker thread while the IDE keeps its handles.
#[test]
fn the_debugger_can_move_to_another_thread() {
    fn assert_send<T: Send>() {}
    assert_send::<Emu8086Debugger>();
}
