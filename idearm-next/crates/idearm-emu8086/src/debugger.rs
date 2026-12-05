//! The debugger engine of the built-in emulator: one loaded program, its breakpoints, and the
//! commands and queries a debug session needs.
//!
//! The engine is synchronous and owns everything it runs. A command ([`Emu8086Debugger::resume`],
//! the steps) blocks until the program stops and says why with a [`StopReason`]; console output
//! and problems reach the [`EngineEvent`] sink while it runs. To drive it from an IDE, run the
//! commands on a worker thread and keep two handles on the calling side:
//!
//! - [`DebugControl`], to pause or stop a program that is running;
//! - [`Keyboard`], to type while it runs.
//!
//! A program that reads the keyboard with nothing typed stops with
//! [`StopReason::WaitingForInput`]; type, then call [`Emu8086Debugger::continue_after_input`] to
//! go on with the command that was interrupted.

use std::collections::HashSet;
use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use idearm_domain::debug::{Breakpoint, CallFrame, DebugCapability, DisasmLine, MemoryView, RegisterState, StackFrame};
use idearm_domain::diagnostic::{Diagnostic, Location, Severity};

use crate::cpu::{BREAKPOINT, Cpu8086, State};
use crate::disassembler;
use crate::dos::{DosInterruptHandler, Keyboard};
use crate::loader::{self, LoadedProgram};
use crate::memory::RealModeMemory;
use crate::registers::CpuRegisters;
use crate::source_map::{SourceLocation, SourceMap};
use crate::watch;

/// The exit code of a program that was continued past a fault.
pub const FAULT_EXIT_CODE: i32 = 255;

/// The tool name on the diagnostics the engine reports.
pub const TOOL: &str = "emu8086";

/// While a program runs, its output is flushed to the sink at least this often, in
/// instructions, so a slow trickle of characters still shows up promptly.
const FLUSH_INTERVAL: u32 = 0x1_0000;

/// What the engine reports while a command runs.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EngineEvent {
    /// Text the program printed, in chunks rather than one event per character.
    Output(String),
    /// A fault that stopped the program (an error, located on the failing instruction) or a
    /// service the emulator does not provide (a warning; the program goes on).
    Problem(Diagnostic),
}

/// Why a command returned.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StopReason {
    /// The program is stopped where [`Emu8086Debugger::location`] says: a step ended, a
    /// breakpoint or `INT 3` was reached, a pause was requested, or an instruction faulted (an
    /// [`EngineEvent::Problem`] was sent first; continuing from there ends the program).
    Paused,
    /// The program reads the keyboard and nothing is typed.
    WaitingForInput,
    /// The program ended on its own.
    Exited { exit_code: i32, message: String },
    /// The session was stopped. No exit code is reported.
    Stopped,
}

/// Pauses or stops a running program from another thread.
#[derive(Debug, Clone, Default)]
pub struct DebugControl {
    flags: Arc<ControlFlags>,
}

#[derive(Debug, Default)]
struct ControlFlags {
    pause: AtomicBool,
    stop: AtomicBool,
}

impl DebugControl {
    /// Asks the command in progress to return [`StopReason::Paused`] before its next
    /// instruction. A request made while nothing runs is forgotten when the next command starts.
    pub fn request_pause(&self) {
        self.flags.pause.store(true, Ordering::Relaxed);
    }

    /// Ends the session: the command in progress, and every later one, returns
    /// [`StopReason::Stopped`].
    pub fn request_stop(&self) {
        self.flags.stop.store(true, Ordering::Relaxed);
    }
}

/// What a command runs until, besides breakpoints, pauses and the end of the program.
#[derive(Debug, Clone, Copy)]
enum Goal {
    /// One instruction.
    Step,
    /// The instruction after a call, back in the frame that made it.
    ReturnTo {
        cs: u16,
        ip: u16,
        depth: i32,
    },
    /// A return out of the frame at `depth`.
    LeaveFrame {
        depth: i32,
    },
    Continue,
}

pub struct Emu8086Debugger {
    cpu: Cpu8086,
    dos: DosInterruptHandler,
    program: LoadedProgram,
    source_map: SourceMap,
    /// Code offsets of the enabled breakpoints, in the program's code segment.
    breakpoints: HashSet<u16>,
    control: DebugControl,
    events: Box<dyn FnMut(EngineEvent) + Send>,
    /// Set once the program exited or was stopped; commands then only repeat it.
    finished: Option<StopReason>,
    /// The command that was waiting for the keyboard.
    interrupted: Option<Goal>,
}

