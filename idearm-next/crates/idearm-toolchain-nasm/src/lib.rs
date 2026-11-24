//! The NASM toolchain: the Netwide Assembler and GNU ld, for 32-bit and 64-bit
//! Windows PE programs and Linux ELF programs. Both tools run on the host.

mod assembler;
mod diagnostics;
mod linker;
mod linker_diagnostics;
mod native_host;
mod provider;

pub use assembler::NasmAssemblerAdapter;
pub use diagnostics::NasmDiagnosticParser;
pub use linker::GnuLinkerAdapter;
pub use linker_diagnostics::GnuLinkerDiagnosticParser;
pub use provider::NasmToolchainProvider;

/// The lines of a tool's output, whatever line ending it used.
fn lines(output: &str) -> impl Iterator<Item = &str> {
    output.split(['\r', '\n'])
}
