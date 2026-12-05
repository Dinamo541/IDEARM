//! Values a debug session exchanges with the rest of the IDE.

use std::collections::BTreeSet;
use std::fmt;
use std::path::PathBuf;
use std::sync::Arc;

use crate::DomainError;
use crate::diagnostic::Diagnostic;
use crate::execution::ExitInfo;
use crate::model::ToolInstallation;
use crate::port::DebugSession;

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
        Self {
            enabled,
            ..self.clone()
        }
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
    /// Upper-case register names with their values, in the order the debugger reports them.
    pub extended: Vec<(String, u64)>,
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
            extended: Vec::new(),
        }
    }
}

impl RegisterState {
    pub fn ah(&self) -> u8 {
        (self.ax >> 8) as u8
    }
    pub fn al(&self) -> u8 {
        self.ax as u8
    }
    pub fn bh(&self) -> u8 {
        (self.bx >> 8) as u8
    }
    pub fn bl(&self) -> u8 {
        self.bx as u8
    }
    pub fn ch(&self) -> u8 {
        (self.cx >> 8) as u8
    }
    pub fn cl(&self) -> u8 {
        self.cx as u8
    }
    pub fn dh(&self) -> u8 {
        (self.dx >> 8) as u8
    }
    pub fn dl(&self) -> u8 {
        self.dx as u8
    }

    /// Carry (bit 0).
    pub fn cf(&self) -> bool {
        self.flags & 0x0001 != 0
    }
    /// Parity (bit 2).
    pub fn pf(&self) -> bool {
        self.flags & 0x0004 != 0
    }
    /// Auxiliary carry (bit 4).
    pub fn af(&self) -> bool {
        self.flags & 0x0010 != 0
    }
    /// Zero (bit 6).
    pub fn zf(&self) -> bool {
        self.flags & 0x0040 != 0
    }
    /// Sign (bit 7).
    pub fn sf(&self) -> bool {
        self.flags & 0x0080 != 0
    }
    /// Trap (bit 8).
    pub fn tf(&self) -> bool {
        self.flags & 0x0100 != 0
    }
    /// Interrupt enable (bit 9).
    pub fn if_flag(&self) -> bool {
        self.flags & 0x0200 != 0
    }
    /// Direction (bit 10).
    pub fn df(&self) -> bool {
        self.flags & 0x0400 != 0
    }
    /// Overflow (bit 11).
    pub fn of(&self) -> bool {
        self.flags & 0x0800 != 0
    }

    /// What a real-mode DOS program typically starts with: IF set and the stack at the top of its segment.
    pub fn initial_dos_state() -> Self {
        Self {
            sp: 0xFFFE,
            ip: 0x0100,
            cs: 0x0710,
            ds: 0x0710,
            es: 0x0710,
            ss: 0x0710,
            ..Self::default()
        }
    }

    /// The registers of a 32/64-bit program as its debugger names them (`RAX`,
    /// `EAX`, ...), in the order given. The 16-bit fields hold the low word of each.
    /// A name given twice keeps its first position and its last value.
    pub fn from_extended(registers: impl IntoIterator<Item = (String, u64)>) -> Self {
        let mut extended: Vec<(String, u64)> = Vec::new();
        for (name, value) in registers {
            match extended.iter_mut().find(|(known, _)| *known == name) {
                Some(entry) => entry.1 = value,
                None => extended.push((name, value)),
            }
        }
        let low_word = |names: &[&str], fallback: u16| {
            names
                .iter()
                .find_map(|name| lookup(&extended, name))
                .map_or(fallback, |value| value as u16)
        };
        Self {
            ax: low_word(&["RAX", "EAX", "AX"], 0),
            bx: low_word(&["RBX", "EBX", "BX"], 0),
            cx: low_word(&["RCX", "ECX", "CX"], 0),
            dx: low_word(&["RDX", "EDX", "DX"], 0),
            si: low_word(&["RSI", "ESI", "SI"], 0),
            di: low_word(&["RDI", "EDI", "DI"], 0),
            bp: low_word(&["RBP", "EBP", "BP"], 0),
            sp: low_word(&["RSP", "ESP", "SP"], 0),
            ip: low_word(&["RIP", "EIP", "IP"], 0),
            cs: low_word(&["CS"], 0),
            ds: low_word(&["DS"], 0),
            es: low_word(&["ES"], 0),
            ss: low_word(&["SS"], 0),
            flags: low_word(&["RFLAGS", "EFLAGS", "FLAGS"], 0x0202),
            extended,
        }
    }