impl Emu8086Debugger {
    /// Loads an executable (MZ `.EXE`, or `.COM` when there is no MZ header) into a fresh
    /// machine, stopped on its entry point.
    pub fn launch(
        image: &[u8],
        args: &[String],
        source_map: SourceMap,
        breakpoints: &[Breakpoint],
        events: impl FnMut(EngineEvent) + Send + 'static,
    ) -> Self {
        let mut registers = CpuRegisters::new();
        let mut memory = RealModeMemory::new();
        let program = loader::load_program(image, &mut memory, &mut registers, args);
        let cpu = Cpu8086::new(registers, memory);
        Self::new(
            cpu,
            DosInterruptHandler::new(),
            program,
            source_map,
            breakpoints,
            events,
        )
    }

    /// [`Self::launch`] for an executable on disk.
    pub fn launch_file(
        executable: &Path,
        args: &[String],
        source_map: SourceMap,
        breakpoints: &[Breakpoint],
        events: impl FnMut(EngineEvent) + Send + 'static,
    ) -> std::io::Result<Self> {
        let image = std::fs::read(executable)?;
        Ok(Self::launch(&image, args, source_map, breakpoints, events))
    }

    /// Debugs a machine that is already set up, stopped where its `CS:IP` point. Keyboard reads
    /// wait for keys from here on.
    pub fn new(
        cpu: Cpu8086,
        mut dos: DosInterruptHandler,
        program: LoadedProgram,
        source_map: SourceMap,
        breakpoints: &[Breakpoint],
        events: impl FnMut(EngineEvent) + Send + 'static,
    ) -> Self {
        dos.enable_interactive_input();
        let mut debugger = Self {
            cpu,
            dos,
            program,
            source_map,
            breakpoints: HashSet::new(),
            control: DebugControl::default(),
            events: Box::new(events),
            finished: None,
            interrupted: None,
        };
        debugger.set_breakpoints(breakpoints);
        debugger
    }

