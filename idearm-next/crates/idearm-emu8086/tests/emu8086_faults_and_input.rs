//! Mistakes students make (division by zero, a missing '$') and programs that read the keyboard.

mod common;

use common::{debugger, line, machine, write_code};
use idearm_domain::diagnostic::Severity;
use idearm_emu8086::{DosInterruptHandler, NoInterruptHandler, SourceMap, State, StopReason};

#[test]
fn cbw_keeps_ax_sixteen_bits_so_a_later_carry_is_right() {
    let mut cpu = machine();
    // MOV AL, 0FFh / CBW / ADD AX, 1
    write_code(&mut cpu, &[0xB0, 0xFF, 0x98, 0x05, 0x01, 0x00]);
    cpu.step(&mut NoInterruptHandler);
    cpu.step(&mut NoInterruptHandler);
    assert_eq!(cpu.registers.ax, 0xFFFF);
    cpu.step(&mut NoInterruptHandler);
    assert_eq!(cpu.registers.ax, 0x0000);
    assert!(cpu.registers.cf(), "0FFFFh + 1 carries");
    assert!(cpu.registers.zf());
}

#[test]
fn aam_sets_the_zero_flag_from_al() {
    let mut cpu = machine();
    // MOV AL, 0Ah / AAM -> AH = 1, AL = 0
    write_code(&mut cpu, &[0xB0, 0x0A, 0xD4, 0x0A]);
    cpu.step(&mut NoInterruptHandler);
    cpu.step(&mut NoInterruptHandler);
    assert_eq!(cpu.registers.ax, 0x0100);
    assert!(cpu.registers.zf(), "ZF describes AL, which is zero");
}

#[test]
fn division_by_zero_pauses_on_the_div_line_with_an_explanation() {
    let mut cpu = machine();
    // 0000: MOV AX, 10 / 0003: MOV BL, 0 / 0005: DIV BL / 0007: MOV AX, 4C00h / 000A: INT 21h
    write_code(
        &mut cpu,
        &[0xB8, 0x0A, 0x00, 0xB3, 0x00, 0xF6, 0xF3, 0xB8, 0x00, 0x4C, 0xCD, 0x21],
    );
    let mut map = SourceMap::new();
    map.add_mapping("src/main.asm", 7, 0x0000);
    map.add_mapping("src/main.asm", 8, 0x0003);
    map.add_mapping("src/main.asm", 9, 0x0005);
    let (mut session, events) = debugger(cpu, map, &[]);

    assert_eq!(session.resume(), StopReason::Paused);

    let problems = events.problems();
    assert_eq!(problems.len(), 1);
    assert_eq!(problems[0].code, "emu.divide-error");
    assert_eq!(problems[0].severity, Severity::Error);
    let location = problems[0].location.as_ref().expect("the fault has a source location");
    assert_eq!((location.path.as_str(), location.line), ("src/main.asm", Some(9)));
    assert_eq!(line(&session), 9);
    assert_eq!(session.registers().ip, 0x0005, "IP points at the DIV itself");

    // The program cannot go past the fault: continuing ends it.
    match session.resume() {
        StopReason::Exited { exit_code, message } => {
            assert_eq!(exit_code, 255);
            assert!(message.contains("Division by zero"), "{message}");
        }
        other => panic!("expected the program to end, got {other:?}"),
    }
}

#[test]
fn a_program_that_installed_its_own_divide_handler_gets_it_called() {
    let mut cpu = machine();
    // Vector 0 -> 1000:0010, where the handler sets BX.
    cpu.memory.write_physical16(0, 0x0010);
    cpu.memory.write_physical16(2, 0x1000);
    write_code(&mut cpu, &[0xB3, 0x00, 0xF6, 0xF3]); // MOV BL, 0 / DIV BL
    cpu.memory.write8(0x1000, 0x0010, 0xBB); // MOV BX, 1234h
    cpu.memory.write8(0x1000, 0x0011, 0x34);
    cpu.memory.write8(0x1000, 0x0012, 0x12);
    cpu.step(&mut NoInterruptHandler);
    cpu.step(&mut NoInterruptHandler);
    cpu.step(&mut NoInterruptHandler);
    assert_eq!(cpu.registers.bx, 0x1234);
    assert_eq!(cpu.state(), State::Running);
}

#[test]
fn an_unsupported_opcode_is_explained_instead_of_ending_quietly() {
    let mut cpu = machine();
    write_code(&mut cpu, &[0x0F]);
    cpu.step(&mut NoInterruptHandler);
    assert_eq!(cpu.state(), State::Faulted);
    let fault = cpu.fault().unwrap();
    assert_eq!(fault.code, "emu.invalid-opcode");
    assert_eq!(fault.arguments, ["0F"]);
}

#[test]
fn an_unset_interrupt_vector_is_explained_instead_of_running_garbage() {
    let mut cpu = machine();
    write_code(&mut cpu, &[0xCD, 0x33]); // INT 33h: mouse services, which nothing provides
    cpu.step(&mut DosInterruptHandler::new());
    assert_eq!(cpu.state(), State::Faulted);
    assert_eq!(cpu.fault().unwrap().code, "emu.interrupt.unsupported");
    assert_eq!(cpu.registers.ip, 0x0000, "IP points at the INT");
}

