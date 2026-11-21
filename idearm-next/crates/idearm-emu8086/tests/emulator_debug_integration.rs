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

const SOURCE: [&str; 8] =
    [".MODEL tiny", ".CODE", "ORG 100h", "mov ax, 1234h", "mov bx, 5678h", "mov ax, 4C00h", "int 21h", "END"];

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

/// The engine runs on a worker thread while the IDE keeps its handles.
#[test]
fn the_debugger_can_move_to_another_thread() {
    fn assert_send<T: Send>() {}
    assert_send::<Emu8086Debugger>();
}
