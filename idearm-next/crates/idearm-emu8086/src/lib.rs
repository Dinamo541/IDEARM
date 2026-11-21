//! The built-in 8086 emulator: a real-mode CPU, the DOS and BIOS services student programs use,
//! a COM/MZ loader, a listing-based source map, a disassembler, and the debugger engine that
//! ties them together ([`debugger::Emu8086Debugger`]).
//!
//! Nothing here knows about the UI or about the debug ports of the domain; an adapter wraps the
//! engine for those.

pub mod cpu;
pub mod debugger;
pub mod disassembler;
pub mod dos;
pub mod loader;
pub mod memory;
pub mod modrm;
pub mod opcodes;
pub mod registers;
pub mod source_map;
pub mod watch;

pub use cpu::{Cpu8086, Fault, InterruptHandler, NoInterruptHandler, State};
pub use debugger::{DebugControl, Emu8086Debugger, EngineEvent, StopReason};
pub use dos::{DosInterruptHandler, KeyStroke, Keyboard};
pub use loader::LoadedProgram;
pub use memory::RealModeMemory;
pub use registers::CpuRegisters;
pub use source_map::{SourceLocation, SourceMap};
