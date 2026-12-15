//! The 8086 register file and FLAGS.

use idearm_domain::debug::RegisterState;

pub const FLAG_CF: u16 = 0x0001;
pub const FLAG_PF: u16 = 0x0004;
pub const FLAG_AF: u16 = 0x0010;
pub const FLAG_ZF: u16 = 0x0040;
pub const FLAG_SF: u16 = 0x0080;
pub const FLAG_TF: u16 = 0x0100;
pub const FLAG_IF: u16 = 0x0200;
pub const FLAG_DF: u16 = 0x0400;
pub const FLAG_OF: u16 = 0x0800;

/// Bit 1 of FLAGS always reads as 1 on an 8086.
const FLAG_RESERVED: u16 = 0x0002;

/// Mutable 8086 registers. A new set has `SP = FFFEh` and `FLAGS = 0202h` (IF set).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CpuRegisters {
    pub ax: u16,
    pub bx: u16,
    pub cx: u16,
    pub dx: u16,
    pub sp: u16,
    pub bp: u16,
    pub si: u16,
    pub di: u16,
    pub cs: u16,
    pub ds: u16,
    pub ss: u16,
    pub es: u16,
    pub ip: u16,
    pub flags: u16,
}

impl Default for CpuRegisters {
    fn default() -> Self {
        Self {
            ax: 0,
            bx: 0,
            cx: 0,
            dx: 0,
            sp: 0xFFFE,
            bp: 0,
            si: 0,
            di: 0,
            cs: 0,
            ds: 0,
            ss: 0,
            es: 0,
            ip: 0,
            flags: 0x0202,
        }
    }
}

fn low(word: u16) -> u8 {
    word as u8
}

fn high(word: u16) -> u8 {
    (word >> 8) as u8
}

fn with_low(word: u16, value: u8) -> u16 {
    (word & 0xFF00) | u16::from(value)
}

fn with_high(word: u16, value: u8) -> u16 {
    (word & 0x00FF) | (u16::from(value) << 8)
}

impl CpuRegisters {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn al(&self) -> u8 {
        low(self.ax)
    }
    pub fn ah(&self) -> u8 {
        high(self.ax)
    }
    pub fn bl(&self) -> u8 {
        low(self.bx)
    }
    pub fn bh(&self) -> u8 {
        high(self.bx)
    }
    pub fn cl(&self) -> u8 {
        low(self.cx)
    }
    pub fn ch(&self) -> u8 {
        high(self.cx)
    }
    pub fn dl(&self) -> u8 {
        low(self.dx)
    }
    pub fn dh(&self) -> u8 {
        high(self.dx)
    }

    pub fn set_al(&mut self, value: u8) {
        self.ax = with_low(self.ax, value);
    }
    pub fn set_ah(&mut self, value: u8) {
        self.ax = with_high(self.ax, value);
    }
    pub fn set_bl(&mut self, value: u8) {
        self.bx = with_low(self.bx, value);
    }
    pub fn set_bh(&mut self, value: u8) {
        self.bx = with_high(self.bx, value);
    }
    pub fn set_cl(&mut self, value: u8) {
        self.cx = with_low(self.cx, value);
    }
    pub fn set_ch(&mut self, value: u8) {
        self.cx = with_high(self.cx, value);
    }
    pub fn set_dl(&mut self, value: u8) {
        self.dx = with_low(self.dx, value);
    }
    pub fn set_dh(&mut self, value: u8) {
        self.dx = with_high(self.dx, value);
    }

    /// A 16-bit register by its encoding: 0=AX, 1=CX, 2=DX, 3=BX, 4=SP, 5=BP, 6=SI, 7=DI.
    pub fn reg16(&self, index: u8) -> u16 {
        match index & 7 {
            0 => self.ax,
            1 => self.cx,
            2 => self.dx,
            3 => self.bx,
            4 => self.sp,
            5 => self.bp,
            6 => self.si,
            _ => self.di,
        }
    }

    pub fn set_reg16(&mut self, index: u8, value: u16) {
        match index & 7 {
            0 => self.ax = value,
            1 => self.cx = value,
            2 => self.dx = value,
            3 => self.bx = value,
            4 => self.sp = value,
            5 => self.bp = value,
            6 => self.si = value,
            _ => self.di = value,
        }
    }

