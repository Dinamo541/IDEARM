//! The 8086 real-mode CPU: fetch, decode and execute, with flags, segment overrides and repeat
//! prefixes.

use crate::memory::RealModeMemory;
use crate::modrm::{self, DecodedModRm};
use crate::registers::CpuRegisters;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum State {
    Running,
    Halted,
    Terminated,
    /// Stopped on an instruction the program cannot continue from; [`Cpu8086::fault`] says why.
    Faulted,
    /// A keyboard service found no key. `CS:IP` is back on the `INT`, which runs again once
    /// [`Cpu8086::input_arrived`] is called.
    WaitingForInput,
}

/// Why the CPU stopped on an instruction: a stable code (the UI translates it as
/// `diagnostic.<code>`), an English explanation, the values it mentions, and where that
/// instruction starts.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Fault {
    pub code: String,
    pub message: String,
    pub arguments: Vec<String>,
    pub cs: u16,
    pub ip: u16,
}

/// Fault code of an `INT 3` with no handler of the program's own: the debugger pauses there,
/// like on a breakpoint.
pub const BREAKPOINT: &str = "emu.breakpoint";

/// The host side of `INT`: DOS and BIOS services implemented outside the emulated machine.
pub trait InterruptHandler {
    /// Called when an `INT` executes. Returns `true` when the host handled it, `false` to
    /// dispatch through the program's interrupt vector table.
    fn handle_interrupt(&mut self, number: u8, cpu: &mut Cpu8086) -> bool;
}

/// Handles nothing: every interrupt goes to the program's own vector.
pub struct NoInterruptHandler;

impl InterruptHandler for NoInterruptHandler {
    fn handle_interrupt(&mut self, _number: u8, _cpu: &mut Cpu8086) -> bool {
        false
    }
}

const BYTE: u32 = 8;
const WORD: u32 = 16;

const ALU_ADD: u8 = 0;
const ALU_OR: u8 = 1;
const ALU_ADC: u8 = 2;
const ALU_SBB: u8 = 3;
const ALU_AND: u8 = 4;
const ALU_XOR: u8 = 6;
const ALU_CMP: u8 = 7;

fn even_parity(byte: u8) -> bool {
    byte.count_ones().is_multiple_of(2)
}

pub struct Cpu8086 {
    pub registers: CpuRegisters,
    pub memory: RealModeMemory,
    state: State,
    exit_code: u8,
    instructions_executed: u64,
    call_depth: i32,
    fault: Option<Fault>,
    /// Where the instruction being executed starts, prefixes included.
    instruction_cs: u16,
    instruction_ip: u16,
}

impl Cpu8086 {
    pub fn new(registers: CpuRegisters, memory: RealModeMemory) -> Self {
        Self {
            registers,
            memory,
            state: State::Running,
            exit_code: 0,
            instructions_executed: 0,
            call_depth: 0,
            fault: None,
            instruction_cs: 0,
            instruction_ip: 0,
        }
    }

    pub fn state(&self) -> State {
        self.state
    }

    pub fn set_state(&mut self, state: State) {
        self.state = state;
    }

    pub fn exit_code(&self) -> u8 {
        self.exit_code
    }

    pub fn set_exit_code(&mut self, exit_code: u8) {
        self.exit_code = exit_code;
    }

    pub fn instructions_executed(&self) -> u64 {
        self.instructions_executed
    }

    /// Why the CPU is [`State::Faulted`].
    pub fn fault(&self) -> Option<&Fault> {
        self.fault.as_ref()
    }

    /// Stops on the current instruction. `CS:IP` go back to its first byte, so the registers,
    /// the editor and the explanation all point at the instruction that failed.
    pub fn fail(&mut self, code: &str, message: impl Into<String>, arguments: Vec<String>) {
        self.registers.cs = self.instruction_cs;
        self.registers.ip = self.instruction_ip;
        self.fault = Some(Fault {
            code: code.to_string(),
            message: message.into(),
            arguments,
            cs: self.instruction_cs,
            ip: self.instruction_ip,
        });
        self.state = State::Faulted;
    }

    /// Where the instruction being executed (or the last one executed) starts.
    pub fn instruction_ip(&self) -> u16 {
        self.instruction_ip
    }

    /// Continues after an `INT 3` pause: the instruction after it runs next.
    pub fn continue_after_breakpoint(&mut self) {
        if self.state != State::Faulted {
            return;
        }
        if let Some(fault) = self.fault.take_if(|fault| fault.code == BREAKPOINT) {
            self.registers.ip = fault.ip.wrapping_add(1);
            self.state = State::Running;
        }
    }

    /// Suspends the current instruction until a key is typed. `CS:IP` go back to its first
    /// byte, so the keyboard service is asked again when the program continues.
    pub fn wait_for_input(&mut self) {
        self.registers.cs = self.instruction_cs;
        self.registers.ip = self.instruction_ip;
        self.state = State::WaitingForInput;
    }

    /// Lets a CPU that is [`State::WaitingForInput`] run again.
    pub fn input_arrived(&mut self) {
        if self.state == State::WaitingForInput {
            self.state = State::Running;
        }
    }

    /// Calls entered minus returns executed; negative when the program returns more than it calls.
    pub fn call_depth(&self) -> i32 {
        self.call_depth
    }

