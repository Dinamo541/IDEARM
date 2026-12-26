mod common;

use std::thread::sleep;
use std::time::{Duration, Instant};

use common::{breakpoint, debugger, line, machine, main_asm, resume_in_background, write_code};
use idearm_domain::debug::DebugCapability;
use idearm_emu8086::{Emu8086Debugger, SourceMap, StopReason};

fn assert_exited(reason: &StopReason) {
    assert!(
        matches!(reason, StopReason::Exited { .. }),
        "the program ran to its end: {reason:?}"
    );
}

#[test]
fn initial_pause_and_step_into() {
    let mut cpu = machine();
    // MOV AX, 1234h / MOV BX, 5678h
    write_code(&mut cpu, &[0xB8, 0x34, 0x12, 0xBB, 0x78, 0x56]);
    let (mut session, events) = debugger(cpu, main_asm(&[(1, 0x0000), (2, 0x0003)]), &[]);

    // It starts stopped on the entry point, having run nothing.
    assert_eq!(line(&session), 1);
    assert_eq!(session.registers().ax, 0x0000);
    assert!(events.all().is_empty());

    assert_eq!(session.step_into(), StopReason::Paused);
    assert_eq!(line(&session), 2);
    assert_eq!(session.registers().ax, 0x1234);
    assert_eq!(session.registers().ip, 0x0003);
}

#[test]
fn step_over_call() {
    let mut cpu = machine();
    // 0000: CALL 0005 / 0003: NOP / 0004: HLT / 0005: MOV AX, 42h / 0008: RET
    write_code(&mut cpu, &[0xE8, 0x02, 0x00, 0x90, 0xF4, 0xB8, 0x42, 0x00, 0xC3]);
    let (mut session, _) = debugger(cpu, main_asm(&[(1, 0x0000), (2, 0x0003), (5, 0x0005)]), &[]);

    assert_eq!(session.step_over(), StopReason::Paused);

    // The subroutine ran, and execution is on the line after the call.
    assert_eq!(session.registers().ax, 0x0042);
    assert_eq!(session.registers().ip, 0x0003);
    assert_eq!(line(&session), 2);
}

#[test]
fn resume_to_breakpoint() {
    let mut cpu = machine();
    // 0000: MOV AX, 1 / 0003: MOV BX, 2 (breakpoint, line 2) / 0006: MOV CX, 3
    write_code(&mut cpu, &[0xB8, 0x01, 0x00, 0xBB, 0x02, 0x00, 0xB9, 0x03, 0x00]);
    let map = main_asm(&[(1, 0x0000), (2, 0x0003), (3, 0x0006)]);
    let (mut session, _) = debugger(cpu, map, &[breakpoint("MAIN.ASM", 2, true)]);

    assert_eq!(session.resume(), StopReason::Paused);

    assert_eq!(session.registers().ax, 0x0001);
    assert_eq!(session.registers().bx, 0x0000, "the breakpoint line has not run yet");
    assert_eq!(session.registers().ip, 0x0003);
}

#[test]
fn read_memory_and_stack() {
    let mut cpu = machine();
    cpu.memory.write8(0x2000, 0x0010, 0xAA);
    cpu.memory.write8(0x2000, 0x0011, 0xBB);
    cpu.memory.push(&mut cpu.registers, 0x1234);
    let (session, _) = debugger(cpu, SourceMap::new(), &[]);

    let view = session.read_memory(0x2000, 0x0010, 2);
    assert_eq!(view.bytes, [0xAA, 0xBB]);
    assert_eq!((view.segment, view.offset), (0x2000, 0x0010));

    let stack = session.stack(1);
    assert_eq!(stack.len(), 1);
    assert_eq!(stack[0].value, 0x1234);
    assert_eq!(
        (stack[0].segment, stack[0].offset, stack[0].offset_from_sp),
        (0x3000, 0xFFFC, 0)
    );
}

