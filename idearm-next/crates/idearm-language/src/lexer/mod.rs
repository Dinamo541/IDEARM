//! Tokenizer for x86 Assembly in the TASM, MASM and NASM dialects.
//!
//! The lexer runs on every keystroke, so tokens borrow their text from the source and classifying a word does
//! not allocate.

pub mod numeric_literal;

use std::collections::{BTreeSet, HashSet};
use std::sync::LazyLock;

use crate::knowledge::{Corpus, Dialect};
use crate::text::{self, with_upper};

/// Category of a source token.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum TokenType {
    Instruction,
    Register,
    Directive,
    Identifier,
    Number,
    String,
    Comment,
    Comma,
    Colon,
    LBracket,
    RBracket,
    LParen,
    RParen,
    Plus,
    Minus,
    Star,
    Slash,
    Dot,
    Equals,
    Question,
    Eol,
    Eof,
}

/// A token and where it is: 1-based line and column, and its length in UTF-16 code units.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Token<'a> {
    pub kind: TokenType,
    pub text: &'a str,
    pub line: u32,
    pub column: u32,
    pub length: u32,
}

impl<'a> Token<'a> {
    pub fn new(kind: TokenType, text: &'a str, line: u32, column: u32, length: u32) -> Self {
        Self {
            kind,
            text,
            line,
            column,
            length,
        }
    }

    pub fn is(&self, kind: TokenType) -> bool {
        self.kind == kind
    }

    pub fn is_identifier(&self, name: &str) -> bool {
        self.kind == TokenType::Identifier && self.text.eq_ignore_ascii_case(name)
    }

    pub fn is_instruction(&self, mnemonic: &str) -> bool {
        self.kind == TokenType::Instruction && self.text.eq_ignore_ascii_case(mnemonic)
    }

    pub fn is_directive(&self, directive: &str) -> bool {
        self.kind == TokenType::Directive && self.text.eq_ignore_ascii_case(directive)
    }

    /// The text in upper case.
    pub fn normalized(&self) -> String {
        self.text.to_uppercase()
    }

    /// The column just past the token.
    pub(crate) fn end_column(&self) -> u32 {
        self.column + self.length
    }
}

/// The register names the lexer knows without the corpus.
pub const REGISTERS: &[&str] = &[
    "AX", "BX", "CX", "DX", "AH", "AL", "BH", "BL", "CH", "CL", "DH", "DL", "SI", "DI", "SP", "BP", "CS", "DS", "ES",
    "SS", "IP", "FLAGS", "EAX", "EBX", "ECX", "EDX", "ESI", "EDI", "ESP", "EBP", "FS", "GS", "EIP", "EFLAGS", "RAX",
    "RBX", "RCX", "RDX", "RSI", "RDI", "RSP", "RBP", "RIP", "RFLAGS", "R8", "R9", "R10", "R11", "R12", "R13", "R14",
    "R15", "R8D", "R9D", "R10D", "R11D", "R12D", "R13D", "R14D", "R15D", "R8W", "R9W", "R10W", "R11W", "R12W", "R13W",
    "R14W", "R15W", "R8B", "R9B", "R10B", "R11B", "R12B", "R13B", "R14B", "R15B", "SIL", "DIL", "BPL", "SPL",
];

