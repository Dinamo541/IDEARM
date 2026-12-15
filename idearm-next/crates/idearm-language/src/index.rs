//! Multi-file symbol index of an Assembly project, updated one file at a time as files change.

use std::collections::BTreeMap;

use crate::lexer::{AssemblyLexer, TokenType};
use crate::model::Statement;
use crate::parser;

/// Kind of symbol an Assembly source declares.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SymbolKind {
    Procedure,
    Label,
    Variable,
    Constant,
    Segment,
    Macro,
}

/// A symbol declared in a source file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SymbolDefinition {
    pub name: String,
    pub kind: SymbolKind,
    pub file_path: String,
    pub line: u32,
    pub column: u32,
    /// The declaration in short form, such as `main PROC NEAR` or `MAX EQU 10`.
    pub signature: String,
    pub doc_comment: Option<String>,
}

/// An occurrence of an identifier in a source file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SymbolReference {
    pub name: String,
    pub file_path: String,
    pub line: u32,
    pub column: u32,
}

/// The definitions and references of one source file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FileSymbols {
    pub file_path: String,
    pub definitions: Vec<SymbolDefinition>,
    pub references: Vec<SymbolReference>,
}

/// The symbols of every indexed file. Names are matched ignoring case, as the assemblers do by default.
///
/// The index is a plain value: a caller that shares it between threads wraps it in a lock.
#[derive(Debug, Clone, Default)]
pub struct ProjectSymbolIndex {
    /// Keyed by normalized path. Ordered, so lookups that span files are deterministic.
    files: BTreeMap<String, FileSymbols>,
    lexer: AssemblyLexer,
}

impl ProjectSymbolIndex {
    pub fn new(lexer: AssemblyLexer) -> Self {
        Self {
            files: BTreeMap::new(),
            lexer,
        }
    }

    /// Replaces what is known about a file with the symbols of its current text. A blank text removes the file.
    pub fn update_file(&mut self, file_path: &str, source: &str) {
        let path = normalize_path(file_path);
        if source.trim().is_empty() {
            self.files.remove(&path);
            return;
        }

        let tokens = self.lexer.tokenize(source);
        let ast = parser::parse_tokens(&tokens);
        let mut definitions = Vec::new();
        let mut define = |name: &str, kind: SymbolKind, line: u32, column: u32, signature: String| {
            definitions.push(SymbolDefinition {
                name: name.to_owned(),
                kind,
                file_path: path.clone(),
                line,
                column,
                signature,
                doc_comment: None,
            });
        };

        for p in &ast.procedures {
            let distance = if p.is_far { "FAR" } else { "NEAR" };
            define(
                &p.name,
                SymbolKind::Procedure,
                p.line,
                p.column,
                format!("{} PROC {distance}", p.name),
            );
        }
        for l in &ast.labels {
            define(&l.name, SymbolKind::Label, l.line, l.column, format!("{}:", l.name));
        }
        for d in &ast.data_definitions {
            let signature = format!("{} {} {}", d.name, d.directive, d.initial_value);
            define(&d.name, SymbolKind::Variable, d.line, d.column, signature);
        }
        for c in &ast.constants {
            define(
                &c.name,
                SymbolKind::Constant,
                c.line,
                c.column,
                format!("{} EQU {}", c.name, c.value),
            );
        }
        for s in &ast.segments {
            define(
                &s.name,
                SymbolKind::Segment,
                s.line,
                s.column,
                format!("{} SEGMENT", s.name),
            );
        }
        for statement in &ast.statements {
            if let Statement::Macro(m) = statement {
                define(
                    &m.name,
                    SymbolKind::Macro,
                    m.line,
                    m.column,
                    format!("{} MACRO", m.name),
                );
            }
        }

        let references = tokens
            .iter()
            .filter(|token| token.is(TokenType::Identifier))
            .map(|token| SymbolReference {
                name: token.text.to_owned(),
                file_path: path.clone(),
                line: token.line,
                column: token.column,
            })
            .collect();

        self.files.insert(
            path.clone(),
            FileSymbols {
                file_path: path,
                definitions,
                references,
            },
        );
    }

    pub fn remove_file(&mut self, file_path: &str) {
        self.files.remove(&normalize_path(file_path));
    }

    pub fn clear(&mut self) {
        self.files.clear();
    }

    /// The first definition of a symbol across the indexed files.
    pub fn find_definition(&self, symbol_name: &str) -> Option<&SymbolDefinition> {
        let target = symbol_name.trim();
        if target.is_empty() {
            return None;
        }
        self.definitions()
            .find(|definition| same_name(&definition.name, target))
    }

    /// Every reference to a symbol across the indexed files.
    pub fn find_references(&self, symbol_name: &str) -> Vec<&SymbolReference> {
        let target = symbol_name.trim();
        if target.is_empty() {
            return Vec::new();
        }
        self.files
            .values()
            .flat_map(|file| &file.references)
            .filter(|reference| same_name(&reference.name, target))
            .collect()
    }

    /// Every definition whose name starts with the prefix, for completion.
    pub fn find_definitions_starting_with(&self, prefix: &str) -> Vec<&SymbolDefinition> {
        let prefix = prefix.to_lowercase();
        self.definitions()
            .filter(|definition| definition.name.to_lowercase().starts_with(&prefix))
            .collect()
    }

    /// The symbols a file defines; empty when the file is not indexed.
    pub fn definitions_for_file(&self, file_path: &str) -> &[SymbolDefinition] {
        self.files
            .get(&normalize_path(file_path))
            .map_or(&[], |file| &file.definitions)
    }

    /// The procedure or label the code of a line belongs to: the nearest one declared on that line or above
    /// it in the file. A program without PROC is told apart by its labels.
    pub fn code_symbol_at(&self, file_path: &str, line: u32) -> Option<&SymbolDefinition> {
        let code =
            |definition: &&SymbolDefinition| matches!(definition.kind, SymbolKind::Procedure | SymbolKind::Label);
        self.definitions_for_file(file_path)
            .iter()
            .filter(code)
            .filter(|definition| definition.line <= line)
            .max_by_key(|definition| definition.line)
    }

    pub fn file_count(&self) -> usize {
        self.files.len()
    }

    fn definitions(&self) -> impl Iterator<Item = &SymbolDefinition> {
        self.files.values().flat_map(|file| &file.definitions)
    }
}

fn same_name(a: &str, b: &str) -> bool {
    a.eq_ignore_ascii_case(b) || a.to_lowercase() == b.to_lowercase()
}

fn normalize_path(path: &str) -> String {
    path.replace('\\', "/").trim().to_owned()
}
