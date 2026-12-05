//! Turns 8086 machine code back into readable instructions, for the debugger's disassembly panel.
//!
//! It decodes text only and never touches the CPU: [`crate::modrm`] computes an effective
//! address from live registers, which is what execution needs and what disassembly must not
//! depend on, so the addressing modes are written out here instead.
//!
//! The instruction set is the one [`crate::cpu::Cpu8086`] executes. An opcode it does not know
//! is reported as `DB xx`, one byte long, so the panel keeps its place instead of losing the
//! rest of the listing.

use crate::memory::RealModeMemory;

/// One decoded instruction: how long it is, and how it reads.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Instruction {
    pub length: usize,
    pub text: String,
}

const REG8: [&str; 8] = ["AL", "CL", "DL", "BL", "AH", "CH", "DH", "BH"];
const REG16: [&str; 8] = ["AX", "CX", "DX", "BX", "SP", "BP", "SI", "DI"];
const SREG: [&str; 4] = ["ES", "CS", "SS", "DS"];
/// The base of a memory operand for mod 0, 1 and 2, in rm order.
const RM_BASE: [&str; 8] = ["BX+SI", "BX+DI", "BP+SI", "BP+DI", "SI", "DI", "BP", "BX"];
const ALU: [&str; 8] = ["ADD", "OR", "ADC", "SBB", "AND", "SUB", "XOR", "CMP"];
const SHIFT: [&str; 8] = ["ROL", "ROR", "RCL", "RCR", "SHL", "SHR", "SHL", "SAR"];
const CONDITION: [&str; 16] = [
    "JO", "JNO", "JB", "JNB", "JZ", "JNZ", "JBE", "JA", "JS", "JNS", "JP", "JNP", "JL", "JGE", "JLE", "JG",
];

/// The most prefix bytes read in front of one instruction; x86 instructions are at most 15
/// bytes long.
const MAX_PREFIX_BYTES: usize = 14;

/// Decodes the instruction that begins at `start` in a block of machine code. Bytes past the
/// end of the block read as zero.
pub fn decode(code: &[u8], start: usize) -> Instruction {
    Decoder::new(&|index| code.get(index).copied().unwrap_or(0), start).run()
}

/// Decodes the instruction at `segment:offset` in real-mode memory.
pub fn decode_at(memory: &RealModeMemory, segment: u16, offset: u16) -> Instruction {
    Decoder::new(&|index| memory.read8(segment, index as u16), offset.into()).run()
}

/// Reads the bytes of one instruction; the cursor keeps the length honest.
struct Decoder<'a> {
    source: &'a dyn Fn(usize) -> u8,
    start: usize,
    cursor: usize,
    segment_prefix: &'static str,
}

impl<'a> Decoder<'a> {
    fn new(source: &'a dyn Fn(usize) -> u8, start: usize) -> Self {
        Self {
            source,
            start,
            cursor: start,
            segment_prefix: "",
        }
    }

    fn next(&mut self) -> u8 {
        let byte = (self.source)(self.cursor);
        self.cursor += 1;
        byte
    }

    fn next_word(&mut self) -> u16 {
        let low = self.next();
        let high = self.next();
        u16::from_le_bytes([low, high])
    }

    fn run(mut self) -> Instruction {
        let text = self.instruction();
        Instruction {
            length: (self.cursor - self.start).max(1),
            text,
        }
    }

