//! Debugger conformance: flags at defined stops, nested calls and stepping, loops and repeated
//! breakpoints, pause and stop, restart, buffered keyboard input, and fault diagnostics.

mod common;

use std::thread::sleep;
use std::time::{Duration, Instant};

use common::{breakpoint, debugger, line, machine, main_asm, resume_in_background, write_code};
use idearm_domain::diagnostic::Severity;
use idearm_emu8086::{Cpu8086, NoInterruptHandler, SourceMap, State, StopReason};

/// Runs `code` as the next instruction, from `CS:0000`.
fn execute(cpu: &mut Cpu8086, code: &[u8]) {
    cpu.registers.ip = 0x0000;
    write_code(cpu, code);
    cpu.step(&mut NoInterruptHandler);
}

// --- 1. Arithmetic and flags ---

#[test]
fn arithmetic_and_flags_at_defined_stops() {
    let mut cpu = machine();

    // ADD signed overflow: 7FFFh + 1 = 8000h
    cpu.registers.ax = 0x7FFF;
    execute(&mut cpu, &[0x05, 0x01, 0x00]); // ADD AX, 1
    assert_eq!(cpu.registers.ax, 0x8000);
    assert!(cpu.registers.of(), "7FFFh + 1 overflows signed 16-bit");
    assert!(cpu.registers.sf(), "8000h is negative");
    assert!(!cpu.registers.zf());
    assert!(!cpu.registers.cf(), "7FFFh + 1 does not carry unsigned");

    // ADD unsigned carry and zero: FFFFh + 1 = 0000h
    cpu.registers.ax = 0xFFFF;
    execute(&mut cpu, &[0x05, 0x01, 0x00]);
    assert_eq!(cpu.registers.ax, 0x0000);
    assert!(cpu.registers.cf(), "FFFFh + 1 carries");
    assert!(cpu.registers.zf());
    assert!(!cpu.registers.sf());
    assert!(!cpu.registers.of());
    assert!(cpu.registers.pf(), "zero has even parity");

    // ADC with carry-in: 0 + 0 + CF = 1
    cpu.registers.bx = 0x0000;
    execute(&mut cpu, &[0x83, 0xD3, 0x00]); // ADC BX, 0
    assert_eq!(cpu.registers.bx, 0x0001);
    assert!(!cpu.registers.cf(), "carry consumed");
    assert!(!cpu.registers.zf());
    assert!(!cpu.registers.of());

    // ADC 8-bit overflow across 7Fh: 0 + 7Fh + CF = 80h
    cpu.registers.set_cf(true);
    cpu.registers.set_al(0x00);
    execute(&mut cpu, &[0x14, 0x7F]); // ADC AL, 7Fh
    assert_eq!(cpu.registers.al(), 0x80);
    assert!(cpu.registers.of(), "0 + 7Fh + 1 overflows signed 8-bit");
    assert!(cpu.registers.sf());

    // SUB borrow: 5 - 10 = FFFBh
    cpu.registers.cx = 5;
    execute(&mut cpu, &[0x83, 0xE9, 0x0A]); // SUB CX, 10
    assert_eq!(cpu.registers.cx, 0xFFFB);
    assert!(cpu.registers.cf(), "5 - 10 borrows unsigned");
    assert!(cpu.registers.sf());
    assert!(!cpu.registers.zf());
    assert!(!cpu.registers.of());

    // SBB borrow across 80h: 80h - 0 - CF = 7Fh
    cpu.registers.set_cf(true);
    cpu.registers.set_al(0x80);
    execute(&mut cpu, &[0x1C, 0x00]); // SBB AL, 0
    assert_eq!(cpu.registers.al(), 0x7F);
    assert!(cpu.registers.of(), "-128 - 1 underflows signed 8-bit");
    assert!(!cpu.registers.cf());
    assert!(!cpu.registers.sf());

    // NEG 80h = 80h with OF and CF; NEG 0 = 0 with neither
    cpu.registers.set_al(0x80);
    execute(&mut cpu, &[0xF6, 0xD8]); // NEG AL
    assert_eq!(cpu.registers.al(), 0x80);
    assert!(cpu.registers.of(), "negating -128 does not fit in a signed byte");
    assert!(cpu.registers.cf(), "NEG of a non-zero value sets carry");

    cpu.registers.set_al(0x00);
    execute(&mut cpu, &[0xF6, 0xD8]);
    assert_eq!(cpu.registers.al(), 0x00);
    assert!(!cpu.registers.of());
    assert!(!cpu.registers.cf(), "NEG of zero clears carry");
    assert!(cpu.registers.zf());

    // IDIV with a negative dividend: DX:AX = FFFF:FFFE (-2) / 2 = -1, remainder 0
    cpu.registers.dx = 0xFFFF;
    cpu.registers.ax = 0xFFFE;
    cpu.registers.bx = 2;
    execute(&mut cpu, &[0xF7, 0xFB]); // IDIV BX
    assert_eq!(
        cpu.state(),
        State::Running,
        "IDIV of a negative dividend does not fault"
    );
    assert_eq!(cpu.registers.ax, 0xFFFF);
    assert_eq!(cpu.registers.dx, 0x0000);
}