    /// An 8-bit register by its encoding: 0=AL, 1=CL, 2=DL, 3=BL, 4=AH, 5=CH, 6=DH, 7=BH.
    pub fn reg8(&self, index: u8) -> u8 {
        match index & 7 {
            0 => self.al(),
            1 => self.cl(),
            2 => self.dl(),
            3 => self.bl(),
            4 => self.ah(),
            5 => self.ch(),
            6 => self.dh(),
            _ => self.bh(),
        }
    }

    pub fn set_reg8(&mut self, index: u8, value: u8) {
        match index & 7 {
            0 => self.set_al(value),
            1 => self.set_cl(value),
            2 => self.set_dl(value),
            3 => self.set_bl(value),
            4 => self.set_ah(value),
            5 => self.set_ch(value),
            6 => self.set_dh(value),
            _ => self.set_bh(value),
        }
    }

    /// A segment register by its encoding: 0=ES, 1=CS, 2=SS, 3=DS.
    pub fn seg(&self, index: u8) -> u16 {
        match index & 3 {
            0 => self.es,
            1 => self.cs,
            2 => self.ss,
            _ => self.ds,
        }
    }

    pub fn set_seg(&mut self, index: u8, value: u16) {
        match index & 3 {
            0 => self.es = value,
            1 => self.cs = value,
            2 => self.ss = value,
            _ => self.ds = value,
        }
    }

    pub fn cf(&self) -> bool {
        self.flags & FLAG_CF != 0
    }
    pub fn pf(&self) -> bool {
        self.flags & FLAG_PF != 0
    }
    pub fn af(&self) -> bool {
        self.flags & FLAG_AF != 0
    }
    pub fn zf(&self) -> bool {
        self.flags & FLAG_ZF != 0
    }
    pub fn sf(&self) -> bool {
        self.flags & FLAG_SF != 0
    }
    pub fn tf(&self) -> bool {
        self.flags & FLAG_TF != 0
    }
    pub fn if_flag(&self) -> bool {
        self.flags & FLAG_IF != 0
    }
    pub fn df(&self) -> bool {
        self.flags & FLAG_DF != 0
    }
    pub fn of(&self) -> bool {
        self.flags & FLAG_OF != 0
    }

    pub fn set_cf(&mut self, set: bool) {
        self.set_flag_bit(FLAG_CF, set);
    }
    pub fn set_pf(&mut self, set: bool) {
        self.set_flag_bit(FLAG_PF, set);
    }
    pub fn set_af(&mut self, set: bool) {
        self.set_flag_bit(FLAG_AF, set);
    }
    pub fn set_zf(&mut self, set: bool) {
        self.set_flag_bit(FLAG_ZF, set);
    }
    pub fn set_sf(&mut self, set: bool) {
        self.set_flag_bit(FLAG_SF, set);
    }
    pub fn set_tf(&mut self, set: bool) {
        self.set_flag_bit(FLAG_TF, set);
    }
    pub fn set_if(&mut self, set: bool) {
        self.set_flag_bit(FLAG_IF, set);
    }
    pub fn set_df(&mut self, set: bool) {
        self.set_flag_bit(FLAG_DF, set);
    }
    pub fn set_of(&mut self, set: bool) {
        self.set_flag_bit(FLAG_OF, set);
    }

    fn set_flag_bit(&mut self, mask: u16, set: bool) {
        if set {
            self.flags |= mask;
        } else {
            self.flags &= !mask;
        }
        self.flags |= FLAG_RESERVED;
    }

    /// Replaces FLAGS, as POPF and IRET do.
    pub fn set_flags(&mut self, flags: u16) {
        self.flags = flags | FLAG_RESERVED;
    }

    pub fn to_register_state(&self) -> RegisterState {
        RegisterState {
            ax: self.ax,
            bx: self.bx,
            cx: self.cx,
            dx: self.dx,
            si: self.si,
            di: self.di,
            bp: self.bp,
            sp: self.sp,
            ip: self.ip,
            cs: self.cs,
            ds: self.ds,
            es: self.es,
            ss: self.ss,
            flags: self.flags,
            ..RegisterState::default()
        }
    }
}
