//! IDEARM domain: the project model, build and debug rules, and the ports the
//! infrastructure implements. This crate does no I/O and knows nothing about the UI.

pub mod build;
pub mod debug;
pub mod diagnostic;
pub mod dist;
pub mod error;
pub mod execution;
pub mod files;
pub mod info;
pub mod model;
pub mod port;
#[cfg(test)]
mod testing;

pub use error::CodedError;

/// A value that breaks a domain rule.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DomainError(pub String);

impl std::fmt::Display for DomainError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for DomainError {}
