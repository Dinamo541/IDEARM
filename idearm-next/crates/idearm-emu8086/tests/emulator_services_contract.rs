use idearm_emu8086::{Cpu8086, CpuRegisters, DosInterruptHandler, RealModeMemory};

fn setup() -> (Cpu8086, DosInterruptHandler) {
    let registers = CpuRegisters {
        cs: 0x1000,
        ip: 0x0000,
        ds: 0x2000,
        es: 0x2000,
        ..CpuRegisters::new()
    };
    (
        Cpu8086::new(registers, RealModeMemory::new()),
        DosInterruptHandler::new(),
    )
}

/// The problems reported so far, as `code:arguments`.
fn problems(handler: &mut DosInterruptHandler) -> Vec<String> {
    handler
        .take_problems()
        .into_iter()
        .map(|problem| format!("{}:{}", problem.code, problem.arguments.join(",")))
        .collect()
}

#[test]
fn unsupported_int10_reports_a_problem() {
    let (mut cpu, mut handler) = setup();
    // AH = 06h, scroll window up: not provided by the built-in emulator
    cpu.registers.set_ah(0x06);
    cpu.registers.set_al(0);
    cpu.registers.set_bh(7);
    cpu.trigger_interrupt(0x10, &mut handler);

    assert_eq!(problems(&mut handler), ["emu.bios.unsupported:10h:06"]);
}

#[test]
fn unsupported_int16_reports_a_problem() {
    let (mut cpu, mut handler) = setup();
    // AH = 02h, get shift flags: not provided by the built-in emulator
    cpu.registers.set_ah(0x02);
    cpu.trigger_interrupt(0x16, &mut handler);

    assert_eq!(problems(&mut handler), ["emu.bios.unsupported:16h:02"]);
}

#[test]
fn int21h_0ah_buffer_capacity_contract() {
    let (mut cpu, mut handler) = setup();
    // Buffer at DS:0100 of size 5: four characters and the carriage return
    cpu.memory.write8(0x2000, 0x0100, 5);
    cpu.registers.set_ah(0x0A);
    cpu.registers.dx = 0x0100;

    handler.provide_input("ABCDEF\r");
    cpu.trigger_interrupt(0x21, &mut handler);

    assert_eq!(cpu.memory.read8(0x2000, 0x0101), 4);
    assert_eq!(cpu.memory.read8(0x2000, 0x0102), b'A');
    assert_eq!(cpu.memory.read8(0x2000, 0x0103), b'B');
    assert_eq!(cpu.memory.read8(0x2000, 0x0104), b'C');
    assert_eq!(cpu.memory.read8(0x2000, 0x0105), b'D');
    assert_eq!(cpu.memory.read8(0x2000, 0x0106), b'\r');
}

#[test]
fn supported_int10_teletype_output() {
    let (mut cpu, mut handler) = setup();
    cpu.registers.set_ah(0x0E);
    cpu.registers.set_al(b'Z');
    cpu.trigger_interrupt(0x10, &mut handler);

    assert_eq!(handler.captured_output(), "Z");
    assert!(problems(&mut handler).is_empty(), "a supported service reports nothing");
}