#[test]
fn evaluates_watches_written_as_in_the_source() {
    let mut cpu = machine();
    cpu.memory.write8(0x2000, 0x0012, 0x34);
    cpu.memory.write8(0x2000, 0x0013, 0x12);
    cpu.memory.write8(0x3000, 0x0004, 0x7F);
    cpu.registers.bx = 0x0010;
    cpu.registers.bp = 0x0002;
    cpu.registers.ax = 0x0A41;
    let (session, _) = debugger(cpu, SourceMap::new(), &[]);

    let watch = |expression: &str| session.evaluate_expression(expression);
    assert_eq!(watch("ax").as_deref(), Some("2625 (0x0A41)"));
    assert_eq!(watch("AL").as_deref(), Some("65 (0x41)"));
    assert_eq!(watch("[BX+2]").as_deref(), Some("4660 (0x1234)"));
    assert_eq!(watch("byte [bx + 2]").as_deref(), Some("52 (0x34)"));
    assert_eq!(watch("[DS:12h]").as_deref(), Some("4660 (0x1234)"));
    // BP addresses the stack segment, as on a real 8086.
    assert_eq!(watch("byte [bp+2]").as_deref(), Some("127 (0x7F)"));
    assert_eq!(watch("100h - 1").as_deref(), Some("255 (0x00FF)"));
    assert_eq!(
        watch("message"),
        None,
        "a name the listing does not define is not known"
    );
}

/// Hand check D16: `[message]` and `byte [message]` read "cannot be read here" at every stop.
#[test]
fn a_watch_names_the_variables_of_the_listing() {
    let mut cpu = machine();
    cpu.memory.write8(0x2000, 0x0000, b'H');
    cpu.memory.write8(0x2000, 0x0001, b'e');
    cpu.memory.write8(0x2000, 0x0015, 0x34);
    cpu.memory.write8(0x2000, 0x0016, 0x12);
    let mut map = SourceMap::new();
    map.add_data_name("message", 0x0000, false);
    map.add_data_name("total", 0x0015, true);
    let (session, _) = debugger(cpu, map, &[]);

    let watch = |expression: &str| session.evaluate_expression(expression);
    // A variable has the size of its definition unless the watch gives one.
    assert_eq!(watch("[message]").as_deref(), Some("72 (0x48)"));
    assert_eq!(watch("byte [MESSAGE]").as_deref(), Some("72 (0x48)"));
    assert_eq!(watch("word ptr [message]").as_deref(), Some("25928 (0x6548)"));
    assert_eq!(watch("[message+1]").as_deref(), Some("101 (0x65)"));
    assert_eq!(watch("[total]").as_deref(), Some("4660 (0x1234)"));
    assert_eq!(watch("total").as_deref(), Some("4660 (0x1234)"));
    assert_eq!(watch("message").as_deref(), Some("72 (0x48)"));
    assert_eq!(watch("[nothing_here]"), None);
}

#[test]
fn a_paused_endless_loop_reports_where_it_is() {
    let mut cpu = machine();
    // 0000: NOP / 0001: JMP 0000 — the endless loop a student writes by accident
    write_code(&mut cpu, &[0x90, 0xEB, 0xFD]);
    let (session, _) = debugger(cpu, main_asm(&[(7, 0x0000), (8, 0x0001)]), &[]);
    let control = session.control();

    let running = resume_in_background(session);
    // The loop is running; ask it to stop where it is.
    sleep(Duration::from_millis(50));
    let asked = Instant::now();
    control.request_pause();
    let (session, reason) = running.join().unwrap();
    let waited = asked.elapsed();

    assert_eq!(reason, StopReason::Paused);
    // The flag is read before every instruction; the bound only allows for a busy machine.
    assert!(waited < Duration::from_secs(1), "pause took {waited:?}");
    assert!(!session.is_finished(), "the program is paused, not finished");
    // It stopped inside the loop, on one of its two lines, and the registers came with it.
    assert!(matches!(line(&session), 7 | 8), "paused on line {}", line(&session));
    assert_eq!(session.registers().cs, 0x1000);
}

#[test]
fn a_breakpoint_set_while_paused_stops_on_the_next_resume() {
    let mut cpu = machine();
    // 0000: MOV AX, 1 / 0003: MOV BX, 2 / 0006: HLT
    write_code(&mut cpu, &[0xB8, 0x01, 0x00, 0xBB, 0x02, 0x00, 0xF4]);
    // Launched with no breakpoints at all, as a student pressing F5 straight away does.
    let (mut session, _) = debugger(cpu, main_asm(&[(1, 0x0000), (2, 0x0003)]), &[]);

    session.set_breakpoints(&[breakpoint("MAIN.ASM", 2, true)]);
    assert_eq!(session.resume(), StopReason::Paused);

    assert_eq!(line(&session), 2);
    assert_eq!(session.registers().ip, 0x0003);
    assert_eq!(
        session.registers().ax,
        0x0001,
        "the first instruction ran, the second did not"
    );
}