    fn instruction(&mut self) -> String {
        if self.cursor - self.start >= MAX_PREFIX_BYTES {
            // Memory full of prefix bytes (uninitialised data, say) would recurse once per byte;
            // the run of prefixes is shown as data instead.
            return format!("DB {} ; prefixes only", hex8((self.source)(self.start)));
        }
        let opcode = self.next();

        // Prefixes. A segment override belongs to the memory operand that follows; the repeat
        // and lock prefixes read as a word of their own in front of the instruction.
        match opcode {
            0x26 => return self.with_segment("ES:"),
            0x2E => return self.with_segment("CS:"),
            0x36 => return self.with_segment("SS:"),
            0x3E => return self.with_segment("DS:"),
            0xF0 => return format!("LOCK {}", self.instruction()),
            0xF2 => return format!("REPNE {}", self.instruction()),
            0xF3 => return format!("REP {}", self.instruction()),
            _ => {}
        }

        let low = usize::from(opcode & 7);
        match opcode {
            // The eight arithmetic and logic operations share one block of opcodes, in the same
            // six forms each.
            0x00..=0x3F if low < 6 => {
                let mnemonic = ALU[usize::from((opcode >> 3) & 7)];
                match low {
                    0 => self.modrm(mnemonic, false, true),
                    1 => self.modrm(mnemonic, true, true),
                    2 => self.modrm(mnemonic, false, false),
                    3 => self.modrm(mnemonic, true, false),
                    4 => format!("{mnemonic} AL, {}", hex8(self.next())),
                    _ => format!("{mnemonic} AX, {}", hex16(self.next_word())),
                }
            }

            0x40..=0x47 => format!("INC {}", REG16[low]),
            0x48..=0x4F => format!("DEC {}", REG16[low]),
            0x50..=0x57 => format!("PUSH {}", REG16[low]),
            0x58..=0x5F => format!("POP {}", REG16[low]),
            0x70..=0x7F => {
                let displacement = self.next();
                format!(
                    "{} {}",
                    CONDITION[usize::from(opcode - 0x70)],
                    self.short_label(displacement)
                )
            }
            0x91..=0x97 => format!("XCHG AX, {}", REG16[low]),
            0xB0..=0xB7 => format!("MOV {}, {}", REG8[low], hex8(self.next())),
            0xB8..=0xBF => format!("MOV {}, {}", REG16[low], hex16(self.next_word())),

            0x06 => "PUSH ES".into(),
            0x07 => "POP ES".into(),
            0x0E => "PUSH CS".into(),
            0x0F => "POP CS".into(),
            0x16 => "PUSH SS".into(),
            0x17 => "POP SS".into(),
            0x1E => "PUSH DS".into(),
            0x1F => "POP DS".into(),
            0x27 => "DAA".into(),
            0x2F => "DAS".into(),
            0x37 => "AAA".into(),
            0x3F => "AAS".into(),

            // Group 1: an arithmetic or logic operation against an immediate value.
            0x80..=0x83 => self.group1(opcode),

            0x84 => self.modrm("TEST", false, true),
            0x85 => self.modrm("TEST", true, true),
            0x86 => self.modrm("XCHG", false, true),
            0x87 => self.modrm("XCHG", true, true),
            0x88 => self.modrm("MOV", false, true),
            0x89 => self.modrm("MOV", true, true),
            0x8A => self.modrm("MOV", false, false),
            0x8B => self.modrm("MOV", true, false),
            0x8C => self.segment_move(false),
            0x8D => self.modrm("LEA", true, false),
            0x8E => self.segment_move(true),
            0x8F => self.unary("POP", true),

            0x90 => "NOP".into(),
            0x98 => "CBW".into(),
            0x99 => "CWD".into(),
            0x9A => self.far_target("CALL"),
            0x9B => "WAIT".into(),
            0x9C => "PUSHF".into(),
            0x9D => "POPF".into(),
            0x9E => "SAHF".into(),
            0x9F => "LAHF".into(),

            0xA0 => format!("MOV AL, {}", self.direct_memory()),
            0xA1 => format!("MOV AX, {}", self.direct_memory()),
            0xA2 => format!("MOV {}, AL", self.direct_memory()),
            0xA3 => format!("MOV {}, AX", self.direct_memory()),
            0xA4 => "MOVSB".into(),
            0xA5 => "MOVSW".into(),
            0xA6 => "CMPSB".into(),
            0xA7 => "CMPSW".into(),
            0xA8 => format!("TEST AL, {}", hex8(self.next())),
            0xA9 => format!("TEST AX, {}", hex16(self.next_word())),
            0xAA => "STOSB".into(),
            0xAB => "STOSW".into(),
            0xAC => "LODSB".into(),
            0xAD => "LODSW".into(),
            0xAE => "SCASB".into(),
            0xAF => "SCASW".into(),

            0xC2 => format!("RET {}", hex16(self.next_word())),
            0xC3 => "RET".into(),
            0xC4 => self.modrm("LES", true, false),
            0xC5 => self.modrm("LDS", true, false),
            0xC6 => self.immediate_to_memory(false),
            0xC7 => self.immediate_to_memory(true),
            0xCA => format!("RETF {}", hex16(self.next_word())),
            0xCB => "RETF".into(),
            0xCC => "INT 3".into(),
            0xCD => format!("INT {}", hex8(self.next())),
            0xCE => "INTO".into(),
            0xCF => "IRET".into(),

            0xD0 => self.shift(false, "1"),
            0xD1 => self.shift(true, "1"),
            0xD2 => self.shift(false, "CL"),
            0xD3 => self.shift(true, "CL"),
            0xD4 => "AAM".into(),
            0xD5 => "AAD".into(),
            0xD7 => "XLAT".into(),

            0xE0..=0xE3 | 0xEB => {
                let mnemonic = match opcode {
                    0xE0 => "LOOPNZ",
                    0xE1 => "LOOPZ",
                    0xE2 => "LOOP",
                    0xE3 => "JCXZ",
                    _ => "JMP",
                };
                let displacement = self.next();
                format!("{mnemonic} {}", self.short_label(displacement))
            }
            0xE4 => format!("IN AL, {}", hex8(self.next())),
            0xE5 => format!("IN AX, {}", hex8(self.next())),
            0xE6 => format!("OUT {}, AL", hex8(self.next())),
            0xE7 => format!("OUT {}, AX", hex8(self.next())),
            0xE8 | 0xE9 => {
                let mnemonic = if opcode == 0xE8 { "CALL" } else { "JMP" };
                let displacement = self.next_word();
                format!("{mnemonic} {}", self.near_label(displacement))
            }
            0xEA => self.far_target("JMP"),
            0xEC => "IN AL, DX".into(),
            0xED => "IN AX, DX".into(),
            0xEE => "OUT DX, AL".into(),
            0xEF => "OUT DX, AX".into(),

            0xF4 => "HLT".into(),
            0xF5 => "CMC".into(),
            0xF6 => self.group3(false),
            0xF7 => self.group3(true),
            0xF8 => "CLC".into(),
            0xF9 => "STC".into(),
            0xFA => "CLI".into(),
            0xFB => "STI".into(),
            0xFC => "CLD".into(),
            0xFD => "STD".into(),
            0xFE => self.inc_dec(),
            0xFF => self.group5(),

            // Not an instruction this CPU knows: one byte of data, so the next line still lines up.
            _ => format!("DB {}", hex8(opcode)),
        }
    }