/// The directives and operators of MASM and TASM.
pub const MASM_TASM_DIRECTIVES: &[&str] = &[
    ".MODEL",
    ".STACK",
    ".DATA",
    ".CODE",
    ".STARTUP",
    ".EXIT",
    ".8086",
    ".186",
    ".286",
    ".386",
    ".486",
    ".586",
    "PROC",
    "ENDP",
    "SEGMENT",
    "ENDS",
    "ASSUME",
    "GROUP",
    "LABEL",
    "STRUC",
    "DB",
    "DW",
    "DD",
    "DQ",
    "DT",
    "EQU",
    "ORG",
    "ALIGN",
    "EVEN",
    "OFFSET",
    "PTR",
    "BYTE",
    "WORD",
    "DWORD",
    "QWORD",
    "TBYTE",
    "NEAR",
    "FAR",
    "PUBLIC",
    "EXTRN",
    "EXTERN",
    "EXTERNDEF",
    "GLOBAL",
    "INCLUDE",
    "INCLUDELIB",
    "MACRO",
    "ENDM",
    "LOCAL",
    "LOCALS",
    "DUP",
    "SEG",
    "END",
    "IDEAL",
    "P386",
    "P486",
    "P586",
    "QUIRKS",
    "OPTION",
    "INVOKE",
    "PROTO",
    "TITLE",
    "SUBTTL",
    "PAGE",
];

/// The directives and preprocessor words of NASM.
pub const NASM_DIRECTIVES: &[&str] = &[
    "SECTION",
    "SEGMENT",
    "DEFAULT",
    "REL",
    "ABS",
    "GLOBAL",
    "EXTERN",
    "COMMON",
    "CPU",
    "BITS",
    "USE16",
    "USE32",
    "USE64",
    "STRUC",
    "ENDSTRUC",
    "ISTROC",
    "IEND",
    "ALIGN",
    "EVEN",
    "DB",
    "DW",
    "DD",
    "DQ",
    "DT",
    "RESB",
    "RESW",
    "RESD",
    "RESQ",
    "REST",
    "RESO",
    "RESY",
    "RESZ",
    "EQU",
    "TIMES",
    "ORG",
    "END",
    "%MACRO",
    "%ENDMACRO",
    "%DEFINE",
    "%UNDEF",
    "%INCLUDE",
    "%IF",
    "%ELIF",
    "%ELSE",
    "%ENDIF",
    "%REP",
    "%ENDREP",
    "%STRLEN",
    "%SUBSTR",
];

/// The directives of every dialect together, for sources whose dialect is not known.
pub const DIRECTIVES: &[&str] = &[
    ".MODEL",
    ".STACK",
    ".DATA",
    ".CODE",
    ".STARTUP",
    ".EXIT",
    ".8086",
    ".186",
    ".286",
    ".386",
    ".486",
    ".586",
    "PROC",
    "ENDP",
    "END",
    "SEGMENT",
    "ENDS",
    "ASSUME",
    "GROUP",
    "DB",
    "DW",
    "DD",
    "DQ",
    "DT",
    "EQU",
    "LABEL",
    "ORG",
    "OFFSET",
    "PTR",
    "BYTE",
    "WORD",
    "DWORD",
    "QWORD",
    "TBYTE",
    "NEAR",
    "FAR",
    "PUBLIC",
    "EXTRN",
    "EXTERN",
    "EXTERNDEF",
    "GLOBAL",
    "INCLUDE",
    "INCLUDELIB",
    "MACRO",
    "ENDM",
    "LOCAL",
    "LOCALS",
    "DUP",
    "SEG",
    "ALIGN",
    "EVEN",
    "IDEAL",
    "P386",
    "P486",
    "P586",
    "QUIRKS",
    "OPTION",
    "INVOKE",
    "PROTO",
    "TITLE",
    "SUBTTL",
    "PAGE",
    "DEFAULT",
    "REL",
    "ABS",
    "SECTION",
    "RESB",
    "RESW",
    "RESD",
    "RESQ",
    "REST",
    "RESO",
    "RESY",
    "RESZ",
    "TIMES",
    "COMMON",
    "CPU",
    "BITS",
    "USE16",
    "USE32",
    "USE64",
    "STRUC",
    "ENDSTRUC",
    "%MACRO",
    "%ENDMACRO",
    "%DEFINE",
    "%UNDEF",
    "%INCLUDE",
    "%IF",
    "%ELIF",
    "%ELSE",
    "%ENDIF",
    "%REP",
    "%ENDREP",
    "%STRLEN",
    "%SUBSTR",
];

