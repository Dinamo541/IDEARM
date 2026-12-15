//! Reads Turbo Link output: `Error: Undefined symbol PRINTNUMBER in module S:\EXTERN.ASM`.

use std::sync::LazyLock;

use idearm_domain::diagnostic::{Diagnostic, Location};
use idearm_domain::port::DiagnosticParser;
use regex::Regex;

use super::tasm_diagnostics::severity;
use crate::support::lines;

static DIAGNOSTIC: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)^(Error|Fatal|Warning):\s*(.*)$").unwrap());
static MODULE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)\bin module\s+([^\s]+)").unwrap());

#[derive(Debug, Clone, Copy, Default)]
pub struct TlinkDiagnosticParser;

impl DiagnosticParser for TlinkDiagnosticParser {
    fn parse(&self, output: &str, source_paths: &dyn Fn(&str) -> String) -> Vec<Diagnostic> {
        let mut result = Vec::new();
        for raw in lines(output) {
            let Some(diagnostic) = DIAGNOSTIC.captures(raw.trim()) else {
                continue;
            };
            let severity = severity(&diagnostic[1]);
            let message = &diagnostic[2];
            let mut modules: Vec<String> = Vec::new();
            for module in MODULE.captures_iter(message) {
                let path = source_paths(&module[1]);
                if !modules.contains(&path) {
                    modules.push(path);
                }
            }
            if modules.is_empty() {
                result.push(Diagnostic::new(severity, "", message, None, "tlink", raw));
            }
            // Both definitions in a duplicate-symbol error must be navigable in the Problems panel.
            for module in modules {
                let location = Location::new(module, None, None);
                result.push(Diagnostic::new(severity, "", message, Some(location), "tlink", raw));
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
        TlinkDiagnosticParser.parse(&fixture(&format!("tlink-7.1/{case}.txt")), &identity)
    }

    #[test]
    fn parses_unresolved_external_from_fixture() {
        let diagnostics = parse("EXTERN");
        assert_eq!(diagnostics.len(), 1);
        let diagnostic = &diagnostics[0];
        assert_eq!(diagnostic.severity, Severity::Error);
        assert_eq!(diagnostic.tool, "tlink");
        assert!(diagnostic.message.contains("Undefined symbol PRINTNUMBER"));
        assert_eq!(diagnostic.location.as_ref().unwrap().path, "S:\\EXTERN.ASM");
    }

    #[test]
    fn parses_duplicate_symbol_from_fixture() {
        // Both modules of a duplicate symbol produce a diagnostic, for navigation.
        let paths: Vec<String> = parse("DUP")
            .into_iter()
            .map(|diagnostic| diagnostic.location.unwrap().path)
            .collect();
        assert_eq!(paths, ["S:\\DUPA.ASM", "S:\\DUPB.ASM"]);
    }

    #[test]
    fn a_warning_without_a_module_has_no_location() {
        let diagnostics = parse("NOSTK");
        assert_eq!(diagnostics.len(), 1);
        assert_eq!(diagnostics[0].severity, Severity::Warning);
        assert_eq!(diagnostics[0].location, None);
    }

    #[test]
    fn clean_build_produces_no_diagnostics() {
        assert!(parse("HELLO").is_empty());
    }
}
