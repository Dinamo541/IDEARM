//! Values a debug session exchanges with the rest of the IDE.

use std::collections::BTreeMap;

use crate::DomainError;

/// A breakpoint on a source line. The path is project-relative with forward slashes.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Breakpoint {
    path: String,
    line: u32,
    pub enabled: bool,
}

impl Breakpoint {
    /// Normalizes the path: back slashes become forward slashes, surrounding
    /// whitespace and one leading slash are dropped. The line must be at least 1.
    pub fn new(path: &str, line: u32, enabled: bool) -> Result<Self, DomainError> {
        if line < 1 {
            return Err(DomainError(format!("Breakpoint line must be >= 1, was: {line}")));
        }
        let path = path.replace('\\', "/");
        let path = path.trim();
        let path = path.strip_prefix('/').unwrap_or(path).to_string();
        Ok(Self { path, line, enabled })
    }

    pub fn path(&self) -> &str {
        &self.path
    }

    pub fn line(&self) -> u32 {
        self.line
    }

    pub fn with_enabled(&self, enabled: bool) -> Self {
        Self { enabled, ..self.clone() }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum DebugCapability {
    Step,
    Pause,
    Breakpoints,
    Registers,
    Memory,
    Watches,
    CallStack,
    ProgramInput,
    Disassembly,
}

/// The 8086 register set, plus wider registers by name for 32/64-bit targets.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RegisterState {
    pub ax: u16,
    pub bx: u16,
    pub cx: u16,
    pub dx: u16,
    pub si: u16,
    pub di: u16,
    pub bp: u16,
    pub sp: u16,
    pub ip: u16,
    pub cs: u16,
    pub ds: u16,
    pub es: u16,
    pub ss: u16,
    pub flags: u16,
    pub extended: BTreeMap<String, u64>,
}

impl Default for RegisterState {
    /// All registers zero and FLAGS = 0x0202 (the reserved bit and IF set).
    fn default() -> Self {
        Self {
            ax: 0,
            bx: 0,
            cx: 0,
            dx: 0,
            si: 0,
            di: 0,
            bp: 0,
            sp: 0,
            ip: 0,
            cs: 0,
            ds: 0,
            es: 0,
            ss: 0,
            flags: 0x0202,
            extended: BTreeMap::new(),
        }
    }
}

impl RegisterState {
    pub fn ah(&self) -> u8 { (self.ax >> 8) as u8 }
    pub fn al(&self) -> u8 { self.ax as u8 }
    pub fn bh(&self) -> u8 { (self.bx >> 8) as u8 }
    pub fn bl(&self) -> u8 { self.bx as u8 }
    pub fn ch(&self) -> u8 { (self.cx >> 8) as u8 }
    pub fn cl(&self) -> u8 { self.cx as u8 }
    pub fn dh(&self) -> u8 { (self.dx >> 8) as u8 }
    pub fn dl(&self) -> u8 { self.dx as u8 }

    /// Carry (bit 0).
    pub fn cf(&self) -> bool { self.flags & 0x0001 != 0 }
    /// Parity (bit 2).
    pub fn pf(&self) -> bool { self.flags & 0x0004 != 0 }
    /// Auxiliary carry (bit 4).
    pub fn af(&self) -> bool { self.flags & 0x0010 != 0 }
    /// Zero (bit 6).
    pub fn zf(&self) -> bool { self.flags & 0x0040 != 0 }
    /// Sign (bit 7).
    pub fn sf(&self) -> bool { self.flags & 0x0080 != 0 }
    /// Trap (bit 8).
    pub fn tf(&self) -> bool { self.flags & 0x0100 != 0 }
    /// Interrupt enable (bit 9).
    pub fn if_flag(&self) -> bool { self.flags & 0x0200 != 0 }
    /// Direction (bit 10).
    pub fn df(&self) -> bool { self.flags & 0x0400 != 0 }
    /// Overflow (bit 11).
    pub fn of(&self) -> bool { self.flags & 0x0800 != 0 }
}

/// A block of memory read from the debuggee.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MemoryView {
    pub segment: u16,
    pub offset: u16,
    pub bytes: Vec<u8>,
    /// Flat address on 32/64-bit targets; `None` when the view is `segment:offset`.
    pub address: Option<u64>,
}

impl MemoryView {
    pub fn segmented(segment: u16, offset: u16, bytes: Vec<u8>) -> Self {
        Self { segment, offset, bytes, address: None }
    }

    pub fn flat(address: u64, bytes: Vec<u8>) -> Self {
        Self { segment: 0, offset: 0, bytes, address: Some(address) }
    }

    pub fn is_flat(&self) -> bool {
        self.address.is_some()
    }

    /// Real-mode linear address: `segment * 16 + offset`.
    pub fn linear_address(&self) -> u32 {
        ((self.segment as u32) << 4) + self.offset as u32
    }
}

/// One word on the 16-bit stack.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StackFrame {
    pub offset_from_sp: i32,
    pub segment: u16,
    pub offset: u16,
    pub value: u16,
}

/// One entry of the call stack. `line` is 0 when unknown.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CallFrame {
    pub level: u32,
    pub address: String,
    pub function: String,
    pub file: String,
    pub line: u32,
}

impl CallFrame {
    /// A blank function name becomes `??`.
    pub fn new(level: u32, address: &str, function: &str, file: &str, line: u32) -> Self {
        let function = if function.trim().is_empty() { "??" } else { function };
        Self { level, address: address.into(), function: function.into(), file: file.into(), line }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DisasmLine {
    pub location: String,
    pub bytes: String,
    pub text: String,
    pub current: bool,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn breakpoint_normalizes_its_path() {
        let breakpoint = Breakpoint::new(" \\src\\main.asm ", 4, true).unwrap();
        assert_eq!(breakpoint.path(), "src/main.asm");
        assert!(Breakpoint::new("src/main.asm", 0, true).is_err());
    }

    #[test]
    fn register_state_splits_bytes_and_flags() {
        let registers = RegisterState { ax: 0x12FE, flags: 0x0041, ..RegisterState::default() };
        assert_eq!((registers.ah(), registers.al()), (0x12, 0xFE));
        assert!(registers.cf() && registers.zf() && !registers.sf());
        assert!(RegisterState::default().if_flag());
    }

    #[test]
    fn segmented_view_has_a_linear_address() {
        assert_eq!(MemoryView::segmented(0x1234, 0x0010, vec![]).linear_address(), 0x12350);
    }
}
