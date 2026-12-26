//! Parses only tool diagnostics; banners and localized DOS shell output are not diagnostics.

use std::sync::LazyLock;

use idearm_domain::diagnostic::{Diagnostic, Location, Severity};
use idearm_domain::port::DiagnosticParser;
use regex::Regex;

use crate::support::lines;

static WITH_LINE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?i)^\*+(Error|Fatal|Warning)\*+\s+(.+?)\((\d+)\)\s+(.*)$").unwrap());
static WITHOUT_LINE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?i)^\*+(Error|Fatal|Warning)\*+\s+(.*)$").unwrap());
static MISSING_FILE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)Can't locate file:\s*(.+)$").unwrap());

#[derive(Debug, Clone, Copy, Default)]
pub struct TasmDiagnosticParser;

impl DiagnosticParser for TasmDiagnosticParser {
    fn parse(&self, output: &str, source_paths: &dyn Fn(&str) -> String) -> Vec<Diagnostic> {
        let mut result = Vec::new();
        for raw in lines(output) {
            let line = raw.trim();
            if let Some(located) = WITH_LINE.captures(line) {
                let location = Location::new(source_paths(&located[2]), located[3].parse().ok(), None);
                result.push(Diagnostic::new(
                    severity(&located[1]),
                    "",
                    &located[4],
                    Some(location),
                    "tasm",
                    raw,
                ));
                continue;
            }
            if let Some(plain) = WITHOUT_LINE.captures(line) {
                let location = MISSING_FILE
                    .captures(&plain[2])
                    .map(|missing| Location::new(source_paths(&missing[1]), None, None));
                result.push(Diagnostic::new(
                    severity(&plain[1]),
                    "",
                    &plain[2],
                    location,
                    "tasm",
                    raw,
                ));
            }
        }
        result
    }
}

/// The severity Borland tools name as `Error`, `Fatal` or `Warning`.
pub(super) fn severity(word: &str) -> Severity {
    match word.to_ascii_lowercase().as_str() {
        "fatal" => Severity::Fatal,
        "warning" => Severity::Warning,
        _ => Severity::Error,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::{fixture, identity};

    fn parse(case: &str) -> Vec<Diagnostic> {
        TasmDiagnosticParser.parse(&fixture(&format!("tasm-4.1/{case}.txt")), &identity)
    }

    #[test]
    fn parses_undefined_symbol_error_from_fixture() {
        let diagnostics = parse("ERRSYM");
        assert_eq!(diagnostics.len(), 1);
        let diagnostic = &diagnostics[0];
        assert_eq!(diagnostic.severity, Severity::Error);
        assert_eq!(diagnostic.tool, "tasm");
        assert_eq!(diagnostic.message, "Undefined symbol: PRINTNUMBER");
        let location = diagnostic.location.as_ref().unwrap();
        assert_eq!(location.path, "S:\\ERRSYM.ASM");
        assert_eq!(location.line, Some(12));
    }

    #[test]
    fn parses_syntax_error_from_fixture() {
        let diagnostics = parse("ERRSYN");
        let diagnostic = &diagnostics[0];
        assert_eq!(diagnostic.severity, Severity::Error);
        assert_eq!(diagnostic.location.as_ref().unwrap().line, Some(12));
        assert_eq!(diagnostic.message, "Illegal instruction");
    }

    #[test]
    fn parses_fatal_error_from_fixture() {
        let diagnostics = parse("NOEND");
        assert_eq!(diagnostics.len(), 1);
        let diagnostic = &diagnostics[0];
        assert_eq!(diagnostic.severity, Severity::Fatal);
        assert_eq!(diagnostic.message, "Unexpected end of file encountered");
        assert_eq!(diagnostic.location.as_ref().unwrap().line, Some(19));
    }

    #[test]
    fn parses_missing_file_fatal_from_fixture() {
        let diagnostics = parse("NOFILE");
        assert_eq!(diagnostics.len(), 1);
        let diagnostic = &diagnostics[0];
        assert_eq!(diagnostic.severity, Severity::Fatal);
        assert!(diagnostic.message.contains("Can't locate file"));
        assert_eq!(diagnostic.location.as_ref().unwrap().path, "S:\\NOFILE.ASM");
    }

    #[test]
    fn parses_warnings_from_fixture() {
        let diagnostics = parse("WARN");
        assert!(
            diagnostics
                .iter()
                .any(|diagnostic| diagnostic.severity == Severity::Warning)
        );
    }

    #[test]
    fn clean_build_produces_no_diagnostics() {
        assert!(parse("HELLO").is_empty());
    }

    #[test]
    fn a_staged_path_is_mapped_back_to_the_project_file() {
        let mapped = |path: &str| path.replace("S:\\", "project/");
        let diagnostics = TasmDiagnosticParser.parse("**Error** S:\\MAIN.ASM(4) Illegal instruction\r\n", &mapped);
        assert_eq!(diagnostics[0].location.as_ref().unwrap().path, "project/MAIN.ASM");
        assert_eq!(diagnostics[0].raw_line, "**Error** S:\\MAIN.ASM(4) Illegal instruction");
    }
}
