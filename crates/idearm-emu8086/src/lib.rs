//! The built-in 8086 emulator: a real-mode CPU, the DOS and BIOS services student programs use,
//! a COM/MZ loader, a listing-based source map, a disassembler, and the debugger engine that
//! ties them together ([`debugger::Emu8086Debugger`]).
//!
//! The engine knows nothing about the debug ports of the domain: [`session::Emu8086DebugSession`]
//! runs it on a worker thread as a `DebugSession`, and
//! [`provider::Emu8086DebugEnvironmentProvider`] starts one from a build's program and listings.

pub mod cpu;
pub mod debugger;
pub mod disassembler;
pub mod dos;
pub mod loader;
pub mod memory;
pub mod modrm;
pub mod opcodes;
pub mod provider;
pub mod registers;
pub mod session;
pub mod source_map;
pub mod watch;

pub use cpu::{Cpu8086, Fault, InterruptHandler, NoInterruptHandler, State};
pub use debugger::{DebugControl, Emu8086Debugger, EngineEvent, StopReason};
pub use dos::{DosInterruptHandler, KeyStroke, Keyboard};
pub use loader::LoadedProgram;
pub use memory::RealModeMemory;
pub use provider::Emu8086DebugEnvironmentProvider;
pub use registers::CpuRegisters;
pub use session::Emu8086DebugSession;
pub use source_map::{SourceLocation, SourceMap};
