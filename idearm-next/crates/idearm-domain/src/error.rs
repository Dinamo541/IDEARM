//! The failure every port and use case reports.

use std::fmt;

/// The code of the failure a cancelled task ends with.
pub const TASK_CANCELLED: &str = "task.cancelled";

/// A failure the IDE explains to the user: a stable code, an English explanation
/// for logs and developers, and the values the explanation mentions (a path, a
/// tool name).
///
/// The user interface shows the text its language bundle defines for
/// `diagnostic.<code>`, filled with `arguments` in order; the English message is
/// the fallback for codes it does not translate.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CodedError {
    pub code: String,
    pub message: String,
    pub arguments: Vec<String>,
}

impl CodedError {
    pub fn new(code: impl Into<String>, message: impl Into<String>) -> Self {
        Self {
            code: code.into(),
            message: message.into(),
            arguments: Vec::new(),
        }
    }

    /// The values the message mentions, in the order the translated text uses them.
    pub fn with_arguments<I, S>(mut self, arguments: I) -> Self
    where
        I: IntoIterator<Item = S>,
        S: Into<String>,
    {
        self.arguments = arguments.into_iter().map(Into::into).collect();
        self
    }

    pub fn cancelled() -> Self {
        Self::new(TASK_CANCELLED, "The task was cancelled.")
    }

    pub fn is_cancellation(&self) -> bool {
        self.code == TASK_CANCELLED
    }
}

impl fmt::Display for CodedError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message)
    }
}

impl std::error::Error for CodedError {}