    fn fetch8(&mut self) -> u8 {
        let value = self.memory.read8(self.registers.cs, self.registers.ip);
        self.registers.ip = self.registers.ip.wrapping_add(1);
        value
    }

    fn fetch16(&mut self) -> u16 {
        let value = self.memory.read16(self.registers.cs, self.registers.ip);
        self.registers.ip = self.registers.ip.wrapping_add(2);
        value
    }

    /// Executes one instruction at `CS:IP`. Returns `false` without doing anything unless the
    /// CPU is [`State::Running`].
    pub fn step(&mut self, handler: &mut dyn InterruptHandler) -> bool {
        if self.state != State::Running {
            return false;
        }

        self.instruction_cs = self.registers.cs;
        self.instruction_ip = self.registers.ip;
        let mut segment_override = None;
        let mut repeat = 0;

        let opcode = loop {
            let byte = self.fetch8();
            match byte {
                0x26 => segment_override = Some(0),
                0x2E => segment_override = Some(1),
                0x36 => segment_override = Some(2),
                0x3E => segment_override = Some(3),
                0xF2 | 0xF3 => repeat = byte,
                0xF0 => {} // LOCK means nothing with one CPU.
                _ => break byte,
            }
        };

        self.execute(opcode, segment_override, repeat, handler);
        // A suspended keyboard read runs again in full, and counts then.
        if self.state != State::WaitingForInput {
            self.instructions_executed += 1;
        }
        true
    }

