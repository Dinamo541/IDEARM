//! Parses the output of the Netwide Assembler (NASM). Typical formats:
//!
//! ```text
//! file.asm:12: error: expression syntax error
//! file.asm:24: warning: user warning [-w+user]
//! file.asm: fatal: unable to open input file
//! ```

use std::sync::LazyLock;

use idearm_domain::diagnostic::{Diagnostic, Location, Severity};
use idearm_domain::port::DiagnosticParser;
use regex::Regex;

use crate::lines;

static WITH_LINE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?i)^(.+?):(\d+):\s*(error|fatal|warning):\s*(.*)$").unwrap());
static WITHOUT_LINE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?i)^(.+?):\s*(error|fatal|warning):\s*(.*)$").unwrap());

#[derive(Debug, Clone, Copy, Default)]
pub struct NasmDiagnosticParser;

impl DiagnosticParser for NasmDiagnosticParser {
    fn parse(&self, output: &str, source_paths: &dyn Fn(&str) -> String) -> Vec<Diagnostic> {
        let mut result = Vec::new();
        for raw in lines(output) {
            let line = raw.trim();
            if let Some(located) = WITH_LINE.captures(line) {
                let location = Location::new(source_paths(located[1].trim()), located[2].parse().ok(), None);
                result.push(Diagnostic::new(
                    severity(&located[3]),
                    "",
                    located[4].trim(),
                    Some(location),
                    "nasm",
                    raw,
                ));
                continue;
            }
            if let Some(plain) = WITHOUT_LINE.captures(line) {
                let path = plain[1].trim();
                // NASM names itself, not a file, when the problem is in its command line.
                let location =
                    (!path.eq_ignore_ascii_case("nasm")).then(|| Location::new(source_paths(path), None, None));
                result.push(Diagnostic::new(
                    severity(&plain[2]),
                    "",
                    plain[3].trim(),
                    location,
                    "nasm",
                    raw,
                ));
            }
        }
        result
    }
}

/// NASM's `fatal` stops the build exactly as an `error` does.
fn severity(word: &str) -> Severity {
    if word.eq_ignore_ascii_case("warning") {
        Severity::Warning
    } else {
        Severity::Error
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(output: &str) -> Vec<Diagnostic> {
        NasmDiagnosticParser.parse(output, &|path: &str| path.to_string())
    }

    #[test]
    fn parses_standard_error_with_line() {
        let diagnostics = parse("src/main.asm:15: error: symbol `undefined_label' undefined\n");
        assert_eq!(diagnostics.len(), 1);
        let diagnostic = &diagnostics[0];
        assert_eq!(diagnostic.severity, Severity::Error);
        assert_eq!(diagnostic.location, Some(Location::new("src/main.asm", Some(15), None)));
        assert!(diagnostic.message.contains("undefined_label"));
        assert_eq!(diagnostic.tool, "nasm");
    }

    #[test]
    fn parses_warning_with_line() {
        let diagnostics = parse("src/main.asm:22: warning: label alone on a line without a colon [-w+orphan-labels]\n");
        assert_eq!(diagnostics.len(), 1);
        assert_eq!(diagnostics[0].severity, Severity::Warning);
        assert_eq!(
            diagnostics[0].location,
            Some(Location::new("src/main.asm", Some(22), None))
        );
    }

    #[test]
    fn parses_fatal_error_without_line() {
        let diagnostics = parse("missing.asm: fatal: unable to open input file\n");
        assert_eq!(diagnostics.len(), 1);
        assert_eq!(diagnostics[0].severity, Severity::Error);
        assert_eq!(diagnostics[0].location, Some(Location::new("missing.asm", None, None)));
    }

    #[test]
    fn a_problem_in_the_command_line_has_no_location() {
        let diagnostics = parse("nasm: fatal: no input file specified\r\n");
        assert_eq!(diagnostics.len(), 1);
        assert_eq!(diagnostics[0].location, None);
        assert_eq!(diagnostics[0].message, "no input file specified");
    }

    #[test]
    fn ignores_empty_output() {
        assert!(parse("").is_empty());
        assert!(parse("  \n").is_empty());
    }
}