#[test]
fn adc_and_sbb_16_bit_boundary_flags() {
    let mut cpu = machine();

    // 7FFFh + 0 + CF = 8000h
    cpu.registers.set_cf(true);
    cpu.registers.ax = 0x7FFF;
    execute(&mut cpu, &[0x15, 0x00, 0x00]); // ADC AX, 0
    assert_eq!(cpu.registers.ax, 0x8000);
    assert!(cpu.registers.of());
    assert!(cpu.registers.sf());
    assert!(!cpu.registers.zf());
    assert!(!cpu.registers.cf());
    assert!(cpu.registers.af(), "the low nibble carries: Fh + 1");

    // 7FFEh + 1 + CF = 8000h, register to register
    cpu.registers.set_cf(true);
    cpu.registers.ax = 0x7FFE;
    cpu.registers.bx = 0x0001;
    execute(&mut cpu, &[0x11, 0xD8]); // ADC AX, BX
    assert_eq!(cpu.registers.ax, 0x8000);
    assert!(cpu.registers.of());
    assert!(cpu.registers.sf());
    assert!(!cpu.registers.cf());

    // 8000h + 8000h = 0000h
    cpu.registers.set_cf(false);
    cpu.registers.ax = 0x8000;
    cpu.registers.bx = 0x8000;
    execute(&mut cpu, &[0x11, 0xD8]);
    assert_eq!(cpu.registers.ax, 0x0000);
    assert!(cpu.registers.of(), "-32768 + -32768 overflows");
    assert!(cpu.registers.cf());
    assert!(cpu.registers.zf());
    assert!(!cpu.registers.sf());

    // FFFFh + 0 + CF = 0000h
    cpu.registers.set_cf(true);
    cpu.registers.ax = 0xFFFF;
    execute(&mut cpu, &[0x15, 0x00, 0x00]);
    assert_eq!(cpu.registers.ax, 0x0000);
    assert!(cpu.registers.cf());
    assert!(cpu.registers.zf());
    assert!(!cpu.registers.sf());
    assert!(!cpu.registers.of(), "an unsigned wrap is not a signed overflow");
    assert!(cpu.registers.af());
    assert!(cpu.registers.pf());

    // 8000h - 0 - CF = 7FFFh
    cpu.registers.set_cf(true);
    cpu.registers.ax = 0x8000;
    execute(&mut cpu, &[0x1D, 0x00, 0x00]); // SBB AX, 0
    assert_eq!(cpu.registers.ax, 0x7FFF);
    assert!(cpu.registers.of(), "-32768 - 1 underflows");
    assert!(!cpu.registers.sf());
    assert!(!cpu.registers.zf());
    assert!(!cpu.registers.cf());
    assert!(cpu.registers.af(), "the low nibble borrows: 0 - 1");

    // 8000h - 1 = 7FFFh, register to register
    cpu.registers.set_cf(false);
    cpu.registers.ax = 0x8000;
    cpu.registers.bx = 0x0001;
    execute(&mut cpu, &[0x19, 0xD8]); // SBB AX, BX
    assert_eq!(cpu.registers.ax, 0x7FFF);
    assert!(cpu.registers.of());
    assert!(!cpu.registers.sf());
    assert!(!cpu.registers.cf());

    // 0000h - 0 - CF = FFFFh
    cpu.registers.set_cf(true);
    cpu.registers.ax = 0x0000;
    execute(&mut cpu, &[0x1D, 0x00, 0x00]);
    assert_eq!(cpu.registers.ax, 0xFFFF);
    assert!(cpu.registers.cf());
    assert!(cpu.registers.sf());
    assert!(!cpu.registers.zf());
    assert!(!cpu.registers.of());
    assert!(cpu.registers.af());
    assert!(cpu.registers.pf(), "FFh has eight ones");

    // 0000h - 7FFFh - CF = 8000h
    cpu.registers.set_cf(true);
    cpu.registers.ax = 0x0000;
    cpu.registers.bx = 0x7FFF;
    execute(&mut cpu, &[0x19, 0xD8]);
    assert_eq!(cpu.registers.ax, 0x8000);
    assert!(cpu.registers.cf());
    assert!(cpu.registers.sf());
    assert!(!cpu.registers.zf());
    assert!(!cpu.registers.of());
}

