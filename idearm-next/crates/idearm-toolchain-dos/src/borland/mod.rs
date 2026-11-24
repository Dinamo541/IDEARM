//! The Borland family: Turbo Assembler, Turbo Link and Turbo Debugger.

mod provider;
mod tasm_assembler;
mod tasm_diagnostics;
mod tlink_diagnostics;
mod tlink_linker;

pub use provider::BorlandToolchainProvider;
pub use tasm_assembler::TasmAssemblerAdapter;
pub use tasm_diagnostics::TasmDiagnosticParser;
pub use tlink_diagnostics::TlinkDiagnosticParser;
pub use tlink_linker::TlinkLinkerAdapter;