    fn execute(&mut self, op: u8, seg: Option<u8>, repeat: u8, handler: &mut dyn InterruptHandler) {
        match op {
            // ADD, OR, ADC, SBB, AND, SUB, XOR and CMP share one block, in the same six forms each.
            0x00..=0x3F if op & 7 < 6 => self.op_alu(op, seg),

            0x06 => self.push(self.registers.es),
            0x07 => self.registers.es = self.pop(),
            0x0E => self.push(self.registers.cs),
            0x16 => self.push(self.registers.ss),
            0x17 => self.registers.ss = self.pop(),
            0x1E => self.push(self.registers.ds),
            0x1F => self.registers.ds = self.pop(),

            0x27 => self.op_daa(),
            0x2F => self.op_das(),
            0x37 => self.op_aaa(),
            0x3F => self.op_aas(),

            0x40..=0x47 => {
                let value = self.inc(self.registers.reg16(op).into(), WORD);
                self.registers.set_reg16(op, value as u16);
            }
            0x48..=0x4F => {
                let value = self.dec(self.registers.reg16(op).into(), WORD);
                self.registers.set_reg16(op, value as u16);
            }
            0x50..=0x57 => self.push(self.registers.reg16(op)),
            0x58..=0x5F => {
                let value = self.pop();
                self.registers.set_reg16(op, value);
            }

            // PUSH imm16 / imm8 (80186+)
            0x68 => {
                let value = self.fetch16();
                self.push(value);
            }
            0x6A => {
                let value = self.fetch8() as i8;
                self.push(value as u16);
            }

            0x70..=0x7F => {
                let r = &self.registers;
                let condition = match op & 0x0F {
                    0x0 => r.of(),
                    0x1 => !r.of(),
                    0x2 => r.cf(),
                    0x3 => !r.cf(),
                    0x4 => r.zf(),
                    0x5 => !r.zf(),
                    0x6 => r.cf() || r.zf(),
                    0x7 => !r.cf() && !r.zf(),
                    0x8 => r.sf(),
                    0x9 => !r.sf(),
                    0xA => r.pf(),
                    0xB => !r.pf(),
                    0xC => r.sf() != r.of(),
                    0xD => r.sf() == r.of(),
                    0xE => r.zf() || r.sf() != r.of(),
                    _ => !r.zf() && r.sf() == r.of(),
                };
                self.jump_short_if(condition);
            }

            0x80..=0x83 => self.op_group1(op, seg),

            0x84 | 0x85 => {
                let wide = op & 1 == 1;
                let ea = self.decode_modrm(seg);
                let a = self.read_rm(&ea, wide);
                let b = self.reg(ea.reg, wide);
                self.alu(ALU_AND, a.into(), b.into(), bits(wide));
            }
            0x86 | 0x87 => {
                let wide = op & 1 == 1;
                let ea = self.decode_modrm(seg);
                let register_value = self.reg(ea.reg, wide);
                let rm_value = self.read_rm(&ea, wide);
                self.set_reg(ea.reg, wide, rm_value);
                self.write_rm(&ea, wide, register_value);
            }
            0x88 | 0x89 => {
                let wide = op & 1 == 1;
                let ea = self.decode_modrm(seg);
                let value = self.reg(ea.reg, wide);
                self.write_rm(&ea, wide, value);
            }
            0x8A | 0x8B => {
                let wide = op & 1 == 1;
                let ea = self.decode_modrm(seg);
                let value = self.read_rm(&ea, wide);
                self.set_reg(ea.reg, wide, value);
            }
            0x8C => {
                let ea = self.decode_modrm(seg);
                let value = self.registers.seg(ea.reg);
                self.write_rm(&ea, true, value);
            }
            0x8D => {
                let ea = self.decode_modrm(seg);
                self.registers.set_reg16(ea.reg, ea.offset);
            }
            0x8E => {
                let ea = self.decode_modrm(seg);
                let value = self.read_rm(&ea, true);
                self.registers.set_seg(ea.reg, value);
            }
            0x8F => {
                let ea = self.decode_modrm(seg);
                let value = self.pop();
                self.write_rm(&ea, true, value);
            }

            0x90 => {}
            0x91..=0x97 => {
                let ax = self.registers.ax;
                self.registers.ax = self.registers.reg16(op);
                self.registers.set_reg16(op, ax);
            }

            // CBW, CWD
            0x98 => self.registers.ax = self.registers.al() as i8 as u16,
            0x99 => self.registers.dx = if self.registers.ax & 0x8000 != 0 { 0xFFFF } else { 0 },

            // CALL far
            0x9A => {
                let target_ip = self.fetch16();
                let target_cs = self.fetch16();
                self.push(self.registers.cs);
                self.push(self.registers.ip);
                self.registers.cs = target_cs;
                self.registers.ip = target_ip;
                self.call_depth += 1;
            }

            0x9B => {} // WAIT

            0x9C => self.push(self.registers.flags),
            0x9D => {
                let flags = self.pop();
                self.registers.set_flags(flags);
            }
            // SAHF, LAHF
            0x9E => {
                let ah = u16::from(self.registers.ah());
                self.registers.flags = (self.registers.flags & 0xFF00) | (ah & 0xD5) | 0x02;
            }
            0x9F => self.registers.set_ah(self.registers.flags as u8),

            // MOV accumulator, [disp16] and back
            0xA0 => {
                let offset = self.fetch16();
                let value = self.memory.read8(self.data_segment(seg), offset);
                self.registers.set_al(value);
            }
            0xA1 => {
                let offset = self.fetch16();
                self.registers.ax = self.memory.read16(self.data_segment(seg), offset);
            }
            0xA2 => {
                let offset = self.fetch16();
                self.memory.write8(self.data_segment(seg), offset, self.registers.al());
            }
            0xA3 => {
                let offset = self.fetch16();
                self.memory.write16(self.data_segment(seg), offset, self.registers.ax);
            }

            0xA4..=0xA7 | 0xAA..=0xAF => self.string_op(op, seg, repeat),

            // TEST AL/AX, imm
            0xA8 => {
                let imm = self.fetch8();
                self.alu(ALU_AND, self.registers.al().into(), imm.into(), BYTE);
            }
            0xA9 => {
                let imm = self.fetch16();
                self.alu(ALU_AND, self.registers.ax.into(), imm.into(), WORD);
            }

            0xB0..=0xB7 => {
                let value = self.fetch8();
                self.registers.set_reg8(op, value);
            }
            0xB8..=0xBF => {
                let value = self.fetch16();
                self.registers.set_reg16(op, value);
            }

            // Shift/rotate by imm8 (80186+). The count is read before the ModR/M byte, as the
            // Java emulator this was ported from does.
            0xC0 | 0xC1 => {
                let count = self.fetch8();
                self.op_group2(op & 1 == 1, count, seg);
            }

            // RET imm16 / RET
            0xC2 => {
                let extra = self.fetch16();
                self.registers.ip = self.pop();
                self.registers.sp = self.registers.sp.wrapping_add(extra);
                self.call_depth -= 1;
            }
            0xC3 => {
                self.registers.ip = self.pop();
                self.call_depth -= 1;
            }

            // LES, LDS
            0xC4 | 0xC5 => {
                let ea = self.decode_modrm(seg);
                let offset = self.memory.read16(ea.segment, ea.offset);
                let segment = self.memory.read16(ea.segment, ea.offset.wrapping_add(2));
                self.registers.set_reg16(ea.reg, offset);
                if op == 0xC4 {
                    self.registers.es = segment;
                } else {
                    self.registers.ds = segment;
                }
            }

            // MOV rm, imm
            0xC6 => {
                let ea = self.decode_modrm(seg);
                let value = self.fetch8();
                self.write_rm(&ea, false, value.into());
            }
            0xC7 => {
                let ea = self.decode_modrm(seg);
                let value = self.fetch16();
                self.write_rm(&ea, true, value);
            }

            // RETF imm16 / RETF
            0xCA => {
                let extra = self.fetch16();
                self.registers.ip = self.pop();
                self.registers.cs = self.pop();
                self.registers.sp = self.registers.sp.wrapping_add(extra);
                self.call_depth -= 1;
            }
            0xCB => {
                self.registers.ip = self.pop();
                self.registers.cs = self.pop();
                self.call_depth -= 1;
            }

            // INT 3, INT imm8, INTO, IRET
            0xCC => self.trigger_interrupt(3, handler),
            0xCD => {
                let number = self.fetch8();
                self.trigger_interrupt(number, handler);
            }
            0xCE => {
                if self.registers.of() {
                    self.trigger_interrupt(4, handler);
                }
            }
            0xCF => {
                self.registers.ip = self.pop();
                self.registers.cs = self.pop();
                let flags = self.pop();
                self.registers.set_flags(flags);
                self.call_depth -= 1;
            }

            0xD0 | 0xD1 => self.op_group2(op & 1 == 1, 1, seg),
            0xD2 | 0xD3 => self.op_group2(op & 1 == 1, self.registers.cl(), seg),

            // AAM and AAD set SF, ZF and PF from AL; AAM with a zero base is a division by zero.
            0xD4 => {
                let base = self.fetch8();
                if base == 0 {
                    self.divide_error(handler);
                    return;
                }
                let al = self.registers.al();
                self.registers.set_ah(al / base);
                self.registers.set_al(al % base);
                self.set_zf_sf_pf(self.registers.al().into(), BYTE);
            }
            0xD5 => {
                let base = self.fetch8();
                let al = self.registers.al().wrapping_add(self.registers.ah().wrapping_mul(base));
                self.registers.set_al(al);
                self.registers.set_ah(0);
                self.set_zf_sf_pf(al.into(), BYTE);
            }

            // XLATB
            0xD7 => {
                let offset = self.registers.bx.wrapping_add(self.registers.al().into());
                let value = self.memory.read8(self.data_segment(seg), offset);
                self.registers.set_al(value);
            }

            // LOOPNZ, LOOPZ, LOOP
            0xE0..=0xE2 => {
                let displacement = self.fetch8();
                self.registers.cx = self.registers.cx.wrapping_sub(1);
                let condition = match op {
                    0xE0 => !self.registers.zf(),
                    0xE1 => self.registers.zf(),
                    _ => true,
                };
                if self.registers.cx != 0 && condition {
                    self.jump_short(displacement);
                }
            }
            // JCXZ
            0xE3 => {
                let displacement = self.fetch8();
                if self.registers.cx == 0 {
                    self.jump_short(displacement);
                }
            }

            // IN and OUT: no devices are attached, so a port reads as all ones.
            0xE4 => {
                self.fetch8();
                self.registers.set_al(0xFF);
            }
            0xE5 => {
                self.fetch8();
                self.registers.ax = 0xFFFF;
            }
            0xE6 | 0xE7 => {
                self.fetch8();
            }
            0xEC => self.registers.set_al(0xFF),
            0xED => self.registers.ax = 0xFFFF,
            0xEE | 0xEF => {}

            // CALL near
            0xE8 => {
                let displacement = self.fetch16();
                self.push(self.registers.ip);
                self.registers.ip = self.registers.ip.wrapping_add(displacement);
                self.call_depth += 1;
            }
            // JMP near
            0xE9 => {
                let displacement = self.fetch16();
                self.registers.ip = self.registers.ip.wrapping_add(displacement);
            }
            // JMP far
            0xEA => {
                let target_ip = self.fetch16();
                let target_cs = self.fetch16();
                self.registers.cs = target_cs;
                self.registers.ip = target_ip;
            }
            // JMP short
            0xEB => {
                let displacement = self.fetch8();
                self.jump_short(displacement);
            }

            0xF4 => self.state = State::Halted,
            0xF5 => self.registers.set_cf(!self.registers.cf()),

            0xF6 => self.op_group3_byte(seg, handler),
            0xF7 => self.op_group3_word(seg, handler),

            0xF8 => self.registers.set_cf(false),
            0xF9 => self.registers.set_cf(true),
            0xFA => self.registers.set_if(false),
            0xFB => self.registers.set_if(true),
            0xFC => self.registers.set_df(false),
            0xFD => self.registers.set_df(true),

            0xFE => self.op_group4(seg),
            0xFF => self.op_group5(seg),

            _ => self.fail(
                "emu.invalid-opcode",
                format!("The built-in emulator does not implement opcode {op:02X}h."),
                vec![format!("{op:02X}")],
            ),
        }
    }