// --- 2. Nested calls, the call stack, and step into, over and out ---

#[test]
fn nested_calls_and_step_into_over_out() {
    let mut cpu = machine();
    write_code(
        &mut cpu,
        &[
            0xE8, 0x05, 0x00, // 0000: CALL 0008
            0x8B, 0xD8, // 0003: MOV BX, AX
            0xB8, 0x00, 0x4C, // 0005: MOV AX, 4C00h
            0x55, // 0008: PUSH BP
            0x8B, 0xEC, // 0009: MOV BP, SP
            0xE8, 0x04, 0x00, // 000B: CALL 0012
            0x5D, // 000E: POP BP
            0xC3, // 000F: RET
            0x90, // 0010: NOP
            0x90, // 0011: NOP
            0xB8, 0x42, 0x00, // 0012: MOV AX, 42h
            0xC3, // 0015: RET
        ],
    );
    let map = main_asm(&[
        (1, 0x0000),
        (2, 0x0003),
        (3, 0x0005),
        (10, 0x0008),
        (11, 0x0009),
        (12, 0x000B),
        (13, 0x000E),
        (14, 0x000F),
        (20, 0x0012),
        (21, 0x0015),
    ]);
    let (mut session, _) = debugger(cpu, map, &[]);
    assert_eq!(line(&session), 1);

    // Step into the first procedure.
    assert_eq!(session.step_into(), StopReason::Paused);
    assert_eq!(line(&session), 10);
    assert_eq!(session.registers().ip, 0x0008);
    assert_eq!(session.cpu().call_depth(), 1);

    // PUSH BP, then MOV BP, SP.
    session.step_into();
    assert_eq!(line(&session), 11);
    session.step_into();
    assert_eq!(line(&session), 12);
    assert_eq!(session.registers().ip, 0x000B);

    // Step into the leaf.
    session.step_into();
    assert_eq!(line(&session), 20);
    assert_eq!(session.registers().ip, 0x0012);
    assert_eq!(session.cpu().call_depth(), 2);

    // The call stack: the leaf, then its caller through the BP chain.
    let frames = session.call_stack(5);
    assert_eq!(frames[0].level, 0);
    assert_eq!(frames[0].address, "1000:0012");
    assert_eq!(frames[0].line, 20);
    assert_eq!(
        frames[1].address, "1000:0003",
        "the frame of the first procedure returns to main"
    );
    assert_eq!(frames.len(), 2);

    session.step_into(); // MOV AX, 42h
    assert_eq!(line(&session), 21);
    assert_eq!(session.registers().ax, 0x0042);

    // Step out of the leaf, back into the first procedure.
    assert_eq!(session.step_out(), StopReason::Paused);
    assert_eq!(line(&session), 13);
    assert_eq!(session.registers().ip, 0x000E);
    assert_eq!(session.cpu().call_depth(), 1);

    // Step out of the first procedure, back into main.
    assert_eq!(session.step_out(), StopReason::Paused);
    assert_eq!(line(&session), 2);
    assert_eq!(session.registers().ip, 0x0003);
    assert_eq!(session.cpu().call_depth(), 0);
    assert_eq!(session.registers().ax, 0x0042);
}

