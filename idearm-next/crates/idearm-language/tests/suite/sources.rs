//! Not in the Java suite: runs the whole pipeline over the Assembly sources the repository ships, read in place.
//! These are programs that assemble, so the lexer must classify them fully and the linter must not report an
//! error on them.

use std::fs;
use std::path::{Path, PathBuf};

use idearm_domain::diagnostic::Severity;
use idearm_language::index::ProjectSymbolIndex;
use idearm_language::knowledge::Dialect;
use idearm_language::lexer::{AssemblyLexer, TokenType};
use idearm_language::linter::{AssemblyLinter, LintContext};
use idearm_language::parser::AssemblyParser;

fn collect(directory: &Path, sources: &mut Vec<PathBuf>) {
    for entry in fs::read_dir(directory).unwrap_or_else(|e| panic!("{}: {e}", directory.display())) {
        let path = entry.expect("a directory entry").path();
        let extension = path
            .extension()
            .and_then(|e| e.to_str())
            .unwrap_or_default()
            .to_lowercase();
        if path.is_dir() {
            collect(&path, sources);
        } else if extension == "asm" || extension == "inc" {
            sources.push(path);
        }
    }
}

fn repository_sources() -> Vec<(PathBuf, String)> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../..");
    let mut paths = Vec::new();
    for directory in ["examples", "fixtures"] {
        collect(&root.join(directory), &mut paths);
    }
    assert!(!paths.is_empty(), "the repository ships Assembly sources");
    // DOS sources may be stored in a code page; the bytes that are not UTF-8 only occur in strings and comments.
    paths
        .into_iter()
        .map(|path| {
            (
                path.clone(),
                String::from_utf8_lossy(&fs::read(&path).expect("readable")).into_owned(),
            )
        })
        .collect()
}

fn dialect_of(path: &Path) -> Dialect {
    if path.to_string_lossy().to_lowercase().contains("nasm") {
        Dialect::Nasm
    } else {
        Dialect::Tasm
    }
}

#[test]
fn every_token_lies_inside_its_line() {
    for (path, source) in repository_sources() {
        let lines: Vec<&str> = source.lines().collect();
        for token in AssemblyLexer::new(dialect_of(&path)).tokenize(&source) {
            if matches!(token.kind, TokenType::Eol | TokenType::Eof) {
                continue;
            }
            let line = lines[token.line as usize - 1];
            let units: Vec<u16> = line.encode_utf16().collect();
            let start = token.column as usize - 1;
            let span = String::from_utf16_lossy(&units[start..start + token.length as usize]);
            assert_eq!(span, token.text, "{} line {}", path.display(), token.line);
        }
    }
}

#[test]
fn shipped_programs_parse_and_lint_without_errors() {
    for (path, source) in repository_sources() {
        let dialect = dialect_of(&path);
        let name = path.to_string_lossy();
        let ast = AssemblyParser::new(AssemblyLexer::new(dialect)).parse(&source);
        assert!(!ast.statements.is_empty(), "{name} has statements");

        let mut index = ProjectSymbolIndex::new(AssemblyLexer::new(dialect));
        index.update_file(&name, &source);
        let target_cpu = if dialect == Dialect::Nasm { "x86-64" } else { "8086" };
        let context = LintContext::new(&name).with_target_cpu(target_cpu).with_index(&index);
        let errors: Vec<_> = AssemblyLinter::new(dialect)
            .lint(&source, &context)
            .into_iter()
            .filter(|diagnostic| diagnostic.severity >= Severity::Error)
            .collect();
        assert!(errors.is_empty(), "{name}: {errors:#?}");
    }
}
