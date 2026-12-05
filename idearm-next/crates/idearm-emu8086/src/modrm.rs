//! ModR/M decoding: the register or effective address an instruction operates on.

use crate::memory::RealModeMemory;
use crate::registers::CpuRegisters;

/// A decoded ModR/M byte. For a memory operand, `segment:offset` is its effective address and
/// `bytes_consumed` the size of the displacement that followed the byte.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DecodedModRm {
    pub mode: u8,
    pub reg: u8,
    pub rm: u8,
    pub is_register: bool,
    pub segment: u16,
    pub offset: u16,
    pub bytes_consumed: u8,
}

/// Decodes `modrm`, reading any displacement at `CS:IP` without advancing IP.
///
/// `segment_override` is the segment register a prefix selected (0=ES, 1=CS, 2=SS, 3=DS).
pub fn decode(
    modrm: u8,
    registers: &CpuRegisters,
    memory: &RealModeMemory,
    segment_override: Option<u8>,
) -> DecodedModRm {
    let mode = (modrm >> 6) & 3;
    let reg = (modrm >> 3) & 7;
    let rm = modrm & 7;

    if mode == 3 {
        return DecodedModRm {
            mode,
            reg,
            rm,
            is_register: true,
            segment: 0,
            offset: 0,
            bytes_consumed: 0,
        };
    }

    let mut default_segment = registers.ds;
    let mut offset;
    let mut bytes_consumed = 0;

    if mode == 0 && rm == 6 {
        // Direct addressing: [disp16].
        offset = memory.read16(registers.cs, registers.ip);
        bytes_consumed = 2;
    } else {
        // BP-based modes address the stack segment.
        (offset, default_segment) = match rm {
            0 => (registers.bx.wrapping_add(registers.si), registers.ds),
            1 => (registers.bx.wrapping_add(registers.di), registers.ds),
            2 => (registers.bp.wrapping_add(registers.si), registers.ss),
            3 => (registers.bp.wrapping_add(registers.di), registers.ss),
            4 => (registers.si, registers.ds),
            5 => (registers.di, registers.ds),
            6 => (registers.bp, registers.ss),
            _ => (registers.bx, registers.ds),
        };

        if mode == 1 {
            let displacement = memory.read8(registers.cs, registers.ip) as i8;
            bytes_consumed = 1;
            offset = offset.wrapping_add(displacement as u16);
        } else if mode == 2 {
            let displacement = memory.read16(registers.cs, registers.ip);
            bytes_consumed = 2;
            offset = offset.wrapping_add(displacement);
        }
    }

    let segment = segment_override.map_or(default_segment, |index| registers.seg(index));
    DecodedModRm {
        mode,
        reg,
        rm,
        is_register: false,
        segment,
        offset,
        bytes_consumed,
    }
}

pub fn read_rm8(registers: &CpuRegisters, memory: &RealModeMemory, ea: &DecodedModRm) -> u8 {
    if ea.is_register {
        registers.reg8(ea.rm)
    } else {
        memory.read8(ea.segment, ea.offset)
    }
}

pub fn read_rm16(registers: &CpuRegisters, memory: &RealModeMemory, ea: &DecodedModRm) -> u16 {
    if ea.is_register {
        registers.reg16(ea.rm)
    } else {
        memory.read16(ea.segment, ea.offset)
    }
}

pub fn write_rm8(registers: &mut CpuRegisters, memory: &mut RealModeMemory, ea: &DecodedModRm, value: u8) {
    if ea.is_register {
        registers.set_reg8(ea.rm, value);
    } else {
        memory.write8(ea.segment, ea.offset, value);
    }
}

pub fn write_rm16(registers: &mut CpuRegisters, memory: &mut RealModeMemory, ea: &DecodedModRm, value: u16) {
    if ea.is_register {
        registers.set_reg16(ea.rm, value);
    } else {
        memory.write16(ea.segment, ea.offset, value);
    }
}