#[test]
fn step_over_call_with_segment_prefix() {
    let mut cpu = machine();
    write_code(
        &mut cpu,
        &[
            0x2E, 0xFF, 0x16, 0x08, 0x00, // 0000: CALL CS:[0008h], five bytes
            0x8B, 0xD8, // 0005: MOV BX, AX
            0xF4, // 0007: HLT
            0x10, 0x00, // 0008: the address of the procedure, 0010h
            0x00, 0x00, 0x00, 0x00, 0x00, 0x00, //
            0xB8, 0x99, 0x00, // 0010: MOV AX, 99h
            0xC3, // 0013: RET
        ],
    );
    let (mut session, _) = debugger(cpu, main_asm(&[(1, 0x0000), (2, 0x0005), (10, 0x0010)]), &[]);

    assert_eq!(session.step_over(), StopReason::Paused);

    assert_eq!(line(&session), 2);
    assert_eq!(session.registers().ip, 0x0005, "stepped over the whole prefixed CALL");
    assert_eq!(session.registers().ax, 0x0099, "the procedure ran");
    assert_eq!(session.cpu().call_depth(), 0);
}

#[test]
fn step_over_recursive_routine_does_not_stop_prematurely() {
    let mut cpu = machine();
    write_code(
        &mut cpu,
        &[
            0xB9, 0x03, 0x00, // 0000: MOV CX, 3
            0xE8, 0x03, 0x00, // 0003: CALL 0009
            0xBB, 0x01, 0x00, // 0006: MOV BX, 1
            0xE3, 0x06, // 0009: JCXZ 0011
            0x49, // 000B: DEC CX
            0xE8, 0xFA, 0xFF, // 000C: CALL 0009
            0x90, // 000F: NOP
            0x90, // 0010: NOP
            0xC3, // 0011: RET
        ],
    );
    let (mut session, _) = debugger(
        cpu,
        main_asm(&[(1, 0x0000), (2, 0x0003), (3, 0x0006), (5, 0x0009)]),
        &[],
    );

    session.step_into(); // MOV CX, 3
    assert_eq!(line(&session), 2);
    assert_eq!(session.registers().cx, 3);

    // Over the recursive call from main: every level runs before it stops.
    assert_eq!(session.step_over(), StopReason::Paused);

    assert_eq!(line(&session), 3);
    assert_eq!(
        session.registers().ip,
        0x0006,
        "back in main, not paused inside the recursion"
    );
    assert_eq!(session.cpu().call_depth(), 0);
    assert_eq!(session.registers().cx, 0);
}

