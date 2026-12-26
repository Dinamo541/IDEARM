//! What the editor asks about a source while it is being written: completion, hover, explanation, outline,
//! navigation and the educational warnings of one document.

mod completion;
mod document;
mod explain;
mod hover;
mod lint_source;
mod outline;

use idearm_domain::diagnostic::Location;
use idearm_language::index::{ProjectSymbolIndex, SymbolKind};

pub use completion::{CompletionItem, CompletionKind, complete, complete_for_cpu};
pub use document::{DocumentQuery, index_project, word_at};
pub use explain::{ExplainRequest, ExplanationNode, explain, explain_selection};
pub(crate) use hover::find_syntax_item;
pub use hover::{HoverInfo, HoverKind, SymbolFacts, VariableEvaluator, format_binary, hover};
pub use lint_source::LintSource;
pub use outline::{OutlineItem, OutlineKind, outline};

/// Where the symbol under the cursor is defined.
pub fn definition(symbol_name: &str, index: &ProjectSymbolIndex) -> Option<Location> {
    let definition = index.find_definition(symbol_name)?;
    Some(Location::new(
        &definition.file_path,
        Some(definition.line),
        Some(definition.column),
    ))
}

/// Every place the project mentions a symbol.
pub fn references(symbol_name: &str, index: &ProjectSymbolIndex) -> Vec<Location> {
    index
        .find_references(symbol_name)
        .into_iter()
        .map(|reference| Location::new(&reference.file_path, Some(reference.line), Some(reference.column)))
        .collect()
}

/// The kind of a symbol as hover and explanation texts name it.
fn symbol_kind_name(kind: SymbolKind) -> &'static str {
    match kind {
        SymbolKind::Procedure => "PROCEDURE",
        SymbolKind::Label => "LABEL",
        SymbolKind::Variable => "VARIABLE",
        SymbolKind::Constant => "CONSTANT",
        SymbolKind::Segment => "SEGMENT",
        SymbolKind::Macro => "MACRO",
    }
}

/// The length of a text in UTF-16 code units, the unit columns are counted in.
fn utf16_len(text: &str) -> u32 {
    text.encode_utf16().count() as u32
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    /// A small program indexed as `src/main.asm`.
    pub(crate) fn sample_index() -> ProjectSymbolIndex {
        let code = "\
.model small
.data
counter dw 0
.code
main proc
start:
    mov ax, 10h
    call do_work
    mov ax, 4c00h
    int 21h
main endp
do_work proc
    inc counter
    ret
do_work endp
end main
";
        let mut index = ProjectSymbolIndex::default();
        index.update_file("src/main.asm", code);
        index
    }

    #[test]
    fn definition_finds_the_symbol() {
        let location = definition("do_work", &sample_index()).unwrap();
        assert_eq!(location.path, "src/main.asm");
        assert_eq!(location.line, Some(12));
    }

    #[test]
    fn references_find_the_usages() {
        let found = references("counter", &sample_index());
        assert!(!found.is_empty());
        assert!(found.iter().any(|location| location.line == Some(13)));
    }

    #[test]
    fn a_blank_name_has_no_definition_and_no_references() {
        let index = sample_index();
        assert_eq!(definition("  ", &index), None);
        assert_eq!(references("", &index), []);
    }
}
