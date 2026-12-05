use idearm_emu8086::modrm::{decode, read_rm16, write_rm16};
use idearm_emu8086::{CpuRegisters, RealModeMemory};

#[test]
fn direct_register_addressing() {
    let mut regs = CpuRegisters::new();
    let mut memory = RealModeMemory::new();

    // Mod = 11b (register), Reg = 000b (AX), RM = 011b (BX) -> C3h
    let decoded = decode(0xC3, &regs, &memory, None);
    assert!(decoded.is_register);
    assert_eq!(decoded.reg, 0);
    assert_eq!(decoded.rm, 3);
    assert_eq!(decoded.bytes_consumed, 0);

    regs.bx = 0x55AA;
    assert_eq!(read_rm16(&regs, &memory, &decoded), 0x55AA);
    write_rm16(&mut regs, &mut memory, &decoded, 0x1234);
    assert_eq!(regs.bx, 0x1234);
}

#[test]
fn bx_si_addressing() {
    let regs = CpuRegisters {
        ds: 0x2000,
        bx: 0x0100,
        si: 0x0020,
        ..CpuRegisters::new()
    };
    let memory = RealModeMemory::new();

    // Mod = 00b, Reg = 000b, RM = 000b ([BX+SI]) -> 00h
    let decoded = decode(0x00, &regs, &memory, None);
    assert!(!decoded.is_register);
    assert_eq!(decoded.segment, 0x2000);
    assert_eq!(decoded.offset, 0x0120);
    assert_eq!(decoded.bytes_consumed, 0);
}

#[test]
fn bp_di_with_disp8_defaults_to_the_stack_segment() {
    let regs = CpuRegisters {
        ss: 0x4000,
        ds: 0x2000,
        cs: 0x1000,
        ip: 0x0005,
        bp: 0x0200,
        di: 0x0010,
        ..CpuRegisters::new()
    };
    let mut memory = RealModeMemory::new();
    // disp8 = +4 at CS:IP
    memory.write8(0x1000, 0x0005, 0x04);

    // Mod = 01b (disp8), Reg = 000b, RM = 011b ([BP+DI+disp8]) -> 43h
    let decoded = decode(0x43, &regs, &memory, None);
    assert!(!decoded.is_register);
    assert_eq!(decoded.segment, 0x4000, "BP addresses the stack segment");
    assert_eq!(decoded.offset, 0x0214);
    assert_eq!(decoded.bytes_consumed, 1);
}

#[test]
fn segment_override_prefix_takes_precedence() {
    let regs = CpuRegisters {
        es: 0x7000,
        ss: 0x4000,
        cs: 0x1000,
        ip: 0x0005,
        bp: 0x0200,
        ..CpuRegisters::new()
    };
    let mut memory = RealModeMemory::new();
    memory.write8(0x1000, 0x0005, 0x00);

    // Mod = 01b, RM = 110b ([BP+disp8]), overridden to ES (index 0)
    let decoded = decode(0x46, &regs, &memory, Some(0));
    assert_eq!(decoded.segment, 0x7000);
}
