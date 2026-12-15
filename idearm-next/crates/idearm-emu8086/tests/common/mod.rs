//! The machine the emulator tests share: code at 1000:0000, data at 2000h, stack at 3000:FFFEh.

#![allow(dead_code)]

use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use idearm_domain::debug::Breakpoint;
use idearm_domain::diagnostic::Diagnostic;
use idearm_emu8086::{
    Cpu8086, CpuRegisters, DosInterruptHandler, Emu8086Debugger, EngineEvent, LoadedProgram, RealModeMemory, SourceMap,
    StopReason,
};

pub fn machine() -> Cpu8086 {
    let registers = CpuRegisters {
        cs: 0x1000,
        ip: 0x0000,
        ds: 0x2000,
        es: 0x2000,
        ss: 0x3000,
        sp: 0xFFFE,
        ..CpuRegisters::new()
    };
    Cpu8086::new(registers, RealModeMemory::new())
}

/// Writes machine code at `CS:0000`.
pub fn write_code(cpu: &mut Cpu8086, bytes: &[u8]) {
    for (index, &byte) in bytes.iter().enumerate() {
        cpu.memory.write8(cpu.registers.cs, index as u16, byte);
    }
}

pub fn program() -> LoadedProgram {
    LoadedProgram {
        load_segment: 0x1000,
        program_segment: 0x1000,
        initial_cs: 0x1000,
        initial_ip: 0x0000,
        initial_ss: 0x3000,
        initial_sp: 0xFFFE,
        initial_ds: 0x2000,
        initial_es: 0x2000,
        is_com: true,
    }
}

pub fn breakpoint(path: &str, line: u32, enabled: bool) -> Breakpoint {
    Breakpoint::new(path, line, enabled).unwrap()
}

/// A source map of `MAIN.ASM` from `(line, offset)` pairs.
pub fn main_asm(lines: &[(u32, u16)]) -> SourceMap {
    let mut map = SourceMap::new();
    for &(line, offset) in lines {
        map.add_mapping("MAIN.ASM", line, offset);
    }
    map
}

/// Everything a debugger reported, shared with the test.
#[derive(Clone, Default)]
pub struct Events(Arc<Mutex<Vec<EngineEvent>>>);

impl Events {
    pub fn all(&self) -> Vec<EngineEvent> {
        self.0.lock().unwrap().clone()
    }

    pub fn outputs(&self) -> Vec<String> {
        self.all()
            .into_iter()
            .filter_map(|event| match event {
                EngineEvent::Output(text) => Some(text),
                EngineEvent::Problem(_) => None,
            })
            .collect()
    }

    pub fn problems(&self) -> Vec<Diagnostic> {
        self.all()
            .into_iter()
            .filter_map(|event| match event {
                EngineEvent::Problem(diagnostic) => Some(diagnostic),
                EngineEvent::Output(_) => None,
            })
            .collect()
    }
}

/// A debugger over `cpu`, as the Java tests build their session.
pub fn debugger(cpu: Cpu8086, source_map: SourceMap, breakpoints: &[Breakpoint]) -> (Emu8086Debugger, Events) {
    let events = Events::default();
    let sink = events.clone();
    let debugger = Emu8086Debugger::new(
        cpu,
        DosInterruptHandler::new(),
        program(),
        source_map,
        breakpoints,
        move |event| sink.0.lock().unwrap().push(event),
    );
    (debugger, events)
}

/// Resumes on another thread, as an IDE does, and gives the debugger back with why it stopped.
pub fn resume_in_background(mut debugger: Emu8086Debugger) -> std::thread::JoinHandle<(Emu8086Debugger, StopReason)> {
    std::thread::spawn(move || {
        let reason = debugger.resume();
        (debugger, reason)
    })
}

/// The line the debugger is stopped on; 0 when the listing does not know.
pub fn line(debugger: &Emu8086Debugger) -> u32 {
    debugger.location().map_or(0, |location| location.line)
}

/// A file of the repository's `fixtures/listings` folder.
pub fn listing_fixture(assembler: &str, name: &str) -> PathBuf {
    [
        env!("CARGO_MANIFEST_DIR"),
        "..",
        "..",
        "..",
        "fixtures",
        "listings",
        assembler,
        name,
    ]
    .iter()
    .collect()
}

/// Listings are in the DOS code page; every byte is read as the character with that code.
pub fn read_latin1(path: &std::path::Path) -> String {
    std::fs::read(path).unwrap().into_iter().map(char::from).collect()
}