    fn with_segment(&mut self, prefix: &'static str) -> String {
        self.segment_prefix = prefix;
        self.instruction()
    }

    /// An instruction with a ModR/M byte: `wide` picks 16-bit operands, `to_rm` the direction.
    fn modrm(&mut self, mnemonic: &str, wide: bool, to_rm: bool) -> String {
        let modrm = self.next();
        let register = register(usize::from((modrm >> 3) & 7), wide);
        let rm = self.rm_operand(modrm, wide);
        if to_rm {
            format!("{mnemonic} {rm}, {register}")
        } else {
            format!("{mnemonic} {register}, {rm}")
        }
    }

    fn segment_move(&mut self, to_segment: bool) -> String {
        let modrm = self.next();
        let segment = SREG[usize::from((modrm >> 3) & 3)];
        let rm = self.rm_operand(modrm, true);
        if to_segment {
            format!("MOV {segment}, {rm}")
        } else {
            format!("MOV {rm}, {segment}")
        }
    }

    fn group1(&mut self, opcode: u8) -> String {
        let wide = opcode & 1 == 1;
        let modrm = self.next();
        let mnemonic = ALU[usize::from((modrm >> 3) & 7)];
        let rm = self.rm_operand(modrm, wide);
        // 83h is the compact form: one signed byte widened to a word.
        let immediate = if opcode == 0x81 {
            hex16(self.next_word())
        } else {
            hex8(self.next())
        };
        format!("{mnemonic} {}, {immediate}", sized(&rm, wide))
    }

    fn immediate_to_memory(&mut self, wide: bool) -> String {
        let modrm = self.next();
        let rm = self.rm_operand(modrm, wide);
        let immediate = if wide {
            hex16(self.next_word())
        } else {
            hex8(self.next())
        };
        format!("MOV {}, {immediate}", sized(&rm, wide))
    }

    fn shift(&mut self, wide: bool, count: &str) -> String {
        let modrm = self.next();
        let mnemonic = SHIFT[usize::from((modrm >> 3) & 7)];
        let rm = self.rm_operand(modrm, wide);
        format!("{mnemonic} {}, {count}", sized(&rm, wide))
    }

