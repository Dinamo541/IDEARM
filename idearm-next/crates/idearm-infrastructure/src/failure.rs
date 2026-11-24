//! What an adapter's inner step fails with: an I/O error the adapter still has to
//! give a code to, or a failure that already has one.

use std::io;

use idearm_domain::CodedError;

pub(crate) enum Failure {
    Io(io::Error),
    Coded(CodedError),
}

impl Failure {
    /// The coded failure as it is, or the I/O error given a code by `wrap`.
    pub(crate) fn coded_or(self, wrap: impl FnOnce(io::Error) -> CodedError) -> CodedError {
        match self {
            Failure::Io(error) => wrap(error),
            Failure::Coded(error) => error,
        }
    }
}

impl From<io::Error> for Failure {
    fn from(error: io::Error) -> Self {
        Failure::Io(error)
    }
}

impl From<CodedError> for Failure {
    fn from(error: CodedError) -> Self {
        Failure::Coded(error)
    }
}

/// An I/O error that carries one of the IDE's own reasons, such as `path.link.disallowed: C:\x`.
pub(crate) fn reason(text: impl Into<String>) -> io::Error {
    io::Error::other(text.into())
}