    /// What this debugger can do, for the UI to offer.
    pub fn capabilities() -> &'static [DebugCapability] {
        &[
            DebugCapability::Step,
            DebugCapability::Pause,
            DebugCapability::Breakpoints,
            DebugCapability::Registers,
            DebugCapability::Memory,
            DebugCapability::Watches,
            DebugCapability::CallStack,
            DebugCapability::ProgramInput,
            DebugCapability::Disassembly,
        ]
    }

    /// A handle that pauses or stops the program from another thread.
    pub fn control(&self) -> DebugControl {
        self.control.clone()
    }

    /// A handle that types on the program's keyboard from another thread.
    pub fn keyboard(&self) -> Keyboard {
        self.dos.keyboard().clone()
    }

    /// Types `text` on the program's keyboard. `ESC [ A` to `ESC [ D` are the arrow keys.
    pub fn send_input(&self, text: &str) {
        self.dos.provide_input(text);
    }

    /// Replaces the breakpoints. Disabled ones, and lines that hold no instruction, are ignored;
    /// a breakpoint belongs to the program's code segment and stops nowhere else.
    pub fn set_breakpoints(&mut self, breakpoints: &[Breakpoint]) {
        self.breakpoints = breakpoints
            .iter()
            .filter(|breakpoint| breakpoint.enabled)
            .filter_map(|breakpoint| self.source_map.find_offset(breakpoint.path(), breakpoint.line()))
            .collect();
    }

    // --- Commands ---

    /// Executes one instruction, entering calls and interrupt handlers of the program.
    pub fn step_into(&mut self) -> StopReason {
        self.run(Goal::Step)
    }

    /// Executes one instruction; a call or software interrupt runs until it returns.
    pub fn step_over(&mut self) -> StopReason {
        let registers = &self.cpu.registers;
        let goal = match call_length(&self.cpu.memory, registers.cs, registers.ip) {
            Some(length) => Goal::ReturnTo {
                cs: registers.cs,
                ip: registers.ip.wrapping_add(length),
                depth: self.cpu.call_depth(),
            },
            None => Goal::Step,
        };
        self.run(goal)
    }

    /// Runs until the current procedure returns to its caller.
    pub fn step_out(&mut self) -> StopReason {
        self.run(Goal::LeaveFrame {
            depth: self.cpu.call_depth(),
        })
    }

    /// Runs until a breakpoint, a pause, a keyboard read or the end of the program. The
    /// instruction it starts on always executes, so a breakpoint there does not stop it again.
    pub fn resume(&mut self) -> StopReason {
        self.run(Goal::Continue)
    }

    /// Goes on with the command that returned [`StopReason::WaitingForInput`], now that keys
    /// were typed. Returns it again when the keyboard is still empty, and
    /// [`StopReason::Paused`] when no command was waiting.
    pub fn continue_after_input(&mut self) -> StopReason {
        match self.interrupted.take() {
            Some(goal) => self.run(goal),
            None => self.finished.clone().unwrap_or(StopReason::Paused),
        }
    }

    /// Ends the session. A program that already exited keeps its exit.
    pub fn stop(&mut self) -> StopReason {
        self.dos.flush_output();
        self.forward_events();
        self.finish(StopReason::Stopped)
    }

    // --- Queries ---

    /// Whether the program exited or the session was stopped.
    pub fn is_finished(&self) -> bool {
        self.finished.is_some()
    }

    /// Whether the program is stopped on a keyboard read.
    pub fn is_waiting_for_input(&self) -> bool {
        self.cpu.state() == State::WaitingForInput
    }

    /// The source line of the instruction at `CS:IP`, when the listing knows it.
    pub fn location(&self) -> Option<SourceLocation> {
        self.location_of(self.cpu.registers.cs, self.cpu.registers.ip).cloned()
    }

    pub fn registers(&self) -> RegisterState {
        self.cpu.registers.to_register_state()
    }

    pub fn read_memory(&self, segment: u16, offset: u16, length: usize) -> MemoryView {
        MemoryView::segmented(segment, offset, self.cpu.memory.read_block(segment, offset, length))
    }

    /// The `count` words on top of the stack, from `SS:SP` up.
    pub fn stack(&self, count: usize) -> Vec<StackFrame> {
        let (ss, sp) = (self.cpu.registers.ss, self.cpu.registers.sp);
        (0..count)
            .map(|index| {
                let offset = sp.wrapping_add((index * 2) as u16);
                StackFrame {
                    offset_from_sp: (index * 2) as i32,
                    segment: ss,
                    offset,
                    value: self.cpu.memory.read16(ss, offset),
                }
            })
            .collect()
    }

    /// The call stack, at most `depth` frames: where execution is, then the callers.
    ///
    /// The callers are found by following standard near-call frames (`[BP]` is the caller's BP,
    /// `[BP+2]` the return offset), which is a heuristic: a procedure without `PUSH BP / MOV BP,
    /// SP`, a far call or an interrupt handler ends the chain. Function names are unknown (`??`)
    /// because the emulator has no symbols.
    pub fn call_stack(&self, depth: usize) -> Vec<CallFrame> {
        let registers = &self.cpu.registers;
        let mut frames = Vec::new();
        if depth == 0 {
            return frames;
        }
        frames.push(self.call_frame(0, registers.ip));

        let mut bp = registers.bp;
        let mut visited = HashSet::new();
        while frames.len() < depth {
            // A frame pointer outside the live stack, or one seen before, is not a frame.
            if bp == 0 || bp < registers.sp || bp >= 0xFFFE || !visited.insert(bp) {
                break;
            }
            let caller_bp = self.cpu.memory.read16(registers.ss, bp);
            let return_ip = self.cpu.memory.read16(registers.ss, bp.wrapping_add(2));
            frames.push(self.call_frame(frames.len() as u32, return_ip));
            bp = caller_bp;
        }
        frames
    }

    /// The next `count` instructions from `CS:IP`; the first is the one about to run.
    pub fn disassemble(&self, count: usize) -> Vec<DisasmLine> {
        let cs = self.cpu.registers.cs;
        let mut offset = self.cpu.registers.ip;
        (0..count)
            .map(|index| {
                let instruction = disassembler::decode_at(&self.cpu.memory, cs, offset);
                let bytes: Vec<String> = self
                    .cpu
                    .memory
                    .read_block(cs, offset, instruction.length)
                    .iter()
                    .map(|byte| format!("{byte:02X}"))
                    .collect();
                let line = DisasmLine {
                    location: format!("{cs:04X}:{offset:04X}"),
                    bytes: bytes.join(" "),
                    text: instruction.text,
                    current: index == 0,
                };
                offset = offset.wrapping_add(instruction.length as u16);
                line
            })
            .collect()
    }

    /// Evaluates a watch (see [`crate::watch`]); `None` when it cannot be read here.
    pub fn evaluate_expression(&self, expression: &str) -> Option<String> {
        let data = |name: &str| self.source_map.find_data_name(name);
        watch::evaluate(expression, &self.cpu.registers, &self.cpu.memory, &data)
    }

    /// The value of the variable defined on a source line, read through DS as one or two
    /// bytes. `None` for a line that defines no data and for any other size.
    pub fn evaluate_variable(&self, file: &str, line: u32, byte_size: usize) -> Option<u64> {
        let offset = self.source_map.find_data_offset(file, line)?;
        let ds = self.cpu.registers.ds;
        match byte_size {
            1 => Some(u64::from(self.cpu.memory.read8(ds, offset))),
            2 => Some(u64::from(self.cpu.memory.read16(ds, offset))),
            _ => None,
        }
    }

    /// Whether the instruction at `CS:IP` is a call or a software interrupt, which Step Over
    /// runs to its return instead of executing one instruction.
    pub fn is_at_call(&self) -> bool {
        call_length(&self.cpu.memory, self.cpu.registers.cs, self.cpu.registers.ip).is_some()
    }

    /// The tail of everything the program printed.
    pub fn captured_output(&self) -> &str {
        self.dos.captured_output()
    }

    pub fn instructions_executed(&self) -> u64 {
        self.cpu.instructions_executed()
    }

    /// The exit code, once the program ended on its own.
    pub fn exit_code(&self) -> Option<i32> {
        match self.finished {
            Some(StopReason::Exited { exit_code, .. }) => Some(exit_code),
            _ => None,
        }
    }

    /// The emulated machine, for anything the queries above do not cover.
    pub fn cpu(&self) -> &Cpu8086 {
        &self.cpu
    }

    /// The emulated machine, to change a register or memory while the program is stopped.
    pub fn cpu_mut(&mut self) -> &mut Cpu8086 {
        &mut self.cpu
    }

    pub fn program(&self) -> &LoadedProgram {
        &self.program
    }

    // --- The run loop ---

    fn run(&mut self, goal: Goal) -> StopReason {
        if let Some(finished) = &self.finished {
            return finished.clone();
        }
        self.interrupted = None;
        // A pause asked for while nothing ran has nothing left to pause.
        self.control.flags.pause.store(false, Ordering::Relaxed);

        match self.cpu.state() {
            // The fault was reported when it happened; the program cannot go past it.
            State::Faulted => {
                let message = self.cpu.fault().map(|fault| fault.message.clone()).unwrap_or_default();
                return self.finish(StopReason::Exited {
                    exit_code: FAULT_EXIT_CODE,
                    message,
                });
            }
            State::WaitingForInput => {
                if self.dos.keyboard().is_empty() && !self.control.flags.stop.load(Ordering::Relaxed) {
                    self.interrupted = Some(goal);
                    return StopReason::WaitingForInput;
                }
                self.cpu.input_arrived();
            }
            _ => {}
        }

        let mut first_instruction = true;
        let mut since_flush = 0;
        loop {
            if self.control.flags.stop.load(Ordering::Relaxed) {
                return self.stop();
            }
            if !first_instruction && (self.control.flags.pause.swap(false, Ordering::Relaxed) || self.at_breakpoint()) {
                return self.pause();
            }
            first_instruction = false;

            self.cpu.step(&mut self.dos);

            since_flush += 1;
            if since_flush >= FLUSH_INTERVAL {
                since_flush = 0;
                self.dos.flush_output();
            }
            self.forward_events();

            match self.cpu.state() {
                State::Running => {}
                State::WaitingForInput => {
                    // The keyboard service flushed the prompt, and it was forwarded just above.
                    self.interrupted = Some(goal);
                    return StopReason::WaitingForInput;
                }
                State::Halted | State::Terminated => {
                    let exit_code = i32::from(self.cpu.exit_code());
                    let message = if self.cpu.state() == State::Halted {
                        "The program halted the CPU (HLT).".to_string()
                    } else {
                        format!("The program exited with code {exit_code}.")
                    };
                    self.dos.flush_output();
                    self.forward_events();
                    return self.finish(StopReason::Exited { exit_code, message });
                }
                State::Faulted => {
                    if self.cpu.fault().is_some_and(|fault| fault.code == BREAKPOINT) {
                        // INT 3 is a breakpoint the program carries: stop after it, ready to go on.
                        self.cpu.continue_after_breakpoint();
                    } else {
                        self.report_fault();
                    }
                    return self.pause();
                }
            }

            let reached = match goal {
                Goal::Step => true,
                Goal::ReturnTo { cs, ip, depth } => {
                    // The depth check keeps a recursive routine from stopping on the same
                    // address one level down.
                    self.cpu.registers.cs == cs && self.cpu.registers.ip == ip && self.cpu.call_depth() <= depth
                }
                Goal::LeaveFrame { depth } => self.cpu.call_depth() < depth,
                Goal::Continue => false,
            };
            if reached {
                return self.pause();
            }
        }
    }

    fn pause(&mut self) -> StopReason {
        self.dos.flush_output();
        self.forward_events();
        StopReason::Paused
    }

    fn finish(&mut self, reason: StopReason) -> StopReason {
        self.finished.get_or_insert(reason).clone()
    }

    fn at_breakpoint(&self) -> bool {
        self.cpu.registers.cs == self.program.initial_cs && self.breakpoints.contains(&self.cpu.registers.ip)
    }

    /// Hands the sink what the DOS services produced: flushed output, and the services the
    /// program used that the emulator does not provide.
    fn forward_events(&mut self) {
        if self.dos.has_output() {
            for chunk in self.dos.take_output() {
                (self.events)(EngineEvent::Output(chunk));
            }
        }
        if self.dos.has_problems() {
            // The INT that asked for the service is the instruction that just ran.
            let location = self.diagnostic_location(self.cpu.registers.cs, self.cpu.instruction_ip());
            for problem in self.dos.take_problems() {
                let diagnostic = Diagnostic::new(
                    Severity::Warning,
                    problem.code,
                    problem.message,
                    location.clone(),
                    TOOL,
                    "",
                )
                .with_arguments(problem.arguments);
                (self.events)(EngineEvent::Problem(diagnostic));
            }
        }
    }

    fn report_fault(&mut self) {
        let Some(fault) = self.cpu.fault().cloned() else {
            return;
        };
        let location = self.diagnostic_location(fault.cs, fault.ip);
        let diagnostic = Diagnostic::new(Severity::Error, fault.code, fault.message, location, TOOL, "")
            .with_arguments(fault.arguments);
        (self.events)(EngineEvent::Problem(diagnostic));
    }

    fn location_of(&self, cs: u16, ip: u16) -> Option<&SourceLocation> {
        // The listing gives offsets in the program's code segment; the same offset elsewhere is
        // other code.
        if cs == self.program.initial_cs {
            self.source_map.find_location(ip)
        } else {
            None
        }
    }

    fn diagnostic_location(&self, cs: u16, ip: u16) -> Option<Location> {
        self.location_of(cs, ip)
            .map(|location| Location::new(location.file.clone(), Some(location.line), None))
    }

    fn call_frame(&self, level: u32, ip: u16) -> CallFrame {
        let cs = self.cpu.registers.cs;
        let address = format!("{cs:04X}:{ip:04X}");
        match self.location_of(cs, ip) {
            Some(location) => CallFrame::new(level, &address, "", &location.file, location.line),
            None => CallFrame::new(level, &address, "", "", 0),
        }
    }
}

/// The length of the call or software interrupt at `segment:offset`, prefixes included, or
/// `None` when the instruction there is neither.
fn call_length(memory: &RealModeMemory, segment: u16, offset: u16) -> Option<u16> {
    let byte = |index: u16| memory.read8(segment, offset.wrapping_add(index));

    let mut prefixes = 0;
    while prefixes < 4 && matches!(byte(prefixes), 0x26 | 0x2E | 0x36 | 0x3E | 0xF0) {
        prefixes += 1;
    }
    let length = match byte(prefixes) {
        0xE8 => 3,        // CALL near
        0x9A => 5,        // CALL far
        0xCD => 2,        // INT n
        0xCC | 0xCE => 1, // INT 3, INTO
        0xFF => {
            // CALL near or far through a register or memory operand.
            let modrm = byte(prefixes + 1);
            if !matches!((modrm >> 3) & 7, 2 | 3) {
                return None;
            }
            let displacement = match (modrm >> 6, modrm & 7) {
                (0, 6) | (2, _) => 2,
                (1, _) => 1,
                _ => 0,
            };
            2 + displacement
        }
        _ => return None,
    };
    Some(prefixes + length)
}
