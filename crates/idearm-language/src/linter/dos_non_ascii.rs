//! The non-ASCII DOS string rule.

use idearm_domain::diagnostic::{Diagnostic, Severity};

use super::{LintContext, LintRule, SourceEncoding, diagnostic};
use crate::model::SourceFileNode;

/// Warns when a string literal of a UTF-8 file contains non-ASCII characters such as 'ñ', 'á' or '¿'. DOS reads
/// the file byte by byte, so it would show "a├▒o" for "año"; saving the file as CP437 fixes it.
pub struct DosNonAsciiStringRule {
    is_utf8: Box<dyn Fn(&str) -> bool + Send + Sync>,
}

impl Default for DosNonAsciiStringRule {
    /// Takes every file as UTF-8 unless the lint context says otherwise.
    fn default() -> Self {
        Self::new(|_| true)
    }
}

impl DosNonAsciiStringRule {
    pub const CODE: &'static str = "lint.dos-non-ascii-string";

    /// `is_utf8` tells, for a file path, whether the file is stored as UTF-8. It is asked only when the lint
    /// context does not state the encoding.
    pub fn new(is_utf8: impl Fn(&str) -> bool + Send + Sync + 'static) -> Self {
        Self {
            is_utf8: Box::new(is_utf8),
        }
    }

    /// Like [`Self::new`] with a function that gives the encoding of a file; an unknown encoding counts as UTF-8.
    pub fn for_encoding_provider(encoding_of: impl Fn(&str) -> Option<SourceEncoding> + Send + Sync + 'static) -> Self {
        Self::new(move |path| encoding_of(path).is_none_or(|encoding| encoding == SourceEncoding::Utf8))
    }
}

impl LintRule for DosNonAsciiStringRule {
    fn check(&self, ast: &SourceFileNode, context: &LintContext<'_>) -> Vec<Diagnostic> {
        let is_utf8 = match context.encoding {
            Some(encoding) => encoding == SourceEncoding::Utf8,
            None => (self.is_utf8)(context.file_path),
        };
        if !is_utf8 {
            return Vec::new();
        }

        let data = ast
            .data_definitions
            .iter()
            .map(|d| (d.initial_value.as_str(), d.line, d.column));
        let operands = ast
            .instructions
            .iter()
            .flat_map(|i| i.operands.iter().map(|op| (op.as_str(), i.line, i.column)));
        let constants = ast.constants.iter().map(|c| (c.value.as_str(), c.line, c.column));

        let mut diagnostics = Vec::new();
        for (text, line, column) in data.chain(operands).chain(constants) {
            for literal in quoted_literals(text).into_iter().filter(|literal| !literal.is_ascii()) {
                diagnostics.push(diagnostic(
                    Severity::Warning,
                    Self::CODE,
                    format!(
                        "String literal {literal} contains non-ASCII characters in a UTF-8 file; DOS will display \
                         corrupted characters. Save the file with CP437 encoding instead."
                    ),
                    context.location(line, column),
                    literal,
                    vec![literal.to_owned()],
                ));
            }
        }
        diagnostics
    }
}

/// The single-quoted and double-quoted string literals of a text, quotes included. A doubled quote inside a
/// literal (`''` or `""`) is an escaped quote and does not end it.
fn quoted_literals(text: &str) -> Vec<&str> {
    let bytes = text.as_bytes();
    let mut literals = Vec::new();
    let mut start = 0;
    while start < bytes.len() {
        let quote = bytes[start];
        if quote != b'\'' && quote != b'"' {
            start += 1;
            continue;
        }
        let mut at = start + 1;
        let mut last_escaped = None;
        let mut end = None;
        while at < bytes.len() {
            if bytes[at] != quote {
                at += 1;
            } else if bytes.get(at + 1) == Some(&quote) {
                last_escaped = Some(at);
                at += 2;
            } else {
                end = Some(at);
                break;
            }
        }
        // Without a closing quote, the last doubled quote was the closing one followed by a stray quote.
        match end.or(last_escaped) {
            Some(end) => {
                literals.push(&text[start..=end]);
                start = end + 1;
            }
            None => start += 1,
        }
    }
    literals
}