#[test]
fn a_disabled_breakpoint_does_not_stop_the_program() {
    let mut cpu = machine();
    write_code(&mut cpu, &[0xB8, 0x01, 0x00, 0xBB, 0x02, 0x00, 0xF4]);
    let (mut session, _) = debugger(cpu, main_asm(&[(2, 0x0003)]), &[breakpoint("MAIN.ASM", 2, false)]);

    assert_exited(&session.resume());
    assert!(session.is_finished());
}

#[test]
fn a_breakpoint_belongs_to_the_programs_code_segment() {
    let mut cpu = machine();
    // The program jumps to the same offset in another segment; its breakpoint must not trigger there.
    write_code(&mut cpu, &[0xEA, 0x03, 0x00, 0x00, 0x20]); // JMP 2000:0003
    cpu.memory.write8(0x2000, 0x0003, 0xF4); // HLT, where the program would wrongly stop
    let (mut session, _) = debugger(cpu, main_asm(&[(4, 0x0003)]), &[breakpoint("MAIN.ASM", 4, true)]);

    // Offset 0003 in segment 2000 is not the breakpoint's line in segment 1000.
    assert_exited(&session.resume());
}

#[test]
fn the_emulator_declares_what_the_workbench_may_offer() {
    let capabilities = Emu8086Debugger::capabilities();
    for capability in [
        DebugCapability::Step,
        DebugCapability::Pause,
        DebugCapability::Registers,
        DebugCapability::Breakpoints,
        DebugCapability::ProgramInput,
        DebugCapability::Memory,
        DebugCapability::Disassembly,
    ] {
        assert!(capabilities.contains(&capability), "{capability:?}");
    }
}

#[test]
fn stop_ends_the_session() {
    let (mut session, _) = debugger(machine(), SourceMap::new(), &[]);

    assert_eq!(session.stop(), StopReason::Stopped);
    assert!(session.is_finished());
    assert_eq!(
        session.resume(),
        StopReason::Stopped,
        "a stopped session runs nothing more"
    );
}

/// Stop set the CPU to TERMINATED in the first Java version, and the run loop then reported a
/// false "exit code 0" after Stopped.
#[test]
fn stopping_a_running_program_does_not_report_an_exit() {
    let mut cpu = machine();
    write_code(&mut cpu, &[0x90, 0xEB, 0xFD]); // NOP / JMP 0000
    let (session, _) = debugger(cpu, SourceMap::new(), &[]);
    let control = session.control();

    let running = resume_in_background(session);
    sleep(Duration::from_millis(50));
    control.request_stop();
    let (session, reason) = running.join().unwrap();

    assert_eq!(reason, StopReason::Stopped);
    assert_eq!(session.exit_code(), None);
}

/// A program printing in an endless loop sent one event per character, which flooded the IDE.
#[test]
fn an_endless_printing_loop_sends_chunks_and_still_pauses() {
    let mut cpu = machine();
    // 0000: MOV AH, 02h / MOV DL, 'A' / INT 21h / JMP 0000
    write_code(&mut cpu, &[0xB4, 0x02, 0xB2, 0x41, 0xCD, 0x21, 0xEB, 0xF8]);
    let (session, events) = debugger(cpu, SourceMap::new(), &[]);
    let control = session.control();

    let running = resume_in_background(session);
    sleep(Duration::from_millis(200));
    control.request_pause();
    let (_, reason) = running.join().unwrap();
    assert_eq!(reason, StopReason::Paused, "pause did not stop the printing loop");

    let outputs = events.outputs();
    let printed: usize = outputs.iter().map(String::len).sum();
    assert!(printed > 1000, "printed {printed}");
    assert!(
        outputs.len() * 100 < printed,
        "{} events for {printed} characters",
        outputs.len()
    );
}

#[test]
fn disassembles_from_the_current_instruction() {
    let mut cpu = machine();
    write_code(&mut cpu, &[0xB8, 0x34, 0x12, 0xBB, 0x78, 0x56]);
    let (session, _) = debugger(cpu, SourceMap::new(), &[]);

    let instructions = session.disassemble(2);
    assert_eq!(instructions[0].text, "MOV AX, 1234h");
    assert_eq!(instructions[0].bytes, "B8 34 12");
    assert_eq!(instructions[0].location, "1000:0000");
    assert!(instructions[0].current);
    assert_eq!(instructions[1].text, "MOV BX, 5678h");
    assert_eq!(instructions[1].location, "1000:0003");
    assert!(!instructions[1].current);
}
