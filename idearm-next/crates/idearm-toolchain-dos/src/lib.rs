//! The DOS toolchains: Borland TASM/TLINK and Microsoft MASM 6.11/LINK 5.31,
//! built, run and debugged inside DOSBox.
//!
//! Processes are started only through the domain ports (`ProcessExecutor`,
//! `ProcessLauncher`); this crate stages files and writes the batch and
//! configuration files the emulator reads.

pub mod borland;
pub mod dos_arguments;
pub mod execution;
pub mod microsoft;
pub mod resolution;

mod dialect;
mod dosbox_runner;
mod hybrid_runner;
mod path_mapper;
mod source_marks;
mod staging;
mod support;
mod tools;

pub use dialect::DosBoxDialect;
pub use dosbox_runner::DosBoxToolRunner;
pub use hybrid_runner::HybridToolRunner;
pub use path_mapper::PathMapper;

#[cfg(test)]
mod testing;
