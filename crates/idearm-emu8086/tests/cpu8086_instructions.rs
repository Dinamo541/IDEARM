mod common;

use common::{machine, write_code};
use idearm_emu8086::NoInterruptHandler;

#[test]
fn mov_immediate_to_register() {
    let mut cpu = machine();
    // MOV AX, 1234h / MOV BX, 5678h
    write_code(&mut cpu, &[0xB8, 0x34, 0x12, 0xBB, 0x78, 0x56]);

    assert!(cpu.step(&mut NoInterruptHandler));
    assert_eq!(cpu.registers.ax, 0x1234);
    assert_eq!(cpu.registers.ip, 3);

    assert!(cpu.step(&mut NoInterruptHandler));
    assert_eq!(cpu.registers.bx, 0x5678);
    assert_eq!(cpu.registers.ip, 6);
}

#[test]
fn add_and_sub_with_flags() {
    let mut cpu = machine();
    // MOV AL, 50h / ADD AL, 40h -> AL = 90h: +80 + +64 does not fit in a signed byte
    write_code(&mut cpu, &[0xB0, 0x50, 0x04, 0x40]);
    cpu.step(&mut NoInterruptHandler);
    cpu.step(&mut NoInterruptHandler);

    assert_eq!(cpu.registers.al(), 0x90);
    assert!(cpu.registers.sf());
    assert!(!cpu.registers.zf());
    assert!(!cpu.registers.cf());
    assert!(cpu.registers.of());

    // SUB AL, 90h -> AL = 0
    cpu.memory.write8(cpu.registers.cs, 4, 0x2C);
    cpu.memory.write8(cpu.registers.cs, 5, 0x90);
    cpu.step(&mut NoInterruptHandler);

    assert_eq!(cpu.registers.al(), 0x00);
    assert!(cpu.registers.zf());
    assert!(!cpu.registers.sf());
    assert!(!cpu.registers.cf());
}

#[test]
fn call_and_ret() {
    let mut cpu = machine();
    // 0000: CALL 0005 / 0003: HLT / 0004: NOP / 0005: MOV AX, 42h / 0008: RET
    write_code(&mut cpu, &[0xE8, 0x02, 0x00, 0xF4, 0x90, 0xB8, 0x42, 0x00, 0xC3]);

    cpu.step(&mut NoInterruptHandler);
    assert_eq!(cpu.registers.ip, 0x0005);
    assert_eq!(
        cpu.memory.read16(cpu.registers.ss, cpu.registers.sp),
        0x0003,
        "return address pushed"
    );

    cpu.step(&mut NoInterruptHandler);
    assert_eq!(cpu.registers.ax, 0x0042);
    assert_eq!(cpu.registers.ip, 0x0008);

    cpu.step(&mut NoInterruptHandler);
    assert_eq!(cpu.registers.ip, 0x0003, "back after the call");
}

#[test]
fn conditional_jumps() {
    let mut cpu = machine();
    // CMP AX, 0 / JZ +3 / MOV BX, 1 / MOV BX, 2
    write_code(
        &mut cpu,
        &[0x3D, 0x00, 0x00, 0x74, 0x03, 0xBB, 0x01, 0x00, 0xBB, 0x02, 0x00],
    );
    cpu.registers.ax = 0;

    cpu.step(&mut NoInterruptHandler);
    assert!(cpu.registers.zf());

    cpu.step(&mut NoInterruptHandler);
    assert_eq!(cpu.registers.ip, 0x0008, "jumped over MOV BX, 1");

    cpu.step(&mut NoInterruptHandler);
    assert_eq!(cpu.registers.bx, 0x0002);
}

#[test]
fn loop_instruction() {
    let mut cpu = machine();
    // MOV CX, 3 / INC AX / LOOP -3
    write_code(&mut cpu, &[0xB9, 0x03, 0x00, 0x40, 0xE2, 0xFD]);
    cpu.registers.ax = 0;

    cpu.step(&mut NoInterruptHandler);
    assert_eq!(cpu.registers.cx, 3);

    while cpu.registers.cx > 0 {
        cpu.step(&mut NoInterruptHandler);
    }
    assert_eq!(cpu.registers.ax, 3);
    assert_eq!(cpu.registers.cx, 0);
}

#[test]
fn rep_stosb() {
    let mut cpu = machine();
    // Fill 5 bytes at ES:DI with 'A'.
    cpu.registers.di = 0x0100;
    cpu.registers.set_al(b'A');
    cpu.registers.cx = 5;
    // CLD / REP STOSB
    write_code(&mut cpu, &[0xFC, 0xF3, 0xAA]);

    cpu.step(&mut NoInterruptHandler);
    assert!(!cpu.registers.df());

    cpu.step(&mut NoInterruptHandler);
    assert_eq!(cpu.registers.cx, 0);
    assert_eq!(cpu.registers.di, 0x0105);
    for index in 0..5 {
        assert_eq!(cpu.memory.read8(cpu.registers.es, 0x0100 + index), b'A');
    }
}