    /// A division by zero, or a quotient too large for its register. A program that installed
    /// its own INT 0 handler gets it called, as on a real 8086; otherwise the debugger stops on
    /// the instruction and explains it.
    fn divide_error(&mut self, handler: &mut dyn InterruptHandler) {
        if self.vector_installed(0) {
            self.trigger_interrupt(0, handler);
        } else {
            self.fail(
                "emu.divide-error",
                "Division by zero, or a quotient too large for its register.",
                Vec::new(),
            );
        }
    }

    fn vector_installed(&self, number: u8) -> bool {
        let entry = u32::from(number) * 4;
        self.memory.read_physical16(entry) != 0 || self.memory.read_physical16(entry + 2) != 0
    }

    /// Raises interrupt `number`: the host handler gets it first, then the program's vector.
    pub fn trigger_interrupt(&mut self, number: u8, handler: &mut dyn InterruptHandler) {
        if handler.handle_interrupt(number, self) {
            return;
        }
        // The interrupt table starts empty: jumping through an unset vector would run whatever
        // is at 0000:0000.
        if !self.vector_installed(number) {
            if number == 3 {
                self.fail(BREAKPOINT, "INT 3 breakpoint.", Vec::new());
            } else {
                self.fail(
                    "emu.interrupt.unsupported",
                    format!(
                        "The built-in emulator does not provide INT {number:02X}h, and the program installed no handler for it."
                    ),
                    vec![format!("{number:02X}")],
                );
            }
            return;
        }
        self.push(self.registers.flags);
        self.push(self.registers.cs);
        self.push(self.registers.ip);
        self.registers.set_if(false);
        self.registers.set_tf(false);
        let entry = u32::from(number) * 4;
        self.registers.ip = self.memory.read_physical16(entry);
        self.registers.cs = self.memory.read_physical16(entry + 2);
        self.call_depth += 1;
    }

    fn push(&mut self, value: u16) {
        self.memory.push(&mut self.registers, value);
    }

    fn pop(&mut self) -> u16 {
        self.memory.pop(&mut self.registers)
    }

    fn jump_short(&mut self, displacement: u8) {
        self.registers.ip = self.registers.ip.wrapping_add(displacement as i8 as u16);
    }

