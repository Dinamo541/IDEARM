//! Diagnostic parser for Microsoft MASM (ML 6.11).
//!
//! Parses diagnostics formatted like
//! `C:\PATH\FILE.ASM(12): error A2006: undefined symbol : printNumber` or
//! `C:\PATH\FILE.ASM(3): warning A4011: multiple .MODEL directives found`.

use std::sync::LazyLock;

use idearm_domain::diagnostic::{Diagnostic, Location};
use idearm_domain::port::DiagnosticParser;
use regex::Regex;

use super::severity;
use crate::support::lines;

static LOCATED: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)^(.+?)\((\d+)\)\s*:\s*(fatal error|error|warning)\s+([A-Za-z0-9]+)\s*:\s*(.*)$").unwrap()
});
static UNLOCATED: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)^(?:(.+?)\s*:\s*)?(fatal error|error|warning)\s+([A-Za-z0-9]+)\s*:\s*(.*)$").unwrap()
});

#[derive(Debug, Clone, Copy, Default)]
pub struct MasmDiagnosticParser;

impl DiagnosticParser for MasmDiagnosticParser {
    fn parse(&self, output: &str, source_paths: &dyn Fn(&str) -> String) -> Vec<Diagnostic> {
        let mut result = Vec::new();
        for raw in lines(output) {
            let line = raw.trim();
            if line.is_empty() || line.starts_with("Assembling:") {
                continue;
            }
            if let Some(located) = LOCATED.captures(line) {
                let location = Location::new(source_paths(located[1].trim()), located[2].parse().ok(), None);
                result.push(Diagnostic::new(
                    severity(&located[3]),
                    located[4].trim(),
                    located[5].trim(),
                    Some(location),
                    "ml",
                    raw,
                ));
                continue;
            }
            if let Some(unlocated) = UNLOCATED.captures(line) {
                let location = unlocated
                    .get(1)
                    .map(|file| file.as_str().trim())
                    .filter(|file| !file.is_empty())
                    .map(|file| Location::new(source_paths(file), None, None));
                result.push(Diagnostic::new(
                    severity(&unlocated[2]),
                    unlocated[3].trim(),
                    unlocated[4].trim(),
                    location,
                    "ml",
                    raw,
                ));
            }
        }
        result
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::{fixture, identity};
    use idearm_domain::diagnostic::Severity;

    fn parse(case: &str) -> Vec<Diagnostic> {
        MasmDiagnosticParser.parse(&fixture(&format!("ml-6.11/{case}.txt")), &identity)
    }

    fn line(diagnostic: &Diagnostic) -> Option<u32> {
        diagnostic.location.as_ref().unwrap().line
    }

    #[test]
    fn parses_undefined_symbol_error() {
        let diagnostics = parse("ERRSYM");
        assert_eq!(diagnostics.len(), 1);
        let diagnostic = &diagnostics[0];
        assert_eq!(diagnostic.severity, Severity::Error);
        assert_eq!(diagnostic.code, "A2006");
        assert_eq!(diagnostic.message, "undefined symbol : printNumber");
        assert_eq!(diagnostic.tool, "ml");
        assert_eq!(
            diagnostic.location.as_ref().unwrap().path,
            "C:\\IDEARM-FIXTURE\\S\\ERRSYM.ASM"
        );
        assert_eq!(line(diagnostic), Some(12));
    }

    #[test]
    fn parses_multiple_syntax_errors() {
        let diagnostics = parse("ERRSYN");
        assert_eq!(diagnostics.len(), 2);
        assert_eq!(
            (line(&diagnostics[0]), diagnostics[0].code.as_str()),
            (Some(12), "A2008")
        );
        assert_eq!(
            (line(&diagnostics[1]), diagnostics[1].code.as_str()),
            (Some(13), "A2008")
        );
    }

    #[test]
    fn parses_end_directive_required() {
        let diagnostics = parse("NOEND");
        assert_eq!(diagnostics.len(), 1);
        assert_eq!(diagnostics[0].severity, Severity::Error);
        assert_eq!(diagnostics[0].code, "A2088");
        assert_eq!(line(&diagnostics[0]), Some(17));
    }

    #[test]
    fn parses_cpu_instruction_error() {
        let diagnostics = parse("CPU186");
        assert_eq!(diagnostics.len(), 2);
        assert_eq!(
            (line(&diagnostics[0]), diagnostics[0].code.as_str()),
            (Some(8), "A2001")
        );
        assert_eq!(
            (line(&diagnostics[1]), diagnostics[1].code.as_str()),
            (Some(9), "A2070")
        );
    }

    #[test]
    fn parses_warnings_and_errors() {
        let diagnostics = parse("WARN");
        assert_eq!(diagnostics.len(), 2);
        assert_eq!(diagnostics[0].severity, Severity::Warning);
        assert_eq!(
            (line(&diagnostics[0]), diagnostics[0].code.as_str()),
            (Some(3), "A4011")
        );
        assert_eq!(diagnostics[1].severity, Severity::Error);
        assert_eq!(
            (line(&diagnostics[1]), diagnostics[1].code.as_str()),
            (Some(7), "A2008")
        );
    }

    #[test]
    fn clean_build_produces_no_diagnostics() {
        assert!(parse("HELLO").is_empty());
    }

    #[test]
    fn a_fatal_error_without_a_line_keeps_its_file() {
        let diagnostics =
            MasmDiagnosticParser.parse("MAIN.ASM : fatal error A1000: cannot open file : MAIN.ASM", &identity);
        assert_eq!(diagnostics.len(), 1);
        assert_eq!(diagnostics[0].severity, Severity::Fatal);
        assert_eq!(diagnostics[0].code, "A1000");
        assert_eq!(diagnostics[0].location, Some(Location::new("MAIN.ASM", None, None)));
    }
}
