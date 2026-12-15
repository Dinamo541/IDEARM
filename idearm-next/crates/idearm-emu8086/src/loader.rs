//! Loads DOS programs into real-mode memory: flat `.COM` images and relocatable MZ `.EXE` files,
//! each behind a 256-byte PSP.

use std::fmt;

use crate::memory::RealModeMemory;
use crate::registers::CpuRegisters;

/// Where a program was loaded and the registers it starts with.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LoadedProgram {
    /// Segment of the PSP.
    pub load_segment: u16,
    /// Segment of the program image.
    pub program_segment: u16,
    pub initial_cs: u16,
    pub initial_ip: u16,
    pub initial_ss: u16,
    pub initial_sp: u16,
    pub initial_ds: u16,
    pub initial_es: u16,
    pub is_com: bool,
}

/// The file is not an executable this loader understands.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LoadError(pub String);

impl fmt::Display for LoadError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for LoadError {}

pub const DEFAULT_LOAD_SEGMENT: u16 = 0x1000;
/// The PSP is 256 bytes: 16 paragraphs.
pub const PSP_PARAGRAPHS: u16 = 0x10;

/// A `.COM` image is one segment, minus the PSP in front of it.
const COM_MAX_BYTES: usize = 0xFF00;
/// The command tail field of the PSP holds 127 bytes, one of them the terminating CR.
const COMMAND_TAIL_MAX: usize = 126;

/// Loads an MZ executable or, when the bytes do not start with an MZ header, a `.COM` image, at
/// [`DEFAULT_LOAD_SEGMENT`].
pub fn load_program(
    data: &[u8],
    memory: &mut RealModeMemory,
    registers: &mut CpuRegisters,
    args: &[String],
) -> LoadedProgram {
    if is_mz(data) {
        load_mz_image(data, memory, registers, args, DEFAULT_LOAD_SEGMENT)
    } else {
        load_com(data, memory, registers, args, DEFAULT_LOAD_SEGMENT)
    }
}

/// Loads a flat `.COM` image at `segment:0100h` with its PSP at `segment:0000h`.
pub fn load_com(
    data: &[u8],
    memory: &mut RealModeMemory,
    registers: &mut CpuRegisters,
    args: &[String],
    segment: u16,
) -> LoadedProgram {
    setup_psp(memory, segment, args);

    let length = data.len().min(COM_MAX_BYTES);
    memory.load_block(RealModeMemory::to_physical(segment, 0x0100), &data[..length]);

    registers.cs = segment;
    registers.ds = segment;
    registers.es = segment;
    registers.ss = segment;
    registers.ip = 0x0100;
    registers.sp = 0xFFFE;
    registers.bp = 0;
    registers.si = 0x0100;
    registers.di = 0xFFFE;
    registers.ax = 0;
    registers.bx = 0;
    registers.cx = 0;
    registers.dx = segment;
    registers.flags = 0x0202;

    LoadedProgram {
        load_segment: segment,
        program_segment: segment,
        initial_cs: segment,
        initial_ip: 0x0100,
        initial_ss: segment,
        initial_sp: 0xFFFE,
        initial_ds: segment,
        initial_es: segment,
        is_com: true,
    }
}

/// Whether `data` begins with an MZ (or ZM) header.
pub fn is_mz(data: &[u8]) -> bool {
    data.len() >= 28 && matches!(read_word(data, 0), 0x5A4D | 0x4D5A)
}

/// Loads an MZ executable: PSP at `load_segment`, image one PSP later, relocations applied.
pub fn load_mz(
    file: &[u8],
    memory: &mut RealModeMemory,
    registers: &mut CpuRegisters,
    args: &[String],
    load_segment: u16,
) -> Result<LoadedProgram, LoadError> {
    if !is_mz(file) {
        return Err(LoadError("Invalid MZ executable: magic header not found.".into()));
    }
    Ok(load_mz_image(file, memory, registers, args, load_segment))
}