    /// An extended register by name, in any letter case.
    pub fn extended_value(&self, name: &str) -> Option<u64> {
        lookup(&self.extended, &name.to_uppercase())
    }

    /// Whether a register (`AX`, `IP`, `RAX`) or flag (`CF`, `ZF`) differs from
    /// the previous stop. Unknown names never count as changed.
    pub fn is_changed(&self, name: &str, previous: &RegisterState) -> bool {
        let upper = name.to_uppercase();
        let (now, before) = (lookup(&self.extended, &upper), lookup(&previous.extended, &upper));
        if now.is_some() || before.is_some() {
            return now != before;
        }
        match upper.as_str() {
            "AX" => self.ax != previous.ax,
            "BX" => self.bx != previous.bx,
            "CX" => self.cx != previous.cx,
            "DX" => self.dx != previous.dx,
            "SI" => self.si != previous.si,
            "DI" => self.di != previous.di,
            "BP" => self.bp != previous.bp,
            "SP" => self.sp != previous.sp,
            "IP" => self.ip != previous.ip,
            "CS" => self.cs != previous.cs,
            "DS" => self.ds != previous.ds,
            "ES" => self.es != previous.es,
            "SS" => self.ss != previous.ss,
            "FLAGS" => self.flags != previous.flags,
            "CF" => self.cf() != previous.cf(),
            "ZF" => self.zf() != previous.zf(),
            "SF" => self.sf() != previous.sf(),
            "OF" => self.of() != previous.of(),
            "PF" => self.pf() != previous.pf(),
            "AF" => self.af() != previous.af(),
            "IF" => self.if_flag() != previous.if_flag(),
            "DF" => self.df() != previous.df(),
            "TF" => self.tf() != previous.tf(),
            _ => false,
        }
    }

    /// Every register and flag name that differs from the previous stop.
    pub fn changed_registers(&self, previous: &RegisterState) -> BTreeSet<String> {
        const NAMES: [&str; 23] = [
            "AX", "BX", "CX", "DX", "SI", "DI", "BP", "SP", "IP", "CS", "DS", "ES", "SS", "FLAGS", "CF", "ZF", "SF",
            "OF", "PF", "AF", "IF", "DF", "TF",
        ];
        NAMES
            .iter()
            .copied()
            .chain(self.extended.iter().map(|(name, _)| name.as_str()))
            .chain(previous.extended.iter().map(|(name, _)| name.as_str()))
            .filter(|name| self.is_changed(name, previous))
            .map(str::to_string)
            .collect()
    }
}

fn lookup(extended: &[(String, u64)], name: &str) -> Option<u64> {
    extended
        .iter()
        .find(|(known, _)| known == name)
        .map(|(_, value)| *value)
}