    fn jump_short_if(&mut self, condition: bool) {
        let displacement = self.fetch8();
        if condition {
            self.jump_short(displacement);
        }
    }

    /// The segment of a data operand that has no ModR/M byte: DS unless a prefix overrides it.
    fn data_segment(&self, seg: Option<u8>) -> u16 {
        seg.map_or(self.registers.ds, |index| self.registers.seg(index))
    }

    fn decode_modrm(&mut self, seg: Option<u8>) -> DecodedModRm {
        let byte = self.fetch8();
        let decoded = modrm::decode(byte, &self.registers, &self.memory, seg);
        self.registers.ip = self.registers.ip.wrapping_add(decoded.bytes_consumed.into());
        decoded
    }

    fn read_rm(&self, ea: &DecodedModRm, wide: bool) -> u16 {
        if wide {
            modrm::read_rm16(&self.registers, &self.memory, ea)
        } else {
            modrm::read_rm8(&self.registers, &self.memory, ea).into()
        }
    }

    fn write_rm(&mut self, ea: &DecodedModRm, wide: bool, value: u16) {
        if wide {
            modrm::write_rm16(&mut self.registers, &mut self.memory, ea, value);
        } else {
            modrm::write_rm8(&mut self.registers, &mut self.memory, ea, value as u8);
        }
    }

    fn reg(&self, index: u8, wide: bool) -> u16 {
        if wide {
            self.registers.reg16(index)
        } else {
            self.registers.reg8(index).into()
        }
    }

    fn set_reg(&mut self, index: u8, wide: bool, value: u16) {
        if wide {
            self.registers.set_reg16(index, value);
        } else {
            self.registers.set_reg8(index, value as u8);
        }
    }

    // --- Arithmetic and logic ---
    //
    // Operands are widened to `i32` and results masked on return, exactly as the Java emulator
    // computes them: the second operand of the sign-extended immediate form (83h) arrives
    // negative, and the carry rules below see it that way.

    fn set_zf_sf_pf(&mut self, result: i32, bits: u32) {
        self.registers.set_zf(result & mask(bits) == 0);
        self.registers.set_sf(result & sign(bits) != 0);
        self.registers.set_pf(even_parity(result as u8));
    }

    fn add(&mut self, a: i32, b: i32, bits: u32) -> i32 {
        let result = a + b;
        self.set_zf_sf_pf(result, bits);
        self.registers.set_cf(result & (1 << bits) != 0);
        self.registers.set_af((a & 0x0F) + (b & 0x0F) > 0x0F);
        self.registers.set_of((a ^ result) & (b ^ result) & sign(bits) != 0);
        result & mask(bits)
    }

    fn adc(&mut self, a: i32, b: i32, bits: u32) -> i32 {
        let carry = i32::from(self.registers.cf());
        let result = a + b + carry;
        self.set_zf_sf_pf(result, bits);
        self.registers.set_cf(result > mask(bits));
        self.registers.set_af((a & 0x0F) + (b & 0x0F) + carry > 0x0F);
        self.registers.set_of((a ^ result) & (b ^ result) & sign(bits) != 0);
        result & mask(bits)
    }

    fn sub(&mut self, a: i32, b: i32, bits: u32) -> i32 {
        let result = a - b;
        self.set_zf_sf_pf(result, bits);
        self.registers.set_cf(a < b);
        self.registers.set_af((a & 0x0F) < (b & 0x0F));
        self.registers.set_of((a ^ b) & (a ^ result) & sign(bits) != 0);
        result & mask(bits)
    }

    fn sbb(&mut self, a: i32, b: i32, bits: u32) -> i32 {
        let carry = i32::from(self.registers.cf());
        let result = a - (b + carry);
        self.set_zf_sf_pf(result, bits);
        self.registers.set_cf(result < 0);
        self.registers.set_af((a & 0x0F) < (b & 0x0F) + carry);
        self.registers.set_of((a ^ b) & (a ^ result) & sign(bits) != 0);
        result & mask(bits)
    }

    fn logic(&mut self, result: i32, bits: u32) -> i32 {
        let result = result & mask(bits);
        self.registers.set_cf(false);
        self.registers.set_of(false);
        self.set_zf_sf_pf(result, bits);
        result
    }

    /// One of the eight operations of the arithmetic block, by its encoding. CMP returns the
    /// difference; the caller discards it.
    fn alu(&mut self, kind: u8, a: i32, b: i32, bits: u32) -> i32 {
        match kind {
            ALU_ADD => self.add(a, b, bits),
            ALU_OR => self.logic(a | b, bits),
            ALU_ADC => self.adc(a, b, bits),
            ALU_SBB => self.sbb(a, b, bits),
            ALU_AND => self.logic(a & b, bits),
            ALU_XOR => self.logic(a ^ b, bits),
            _ => self.sub(a, b, bits), // SUB (5) and CMP (7)
        }
    }

    /// INC leaves CF alone.
    fn inc(&mut self, value: i32, bits: u32) -> i32 {
        let carry = self.registers.cf();
        let result = self.add(value, 1, bits);
        self.registers.set_cf(carry);
        result
    }

    /// DEC leaves CF alone.
    fn dec(&mut self, value: i32, bits: u32) -> i32 {
        let carry = self.registers.cf();
        let result = self.sub(value, 1, bits);
        self.registers.set_cf(carry);
        result
    }

