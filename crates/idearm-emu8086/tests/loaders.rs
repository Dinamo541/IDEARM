use idearm_emu8086::loader::{load_com, load_mz, load_program};
use idearm_emu8086::{CpuRegisters, RealModeMemory};

#[test]
fn loads_com_at_offset_0100_with_psp() {
    let code = [0xB4, 0x4C, 0xCD, 0x21]; // MOV AH, 4Ch / INT 21h
    let mut memory = RealModeMemory::new();
    let mut regs = CpuRegisters::new();

    let program = load_com(&code, &mut memory, &mut regs, &["test".to_string()], 0x2000);

    assert_eq!(program.load_segment, 0x2000);
    assert_eq!(regs.cs, 0x2000);
    assert_eq!(regs.ds, 0x2000);
    assert_eq!(regs.ss, 0x2000);
    assert_eq!(regs.ip, 0x0100);
    assert_eq!(regs.sp, 0xFFFE);

    assert_eq!(memory.read8(0x2000, 0x0100), 0xB4);

    // The PSP starts with INT 20h.
    assert_eq!(memory.read8(0x2000, 0x0000), 0xCD);
    assert_eq!(memory.read8(0x2000, 0x0001), 0x20);

    // The command tail at 80h: length, " test", CR.
    assert_eq!(memory.read8(0x2000, 0x0080), 5);
    assert_eq!(memory.read_block(0x2000, 0x0081, 6), b" test\r");
}

/// A 64-byte MZ file: a 32-byte header with one relocation, then `MOV AX, 0000h / INT 21h`.
fn mz_file() -> Vec<u8> {
    let mut file = vec![0u8; 64];
    let mut word = |offset: usize, value: u16| file[offset..offset + 2].copy_from_slice(&value.to_le_bytes());
    word(0, 0x5A4D); // 'MZ'
    word(2, 64); // bytes on the last page
    word(4, 1); // pages
    word(6, 1); // relocations
    word(8, 2); // header paragraphs
    word(14, 0x10); // SS, relative to the program
    word(16, 0x200); // SP
    word(20, 0x00); // IP
    word(22, 0x00); // CS, relative to the program
    word(24, 28); // relocation table offset
    // The relocation: the word at 0000:0001, the operand of the MOV.
    word(28, 1);
    word(30, 0);
    file[32..37].copy_from_slice(&[0xB8, 0x00, 0x00, 0xCD, 0x21]);
    file
}

#[test]
fn loads_mz_with_relocations_and_psp() {
    let mut memory = RealModeMemory::new();
    let mut regs = CpuRegisters::new();
    let args = ["arg1".to_string(), "arg2".to_string()];

    let program = load_mz(&mz_file(), &mut memory, &mut regs, &args, 0x1000).unwrap();

    assert_eq!(program.load_segment, 0x1000);
    assert_eq!(program.program_segment, 0x1010);
    assert_eq!(regs.cs, 0x1010);
    assert_eq!(regs.ip, 0x0000);
    assert_eq!(regs.ss, 0x1020);
    assert_eq!(regs.sp, 0x0200);
    assert_eq!(regs.ds, 0x1000, "DS starts on the PSP");

    assert_eq!(
        memory.read16(0x1010, 1),
        0x1010,
        "the relocation adds the program segment"
    );

    assert_eq!(memory.read8(0x1000, 0), 0xCD);
    assert_eq!(memory.read8(0x1000, 1), 0x20);
}

#[test]
fn tells_mz_from_com_by_the_header() {
    let mut memory = RealModeMemory::new();
    let mut regs = CpuRegisters::new();

    assert!(!load_program(&mz_file(), &mut memory, &mut regs, &[]).is_com);
    assert!(load_program(&[0xC3], &mut memory, &mut regs, &[]).is_com);
    assert!(load_mz(&[0xC3], &mut memory, &mut regs, &[], 0x1000).is_err());
}