/// How a debug session addresses the memory of its program.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum MemoryAddressing {
    /// `segment:offset`, as a 16-bit real-mode program does.
    Segmented,
    /// One flat address, as a 32/64-bit program does.
    Flat,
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
        Self {
            segment,
            offset,
            bytes,
            address: None,
        }
    }

    pub fn flat(address: u64, bytes: Vec<u8>) -> Self {
        Self {
            segment: 0,
            offset: 0,
            bytes,
            address: Some(address),
        }
    }

    pub fn is_flat(&self) -> bool {
        self.address.is_some()
    }

    /// Real-mode linear address: `segment * 16 + offset`.
    pub fn linear_address(&self) -> u32 {
        ((self.segment as u32) << 4) + self.offset as u32
    }

    pub fn len(&self) -> usize {
        self.bytes.len()
    }

    pub fn is_empty(&self) -> bool {
        self.bytes.is_empty()
    }

    /// One 16-byte row as hexadecimal pairs, with a wider gap after the eighth;
    /// a short last row is padded so the columns stay aligned. Empty past the end.
    pub fn format_hex_row(&self, row_index: usize) -> String {
        let row = self.row(row_index);
        if row.is_empty() {
            return String::new();
        }
        let mut text = String::new();
        for column in 0..16 {
            match row.get(column) {
                Some(byte) => text.push_str(&format!("{byte:02X}")),
                None => text.push_str("  "),
            }
            if column < 15 {
                text.push_str(if column == 7 { "  " } else { " " });
            }
        }
        text
    }

    /// One 16-byte row as printable ASCII, with dots for everything else.
    pub fn format_ascii_row(&self, row_index: usize) -> String {
        self.row(row_index)
            .iter()
            .map(|&byte| if (32..=126).contains(&byte) { byte as char } else { '.' })
            .collect()
    }

    /// The whole view as `address  hex  |ascii|` lines.
    pub fn to_hex_dump(&self) -> String {
        let mut dump = String::new();
        for row in 0..self.bytes.len().div_ceil(16) {
            let hex = self.format_hex_row(row);
            let ascii = self.format_ascii_row(row);
            let location = match self.address {
                // 32-bit programs read better with 8 digits; a 64-bit address needs all 16.
                Some(address) if address.saturating_add(self.bytes.len() as u64) > 0xFFFF_FFFF => {
                    format!("{:016X}", address.wrapping_add(row as u64 * 16))
                }
                Some(address) => format!("{:08X}", address + row as u64 * 16),
                None => format!(
                    "{:04X}:{:04X}",
                    self.segment,
                    self.offset.wrapping_add((row * 16) as u16)
                ),
            };
            dump.push_str(&format!("{location}  {hex:<48}  |{ascii}|\n"));
        }
        dump
    }

    fn row(&self, row_index: usize) -> &[u8] {
        let start = row_index.saturating_mul(16).min(self.bytes.len());
        &self.bytes[start..(start + 16).min(self.bytes.len())]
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
    /// What a frame is called when the debugger has no name for it.
    pub const UNKNOWN_FUNCTION: &str = "??";

    /// A blank function name becomes `??`.
    pub fn new(level: u32, address: &str, function: &str, file: &str, line: u32) -> Self {
        let function = if function.trim().is_empty() {
            Self::UNKNOWN_FUNCTION
        } else {
            function
        };
        Self {
            level,
            address: address.into(),
            function: function.into(),
            file: file.into(),
            line,
        }
    }

    /// The frame as one line, e.g. `#0 0x00401000 in main at src/main.asm:12`.
    pub fn to_display_string(&self) -> String {
        let mut text = format!("#{}", self.level);
        if !self.address.is_empty() {
            text.push_str(&format!(" {}", self.address));
        }
        text.push_str(&format!(" in {}", self.function));
        if !self.file.is_empty() {
            text.push_str(&format!(" at {}", self.file));
            if self.line > 0 {
                text.push_str(&format!(":{}", self.line));
            }
        }
        text
    }
}

/// One disassembled instruction, as the debugger's disassembly panel shows it.
///
/// `location` is already written the way the target addresses memory
/// (`1000:0003` for a real-mode DOS program, a flat hexadecimal address for a
/// 32/64-bit one) because only the backend knows which it is. `bytes` is the
/// machine code as space-separated hexadecimal pairs, and `current` marks the
/// instruction the program is about to run.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DisasmLine {
    pub location: String,
    pub bytes: String,
    pub text: String,
    pub current: bool,
}

impl DisasmLine {
    /// The row as one line, for a list that shows plain text.
    pub fn to_display_string(&self) -> String {
        format!("{}  {:<14} {}", self.location, self.bytes, self.text)
    }
}

/// Lifecycle and execution events emitted during a debug session.
#[derive(Clone)]
pub enum DebugEvent {
    Started {
        project_root: PathBuf,
        debugger: String,
    },
    Paused {
        file: String,
        line: u32,
        registers: RegisterState,
    },
    Resumed,
    Output(String),
    Stopped,
    Exited(ExitInfo),
    /// The session is up; the user interface drives it through this handle.
    SessionAttached(Arc<dyn DebugSession>),
    /// The program is reading the keyboard and nothing is typed yet; see `DebugSession::send_input`.
    WaitingForInput,
    /// Something the program did that the debugger explains, such as a division by
    /// zero or an instruction the emulator does not implement. The code and
    /// arguments let the user interface show it in its language.
    Problem(Diagnostic),
}

impl DebugEvent {
    /// Whether this event ends the session; exactly one such event reaches the user interface.
    pub fn is_terminal(&self) -> bool {
        matches!(self, DebugEvent::Exited(_) | DebugEvent::Stopped)
    }
}