    fn op_alu(&mut self, op: u8, seg: Option<u8>) {
        let kind = (op >> 3) & 7;
        let wide = op & 1 == 1;
        let bits = bits(wide);
        match op & 7 {
            0 | 1 => {
                let ea = self.decode_modrm(seg);
                let a = self.read_rm(&ea, wide);
                let b = self.reg(ea.reg, wide);
                let result = self.alu(kind, a.into(), b.into(), bits);
                if kind != ALU_CMP {
                    self.write_rm(&ea, wide, result as u16);
                }
            }
            2 | 3 => {
                let ea = self.decode_modrm(seg);
                let a = self.reg(ea.reg, wide);
                let b = self.read_rm(&ea, wide);
                let result = self.alu(kind, a.into(), b.into(), bits);
                if kind != ALU_CMP {
                    self.set_reg(ea.reg, wide, result as u16);
                }
            }
            _ => {
                let a = self.reg(0, wide);
                let b = if wide { self.fetch16() } else { self.fetch8().into() };
                let result = self.alu(kind, a.into(), b.into(), bits);
                if kind != ALU_CMP {
                    self.set_reg(0, wide, result as u16);
                }
            }
        }
    }

    fn op_daa(&mut self) {
        let mut al = i32::from(self.registers.al());
        let old_cf = self.registers.cf();
        let old_af = self.registers.af();
        if (al & 0x0F) > 9 || old_af {
            al += 6;
            self.registers.set_af(true);
        }
        if al > 0x9F || old_cf {
            al += 0x60;
            self.registers.set_cf(true);
        }
        self.registers.set_al(al as u8);
        self.set_zf_sf_pf(al, BYTE);
    }

    fn op_das(&mut self) {
        let mut al = i32::from(self.registers.al());
        let old_cf = self.registers.cf();
        let old_af = self.registers.af();
        if (al & 0x0F) > 9 || old_af {
            al -= 6;
            self.registers.set_af(true);
        }
        if al > 0x9F || old_cf {
            al -= 0x60;
            self.registers.set_cf(true);
        }
        self.registers.set_al(al as u8);
        self.set_zf_sf_pf(al, BYTE);
    }

    fn op_aaa(&mut self) {
        let adjust = (self.registers.al() & 0x0F) > 9 || self.registers.af();
        if adjust {
            self.registers.set_al(self.registers.al().wrapping_add(6));
            self.registers.set_ah(self.registers.ah().wrapping_add(1));
        }
        self.registers.set_af(adjust);
        self.registers.set_cf(adjust);
        self.registers.set_al(self.registers.al() & 0x0F);
    }

    fn op_aas(&mut self) {
        let adjust = (self.registers.al() & 0x0F) > 9 || self.registers.af();
        if adjust {
            self.registers.set_al(self.registers.al().wrapping_sub(6));
            self.registers.set_ah(self.registers.ah().wrapping_sub(1));
        }
        self.registers.set_af(adjust);
        self.registers.set_cf(adjust);
        self.registers.set_al(self.registers.al() & 0x0F);
    }

    /// 80h-83h: an arithmetic or logic operation against an immediate value.
    fn op_group1(&mut self, op: u8, seg: Option<u8>) {
        let wide = op & 1 == 1;
        let ea = self.decode_modrm(seg);
        let immediate = match op {
            0x81 => i32::from(self.fetch16()),
            // 83h is the compact form: one signed byte, which stays negative here.
            0x83 => i32::from(self.fetch8() as i8),
            _ => i32::from(self.fetch8()),
        };
        let kind = ea.reg;
        let source = self.read_rm(&ea, wide);
        let result = self.alu(kind, source.into(), immediate, bits(wide));
        if kind != ALU_CMP {
            self.write_rm(&ea, wide, result as u16);
        }
    }

    /// Shifts and rotates. Flags are updated on every single-bit step, so OF describes the last
    /// one; SF, ZF and PF change only for the shifts.
    fn op_group2(&mut self, wide: bool, count: u8, seg: Option<u8>) {
        let ea = self.decode_modrm(seg);
        let operation = ea.reg;
        let count = count & 0x1F;
        if count == 0 {
            return;
        }

        let bits = bits(wide);
        let top = bits - 1;
        let mask = mask(bits) as u32;
        let sign = 1u32 << top;
        let mut value = u32::from(self.read_rm(&ea, wide));
        for _ in 0..count {
            let msb = (value >> top) & 1;
            let lsb = value & 1;
            let old_cf = u32::from(self.registers.cf());
            match operation {
                0 => {
                    // ROL
                    value = ((value << 1) | msb) & mask;
                    self.registers.set_cf(msb != 0);
                    self.registers.set_of((value >> top) & 1 != msb);
                }
                1 => {
                    // ROR
                    value = ((value >> 1) | (lsb << top)) & mask;
                    self.registers.set_cf(lsb != 0);
                    self.registers.set_of((value ^ (value << 1)) & sign != 0);
                }
                2 => {
                    // RCL
                    value = ((value << 1) | old_cf) & mask;
                    self.registers.set_cf(msb != 0);
                    self.registers.set_of((value >> top) & 1 != msb);
                }
                3 => {
                    // RCR
                    value = ((value >> 1) | (old_cf << top)) & mask;
                    self.registers.set_cf(lsb != 0);
                    self.registers.set_of((value ^ (value << 1)) & sign != 0);
                }
                4 | 6 => {
                    // SHL / SAL
                    value = (value << 1) & mask;
                    self.registers.set_cf(msb != 0);
                    self.registers.set_of((value >> top) & 1 != msb);
                }
                5 => {
                    // SHR
                    value >>= 1;
                    self.registers.set_cf(lsb != 0);
                    self.registers.set_of(msb != 0);
                }
                _ => {
                    // SAR keeps the sign bit.
                    value = (value >> 1) | (value & sign);
                    self.registers.set_cf(lsb != 0);
                    self.registers.set_of(false);
                }
            }
        }
        if operation >= 4 {
            self.set_zf_sf_pf(value as i32, bits);
        }
        self.write_rm(&ea, wide, value as u16);
    }