/// The directive list a dialect starts from before the corpus adds its syntax items. This table is the one place
/// where the lexer tells dialects apart.
pub(crate) fn base_directives(dialect: Dialect) -> &'static [&'static str] {
    match dialect {
        Dialect::Nasm => NASM_DIRECTIVES,
        Dialect::Masm | Dialect::Tasm => MASM_TASM_DIRECTIVES,
        Dialect::Gas | Dialect::Common | Dialect::Unknown => DIRECTIVES,
    }
}

static REGISTER_SET: LazyLock<HashSet<&'static str>> = LazyLock::new(|| REGISTERS.iter().copied().collect());

/// Whether the word is a directive of the dialect, ignoring case and surrounding space.
pub fn is_directive(word: &str, dialect: Dialect) -> bool {
    Corpus::get().analysis_view().is_directive(word, dialect)
}

/// Whether the word names a register, ignoring case and surrounding space.
pub fn is_register(word: &str) -> bool {
    let word = word.trim();
    !word.is_empty() && with_upper(word, |upper| is_register_upper(upper, Corpus::get().register_names()))
}

fn is_register_upper(upper: &str, corpus_names: &BTreeSet<String>) -> bool {
    REGISTER_SET.contains(upper) || corpus_names.contains(upper)
}

/// Tokenizer for one assembler dialect. `Dialect::Unknown` accepts the words of every dialect.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AssemblyLexer {
    dialect: Dialect,
}

impl Default for AssemblyLexer {
    fn default() -> Self {
        Self::new(Dialect::Unknown)
    }
}

/// The word lists of the active dialect, looked up once per call instead of once per word.
struct Vocabulary {
    mnemonics: &'static BTreeSet<String>,
    directives: &'static BTreeSet<String>,
    registers: &'static BTreeSet<String>,
}

impl Vocabulary {
    fn classify(&self, word: &str) -> TokenType {
        if numeric_literal::is_literal(word) {
            return TokenType::Number;
        }
        with_upper(word, |upper| {
            if is_register_upper(upper, self.registers) {
                TokenType::Register
            } else if self.mnemonics.contains(upper) {
                TokenType::Instruction
            } else if self.directives.contains(upper) {
                TokenType::Directive
            } else {
                TokenType::Identifier
            }
        })
    }

    fn is_directive(&self, word: &str) -> bool {
        with_upper(word, |upper| self.directives.contains(upper))
    }
}

impl AssemblyLexer {
    pub fn new(dialect: Dialect) -> Self {
        Self { dialect }
    }

    fn vocabulary(&self) -> Vocabulary {
        let corpus = Corpus::get();
        let analysis = corpus.analysis_view();
        Vocabulary {
            mnemonics: analysis.recognized_mnemonics(self.dialect),
            directives: analysis.recognized_directives(self.dialect),
            registers: corpus.register_names(),
        }
    }

    /// Tokenizes a whole source. Every line ends with an `Eol` token and the stream ends with one `Eof`.
    pub fn tokenize<'a>(&self, source: &'a str) -> Vec<Token<'a>> {
        if source.is_empty() {
            return vec![Token::new(TokenType::Eof, "", 1, 1, 0)];
        }
        let vocabulary = self.vocabulary();
        let mut tokens = Vec::with_capacity(source.len() / 4);
        let mut line_number = 0;
        let mut end_column = 1;
        for line in text::lines(source) {
            line_number += 1;
            end_column = scan_line(&vocabulary, line, line_number, &mut tokens);
            tokens.push(Token::new(TokenType::Eol, "\n", line_number, end_column, 1));
        }
        tokens.push(Token::new(TokenType::Eof, "", line_number, end_column, 0));
        tokens
    }

    /// Tokenizes one line, without the closing `Eol`.
    pub fn tokenize_line<'a>(&self, line: &'a str, line_number: u32) -> Vec<Token<'a>> {
        let mut tokens = Vec::new();
        scan_line(&self.vocabulary(), line, line_number, &mut tokens);
        tokens
    }
}

