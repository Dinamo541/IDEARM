//! The Microsoft family: MASM 6.11 (ML), LINK 5.31 and CodeView.

mod link_diagnostics;
mod link_linker;
mod masm_assembler;
mod masm_diagnostics;
mod provider;

pub use link_diagnostics::MasmLinkerDiagnosticParser;
pub use link_linker::MasmLinkerAdapter;
pub use masm_assembler::MasmAssemblerAdapter;
pub use masm_diagnostics::MasmDiagnosticParser;
pub use provider::Microsoft16ToolchainProvider;

use idearm_domain::diagnostic::Severity;

/// The severity Microsoft tools name as `fatal error`, `error` or `warning`.
fn severity(word: &str) -> Severity {
    let word = word.to_ascii_lowercase();
    if word.contains("fatal") {
        Severity::Fatal
    } else if word.contains("error") {
        Severity::Error
    } else {
        Severity::Warning
    }
}
