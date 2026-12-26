//! Ports `AssemblyLexerTest` and `NumericLiteralTest`.

use idearm_language::lexer::{AssemblyLexer, Token, TokenType, numeric_literal};

fn lexer() -> AssemblyLexer {
    AssemblyLexer::default()
}

#[test]
fn tokenizes_instructions_and_registers() {
    let tokens = lexer().tokenize("MOV AX, BX\nADD DX, 10h");
    let seen: Vec<(TokenType, &str)> = tokens.iter().take(9).map(|t| (t.kind, t.text)).collect();
    assert_eq!(
        seen,
        vec![
            (TokenType::Instruction, "MOV"),
            (TokenType::Register, "AX"),
            (TokenType::Comma, ","),
            (TokenType::Register, "BX"),
            (TokenType::Eol, "\n"),
            (TokenType::Instruction, "ADD"),
            (TokenType::Register, "DX"),
            (TokenType::Comma, ","),
            (TokenType::Number, "10h"),
        ]
    );
}

#[test]
fn tokenizes_labels_and_strings_and_comments() {
    let tokens = lexer().tokenize("entrada:\n  mensaje DB 'Hola Mundo', '$' ; saludo");
    assert_eq!((tokens[0].kind, tokens[0].text), (TokenType::Identifier, "entrada"));
    assert_eq!(tokens[1].kind, TokenType::Colon);
    assert!(
        tokens
            .iter()
            .any(|t| t.is(TokenType::String) && t.text == "'Hola Mundo'")
    );
    assert!(
        tokens
            .iter()
            .any(|t| t.is(TokenType::Comment) && t.text.contains("saludo"))
    );
}

#[test]
fn tokenizes_directives_with_dot() {
    let tokens = lexer().tokenize(".model small\n.stack 100h\n.data\n.code");
    assert_eq!(tokens.iter().filter(|t| t.is(TokenType::Directive)).count(), 4);
}

#[test]
fn tokenizes_numeric_formats() {
    let tokens = lexer().tokenize("123 0x1A 0FFh 1010b 77o");
    let numbers: Vec<&str> = tokens
        .iter()
        .filter(|t| t.is(TokenType::Number))
        .map(|t| t.text)
        .collect();
    assert_eq!(numbers, vec!["123", "0x1A", "0FFh", "1010b", "77o"]);
}

#[test]
fn classifies_as_an_instruction_exactly_what_the_catalog_knows() {
    // The lexer, the editor highlighter and the unknown-instruction rule share one list (ADR-011); these words
    // used to be missing from the lexer's own copy of it and were read as plain identifiers.
    for mnemonic in ["BSWAP", "XADD", "MOVZX", "CMOVZ", "PUSHAD", "CPUID", "RDTSC"] {
        let line = format!("  {mnemonic} eax");
        let tokens = lexer().tokenize_line(&line, 1);
        assert_eq!(
            tokens[0].kind,
            TokenType::Instruction,
            "{mnemonic} should be an instruction"
        );
    }
    assert_eq!(lexer().tokenize_line("  MUV ax, 1", 1)[0].kind, TokenType::Identifier);
}

// --- Not in the Java suite: the position conventions the port must keep ---

#[test]
fn positions_are_one_based_and_every_line_ends_with_eol() {
    let tokens = lexer().tokenize("  mov ax, 1 ; uno\r\n\r\nfin:");
    assert_eq!(tokens[0], Token::new(TokenType::Instruction, "mov", 1, 3, 3));
    assert_eq!(tokens[4], Token::new(TokenType::Comment, "; uno", 1, 13, 5));
    assert_eq!(tokens[5], Token::new(TokenType::Eol, "\n", 1, 18, 1));
    assert_eq!(tokens[6], Token::new(TokenType::Eol, "\n", 2, 1, 1));
    assert_eq!(tokens[7], Token::new(TokenType::Identifier, "fin", 3, 1, 3));
    assert_eq!(tokens.last(), Some(&Token::new(TokenType::Eof, "", 3, 5, 0)));
    assert_eq!(lexer().tokenize(""), vec![Token::new(TokenType::Eof, "", 1, 1, 0)]);
}

#[test]
fn columns_count_utf16_units_after_non_ascii_text() {
    let tokens = lexer().tokenize_line("msg db 'año' , 1", 1);
    assert_eq!(tokens[2], Token::new(TokenType::String, "'año'", 1, 8, 5));
    assert_eq!(tokens[3], Token::new(TokenType::Comma, ",", 1, 14, 1));
}

#[test]
fn a_dot_that_starts_no_directive_is_punctuation_before_a_name() {
    let tokens = lexer().tokenize_line(".bucle", 1);
    assert_eq!(tokens[0], Token::new(TokenType::Dot, ".", 1, 1, 1));
    assert_eq!(tokens[1], Token::new(TokenType::Identifier, "bucle", 1, 2, 5));
}

// --- NumericLiteralTest ---

#[test]
fn reads_every_radix_form() {
    let cases = [
        ("0Ah", 10),
        ("21h", 33),
        ("0FFFFh", 65535),
        ("0bh", 11),
        ("0b1h", 177),
        ("0h", 0),
        ("0x1F", 31),
        ("0X1f", 31),
        ("0h1F", 31),
        ("1010b", 10),
        ("0b101", 5),
        ("0b", 0),
        ("17o", 15),
        ("17q", 15),
        ("0o17", 15),
        ("0q17", 15),
        ("42", 42),
        ("10d", 10),
        ("0d10", 10),
        ("0", 0),
    ];
    for (literal, expected) in cases {
        assert!(numeric_literal::is_literal(literal), "{literal}");
        assert_eq!(numeric_literal::parse(literal), Some(expected), "{literal}");
    }
}

#[test]
fn rejects_words_that_are_not_numbers() {
    for word in [
        "", " ", "AH", "beach", "fah", "each", "1e", "0x", "0xg", "12a", "19o", "102b", "$0F",
    ] {
        assert!(!numeric_literal::is_literal(word), "{word}");
        assert_eq!(numeric_literal::parse(word), None, "{word}");
    }
}

#[test]
fn reads_full_sixty_four_bit_values_as_unsigned() {
    assert_eq!(numeric_literal::parse("0FFFFFFFFFFFFFFFFh"), Some(-1));
    assert_eq!(numeric_literal::parse("8000000000000000h"), Some(i64::MIN));
}

#[test]
fn an_overflowing_literal_has_the_shape_but_no_value() {
    assert!(numeric_literal::is_literal("1FFFFFFFFFFFFFFFFh"));
    assert_eq!(numeric_literal::parse("1FFFFFFFFFFFFFFFFh"), None);
}
