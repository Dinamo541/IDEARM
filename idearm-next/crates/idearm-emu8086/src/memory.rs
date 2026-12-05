//! One megabyte of real-mode memory, addressed as `segment:offset`.

use crate::registers::CpuRegisters;

pub const MEMORY_SIZE: usize = 1024 * 1024;
pub const ADDRESS_MASK: u32 = 0xF_FFFF;

/// Real-mode memory with 20-bit physical addresses. Addresses wrap at 1 MiB, and an offset wraps
/// inside its segment.
#[derive(Clone)]
pub struct RealModeMemory {
    bytes: Vec<u8>,
}

impl Default for RealModeMemory {
    fn default() -> Self {
        Self {
            bytes: vec![0; MEMORY_SIZE],
        }
    }
}

impl RealModeMemory {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn to_physical(segment: u16, offset: u16) -> u32 {
        ((u32::from(segment) << 4) + u32::from(offset)) & ADDRESS_MASK
    }

    pub fn read8(&self, segment: u16, offset: u16) -> u8 {
        self.bytes[Self::to_physical(segment, offset) as usize]
    }

    pub fn read16(&self, segment: u16, offset: u16) -> u16 {
        let low = self.read8(segment, offset);
        let high = self.read8(segment, offset.wrapping_add(1));
        u16::from_le_bytes([low, high])
    }

    pub fn write8(&mut self, segment: u16, offset: u16, value: u8) {
        self.bytes[Self::to_physical(segment, offset) as usize] = value;
    }

    pub fn write16(&mut self, segment: u16, offset: u16, value: u16) {
        let [low, high] = value.to_le_bytes();
        self.write8(segment, offset, low);
        self.write8(segment, offset.wrapping_add(1), high);
    }

    pub fn read_physical8(&self, address: u32) -> u8 {
        self.bytes[(address & ADDRESS_MASK) as usize]
    }

    pub fn read_physical16(&self, address: u32) -> u16 {
        let low = self.read_physical8(address);
        let high = self.read_physical8(address.wrapping_add(1));
        u16::from_le_bytes([low, high])
    }

    pub fn write_physical8(&mut self, address: u32, value: u8) {
        self.bytes[(address & ADDRESS_MASK) as usize] = value;
    }

    pub fn write_physical16(&mut self, address: u32, value: u16) {
        let [low, high] = value.to_le_bytes();
        self.write_physical8(address, low);
        self.write_physical8(address.wrapping_add(1), high);
    }

    /// Copies `length` bytes starting at `segment:offset`; the offset wraps inside the segment.
    pub fn read_block(&self, segment: u16, offset: u16, length: usize) -> Vec<u8> {
        (0..length)
            .map(|index| self.read8(segment, offset.wrapping_add(index as u16)))
            .collect()
    }

    /// Copies `data` to a physical address, wrapping at 1 MiB.
    pub fn load_block(&mut self, address: u32, data: &[u8]) {
        for (index, &byte) in data.iter().enumerate() {
            self.write_physical8(address.wrapping_add(index as u32), byte);
        }
    }

    pub fn push(&mut self, registers: &mut CpuRegisters, value: u16) {
        registers.sp = registers.sp.wrapping_sub(2);
        self.write16(registers.ss, registers.sp, value);
    }

    pub fn pop(&mut self, registers: &mut CpuRegisters) -> u16 {
        let value = self.read16(registers.ss, registers.sp);
        registers.sp = registers.sp.wrapping_add(2);
        value
    }

    pub fn clear(&mut self) {
        self.bytes.fill(0);
    }
}