    /// F6h: TEST, NOT, NEG, MUL, IMUL, DIV and IDIV on a byte.
    fn op_group3_byte(&mut self, seg: Option<u8>, handler: &mut dyn InterruptHandler) {
        let ea = self.decode_modrm(seg);
        let source = modrm::read_rm8(&self.registers, &self.memory, &ea);
        match ea.reg {
            0 | 1 => {
                let immediate = self.fetch8();
                self.alu(ALU_AND, source.into(), immediate.into(), BYTE);
            }
            2 => self.write_rm(&ea, false, (!source).into()),
            3 => {
                let result = self.sub(0, source.into(), BYTE);
                self.write_rm(&ea, false, result as u16);
                self.registers.set_cf(source != 0);
            }
            4 => {
                self.registers.ax = u16::from(self.registers.al()) * u16::from(source);
                let carry = self.registers.ah() != 0;
                self.registers.set_cf(carry);
                self.registers.set_of(carry);
            }
            5 => {
                let product = i32::from(self.registers.al() as i8) * i32::from(source as i8);
                self.registers.ax = product as u16;
                let carry = !(-128..=127).contains(&product);
                self.registers.set_cf(carry);
                self.registers.set_of(carry);
            }
            6 => {
                if source == 0 {
                    return self.divide_error(handler);
                }
                let quotient = self.registers.ax / u16::from(source);
                let remainder = self.registers.ax % u16::from(source);
                if quotient > 0xFF {
                    return self.divide_error(handler);
                }
                self.registers.set_al(quotient as u8);
                self.registers.set_ah(remainder as u8);
            }
            _ => {
                if source == 0 {
                    return self.divide_error(handler);
                }
                let dividend = i32::from(self.registers.ax as i16);
                let divisor = i32::from(source as i8);
                let quotient = dividend / divisor;
                let remainder = dividend % divisor;
                if !(-128..=127).contains(&quotient) {
                    return self.divide_error(handler);
                }
                self.registers.set_al(quotient as u8);
                self.registers.set_ah(remainder as u8);
            }
        }
    }

    /// F7h: TEST, NOT, NEG, MUL, IMUL, DIV and IDIV on a word.
    fn op_group3_word(&mut self, seg: Option<u8>, handler: &mut dyn InterruptHandler) {
        let ea = self.decode_modrm(seg);
        let source = modrm::read_rm16(&self.registers, &self.memory, &ea);
        match ea.reg {
            0 | 1 => {
                let immediate = self.fetch16();
                self.alu(ALU_AND, source.into(), immediate.into(), WORD);
            }
            2 => self.write_rm(&ea, true, !source),
            3 => {
                let result = self.sub(0, source.into(), WORD);
                self.write_rm(&ea, true, result as u16);
                self.registers.set_cf(source != 0);
            }
            4 => {
                let product = u32::from(self.registers.ax) * u32::from(source);
                self.registers.ax = product as u16;
                self.registers.dx = (product >> 16) as u16;
                let carry = self.registers.dx != 0;
                self.registers.set_cf(carry);
                self.registers.set_of(carry);
            }
            5 => {
                let product = i32::from(self.registers.ax as i16) * i32::from(source as i16);
                self.registers.ax = product as u16;
                self.registers.dx = (product >> 16) as u16;
                let carry = !(-32768..=32767).contains(&product);
                self.registers.set_cf(carry);
                self.registers.set_of(carry);
            }
            6 => {
                if source == 0 {
                    return self.divide_error(handler);
                }
                let dividend = (u32::from(self.registers.dx) << 16) | u32::from(self.registers.ax);
                let quotient = dividend / u32::from(source);
                let remainder = dividend % u32::from(source);
                if quotient > 0xFFFF {
                    return self.divide_error(handler);
                }
                self.registers.ax = quotient as u16;
                self.registers.dx = remainder as u16;
            }
            _ => {
                if source == 0 {
                    return self.divide_error(handler);
                }
                // DX:AX is one signed 32-bit number; the quotient is checked in 64 bits because
                // 8000:0000h / -1 does not fit in 32.
                let dividend = i64::from(((u32::from(self.registers.dx) << 16) | u32::from(self.registers.ax)) as i32);
                let divisor = i64::from(source as i16);
                let quotient = dividend / divisor;
                let remainder = dividend % divisor;
                if !(-32768..=32767).contains(&quotient) {
                    return self.divide_error(handler);
                }
                self.registers.ax = quotient as u16;
                self.registers.dx = remainder as u16;
            }
        }
    }