#[test]
fn call_stack_depth_limits_and_corrupt_or_cyclic_bp() {
    let map = main_asm(&[(10, 0x0010), (20, 0x0020), (30, 0x0030)]);
    let (mut session, _) = debugger(machine(), map, &[]);

    assert!(session.call_stack(0).is_empty());

    // Three frames chained through BP in the stack segment.
    {
        let cpu = session.cpu_mut();
        cpu.registers.ip = 0x0010;
        cpu.registers.sp = 0xFFF0;
        cpu.registers.bp = 0xFFF4;
        // Frame 1: BP = FFF4h -> caller's BP FFFAh, returns to 0020h
        cpu.memory.write16(0x3000, 0xFFF4, 0xFFFA);
        cpu.memory.write16(0x3000, 0xFFF6, 0x0020);
        // Frame 2: BP = FFFAh -> caller's BP 0000h (the end), returns to 0030h
        cpu.memory.write16(0x3000, 0xFFFA, 0x0000);
        cpu.memory.write16(0x3000, 0xFFFC, 0x0030);
    }

    let one = session.call_stack(1);
    assert_eq!(one.len(), 1);
    assert_eq!(one[0].level, 0);
    assert_eq!(one[0].address, "1000:0010");
    assert_eq!(one[0].function, "??", "no symbol is made up when none is known");
    assert_eq!(one[0].line, 10);

    let two = session.call_stack(2);
    assert_eq!(two.len(), 2);
    assert_eq!(two[1].level, 1);
    assert_eq!(two[1].address, "1000:0020");
    assert_eq!(two[1].line, 20);

    let all = session.call_stack(5);
    assert_eq!(all.len(), 3);
    assert_eq!(all[2].level, 2);
    assert_eq!(all[2].address, "1000:0030");
    assert_eq!(all[2].line, 30);

    // A frame that points to itself ends the chain.
    session.cpu_mut().memory.write16(0x3000, 0xFFF4, 0xFFF4);
    assert_eq!(session.call_stack(10).len(), 2);

    // A BP below SP is not a frame.
    session.cpu_mut().registers.bp = 0xFFEE;
    session.cpu_mut().registers.sp = 0xFFF0;
    assert_eq!(session.call_stack(5).len(), 1);

    // Nor is one at the very top of the segment.
    session.cpu_mut().registers.bp = 0xFFFE;
    session.cpu_mut().registers.sp = 0xFFE0;
    assert_eq!(session.call_stack(5).len(), 1);

    // Nor is zero.
    session.cpu_mut().registers.bp = 0x0000;
    assert_eq!(session.call_stack(5).len(), 1);
}

// --- 3. Conditional branches and loops ---

#[test]
fn conditional_branches_and_loop_instructions() {
    let mut cpu = machine();
    write_code(
        &mut cpu,
        &[
            0xB8, 0x0A, 0x00, // 0000: MOV AX, 10
            0x3D, 0x0A, 0x00, // 0003: CMP AX, 10
            0x74, 0x03, // 0006: JZ 000B, taken
            0xBB, 0xAD, 0x0B, // 0008: MOV BX, 0BADh, skipped
            0xBB, 0x01, 0x00, // 000B: MOV BX, 1
            0xB9, 0x03, 0x00, // 000E: MOV CX, 3
            0x83, 0xC2, 0x02, // 0011: ADD DX, 2
            0xE2, 0xFB, // 0014: LOOP 0011
            0xF4, // 0016: HLT
        ],
    );
    let map = main_asm(&[
        (1, 0x0000),
        (2, 0x0003),
        (3, 0x0006),
        (4, 0x0008),
        (5, 0x000B),
        (6, 0x000E),
        (7, 0x0011),
        (8, 0x0016),
    ]);
    let (mut session, _) = debugger(cpu, map, &[]);

    session.step_into(); // MOV AX, 10
    assert_eq!(line(&session), 2);
    session.step_into(); // CMP AX, 10
    assert_eq!(line(&session), 3);
    assert!(session.registers().zf());

    session.step_into(); // JZ, taken
    assert_eq!(line(&session), 5);
    assert_eq!(session.registers().ip, 0x000B);
    assert_ne!(session.registers().bx, 0x0BAD);

    // On to a breakpoint after the loop.
    session.set_breakpoints(&[breakpoint("MAIN.ASM", 8, true)]);
    assert_eq!(session.resume(), StopReason::Paused);

    assert_eq!(line(&session), 8);
    assert_eq!(session.registers().ip, 0x0016);
    assert_eq!(session.registers().cx, 0, "LOOP counted CX down to 0");
    assert_eq!(session.registers().dx, 6, "three iterations of ADD DX, 2");
}

