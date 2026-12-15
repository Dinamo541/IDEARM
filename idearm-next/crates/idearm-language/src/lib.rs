//! IDEARM language services for x86 Assembly: the lexer, the line-oriented parser and its AST, the multi-file
//! symbol index, the educational linter, the instruction catalog and the knowledge corpus behind the Academic
//! Center. This crate does no I/O beyond the corpus files embedded at compile time, and knows nothing about the UI.
//!
//! Positions are 1-based. A column counts UTF-16 code units, as the editor does, so it equals the character index
//! plus one for everything but astral characters.

pub mod catalog;
pub mod index;
pub mod knowledge;
pub mod lexer;
pub mod linter;
pub mod model;
pub mod parser;

mod text;

/// The two languages the corpus is written in.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum Language {
    #[default]
    English,
    Spanish,
}

impl Language {
    /// Spanish for any code that starts with `es` (`es`, `es_MX`, `ES-cr`); English otherwise.
    pub fn from_code(code: &str) -> Self {
        let code = code.trim_start();
        if code.len() >= 2 && code.as_bytes()[..2].eq_ignore_ascii_case(b"es") {
            Language::Spanish
        } else {
            Language::English
        }
    }

    /// Picks the text written in this language.
    pub fn pick<'a>(self, english: &'a str, spanish: &'a str) -> &'a str {
        match self {
            Language::English => english,
            Language::Spanish => spanish,
        }
    }
}
