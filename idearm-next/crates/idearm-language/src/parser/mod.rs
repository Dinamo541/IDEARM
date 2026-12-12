//! Line-oriented parser that builds a [`SourceFileNode`] from tokenized Assembly.
//!
//! It is error tolerant on purpose: the source is parsed while it is being typed, so a line the parser does not
//! understand is skipped or recorded as unknown, and the rest of the file still yields its symbols.

pub mod operands;

use crate::lexer::{AssemblyLexer, Token, TokenType};
use crate::model::*;
use crate::text;

/// Parser for one assembler dialect, the one of its lexer.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct AssemblyParser {
    lexer: AssemblyLexer,
}

impl AssemblyParser {
    pub fn new(lexer: AssemblyLexer) -> Self {
        Self { lexer }
    }

    /// Tokenizes and parses a source text.
    pub fn parse(&self, source: &str) -> SourceFileNode {
        let lines: Vec<&str> = text::lines(source).collect();
        parse(&self.lexer.tokenize(source), Some(&lines))
    }
}

/// Parses tokens that were produced elsewhere. Without the source text an `INCLUDE` path is only its first token;
/// [`AssemblyParser::parse`] reads it whole.
pub fn parse_tokens(tokens: &[Token<'_>]) -> SourceFileNode {
    parse(tokens, None)
}

/// A procedure or a classical segment whose closing directive has not been seen yet.
struct Open {
    /// Upper case, the key the closing directive is matched by.
    key: String,
    name: String,
    line: u32,
    column: u32,
    is_far: bool,
    is_public: bool,
}

#[derive(Default)]
struct Parser {
    file: SourceFileNode,
    open_procedures: Vec<Open>,
    open_segments: Vec<Open>,
}

/// `lines` is the source text, one entry per line, when it is available. An INCLUDE names a file rather than an
/// expression, so its path is read from the line instead of from the tokens, which split `macros.inc` in three
/// and drop a DOS backslash altogether.
fn parse(tokens: &[Token<'_>], lines: Option<&[&str]>) -> SourceFileNode {
    let mut parser = Parser::default();
    let statements = tokens.split(|t| t.is(TokenType::Eol));
    let mut line: Vec<Token<'_>> = Vec::new();
    for statement in statements {
        line.clear();
        let end = statement
            .iter()
            .position(|t| t.is(TokenType::Eof))
            .unwrap_or(statement.len());
        line.extend(statement[..end].iter().filter(|t| !t.is(TokenType::Comment)));
        if let Some(first) = line.first() {
            parser.parse_line(&line, first.line, lines);
        }
        if end < statement.len() {
            break;
        }
    }

    // A procedure still open at the end of the file ends there.
    let last_line = tokens.last().map_or(1, |t| t.line);
    for open in parser.open_procedures.drain(..) {
        parser.file.procedures.push(open.into_procedure(last_line));
    }
    parser.file
}

impl Open {
    fn into_procedure(self, end_line: u32) -> ProcedureNode {
        ProcedureNode {
            name: self.name,
            line: self.line,
            column: self.column,
            end_line,
            is_far: self.is_far,
            is_public: self.is_public,
        }
    }

    /// Records an opening, replacing an earlier one of the same name that was never closed.
    fn register(list: &mut Vec<Open>, open: Open) {
        match list.iter_mut().find(|existing| existing.key == open.key) {
            Some(existing) => *existing = open,
            None => list.push(open),
        }
    }

    fn take(list: &mut Vec<Open>, name: &str) -> Option<Open> {
        let key = name.to_uppercase();
        let at = list.iter().position(|open| open.key == key)?;
        Some(list.remove(at))
    }
}

impl Parser {
    fn parse_line(&mut self, line: &[Token<'_>], line_number: u32, lines: Option<&[&str]>) {
        let mut at = 0;

        // A label at the start of the line: "name:". An instruction may follow it.
        if line.len() >= 2
            && line[1].is(TokenType::Colon)
            && matches!(line[0].kind, TokenType::Identifier | TokenType::Instruction)
        {
            let name = line[0].text;
            let label = LabelNode {
                name: name.to_owned(),
                line: line_number,
                column: line[0].column,
                is_local: name.starts_with('.') || name.starts_with("@@"),
            };
            self.file.labels.push(label.clone());
            self.file.statements.push(Statement::Label(label));
            at = 2;
            if at >= line.len() {
                return;
            }
        }

        let first = &line[at];
        let second = line.get(at + 1);
        let column = first.column;
        let join = |from: usize| line[from..].iter().map(|t| t.text).collect::<Vec<_>>().join(" ");

        if first.is(TokenType::Directive) {
            let directive = first.normalized();
            match directive.as_str() {
                ".CODE" | ".DATA" | ".STACK" => {
                    let segment = SegmentNode {
                        name: directive[1..].to_owned(),
                        kind: directive[1..].to_lowercase(),
                        line: line_number,
                        column,
                        end_line: line_number,
                    };
                    self.file.segments.push(segment.clone());
                    self.file.statements.push(Statement::Segment(segment));
                    return;
                }
                // .EXIT and .STARTUP generate code (the DOS exit and the DS setup), so they are statements the
                // rules must see, such as "does main end the program?".
                ".EXIT" | ".STARTUP" => {
                    self.push_instruction(directive, line, at, line_number);
                    return;
                }
                "INCLUDE" if second.is_some() => {
                    let include = IncludeNode {
                        path: include_path(&line[at + 1], first, lines),
                        line: line_number,
                        column,
                    };
                    self.file.includes.push(include.clone());
                    self.file.statements.push(Statement::Include(include));
                    return;
                }
                // "EXTRN finish:NEAR, total:WORD", MASM's "EXTERNDEF finish:PROC", or NASM's "extern printf":
                // the first word of each entry.
                "EXTRN" | "EXTERN" | "EXTERNDEF" => {
                    let entries = line[at + 1..].split(|token| token.is(TokenType::Comma));
                    self.file.externals.extend(
                        entries
                            .filter_map(|entry| entry.first())
                            .map(|name| name.text.to_owned()),
                    );
                }
                _ => {}
            }
        }

        if let Some(second) = second {
            let open = |is_far: bool, is_public: bool| Open {
                key: first.text.to_uppercase(),
                name: first.text.to_owned(),
                line: line_number,
                column,
                is_far,
                is_public,
            };

            // Classical "name SEGMENT ... name ENDS". The node is recorded when the segment closes.
            if second.is_directive("SEGMENT") {
                Open::register(&mut self.open_segments, open(false, false));
                return;
            }
            if second.is_directive("ENDS") {
                if let Some(open) = Open::take(&mut self.open_segments, first.text) {
                    let segment = SegmentNode {
                        name: open.name,
                        kind: "segment".to_owned(),
                        line: open.line,
                        column: open.column,
                        end_line: line_number,
                    };
                    self.file.segments.push(segment.clone());
                    self.file.statements.push(Statement::Segment(segment));
                }
                return;
            }

            // "name PROC [options]" ... "name ENDP".
            if second.is_directive("PROC") {
                let has_option = |option: &str| line[at + 2..].iter().any(|t| t.text.eq_ignore_ascii_case(option));
                Open::register(&mut self.open_procedures, open(has_option("FAR"), has_option("PUBLIC")));
                return;
            }
            if second.is_directive("ENDP") {
                if let Some(open) = Open::take(&mut self.open_procedures, first.text) {
                    let procedure = open.into_procedure(line_number);
                    self.file.procedures.push(procedure.clone());
                    self.file.statements.push(Statement::Procedure(procedure));
                }
                return;
            }

            // "name MACRO [parameters]". The body is not parsed; the name is what the rules need, because an
            // invocation of it is indistinguishable from a mistyped instruction.
            if second.is_directive("MACRO") {
                let name = first.text.to_owned();
                self.file.statements.push(Statement::Macro(MacroNode {
                    name,
                    line: line_number,
                    column,
                }));
                return;
            }

            // "name EQU value" or "name = value".
            if line.len() > at + 2 && (second.is_directive("EQU") || second.is(TokenType::Equals)) {
                let constant = ConstantNode {
                    name: first.text.to_owned(),
                    value: join(at + 2),
                    line: line_number,
                    column,
                };
                self.file.constants.push(constant.clone());
                self.file.statements.push(Statement::Constant(constant));
                return;
            }

            // "name DB|DW|DD|DQ|DT value".
            if is_data_directive(second) {
                self.push_data(first.text, second, join(at + 2), line_number, column);
                return;
            }
        }

        // An anonymous data definition: "DB|DW|DD|DQ|DT value".
        if is_data_directive(first) {
            self.push_data("", first, join(at + 1), line_number, column);
            return;
        }

        if first.is(TokenType::Instruction) {
            self.push_instruction(first.normalized(), line, at, line_number);
            return;
        }

        // A word in instruction position that nothing above recognised. Recorded, not judged: it may be a macro
        // invocation or a symbol defined in another file, so only the rules decide whether it is a mistake.
        if first.is(TokenType::Identifier) && starts_unrecognised_statement(second) {
            self.file.statements.push(Statement::Unknown(UnknownStatementNode {
                word: first.text.to_owned(),
                line: line_number,
                column,
                length: first.length,
            }));
        }
    }

    fn push_instruction(&mut self, mnemonic: String, line: &[Token<'_>], at: usize, line_number: u32) {
        let parsed_operands = operands::parse_operands(line, at + 1);
        let instruction = InstructionNode {
            mnemonic,
            operands: parsed_operands
                .iter()
                .map(|operand| operand.raw_text().to_owned())
                .collect(),
            line: line_number,
            column: line[at].column,
            comment: None,
            parsed_operands,
        };
        self.file.instructions.push(instruction.clone());
        self.file.statements.push(Statement::Instruction(instruction));
    }

    fn push_data(&mut self, name: &str, directive: &Token<'_>, initial_value: String, line: u32, column: u32) {
        let data = DataNode {
            name: name.to_owned(),
            directive: directive.normalized(),
            initial_value,
            line,
            column,
        };
        self.file.data_definitions.push(data.clone());
        self.file.statements.push(Statement::Data(data));
    }
}

/// Whether a line starting with an identifier is genuinely unrecognised, rather than a declaration whose
/// directive this parser does not build a node for, such as `buffer LABEL BYTE` or `total =`.
fn starts_unrecognised_statement(second: Option<&Token<'_>>) -> bool {
    second.is_none_or(|t| !matches!(t.kind, TokenType::Directive | TokenType::Colon | TokenType::Equals))
}

fn is_data_directive(token: &Token<'_>) -> bool {
    token.is(TokenType::Directive) && text::is_any_ignore_case(token.text, &["DB", "DW", "DD", "DQ", "DT"])
}

/// The file an INCLUDE names. The lexer reads a line as code, so it splits `manzana.inc` into three tokens and
/// drops the backslashes of `inc\macros.inc`; the name is therefore taken from the line as written. Callers that
/// only hand over tokens still get the first one.
fn include_path(argument: &Token<'_>, directive: &Token<'_>, lines: Option<&[&str]>) -> String {
    let written = lines
        .and_then(|lines| lines.get(directive.line.checked_sub(1)? as usize))
        .and_then(|line| written_argument(directive, line))
        .filter(|written| !written.is_empty());
    written.unwrap_or(argument.text).replace(['"', '\''], "")
}

/// What follows a directive on its line: one name, without a trailing comment and without its quotes.
fn written_argument<'a>(directive: &Token<'_>, line: &'a str) -> Option<&'a str> {
    let rest = &line[byte_offset(line, directive.end_column() - 1)?..];
    let rest = rest.split(';').next().unwrap_or_default().trim();
    let quote = rest.chars().next()?;
    if quote == '"' || quote == '\'' {
        let unquoted = &rest[1..];
        return Some(unquoted.split(quote).next().unwrap_or(unquoted));
    }
    rest.split_whitespace().next()
}

/// The byte offset of a UTF-16 offset inside a line, or `None` when it is at or past the end.
fn byte_offset(line: &str, utf16_offset: u32) -> Option<usize> {
    let mut units = 0;
    line.char_indices().find_map(|(at, ch)| {
        let found = (units == utf16_offset).then_some(at);
        units += ch.len_utf16() as u32;
        found
    })
}
