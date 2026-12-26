use idearm_emu8086::{CpuRegisters, RealModeMemory};

#[test]
fn segment_offset_to_physical_conversion() {
    assert_eq!(RealModeMemory::to_physical(0x0000, 0x0000), 0x00000);
    assert_eq!(RealModeMemory::to_physical(0x1000, 0x0000), 0x10000);
    assert_eq!(RealModeMemory::to_physical(0x1000, 0x0050), 0x10050);
    assert_eq!(RealModeMemory::to_physical(0x1005, 0x0000), 0x10050);
    // Addresses wrap at 1 MiB.
    assert_eq!(RealModeMemory::to_physical(0xFFFF, 0x001F), 0x0000F);
}

#[test]
fn read_write_word_and_byte() {
    let mut memory = RealModeMemory::new();
    memory.write8(0x2000, 0x0100, 0x34);
    memory.write8(0x2000, 0x0101, 0x12);

    assert_eq!(memory.read8(0x2000, 0x0100), 0x34);
    assert_eq!(memory.read8(0x2000, 0x0101), 0x12);
    assert_eq!(memory.read16(0x2000, 0x0100), 0x1234, "words are little-endian");

    memory.write16(0x3000, 0x0200, 0xABCD);
    assert_eq!(memory.read8(0x3000, 0x0200), 0xCD);
    assert_eq!(memory.read8(0x3000, 0x0201), 0xAB);
    assert_eq!(memory.read16(0x3000, 0x0200), 0xABCD);
}

#[test]
fn push_and_pop() {
    let mut memory = RealModeMemory::new();
    let mut regs = CpuRegisters {
        ss: 0x5000,
        sp: 0x1000,
        ..CpuRegisters::new()
    };

    memory.push(&mut regs, 0xCAFE);
    assert_eq!(regs.sp, 0x0FFE);
    assert_eq!(memory.read16(0x5000, 0x0FFE), 0xCAFE);

    memory.push(&mut regs, 0xBABE);
    assert_eq!(regs.sp, 0x0FFC);

    assert_eq!(memory.pop(&mut regs), 0xBABE);
    assert_eq!(regs.sp, 0x0FFE);

    assert_eq!(memory.pop(&mut regs), 0xCAFE);
    assert_eq!(regs.sp, 0x1000);
}