    /// F6h and F7h: TEST, NOT, NEG and the multiply and divide instructions.
    fn group3(&mut self, wide: bool) -> String {
        let modrm = self.next();
        let operation = (modrm >> 3) & 7;
        let rm = self.rm_operand(modrm, wide);
        let mnemonic = match operation {
            0 | 1 => {
                let immediate = if wide {
                    hex16(self.next_word())
                } else {
                    hex8(self.next())
                };
                return format!("TEST {}, {immediate}", sized(&rm, wide));
            }
            2 => "NOT",
            3 => "NEG",
            4 => "MUL",
            5 => "IMUL",
            6 => "DIV",
            _ => "IDIV",
        };
        format!("{mnemonic} {}", sized(&rm, wide))
    }

    /// FEh: INC and DEC on a byte.
    fn inc_dec(&mut self) -> String {
        let modrm = self.next();
        let mnemonic = if (modrm >> 3) & 7 == 0 { "INC" } else { "DEC" };
        let rm = self.rm_operand(modrm, false);
        format!("{mnemonic} {}", sized(&rm, false))
    }

    /// FFh: increment, decrement, the indirect calls and jumps, and push.
    fn group5(&mut self) -> String {
        let modrm = self.next();
        let rm = self.rm_operand(modrm, true);
        match (modrm >> 3) & 7 {
            0 => format!("INC {}", sized(&rm, true)),
            1 => format!("DEC {}", sized(&rm, true)),
            2 => format!("CALL {rm}"),
            3 => format!("CALL FAR {rm}"),
            4 => format!("JMP {rm}"),
            5 => format!("JMP FAR {rm}"),
            _ => format!("PUSH {}", sized(&rm, true)),
        }
    }

    fn unary(&mut self, mnemonic: &str, wide: bool) -> String {
        let modrm = self.next();
        let rm = self.rm_operand(modrm, wide);
        format!("{mnemonic} {}", sized(&rm, wide))
    }

    fn far_target(&mut self, mnemonic: &str) -> String {
        let offset = self.next_word();
        let segment = self.next_word();
        format!("{mnemonic} {segment:04X}:{offset:04X}")
    }

    /// A register or memory operand, as the ModR/M byte describes it.
    fn rm_operand(&mut self, modrm: u8, wide: bool) -> String {
        let mode = (modrm >> 6) & 3;
        let rm = usize::from(modrm & 7);
        if mode == 3 {
            return register(rm, wide).to_string();
        }
        if mode == 0 && rm == 6 {
            return self.direct_memory();
        }
        let mut address = RM_BASE[rm].to_string();
        if mode == 1 {
            let displacement = self.next() as i8;
            address.push(if displacement < 0 { '-' } else { '+' });
            address.push_str(&hex_literal(displacement.unsigned_abs().into(), 2));
        } else if mode == 2 {
            address.push('+');
            address.push_str(&hex16(self.next_word()));
        }
        self.memory_at(&address)
    }

    /// A memory operand addressed by a 16-bit offset that follows in the code.
    fn direct_memory(&mut self) -> String {
        let offset = hex16(self.next_word());
        self.memory_at(&offset)
    }

    /// Wraps a memory operand in brackets, carrying any segment override the prefix asked for.
    fn memory_at(&self, address: &str) -> String {
        format!("[{}{address}]", self.segment_prefix)
    }

    /// The target of a jump that counts from the end of the instruction, written as an absolute
    /// offset.
    fn short_label(&self, displacement: u8) -> String {
        hex_literal((self.cursor as u16).wrapping_add(displacement as i8 as u16), 4)
    }

    fn near_label(&self, displacement: u16) -> String {
        hex_literal((self.cursor as u16).wrapping_add(displacement), 4)
    }
}

/// Says how wide a memory operand is. A register already says it, and an immediate on its own
/// does not: without this, `MOV [BX], 1` would not say whether one byte or two are written.
fn sized(operand: &str, wide: bool) -> String {
    if operand.starts_with('[') {
        format!("{} {operand}", if wide { "WORD PTR" } else { "BYTE PTR" })
    } else {
        operand.to_string()
    }
}

fn register(index: usize, wide: bool) -> &'static str {
    if wide { REG16[index] } else { REG8[index] }
}

fn hex8(value: u8) -> String {
    hex_literal(value.into(), 2)
}

fn hex16(value: u16) -> String {
    hex_literal(value, 4)
}

/// A hexadecimal literal as an assembler accepts it: an `h` suffix, and a leading zero when the
/// value would otherwise begin with a letter and read as a name.
fn hex_literal(value: u16, digits: usize) -> String {
    let text = format!("{value:0digits$X}");
    if text.starts_with(|first: char| first.is_ascii_digit()) {
        format!("{text}h")
    } else {
        format!("0{text}h")
    }
}
