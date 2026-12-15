//! Diagnostic parser for Microsoft 16-bit LINK (Version 5.31).
//!
//! Parses diagnostics formatted like
//! `C:\OBJ\EXTERN.OBJ(C:\SRC\EXTERN.ASM) : error L2029: 'printNumber' : unresolved external` or
//! `LINK : warning L4021: no stack segment`.

use std::sync::LazyLock;

use idearm_domain::diagnostic::{Diagnostic, Location};
use idearm_domain::port::DiagnosticParser;
use regex::Regex;

use super::severity;
use crate::support::lines;

static MODULE_LOCATED: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)^(.+?)\((.+?)\)\s*:\s*(fatal error|error|warning)\s+([A-Za-z0-9]+)\s*:\s*(.*)$").unwrap()
});
static GENERIC_LINK: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)^(?:LINK(?:\.EXE)?\s*)?:?\s*(fatal error|error|warning)\s+([A-Za-z0-9]+)\s*:\s*(.*)$").unwrap()
});

const NOISE: [&str; 4] = ["Microsoft (R)", "Copyright (C)", "There was ", "There were "];

#[derive(Debug, Clone, Copy, Default)]
pub struct MasmLinkerDiagnosticParser;

impl DiagnosticParser for MasmLinkerDiagnosticParser {
    fn parse(&self, output: &str, source_paths: &dyn Fn(&str) -> String) -> Vec<Diagnostic> {
        let mut result = Vec::new();
        for raw in lines(output) {
            let line = raw.trim();
            if line.is_empty() || NOISE.iter().any(|prefix| line.starts_with(prefix)) {
                continue;
            }
            if let Some(module) = MODULE_LOCATED.captures(line) {
                let location = Location::new(source_paths(module[2].trim()), None, None);
                result.push(Diagnostic::new(
                    severity(&module[3]),
                    module[4].trim(),
                    module[5].trim(),
                    Some(location),
                    "link",
                    raw,
                ));
                continue;
            }
            if let Some(generic) = GENERIC_LINK.captures(line) {
                result.push(Diagnostic::new(
                    severity(&generic[1]),
                    generic[2].trim(),
                    generic[3].trim(),
                    None,
                    "link",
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
        MasmLinkerDiagnosticParser.parse(&fixture(&format!("link-5.31/{case}.txt")), &identity)
    }

    #[test]
    fn parses_unresolved_external_error() {
        let diagnostics = parse("EXTERN");
        assert_eq!(diagnostics.len(), 1);
        let diagnostic = &diagnostics[0];
        assert_eq!(diagnostic.severity, Severity::Error);
        assert_eq!(diagnostic.code, "L2029");
        assert_eq!(diagnostic.message, "'printNumber' : unresolved external");
        assert_eq!(diagnostic.tool, "link");
        assert_eq!(
            diagnostic.location.as_ref().unwrap().path,
            "C:\\IDEARM-FIXTURE\\S\\EXTERN.ASM"
        );
    }

    #[test]
    fn parses_duplicate_symbol_errors() {
        let diagnostics = parse("DUP");
        assert_eq!(diagnostics.len(), 2);
        assert_eq!(diagnostics[0].code, "L2025");
        assert_eq!(diagnostics[0].message, "helper : symbol defined more than once");
        assert_eq!(
            diagnostics[0].location.as_ref().unwrap().path,
            "C:\\IDEARM-FIXTURE\\S\\DUPB.ASM"
        );
        assert_eq!(diagnostics[1].code, "L2025");
        assert_eq!(diagnostics[1].message, "main : symbol defined more than once");
        assert_eq!(
            diagnostics[1].location.as_ref().unwrap().path,
            "C:\\IDEARM-FIXTURE\\S\\DUPB.ASM"
        );
    }

    #[test]
    fn parses_no_stack_warning() {
        let diagnostics = parse("NOSTK");
        assert_eq!(diagnostics.len(), 1);
        let diagnostic = &diagnostics[0];
        assert_eq!(diagnostic.severity, Severity::Warning);
        assert_eq!(diagnostic.code, "L4021");
        assert_eq!(diagnostic.message, "no stack segment");
        assert_eq!(diagnostic.location, None);
    }

    #[test]
    fn clean_link_produces_no_diagnostics() {
        assert!(parse("HELLO").is_empty());
    }
}