fn load_mz_image(
    file: &[u8],
    memory: &mut RealModeMemory,
    registers: &mut CpuRegisters,
    args: &[String],
    load_segment: u16,
) -> LoadedProgram {
    let bytes_on_last_page = usize::from(read_word(file, 2));
    let pages = usize::from(read_word(file, 4));
    let relocation_count = usize::from(read_word(file, 6));
    let header_paragraphs = usize::from(read_word(file, 8));
    let relative_ss = read_word(file, 14);
    let initial_sp = read_word(file, 16);
    let initial_ip = read_word(file, 20);
    let relative_cs = read_word(file, 22);
    let relocation_table = usize::from(read_word(file, 24));

    let program_segment = load_segment.wrapping_add(PSP_PARAGRAPHS);

    setup_psp(memory, load_segment, args);

    // The header says how long the file is meant to be; a truncated file loads what it has.
    let header_size = header_paragraphs * 16;
    let declared_size = if bytes_on_last_page == 0 {
        pages * 512
    } else {
        (pages * 512 + bytes_on_last_page).saturating_sub(512)
    };
    let image_end = declared_size.max(header_size).min(file.len());
    if image_end > header_size {
        memory.load_block(
            RealModeMemory::to_physical(program_segment, 0),
            &file[header_size..image_end],
        );
    }

    for index in 0..relocation_count {
        let entry = relocation_table + index * 4;
        if entry + 4 <= file.len() {
            let offset = read_word(file, entry);
            let segment = program_segment.wrapping_add(read_word(file, entry + 2));
            let patched = memory.read16(segment, offset).wrapping_add(program_segment);
            memory.write16(segment, offset, patched);
        }
    }

    let initial_cs = program_segment.wrapping_add(relative_cs);
    let initial_ss = program_segment.wrapping_add(relative_ss);

    registers.cs = initial_cs;
    registers.ip = initial_ip;
    registers.ss = initial_ss;
    registers.sp = initial_sp;
    // DS and ES start on the PSP.
    registers.ds = load_segment;
    registers.es = load_segment;
    registers.ax = 0;
    registers.bx = 0;
    registers.cx = 0;
    registers.dx = 0;
    registers.si = 0;
    registers.di = 0;
    registers.bp = 0;
    registers.flags = 0x0202;

    LoadedProgram {
        load_segment,
        program_segment,
        initial_cs,
        initial_ip,
        initial_ss,
        initial_sp,
        initial_ds: load_segment,
        initial_es: load_segment,
        is_com: false,
    }
}

/// Writes the Program Segment Prefix at `segment:0000h`.
fn setup_psp(memory: &mut RealModeMemory, segment: u16, args: &[String]) {
    let psp = RealModeMemory::to_physical(segment, 0);
    for index in 0..256 {
        memory.write_physical8(psp + index, 0);
    }

    // 00h: INT 20h, so a RET to offset 0 ends the program.
    memory.write_physical8(psp, 0xCD);
    memory.write_physical8(psp + 1, 0x20);
    // 02h: segment of the first byte past the program's memory.
    memory.write_physical16(psp + 2, 0x9FFF);
    // 2Ch: environment segment.
    memory.write_physical16(psp + 0x2C, segment.wrapping_sub(0x10));

    // 80h: command tail, as a length, the text and a CR.
    let tail = if args.is_empty() {
        String::new()
    } else {
        format!(" {}", args.join(" "))
    };
    let tail: Vec<u8> = tail
        .chars()
        .map(|c| if c.is_ascii() { c as u8 } else { b'?' })
        .take(COMMAND_TAIL_MAX)
        .collect();
    memory.write_physical8(psp + 0x80, tail.len() as u8);
    memory.load_block(psp + 0x81, &tail);
    memory.write_physical8(psp + 0x81 + tail.len() as u32, 0x0D);
}

/// A little-endian word of the file; zero when it lies past the end.
fn read_word(data: &[u8], offset: usize) -> u16 {
    match data.get(offset..offset + 2) {
        Some(bytes) => u16::from_le_bytes([bytes[0], bytes[1]]),
        None => 0,
    }
}