// --- 4. A breakpoint hit again and again ---

#[test]
fn repeated_breakpoint_in_loop_advances_and_traps_next_iteration() {
    let mut cpu = machine();
    write_code(
        &mut cpu,
        &[
            0xBA, 0x00, 0x00, // 0000: MOV DX, 0
            0xB9, 0x03, 0x00, // 0003: MOV CX, 3
            0x83, 0xC2, 0x0A, // 0006: ADD DX, 10, the breakpoint (line 3)
            0xE2, 0xFB, // 0009: LOOP 0006
            0xF4, // 000B: HLT
        ],
    );
    let map = main_asm(&[(1, 0x0000), (2, 0x0003), (3, 0x0006), (4, 0x000B)]);
    let (mut session, _) = debugger(cpu, map, &[breakpoint("MAIN.ASM", 3, true)]);

    for (iteration, (cx, dx)) in [(3, 0), (2, 10), (1, 20)].into_iter().enumerate() {
        // Continuing from the breakpoint runs its instruction instead of stopping on it again.
        assert_eq!(session.resume(), StopReason::Paused, "iteration {iteration}");
        assert_eq!(line(&session), 3);
        assert_eq!(session.registers().ip, 0x0006);
        assert_eq!(session.registers().cx, cx);
        assert_eq!(session.registers().dx, dx);
    }

    // The third iteration runs, CX reaches 0 and the program ends.
    assert!(matches!(session.resume(), StopReason::Exited { .. }));
    assert_eq!(session.registers().dx, 30);
}

// --- 5. Pausing and stopping an endless loop ---

#[test]
fn pause_and_stop_infinite_loop_under_bounded_timeout() {
    let mut cpu = machine();
    // 0000: INC AX / 0001: JMP 0000
    write_code(&mut cpu, &[0x40, 0xEB, 0xFD]);
    let (session, _) = debugger(cpu, main_asm(&[(1, 0x0000), (2, 0x0001)]), &[]);
    let control = session.control();

    let running = resume_in_background(session);
    sleep(Duration::from_millis(50));
    let asked = Instant::now();
    control.request_pause();
    let (session, reason) = running.join().unwrap();

    assert_eq!(reason, StopReason::Paused);
    assert!(
        asked.elapsed() < Duration::from_secs(1),
        "pause took {:?}",
        asked.elapsed()
    );
    assert!(matches!(line(&session), 1 | 2));
    assert!(!session.is_finished(), "paused, not ended");
    assert!(session.instructions_executed() > 100, "the loop was running");

    // Run again, then stop.
    let running = resume_in_background(session);
    sleep(Duration::from_millis(50));
    let asked = Instant::now();
    control.request_stop();
    let (session, reason) = running.join().unwrap();

    assert_eq!(reason, StopReason::Stopped);
    assert!(session.is_finished());
    assert!(
        asked.elapsed() < Duration::from_secs(1),
        "stop took {:?}",
        asked.elapsed()
    );
}

// --- 6. Restart ---