impl fmt::Debug for DebugEvent {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            DebugEvent::Started { project_root, debugger } => f
                .debug_struct("Started")
                .field("project_root", project_root)
                .field("debugger", debugger)
                .finish(),
            DebugEvent::Paused { file, line, registers } => f
                .debug_struct("Paused")
                .field("file", file)
                .field("line", line)
                .field("registers", registers)
                .finish(),
            DebugEvent::Resumed => f.write_str("Resumed"),
            DebugEvent::Output(text) => f.debug_tuple("Output").field(text).finish(),
            DebugEvent::Stopped => f.write_str("Stopped"),
            DebugEvent::Exited(exit) => f.debug_tuple("Exited").field(exit).finish(),
            DebugEvent::SessionAttached(_) => f.write_str("SessionAttached"),
            DebugEvent::WaitingForInput => f.write_str("WaitingForInput"),
            DebugEvent::Problem(diagnostic) => f.debug_tuple("Problem").field(diagnostic).finish(),
        }
    }
}

/// The DOS debugger that reads the debug information a toolchain emits, for
/// projects that debug in a DOSBox window instead of the built-in emulator.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ExternalDebugger {
    /// What `DebugLaunchSpec::debugger_kind` carries, such as `td` or `cv`.
    pub kind: &'static str,
    /// The registry roles that may hold it, in the order they are tried.
    pub tool_ids: &'static [&'static str],
    /// How the user knows it, such as "Turbo Debugger".
    pub name: &'static str,
    /// Its program file, such as `TD.EXE`.
    pub executable: &'static str,
    /// The assembler it belongs to, such as "TASM".
    pub assembler: &'static str,
}