/// A position in a line: the byte offset, and the 1-based column it corresponds to.
struct Cursor<'a> {
    line: &'a str,
    at: usize,
    column: u32,
}

impl<'a> Cursor<'a> {
    fn peek(&self) -> Option<char> {
        self.line[self.at..].chars().next()
    }

    fn bump(&mut self, ch: char) {
        self.at += ch.len_utf8();
        self.column += ch.len_utf16() as u32;
    }

    fn skip_while(&mut self, accept: impl Fn(char) -> bool) {
        while let Some(ch) = self.peek().filter(|ch| accept(*ch)) {
            self.bump(ch);
        }
    }
}

/// Appends the tokens of a line and returns the column just past its end.
fn scan_line<'a>(vocabulary: &Vocabulary, line: &'a str, line_number: u32, tokens: &mut Vec<Token<'a>>) -> u32 {
    let mut cursor = Cursor { line, at: 0, column: 1 };
    while let Some(ch) = cursor.peek() {
        if ch.is_whitespace() {
            cursor.bump(ch);
            continue;
        }
        let start = cursor.at;
        let start_column = cursor.column;
        let mut push = |kind: TokenType, cursor: &Cursor<'a>| {
            let text = &line[start..cursor.at];
            tokens.push(Token::new(
                kind,
                text,
                line_number,
                start_column,
                cursor.column - start_column,
            ));
        };

        if ch == ';' {
            let comment = &line[start..];
            cursor.at = line.len();
            cursor.column += text::utf16_len(comment);
            push(TokenType::Comment, &cursor);
            break;
        }

        if ch == '\'' || ch == '"' {
            cursor.bump(ch);
            cursor.skip_while(|c| c != ch);
            // An unterminated string runs to the end of the line.
            if cursor.peek().is_some() {
                cursor.bump(ch);
            }
            push(TokenType::String, &cursor);
            continue;
        }

        let punctuation = match ch {
            ',' => Some(TokenType::Comma),
            ':' => Some(TokenType::Colon),
            '[' => Some(TokenType::LBracket),
            ']' => Some(TokenType::RBracket),
            '(' => Some(TokenType::LParen),
            ')' => Some(TokenType::RParen),
            '+' => Some(TokenType::Plus),
            '-' => Some(TokenType::Minus),
            '*' => Some(TokenType::Star),
            '/' => Some(TokenType::Slash),
            '=' => Some(TokenType::Equals),
            '?' => Some(TokenType::Question),
            _ => None,
        };
        if let Some(kind) = punctuation {
            cursor.bump(ch);
            push(kind, &cursor);
            continue;
        }

        if ch == '%' || ch == '.' {
            cursor.bump(ch);
            cursor.skip_while(is_word_char);
            let word = &line[start..cursor.at];
            if vocabulary.is_directive(word) {
                push(TokenType::Directive, &cursor);
            } else if ch == '%' {
                push(TokenType::Identifier, &cursor);
            } else {
                // A dot that starts no directive is punctuation, and what follows it is a name: `.loop`, `rec.x`.
                tokens.push(Token::new(TokenType::Dot, &word[..1], line_number, start_column, 1));
                if word.len() > 1 {
                    let length = cursor.column - start_column - 1;
                    tokens.push(Token::new(
                        TokenType::Identifier,
                        &word[1..],
                        line_number,
                        start_column + 1,
                        length,
                    ));
                }
            }
            continue;
        }

        cursor.skip_while(is_word_char);
        let word = &line[start..cursor.at];
        if word.is_empty() {
            // A character that starts nothing known is skipped.
            cursor.bump(ch);
            continue;
        }
        push(vocabulary.classify(word), &cursor);
    }
    cursor.column
}

fn is_word_char(c: char) -> bool {
    c.is_alphanumeric() || matches!(c, '_' | '@' | '?' | '$')
}