#[test]
fn restart_through_fresh_session_construction_resets_state() {
    // 0000: MOV AX, 1234h / 0003: MOV BX, 5678h / 0006: HLT
    let code = [0xB8, 0x34, 0x12, 0xBB, 0x78, 0x56, 0xF4];
    let map = main_asm(&[(1, 0x0000), (2, 0x0003), (3, 0x0006)]);
    let breakpoints = [breakpoint("MAIN.ASM", 2, true)];

    let mut cpu = machine();
    write_code(&mut cpu, &code);
    let (mut first, _) = debugger(cpu, map.clone(), &breakpoints);
    assert_eq!(first.resume(), StopReason::Paused);
    assert_eq!(line(&first), 2);
    assert_eq!(first.registers().ax, 0x1234);
    assert_eq!(first.stop(), StopReason::Stopped);

    // A restart is a new machine and a new session.
    let mut cpu = machine();
    write_code(&mut cpu, &code);
    let (mut second, events) = debugger(cpu, map, &breakpoints);

    assert_eq!(line(&second), 1);
    assert_eq!(second.registers().ax, 0x0000);
    assert_eq!(second.registers().bx, 0x0000);
    assert_eq!(second.instructions_executed(), 0);
    assert!(events.all().is_empty());

    assert_eq!(second.resume(), StopReason::Paused);
    assert_eq!(line(&second), 2);
    assert_eq!(second.registers().ax, 0x1234);
    assert_eq!(second.registers().ip, 0x0003);
}

// --- 7. Keyboard and buffered input ---

#[test]
fn buffered_input_with_backspace_and_limit_protection() {
    let mut cpu = machine();
    // Buffer at DS:0100h of size 6 / MOV AH, 0Ah / MOV DX, 0100h / INT 21h / MOV AX, 4C00h / INT 21h
    cpu.memory.write8(0x2000, 0x0100, 6);
    write_code(
        &mut cpu,
        &[0xB4, 0x0A, 0xBA, 0x00, 0x01, 0xCD, 0x21, 0xB8, 0x00, 0x4C, 0xCD, 0x21],
    );
    let (mut session, _) = debugger(cpu, SourceMap::new(), &[]);

    assert_eq!(session.resume(), StopReason::WaitingForInput);
    // Backspace erases the 'x'.
    session.send_input("Tex\x08st\r");
    assert!(matches!(
        session.continue_after_input(),
        StopReason::Exited { exit_code: 0, .. }
    ));

    let memory = &session.cpu().memory;
    assert_eq!(memory.read8(0x2000, 0x0101), 4);
    assert_eq!(memory.read_block(0x2000, 0x0102, 5), b"Test\r");
}

#[test]
fn buffered_input_excess_characters_discarded_without_leaking_enter() {
    let mut cpu = machine();
    // A buffer of size 4 holds three characters.
    cpu.memory.write8(0x2000, 0x0100, 4);
    write_code(
        &mut cpu,
        &[
            0xB4, 0x0A, 0xBA, 0x00, 0x01, 0xCD, 0x21, // INT 21h AH = 0Ah
            0xB4, 0x01, 0xCD, 0x21, // INT 21h AH = 01h
            0xF4, // HLT
        ],
    );
    let (mut session, _) = debugger(cpu, SourceMap::new(), &[]);

    assert_eq!(session.resume(), StopReason::WaitingForInput);
    session.send_input("ABCDEF\r");
    session.send_input("Z");
    assert!(matches!(session.continue_after_input(), StopReason::Exited { .. }));

    let memory = &session.cpu().memory;
    assert_eq!(memory.read8(0x2000, 0x0101), 3, "capped at three characters");
    assert_eq!(memory.read_block(0x2000, 0x0102, 3), b"ABC");
    assert_eq!(
        session.cpu().registers.al(),
        b'Z',
        "the second read got its own key, not a leftover Enter"
    );
}

