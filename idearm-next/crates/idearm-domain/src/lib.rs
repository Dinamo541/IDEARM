//! IDEARM domain: the project model, build and debug rules, and the ports the
//! infrastructure implements. This crate does no I/O and knows nothing about the UI.

pub mod debug;
pub mod diagnostic;

/// A value that breaks a domain rule.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DomainError(pub String);

impl std::fmt::Display for DomainError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for DomainError {}
