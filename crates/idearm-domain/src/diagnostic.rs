//! Problems reported by a tool or by the IDE's own linter.

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Severity {
    Info,
    Warning,
    Error,
    Fatal,
}

impl Severity {
    /// The name in files and in what scripts read. It never changes: `tools.toml`, the command line's JSON
    /// and the contract carry it.
    pub fn name(self) -> &'static str {
        match self {
            Severity::Info => "INFO",
            Severity::Warning => "WARNING",
            Severity::Error => "ERROR",
            Severity::Fatal => "FATAL",
        }
    }
}

/// A place in a source file. Line, column and length are 1-based when present.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Location {
    pub path: String,
    pub line: Option<u32>,
    pub column: Option<u32>,
    pub length: Option<u32>,
}

impl Location {
    pub fn new(path: impl Into<String>, line: Option<u32>, column: Option<u32>) -> Self {
        Self {
            path: path.into(),
            line,
            column,
            length: None,
        }
    }

    pub fn with_length(mut self, length: u32) -> Self {
        self.length = Some(length);
        self
    }

    /// A location whose line, column and length were checked to be positive: an
    /// absent value is `None`, never an invented line zero.
    pub fn checked(
        path: impl Into<String>,
        line: Option<u32>,
        column: Option<u32>,
        length: Option<u32>,
    ) -> Result<Self, crate::DomainError> {
        if [line, column, length].contains(&Some(0)) {
            return Err(crate::DomainError(
                "Source line, column and length must be positive.".into(),
            ));
        }
        Ok(Self {
            path: path.into(),
            line,
            column,
            length,
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Diagnostic {
    pub severity: Severity,
    /// Stable code; the UI uses it as the localization key.
    pub code: String,
    pub message: String,
    pub location: Option<Location>,
    pub tool: String,
    pub raw_line: String,
    /// Values the localized message interpolates.
    pub arguments: Vec<String>,
}

impl Diagnostic {
    pub fn new(
        severity: Severity,
        code: impl Into<String>,
        message: impl Into<String>,
        location: Option<Location>,
        tool: impl Into<String>,
        raw_line: impl Into<String>,
    ) -> Self {
        Self {
            severity,
            code: code.into(),
            message: message.into(),
            location,
            tool: tool.into(),
            raw_line: raw_line.into(),
            arguments: Vec::new(),
        }
    }

    pub fn with_arguments(mut self, arguments: Vec<String>) -> Self {
        self.arguments = arguments;
        self
    }

    /// Whether this problem stops a build or a run.
    pub fn is_error(&self) -> bool {
        self.severity >= Severity::Error
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn carries_the_span_of_the_problem_when_one_is_known() {
        let location = Location::new("main.asm", Some(12), Some(5)).with_length(3);
        assert_eq!(
            (location.line, location.column, location.length),
            (Some(12), Some(5), Some(3))
        );
    }

    #[test]
    fn has_no_span_when_only_the_line_and_column_are_known() {
        // What every assembler reports: it names the line, never how wide the problem is.
        assert_eq!(Location::new("main.asm", Some(12), Some(5)).length, None);
    }

    #[test]
    fn rejects_a_span_that_covers_nothing() {
        assert!(Location::checked("main.asm", Some(1), Some(1), Some(0)).is_err());
        assert!(Location::checked("main.asm", Some(0), None, None).is_err());
        assert!(Location::checked("main.asm", Some(1), None, None).is_ok());
    }

    #[test]
    fn errors_and_fatal_problems_stop_a_build() {
        let problem = |severity| Diagnostic::new(severity, "code", "message", None, "idearm", "");
        assert!(problem(Severity::Error).is_error() && problem(Severity::Fatal).is_error());
        assert!(!problem(Severity::Warning).is_error() && !problem(Severity::Info).is_error());
    }
}