#[test]
fn a_string_without_its_dollar_stops_instead_of_hanging() {
    let mut cpu = machine();
    let mut dos = DosInterruptHandler::new();
    // MOV AH, 09h / MOV DX, 0 / INT 21h, with no '$' anywhere in the data segment
    write_code(&mut cpu, &[0xB4, 0x09, 0xBA, 0x00, 0x00, 0xCD, 0x21]);
    for offset in 0..=0xFFFF {
        cpu.memory.write8(0x2000, offset, b'A');
    }
    cpu.step(&mut dos);
    cpu.step(&mut dos);
    cpu.step(&mut dos);
    assert_eq!(cpu.state(), State::Faulted);
    assert_eq!(cpu.fault().unwrap().code, "emu.string.unterminated");
    assert_eq!(cpu.fault().unwrap().arguments, ["2000:0000"]);
}

#[test]
fn an_unsupported_dos_function_is_reported_once_and_the_program_goes_on() {
    let mut cpu = machine();
    // MOV AH, 3Dh (open a file, which the emulator does not do) / INT 21h / INT 21h / HLT
    write_code(&mut cpu, &[0xB4, 0x3D, 0xCD, 0x21, 0xCD, 0x21, 0xF4]);
    let (mut session, events) = debugger(cpu, SourceMap::new(), &[]);

    assert!(matches!(session.resume(), StopReason::Exited { .. }));

    let problems = events.problems();
    assert_eq!(problems.len(), 1);
    assert_eq!(problems[0].code, "emu.dos.unsupported");
    assert_eq!(problems[0].severity, Severity::Warning);
    assert_eq!(problems[0].arguments, ["3D"]);
}

#[test]
fn a_program_reading_a_line_waits_for_the_user_to_type_it() {
    let mut cpu = machine();
    // Buffer at DS:0100 (size 10) / MOV AH, 0Ah / MOV DX, 0100h / INT 21h / MOV AX, 4C00h / INT 21h
    cpu.memory.write8(0x2000, 0x0100, 10);
    write_code(
        &mut cpu,
        &[0xB4, 0x0A, 0xBA, 0x00, 0x01, 0xCD, 0x21, 0xB8, 0x00, 0x4C, 0xCD, 0x21],
    );
    let (mut session, _) = debugger(cpu, SourceMap::new(), &[]);

    assert_eq!(session.resume(), StopReason::WaitingForInput);
    assert!(session.is_waiting_for_input());
    assert!(
        !session.is_finished(),
        "the program waits for the keyboard instead of reading Enter"
    );
    assert_eq!(
        session.continue_after_input(),
        StopReason::WaitingForInput,
        "nothing was typed yet"
    );

    session.send_input("Ana\r");
    assert_eq!(
        session.continue_after_input(),
        StopReason::Exited {
            exit_code: 0,
            message: "The program exited with code 0.".into()
        }
    );

    let memory = &session.cpu().memory;
    assert_eq!(memory.read8(0x2000, 0x0101), 3, "characters read");
    assert_eq!(memory.read_block(0x2000, 0x0102, 3), b"Ana");
    assert!(
        session.captured_output().starts_with("Ana"),
        "the typed line is echoed: {}",
        session.captured_output()
    );
}

/// The line may arrive in pieces; what was typed before the keyboard ran dry is kept.
#[test]
fn a_line_typed_in_two_parts_is_read_as_one() {
    let mut cpu = machine();
    cpu.memory.write8(0x2000, 0x0100, 10);
    write_code(&mut cpu, &[0xB4, 0x0A, 0xBA, 0x00, 0x01, 0xCD, 0x21, 0xF4]);
    let (mut session, events) = debugger(cpu, SourceMap::new(), &[]);

    session.send_input("An");
    assert_eq!(session.resume(), StopReason::WaitingForInput);
    assert_eq!(
        events.outputs().concat(),
        "An",
        "what was typed is echoed before the program waits"
    );

    session.send_input("a\r");
    assert!(matches!(session.continue_after_input(), StopReason::Exited { .. }));

    assert_eq!(session.cpu().memory.read8(0x2000, 0x0101), 3);
    assert_eq!(session.cpu().memory.read_block(0x2000, 0x0102, 4), b"Ana\r");
    assert_eq!(session.captured_output(), "Ana\r");
}

#[test]
fn read_character_returns_the_typed_key() {
    let mut cpu = machine();
    // MOV AH, 01h / INT 21h / HLT
    write_code(&mut cpu, &[0xB4, 0x01, 0xCD, 0x21, 0xF4]);
    let (mut session, _) = debugger(cpu, SourceMap::new(), &[]);

    session.send_input("x");
    assert!(matches!(session.resume(), StopReason::Exited { .. }));
    assert_eq!(session.cpu().registers.al(), b'x');
}

#[test]
fn stopping_while_the_program_waits_for_a_key_ends_the_session() {
    let mut cpu = machine();
    // MOV AH, 07h / INT 21h (read a key without echo) / HLT
    write_code(&mut cpu, &[0xB4, 0x07, 0xCD, 0x21, 0xF4]);
    let (mut session, _) = debugger(cpu, SourceMap::new(), &[]);

    assert_eq!(session.resume(), StopReason::WaitingForInput);
    assert_eq!(session.stop(), StopReason::Stopped);
    assert!(session.is_finished());
    assert_eq!(session.continue_after_input(), StopReason::Stopped);
}