    /// FEh: INC and DEC on a byte.
    fn op_group4(&mut self, seg: Option<u8>) {
        let ea = self.decode_modrm(seg);
        match ea.reg {
            0 => {
                let value = self.inc(self.read_rm(&ea, false).into(), BYTE);
                self.write_rm(&ea, false, value as u16);
            }
            1 => {
                let value = self.dec(self.read_rm(&ea, false).into(), BYTE);
                self.write_rm(&ea, false, value as u16);
            }
            other => self.fail(
                "emu.invalid-opcode",
                format!("The built-in emulator does not implement opcode FEh sub-function {other}."),
                vec![format!("FE:{other}")],
            ),
        }
    }

    /// FFh: INC, DEC, the indirect calls and jumps, and PUSH.
    fn op_group5(&mut self, seg: Option<u8>) {
        let ea = self.decode_modrm(seg);
        match ea.reg {
            0 => {
                let value = self.inc(self.read_rm(&ea, true).into(), WORD);
                self.write_rm(&ea, true, value as u16);
            }
            1 => {
                let value = self.dec(self.read_rm(&ea, true).into(), WORD);
                self.write_rm(&ea, true, value as u16);
            }
            2 => {
                let target = self.read_rm(&ea, true);
                self.push(self.registers.ip);
                self.registers.ip = target;
                self.call_depth += 1;
            }
            3 => {
                let target_ip = self.memory.read16(ea.segment, ea.offset);
                let target_cs = self.memory.read16(ea.segment, ea.offset.wrapping_add(2));
                self.push(self.registers.cs);
                self.push(self.registers.ip);
                self.registers.cs = target_cs;
                self.registers.ip = target_ip;
                self.call_depth += 1;
            }
            4 => self.registers.ip = self.read_rm(&ea, true),
            5 => {
                self.registers.ip = self.memory.read16(ea.segment, ea.offset);
                self.registers.cs = self.memory.read16(ea.segment, ea.offset.wrapping_add(2));
            }
            6 => {
                let value = self.read_rm(&ea, true);
                self.push(value);
            }
            other => self.fail(
                "emu.invalid-opcode",
                format!("The built-in emulator does not implement opcode FFh sub-function {other}."),
                vec![format!("FF:{other}")],
            ),
        }
    }

    /// MOVS, CMPS, STOS, LODS and SCAS, with their repeat prefix: a whole repeated operation is
    /// one step.
    fn string_op(&mut self, op: u8, seg: Option<u8>, repeat: u8) {
        let wide = op & 1 == 1;
        let size: u16 = if wide { 2 } else { 1 };
        let advance = if self.registers.df() { size.wrapping_neg() } else { size };
        let source_segment = self.data_segment(seg);
        let compares = matches!(op, 0xA6 | 0xA7 | 0xAE | 0xAF);
        let width = bits(wide);

        let mut count = if repeat == 0 { 1 } else { self.registers.cx };
        while count > 0 {
            let (si, di, es) = (self.registers.si, self.registers.di, self.registers.es);
            match op {
                0xA4 | 0xA5 => {
                    // MOVS
                    if wide {
                        let word = self.memory.read16(source_segment, si);
                        self.memory.write16(es, di, word);
                    } else {
                        let byte = self.memory.read8(source_segment, si);
                        self.memory.write8(es, di, byte);
                    }
                    self.registers.si = si.wrapping_add(advance);
                    self.registers.di = di.wrapping_add(advance);
                }
                0xA6 | 0xA7 => {
                    // CMPS
                    let (a, b) = if wide {
                        (self.memory.read16(source_segment, si), self.memory.read16(es, di))
                    } else {
                        (
                            self.memory.read8(source_segment, si).into(),
                            self.memory.read8(es, di).into(),
                        )
                    };
                    self.sub(a.into(), b.into(), width);
                    self.registers.si = si.wrapping_add(advance);
                    self.registers.di = di.wrapping_add(advance);
                }
                0xAA | 0xAB => {
                    // STOS
                    if wide {
                        self.memory.write16(es, di, self.registers.ax);
                    } else {
                        self.memory.write8(es, di, self.registers.al());
                    }
                    self.registers.di = di.wrapping_add(advance);
                }
                0xAC | 0xAD => {
                    // LODS
                    if wide {
                        self.registers.ax = self.memory.read16(source_segment, si);
                    } else {
                        let byte = self.memory.read8(source_segment, si);
                        self.registers.set_al(byte);
                    }
                    self.registers.si = si.wrapping_add(advance);
                }
                _ => {
                    // SCAS
                    let (a, b) = if wide {
                        (self.registers.ax, self.memory.read16(es, di))
                    } else {
                        (self.registers.al().into(), self.memory.read8(es, di).into())
                    };
                    self.sub(a.into(), b.into(), width);
                    self.registers.di = di.wrapping_add(advance);
                }
            }

            if repeat == 0 {
                break;
            }
            self.registers.cx = self.registers.cx.wrapping_sub(1);
            count = self.registers.cx;
            // REPE stops on a difference, REPNE on a match; only the comparing operations look.
            if compares && (repeat == 0xF3) != self.registers.zf() {
                break;
            }
        }
    }
}

fn bits(wide: bool) -> u32 {
    if wide { WORD } else { BYTE }
}

fn mask(bits: u32) -> i32 {
    (1 << bits) - 1
}

fn sign(bits: u32) -> i32 {
    1 << (bits - 1)
}