#[test]
fn buffered_input_zero_and_one_max_len_contracts() {
    // A buffer of size 0: the call returns at once and changes nothing.
    let mut cpu = machine();
    cpu.memory.write8(0x2000, 0x0100, 0);
    cpu.memory.write8(0x2000, 0x0101, 0x33);
    cpu.memory.write8(0x2000, 0x0102, 0x44);
    // MOV AH, 0Ah / MOV DX, 0100h / INT 21h / MOV AX, 1111h / HLT
    write_code(
        &mut cpu,
        &[0xB4, 0x0A, 0xBA, 0x00, 0x01, 0xCD, 0x21, 0xB8, 0x11, 0x11, 0xF4],
    );
    let (mut session, _) = debugger(cpu, SourceMap::new(), &[]);

    assert!(
        matches!(session.resume(), StopReason::Exited { .. }),
        "it must not wait for the keyboard"
    );
    assert_eq!(session.registers().ax, 0x1111);
    assert_eq!(session.cpu().memory.read_block(0x2000, 0x0100, 3), [0x00, 0x33, 0x44]);

    // A buffer of size 1: only Enter is accepted.
    let mut cpu = machine();
    cpu.memory.write8(0x2000, 0x0200, 1);
    cpu.memory.write8(0x2000, 0x0201, 0x99);
    cpu.memory.write8(0x2000, 0x0202, 0x99);
    cpu.memory.write8(0x2000, 0x0203, 0x55);
    // MOV AH, 0Ah / MOV DX, 0200h / INT 21h / MOV AX, 2222h / HLT
    write_code(
        &mut cpu,
        &[0xB4, 0x0A, 0xBA, 0x00, 0x02, 0xCD, 0x21, 0xB8, 0x22, 0x22, 0xF4],
    );
    let (mut session, _) = debugger(cpu, SourceMap::new(), &[]);

    assert_eq!(session.resume(), StopReason::WaitingForInput);
    session.send_input("ignored\r");
    assert!(matches!(session.continue_after_input(), StopReason::Exited { .. }));

    assert_eq!(session.registers().ax, 0x2222);
    assert_eq!(
        session.cpu().memory.read_block(0x2000, 0x0200, 4),
        [0x01, 0x00, b'\r', 0x55]
    );
}

// --- 8. Fault diagnostics ---

#[test]
fn invalid_opcode_modrm_surfaces_problem_diagnostic() {
    let mut cpu = machine();
    // FFh with sub-function 7, which no 8086 has
    write_code(&mut cpu, &[0xFF, 0x38]);
    let (mut session, events) = debugger(cpu, main_asm(&[(12, 0x0000)]), &[]);

    assert_eq!(session.resume(), StopReason::Paused);

    let problems = events.problems();
    assert_eq!(problems.len(), 1);
    assert_eq!(problems[0].code, "emu.invalid-opcode");
    assert_eq!(problems[0].severity, Severity::Error);
    assert_eq!(problems[0].arguments, ["FF:7"]);
    assert_eq!(
        problems[0].location.as_ref().and_then(|location| location.line),
        Some(12)
    );
    assert_eq!(session.registers().ip, 0x0000, "IP points at the invalid instruction");

    assert!(matches!(session.resume(), StopReason::Exited { exit_code: 255, .. }));
    assert_eq!(session.exit_code(), Some(255));
}

#[test]
fn software_breakpoint_int3_pauses_and_resumes_smoothly() {
    let mut cpu = machine();
    // 0000: MOV AX, 1111h / 0003: INT 3 / 0004: MOV BX, 2222h / 0007: HLT
    write_code(&mut cpu, &[0xB8, 0x11, 0x11, 0xCC, 0xBB, 0x22, 0x22, 0xF4]);
    let (mut session, events) = debugger(cpu, main_asm(&[(1, 0x0000), (2, 0x0003), (3, 0x0004)]), &[]);

    // INT 3 stops the program on the instruction after it.
    assert_eq!(session.resume(), StopReason::Paused);
    assert_eq!(line(&session), 3);
    assert_eq!(session.registers().ip, 0x0004);
    assert_eq!(session.registers().ax, 0x1111);
    assert_eq!(session.registers().bx, 0x0000);
    assert!(events.problems().is_empty(), "a breakpoint is not a problem");

    assert!(matches!(session.resume(), StopReason::Exited { .. }));
    assert_eq!(session.registers().bx, 0x2222);
}