/// What a debug environment needs to launch an interactive or emulated session.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DebugLaunchSpec {
    pub executable: PathBuf,
    pub project_root: PathBuf,
    pub resources: Vec<PathBuf>,
    pub args: Vec<String>,
    pub environment_installation: ToolInstallation,
    pub debugger_installation: ToolInstallation,
    pub breakpoints: Vec<Breakpoint>,
    pub staging_directory: PathBuf,
    /// Which debugger drives the session: `gdb`, `emu8086`, `td` or `cv`.
    pub debugger_kind: String,
    /// Each assembled source (project-relative, as in `idearm.toml`) with the
    /// listing the build produced for it, entry source first; an emulator maps
    /// addresses to source lines with them.
    pub listings: Vec<(String, PathBuf)>,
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
        let registers = RegisterState {
            ax: 0x12FE,
            flags: 0x0041,
            ..RegisterState::default()
        };
        assert_eq!((registers.ah(), registers.al()), (0x12, 0xFE));
        assert!(registers.cf() && registers.zf() && !registers.sf());
        assert!(RegisterState::default().if_flag());
    }

    #[test]
    fn segmented_view_has_a_linear_address() {
        assert_eq!(MemoryView::segmented(0x1234, 0x0010, vec![]).linear_address(), 0x12350);
    }

    #[test]
    fn breakpoint_trims_and_drops_one_leading_slash() {
        let breakpoint = Breakpoint::new("/src/lib/UTILS.ASM ", 25, true).unwrap();
        assert_eq!(breakpoint.path(), "src/lib/UTILS.ASM");
        assert_eq!(breakpoint.line(), 25);
        assert!(breakpoint.enabled);
    }

    #[test]
    fn with_enabled_creates_an_updated_copy() {
        let breakpoint = Breakpoint::new("src/MAIN.ASM", 42, true).unwrap();
        let disabled = breakpoint.with_enabled(false);
        assert!(!disabled.enabled);
        assert_eq!(
            (disabled.path(), disabled.line()),
            (breakpoint.path(), breakpoint.line())
        );
    }

    #[test]
    fn call_frame_formats_a_display_string_with_full_details() {
        let frame = CallFrame::new(0, "0x00401000", "main", "src/main.asm", 15);
        assert_eq!(frame.to_display_string(), "#0 0x00401000 in main at src/main.asm:15");
    }

    #[test]
    fn call_frame_handles_empty_fields() {
        let frame = CallFrame::new(1, "", "", "", 0);
        assert_eq!(frame.function, "??");
        assert_eq!(frame.to_display_string(), "#1 in ??");
    }

    #[test]
    fn call_frame_formats_without_a_line_number() {
        let frame = CallFrame::new(2, "0x7FF61234", "printf", "libc.so", 0);
        assert_eq!(frame.to_display_string(), "#2 0x7FF61234 in printf at libc.so");
    }

    #[test]
    fn disassembly_line_pads_the_machine_code_column() {
        let line = DisasmLine {
            location: "1000:0003".into(),
            bytes: "B4 09".into(),
            text: "mov ah, 09h".into(),
            current: true,
        };
        assert_eq!(line.to_display_string(), "1000:0003  B4 09          mov ah, 09h");
    }

    #[test]
    fn calculates_linear_20_bit_addresses() {
        assert_eq!(
            MemoryView::segmented(0x0710, 0x0020, vec![0; 16]).linear_address(),
            0x07120
        );
        assert_eq!(
            MemoryView::segmented(0xF000, 0xFFF0, vec![0; 16]).linear_address(),
            0xFFFF0
        );
    }

    #[test]
    fn formats_hex_and_ascii_rows() {
        let view = MemoryView::segmented(0x1000, 0x0000, b"Hello, World!\r\n$".to_vec());
        assert_eq!(view.len(), 16);
        assert_eq!(
            view.format_hex_row(0),
            "48 65 6C 6C 6F 2C 20 57  6F 72 6C 64 21 0D 0A 24"
        );
        // Printable ASCII keeps its characters; 0x0D and 0x0A become dots.
        assert_eq!(view.format_ascii_row(0), "Hello, World!..$");
        assert_eq!(view.format_hex_row(1), "");
    }

    #[test]
    fn a_short_last_row_keeps_the_columns_aligned() {
        let view = MemoryView::segmented(0x1000, 0xFFF0, vec![0x41; 18]);
        assert_eq!(view.format_hex_row(1).len(), 48);
        assert!(view.format_hex_row(1).starts_with("41 41   "));
        let dump = view.to_hex_dump();
        assert!(dump.starts_with("1000:FFF0  41 41"), "{dump}");
        assert!(
            dump.contains("\n1000:0000  41 41 "),
            "the offset wraps inside the segment: {dump}"
        );
        assert!(dump.ends_with("  |AA|\n"), "{dump}");
    }

    #[test]
    fn a_flat_view_shows_the_programs_own_addresses() {
        let dump32 = MemoryView::flat(0x0040_3000, vec![0; 20]).to_hex_dump();
        assert!(dump32.starts_with("00403000  "), "{dump32}");
        assert!(dump32.contains("\n00403010  "), "{dump32}");

        let dump64 = MemoryView::flat(0x7FF6_1234_5000, vec![0; 20]).to_hex_dump();
        assert!(dump64.starts_with("00007FF612345000  "), "{dump64}");

        assert!(MemoryView::flat(0, vec![0; 20]).is_flat());
        assert!(!MemoryView::segmented(0x0710, 0, vec![0; 20]).is_flat());
    }

    #[test]
    fn extracts_high_and_low_bytes() {
        let state = RegisterState {
            ax: 0x1234,
            bx: 0x5678,
            cx: 0x9ABC,
            dx: 0xDEF0,
            ..RegisterState::default()
        };
        assert_eq!((state.ah(), state.al()), (0x12, 0x34));
        assert_eq!((state.bh(), state.bl()), (0x56, 0x78));
        assert_eq!((state.ch(), state.cl()), (0x9A, 0xBC));
        assert_eq!((state.dh(), state.dl()), (0xDE, 0xF0));
    }

    #[test]
    fn extracts_condition_code_flags() {
        let all = RegisterState {
            flags: 0x0FD5,
            ..RegisterState::default()
        };
        let flags = |state: &RegisterState| {
            [
                state.cf(),
                state.pf(),
                state.af(),
                state.zf(),
                state.sf(),
                state.tf(),
                state.if_flag(),
                state.df(),
                state.of(),
            ]
        };
        assert_eq!(flags(&all), [true; 9]);
        assert_eq!(
            flags(&RegisterState {
                flags: 0,
                ..RegisterState::default()
            }),
            [false; 9]
        );
    }

    #[test]
    fn initial_dos_state_provides_standard_values() {
        let initial = RegisterState::initial_dos_state();
        assert_eq!((initial.ip, initial.cs, initial.sp), (0x0100, 0x0710, 0xFFFE));
        assert!(initial.if_flag());
    }

    #[test]
    fn detects_changed_registers_and_flags() {
        let before = RegisterState {
            ax: 0x1000,
            bx: 0x2000,
            ip: 0x100,
            flags: 0x0202,
            ..RegisterState::default()
        };
        // AX, IP, CF and ZF changed.
        let after = RegisterState {
            ax: 0x1001,
            bx: 0x2000,
            ip: 0x102,
            flags: 0x0243,
            ..RegisterState::default()
        };
        assert!(after.is_changed("AX", &before));
        assert!(!after.is_changed("BX", &before));
        assert!(after.is_changed("ip", &before));
        assert!(after.is_changed("CF", &before));
        assert!(after.is_changed("ZF", &before));
        assert!(!after.is_changed("OF", &before));

        let changed = after.changed_registers(&before);
        assert_eq!(
            changed.into_iter().collect::<Vec<_>>(),
            ["AX", "CF", "FLAGS", "IP", "ZF"]
        );
    }

    #[test]
    fn supports_extended_64_bit_registers() {
        let with = |rax: u64| RegisterState {
            extended: vec![("RAX".to_string(), rax), ("RBX".to_string(), 0x100)],
            ..RegisterState::default()
        };
        let before = with(0x1122_3344_5566_7788);
        let after = with(0x99AA_BBCC_DDEE_FF00);
        assert_eq!(before.extended_value("rax"), Some(0x1122_3344_5566_7788));
        assert_eq!(before.extended_value("RBX"), Some(0x100));
        assert_eq!(before.extended_value("RCX"), None);
        assert!(after.is_changed("RAX", &before));
        assert!(!after.is_changed("RBX", &before));
        assert_eq!(
            after.changed_registers(&before).into_iter().collect::<Vec<_>>(),
            ["RAX"]
        );
    }

    #[test]
    fn builds_from_an_extended_map() {
        let state = RegisterState::from_extended([
            ("RAX".to_string(), 0x1122_3344_5566_7788),
            ("RBX".to_string(), 0x2233_4455_6677_8899),
            ("RIP".to_string(), 0x0040_1050),
            // ZF and PF set.
            ("RFLAGS".to_string(), 0x0246),
        ]);
        assert_eq!((state.ax, state.bx, state.ip), (0x7788, 0x8899, 0x1050));
        assert_eq!(state.extended_value("RAX"), Some(0x1122_3344_5566_7788));
        assert_eq!(state.extended_value("RIP"), Some(0x0040_1050));
        assert!(state.zf() && state.pf() && !state.cf());
        assert_eq!(RegisterState::from_extended([]), RegisterState::default());
    }

    #[test]
    fn extended_registers_keep_the_order_the_debugger_reports() {
        let reported = ["RSP", "RAX", "RIP", "RBX"];
        let state =
            RegisterState::from_extended(reported.iter().zip(1..).map(|(name, value)| (name.to_string(), value)));
        assert_eq!(
            state.extended.iter().map(|(name, _)| name.as_str()).collect::<Vec<_>>(),
            reported
        );

        // A register reported again keeps its place and takes the new value.
        let again =
            RegisterState::from_extended([("RBX".to_string(), 1), ("RAX".to_string(), 2), ("RBX".to_string(), 3)]);
        assert_eq!(again.extended, [("RBX".to_string(), 3), ("RAX".to_string(), 2)]);
    }

    #[test]
    fn a_sorted_map_is_still_accepted() {
        let map = std::collections::BTreeMap::from([("RBX".to_string(), 2), ("RAX".to_string(), 1)]);
        assert_eq!(
            RegisterState::from_extended(map).extended,
            [("RAX".to_string(), 1), ("RBX".to_string(), 2)]
        );
    }

    #[test]
    fn only_exited_and_stopped_end_a_session() {
        assert!(DebugEvent::Stopped.is_terminal());
        assert!(DebugEvent::Exited(ExitInfo::success(std::time::Duration::ZERO)).is_terminal());
        assert!(!DebugEvent::Resumed.is_terminal());
        assert!(!DebugEvent::Output("text".into()).is_terminal());
    }
}
