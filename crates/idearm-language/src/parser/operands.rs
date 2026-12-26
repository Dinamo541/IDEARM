//! Structured parser for instruction operands (AA-P4-01): it turns the tokens of an operand into a register, an
//! immediate, a memory expression with base, index, scale and displacement, or a symbol, each with its exact
//! columns. Anything it does not understand becomes an [`UnknownOperand`]; it never fails.

use crate::lexer::{AssemblyLexer, Token, TokenType, numeric_literal};
use crate::model::*;
use crate::text::{is_any_ignore_case, with_upper};

/// Parses the comma-separated operands of a tokenized line, starting at `start`.
pub fn parse_operands(line: &[Token<'_>], start: usize) -> Vec<ParsedOperand> {
    let rest = line.get(start..).unwrap_or_default();
    let end = rest
        .iter()
        .position(|t| matches!(t.kind, TokenType::Comment | TokenType::Eol | TokenType::Eof))
        .unwrap_or(rest.len());
    rest[..end]
        .split(|t| t.is(TokenType::Comma))
        .filter(|operand| !operand.is_empty())
        .map(parse_single_operand)
        .collect()
}

/// Parses the text of one operand. `base_column` is the column its first character has in the source.
pub fn parse_operand(text: &str, line: u32, base_column: u32) -> ParsedOperand {
    let unknown = |raw: &str, end_column: u32| {
        ParsedOperand::Unknown(UnknownOperand {
            raw_text: raw.to_owned(),
            line,
            start_column: base_column,
            end_column,
        })
    };
    if text.trim().is_empty() {
        return unknown("", base_column);
    }
    let tokens: Vec<Token<'_>> = AssemblyLexer::default()
        .tokenize(text.trim())
        .into_iter()
        .filter(|t| !matches!(t.kind, TokenType::Eol | TokenType::Eof))
        .map(|t| Token {
            line,
            column: base_column + t.column - 1,
            ..t
        })
        .collect();
    if tokens.is_empty() {
        return unknown(text, base_column + crate::text::utf16_len(text));
    }
    parse_single_operand(&tokens)
}

/// Parses one operand given as a contiguous run of tokens.
pub fn parse_single_operand(tokens: &[Token<'_>]) -> ParsedOperand {
    let (Some(first), Some(last)) = (tokens.first(), tokens.last()) else {
        return ParsedOperand::Unknown(UnknownOperand {
            raw_text: String::new(),
            line: 1,
            start_column: 1,
            end_column: 1,
        });
    };
    let line = first.line;
    let start_column = first.column;
    let end_column = last.end_column();
    let raw_text = raw_text(tokens);

    // An optional size prefix and an optional segment override, in either order.
    let mut at = 0;
    let mut size: Option<Prefix> = None;
    let mut segment: Option<Prefix> = None;
    loop {
        if size.is_none()
            && let Some(found) = match_size_prefix(tokens, at)
        {
            at += found.consumed;
            size = Some(found);
        } else if segment.is_none()
            && let Some(found) = match_segment_override(tokens, at)
        {
            at += found.consumed;
            segment = Some(found);
        } else {
            break;
        }
    }

    let unknown = |raw_text: String| {
        ParsedOperand::Unknown(UnknownOperand {
            raw_text,
            line,
            start_column,
            end_column,
        })
    };
    let remaining = &tokens[at..];
    if remaining.is_empty() {
        return unknown(raw_text);
    }

    let memory = |expression: MemoryExpression, raw_text: String, size: Option<Prefix>, segment: Option<Prefix>| {
        let (size_prefix, size_component) = size.map(|p| (p.text, p.component)).unzip();
        let (segment_override, segment_component) = segment.map(|p| (p.text, p.component)).unzip();
        ParsedOperand::Memory(Box::new(MemoryOperand {
            raw_text,
            line,
            start_column,
            end_column,
            segment_override,
            segment_component,
            size_prefix,
            size_component,
            expression,
        }))
    };

    // A bracketed memory expression: [bx+si+4], [bp-2], [eax*4+tabla], possibly after a symbol as in tabla[si].
    let open = remaining.iter().rposition(|t| t.is(TokenType::LBracket));
    let close = remaining.iter().rposition(|t| t.is(TokenType::RBracket));
    if let (Some(open), Some(close)) = (open, close)
        && open < close
    {
        let leading_symbol = remaining[0]
            .is(TokenType::Identifier)
            .then(|| component(&remaining[0], remaining[0].text, ComponentRole::Symbol))
            .filter(|_| open > 0);
        let expression = memory_expression(
            &remaining[open + 1..close],
            remaining[open].column,
            remaining[close].end_column(),
            leading_symbol,
        );
        return memory(expression, raw_text, size, segment);
    }

    // Without brackets, a segment override or a size prefix still means memory: ES:variable, word ptr var.
    if size.is_some() || segment.is_some() {
        return memory(direct_memory_expression(remaining), raw_text, size, segment);
    }

    if let [single] = remaining {
        if single.is(TokenType::Register) || is_known_register(single.text) {
            return ParsedOperand::Register(RegisterOperand {
                raw_text,
                line,
                start_column,
                end_column,
                register_name: single.normalized(),
                bit_size: lookup_register_bit_size(single.text),
            });
        }
        let immediate = |raw_text: String, numeric_value: Option<i64>, bit_size_hint: u32| {
            ParsedOperand::Immediate(ImmediateOperand {
                raw_text,
                line,
                start_column,
                end_column,
                numeric_value,
                bit_size_hint,
            })
        };
        match single.kind {
            TokenType::Number => {
                let value = parse_numeric_literal(single.text);
                return immediate(raw_text, value, infer_bit_size(value));
            }
            TokenType::String => return immediate(raw_text, None, 8),
            TokenType::Identifier => {
                return ParsedOperand::Symbol(SymbolOperand {
                    raw_text,
                    line,
                    start_column,
                    end_column,
                    symbol_name: single.text.to_owned(),
                });
            }
            _ => {}
        }
    }

    // An expression of numbers and symbols without brackets: 2+3, var + 4.
    let is_expression = remaining.iter().all(|t| {
        matches!(
            t.kind,
            TokenType::Number | TokenType::Identifier | TokenType::Plus | TokenType::Minus
        )
    });
    if is_expression {
        let symbol_name = if remaining[0].text.eq_ignore_ascii_case("OFFSET") && remaining.len() > 1 {
            remaining[1].text
        } else if let Some(value) = evaluate_constant_expression(remaining) {
            return ParsedOperand::Immediate(ImmediateOperand {
                raw_text,
                line,
                start_column,
                end_column,
                numeric_value: Some(value),
                bit_size_hint: infer_bit_size(Some(value)),
            });
        } else {
            remaining[0].text
        };
        return ParsedOperand::Symbol(SymbolOperand {
            raw_text,
            line,
            start_column,
            end_column,
            symbol_name: symbol_name.to_owned(),
        });
    }
    unknown(raw_text)
}

fn component(token: &Token<'_>, text: &str, role: ComponentRole) -> OperandComponent {
    OperandComponent {
        text: text.to_owned(),
        line: token.line,
        start_column: token.column,
        end_column: token.end_column(),
        role,
    }
}

fn memory_expression(
    inner: &[Token<'_>],
    bracket_start: u32,
    bracket_end: u32,
    leading_symbol: Option<OperandComponent>,
) -> MemoryExpression {
    let mut expression = MemoryExpression {
        raw_inner: inner.iter().map(|t| t.text).collect::<Vec<_>>().join(" "),
        bracket_start_column: Some(bracket_start),
        bracket_end_column: Some(bracket_end),
        base: None,
        index: None,
        scale: 1,
        scale_component: None,
        displacement_symbol: leading_symbol.as_ref().map(|symbol| symbol.text.clone()),
        displacement: leading_symbol.clone(),
        displacement_value: None,
        components: leading_symbol.into_iter().collect(),
    };

    for term in terms(inner) {
        if term.is_scale_multiplication() {
            let index = term.register_component();
            expression.scale = term.scale_value();
            expression.scale_component = term.scale_component();
            expression.components.push(index.clone());
            expression.components.extend(expression.scale_component.clone());
            expression.index = Some(index);
        } else if term.is_register() {
            let register = term.register_component();
            expression.components.push(register.clone());
            let name = register.text.as_str();
            let (base, index) = (&mut expression.base, &mut expression.index);
            // Two bases or two indices are kept, each in the free slot, so validation can report them.
            if matches!(name, "BX" | "BP") {
                if base.is_none() {
                    *base = Some(register);
                } else if index.is_none() {
                    *index = Some(register);
                }
            } else if matches!(name, "SI" | "DI") {
                if index.is_none() {
                    *index = Some(register);
                } else if base.is_none() {
                    *base = Some(register);
                }
            } else if base.is_none() {
                *base = Some(register);
            } else if index.is_none() {
                // The stack pointer cannot be a SIB index, so the assembler always encodes it as the base:
                // [esp+4] and [eax+esp] are both valid.
                let base_is_stack_pointer = base.as_ref().is_some_and(|b| is_stack_pointer(&b.text));
                if is_stack_pointer(name) && !base_is_stack_pointer {
                    *index = base.replace(register);
                } else {
                    *index = Some(register);
                }
            }
        } else if term.is_numeric() {
            let value = term.numeric_value();
            expression.displacement_value = Some(
                expression
                    .displacement_value
                    .map_or(value, |sum| sum.wrapping_add(value)),
            );
            let displacement = term.to_component(ComponentRole::Displacement);
            expression.components.push(displacement.clone());
            expression.displacement = Some(displacement);
        } else if term.is_identifier() {
            expression.displacement_symbol = Some(term.raw_text());
            let symbol = term.to_component(ComponentRole::Symbol);
            expression.components.push(symbol.clone());
            expression.displacement = Some(symbol);
        } else {
            expression.components.push(term.to_component(ComponentRole::Unknown));
        }
    }
    expression
}

/// The address of an operand written without brackets, such as the `variable` of `ES:variable`.
fn direct_memory_expression(tokens: &[Token<'_>]) -> MemoryExpression {
    let components: Vec<OperandComponent> = tokens
        .iter()
        .filter(|t| t.is(TokenType::Identifier))
        .map(|t| component(t, t.text, ComponentRole::Symbol))
        .collect();
    let displacement = components.last().cloned();
    MemoryExpression {
        raw_inner: tokens.iter().map(|t| t.text).collect::<Vec<_>>().join(" "),
        bracket_start_column: None,
        bracket_end_column: None,
        base: None,
        index: None,
        scale: 1,
        scale_component: None,
        displacement_symbol: displacement.as_ref().map(|d| d.text.clone()),
        displacement,
        displacement_value: None,
        components,
    }
}

/// One addend of a memory expression: the tokens between two `+` or `-` signs, and the sign before them.
struct Term<'t, 'a> {
    tokens: &'t [Token<'a>],
    negative: bool,
}

impl Term<'_, '_> {
    fn single(&self) -> Option<&Token<'_>> {
        match self.tokens {
            [single] => Some(single),
            _ => None,
        }
    }

    /// `eax * 4` or `4 * eax`.
    fn is_scale_multiplication(&self) -> bool {
        self.tokens.len() >= 3 && self.tokens.iter().any(|t| t.is(TokenType::Star))
    }

    fn is_register(&self) -> bool {
        self.single().is_some_and(is_register_token)
    }

    fn is_numeric(&self) -> bool {
        self.single()
            .is_some_and(|t| t.is(TokenType::Number) || parse_numeric_literal(t.text).is_some())
    }

    fn is_identifier(&self) -> bool {
        self.single().is_some_and(|t| t.is(TokenType::Identifier))
    }

    fn numeric_value(&self) -> i64 {
        let value = parse_numeric_literal(self.tokens[0].text).unwrap_or(0);
        if self.negative { value.wrapping_neg() } else { value }
    }

    fn raw_text(&self) -> String {
        let sign = if self.negative { "-" } else { "" };
        std::iter::once(sign)
            .chain(self.tokens.iter().map(|t| t.text))
            .collect()
    }

    fn to_component(&self, role: ComponentRole) -> OperandComponent {
        let (first, last) = (&self.tokens[0], &self.tokens[self.tokens.len() - 1]);
        OperandComponent {
            text: self.raw_text(),
            line: first.line,
            start_column: first.column,
            end_column: last.end_column(),
            role,
        }
    }

    fn register_component(&self) -> OperandComponent {
        match self.tokens.iter().find(|t| is_register_token(t)) {
            Some(register) => component(register, &register.normalized(), ComponentRole::Register),
            None => self.to_component(ComponentRole::Register),
        }
    }

    fn numbers(&self) -> impl Iterator<Item = &Token<'_>> {
        self.tokens.iter().filter(|t| t.is(TokenType::Number))
    }

    fn scale_value(&self) -> i32 {
        self.numbers()
            .find_map(|t| parse_numeric_literal(t.text))
            .map_or(1, |n| n as i32)
    }

    fn scale_component(&self) -> Option<OperandComponent> {
        self.numbers()
            .next()
            .map(|t| component(t, t.text, ComponentRole::Scale))
    }
}

fn terms<'t, 'a>(inner: &'t [Token<'a>]) -> Vec<Term<'t, 'a>> {
    let mut terms = Vec::new();
    let mut start = 0;
    let mut negative = false;
    for (at, token) in inner.iter().enumerate() {
        if matches!(token.kind, TokenType::Plus | TokenType::Minus) {
            if at > start {
                terms.push(Term {
                    tokens: &inner[start..at],
                    negative,
                });
            }
            negative = token.is(TokenType::Minus);
            start = at + 1;
        }
    }
    if start < inner.len() {
        terms.push(Term {
            tokens: &inner[start..],
            negative,
        });
    }
    terms
}

/// A size prefix or a segment override found at the start of an operand.
struct Prefix {
    text: String,
    component: OperandComponent,
    consumed: usize,
}

/// `BYTE PTR`, `WORD PTR`, `FAR PTR`..., or a NASM size keyword on its own: `byte`, `dword`, `short`.
fn match_size_prefix(tokens: &[Token<'_>], start: usize) -> Option<Prefix> {
    let first = tokens.get(start)?;
    if let Some(second) = tokens.get(start + 1)
        && second.text.eq_ignore_ascii_case("PTR")
        && is_any_ignore_case(first.text, &["BYTE", "WORD", "DWORD", "QWORD", "TBYTE", "NEAR", "FAR"])
    {
        let text = format!("{} PTR", first.normalized());
        let component = OperandComponent {
            text: text.clone(),
            line: first.line,
            start_column: first.column,
            end_column: second.end_column(),
            role: ComponentRole::SizePrefix,
        };
        return Some(Prefix {
            text,
            component,
            consumed: 2,
        });
    }
    const KEYWORDS: &[&str] = &[
        "BYTE", "WORD", "DWORD", "QWORD", "TWORD", "OWORD", "YWORD", "ZWORD", "NEAR", "FAR", "SHORT",
    ];
    is_any_ignore_case(first.text, KEYWORDS).then(|| {
        let text = first.normalized();
        Prefix {
            component: component(first, &text, ComponentRole::SizePrefix),
            text,
            consumed: 1,
        }
    })
}

/// `ES:`, `DS:`, `SS:`, `CS:`, `FS:` or `GS:`.
fn match_segment_override(tokens: &[Token<'_>], start: usize) -> Option<Prefix> {
    let first = tokens.get(start)?;
    let colon = tokens.get(start + 1).filter(|t| t.is(TokenType::Colon))?;
    if !is_any_ignore_case(first.text, &["CS", "DS", "SS", "ES", "FS", "GS"]) {
        return None;
    }
    let segment = first.normalized();
    let component = OperandComponent {
        text: format!("{segment}:"),
        line: first.line,
        start_column: first.column,
        end_column: colon.end_column(),
        role: ComponentRole::SegmentOverride,
    };
    Some(Prefix {
        text: segment,
        component,
        consumed: 2,
    })
}

/// The operand as text, with one space between tokens except around brackets, colons and arithmetic signs.
fn raw_text(tokens: &[Token<'_>]) -> String {
    use TokenType as T;
    let mut text = String::new();
    for (at, token) in tokens.iter().enumerate() {
        if at > 0 {
            let previous = tokens[at - 1].kind;
            let glued = matches!(
                previous,
                T::LBracket | T::LParen | T::Colon | T::Plus | T::Minus | T::Star
            ) || matches!(
                token.kind,
                T::RBracket | T::RParen | T::Colon | T::Plus | T::Minus | T::Star
            );
            if !glued {
                text.push(' ');
            }
        }
        text.push_str(token.text);
    }
    text
}

fn is_register_token(token: &Token<'_>) -> bool {
    token.is(TokenType::Register) || is_known_register(token.text)
}

/// Whether the word is a register by its spelling alone, whatever the lexer made of it. `DP` is accepted along
/// with `DI`, as in the Java reference.
fn is_known_register(text: &str) -> bool {
    if general_register_bits(text) > 0 {
        return true;
    }
    with_upper(text, |upper| {
        let numbered = |prefix: &str, max: u32| {
            upper.strip_prefix(prefix).is_some_and(|digits| {
                let canonical = digits.len() == 1 || (digits.len() == 2 && !digits.starts_with('0'));
                canonical && digits.parse::<u32>().is_ok_and(|n| n <= max)
            })
        };
        matches!(upper, "DP" | "ST")
            || numbered("MM", 7)
            || ["XMM", "YMM", "ZMM"].iter().any(|prefix| numbered(prefix, 31))
            || upper
                .strip_prefix("ST(")
                .and_then(|rest| rest.strip_suffix(')'))
                .is_some_and(|digit| digit.len() == 1 && numbered_ok(digit, 7))
    })
}

fn numbered_ok(digit: &str, max: u32) -> bool {
    digit.parse::<u32>().is_ok_and(|n| n <= max)
}

/// The width of a register in bits: 8 to 64 for the general ones, 80 for the x87 stack, 128, 256 and 512 for the
/// vector registers, and 0 for a word that is not a register.
pub fn lookup_register_bit_size(text: &str) -> u32 {
    let bits = general_register_bits(text);
    if bits > 0 {
        return bits;
    }
    with_upper(text, |upper| {
        let is_mmx = upper.len() == 3 && upper.starts_with("MM") && numbered_ok(&upper[2..], 7);
        if is_mmx {
            64
        } else if upper.starts_with("ST") {
            80
        } else if upper.starts_with("XMM") {
            128
        } else if upper.starts_with("YMM") {
            256
        } else if upper.starts_with("ZMM") {
            512
        } else {
            0
        }
    })
}

/// The value of a numeric or one-character literal, with an optional sign: `10h`, `-2`, `'A'`.
pub fn parse_numeric_literal(text: &str) -> Option<i64> {
    let trimmed = text.trim();
    let (negative, body) = match trimmed.strip_prefix('-') {
        Some(rest) => (true, rest.trim()),
        None => (false, trimmed.strip_prefix('+').map_or(trimmed, str::trim)),
    };
    let mut chars = body.chars();
    let value = match (chars.next(), chars.next(), chars.next(), chars.next()) {
        (Some(open @ ('\'' | '"')), Some(character), Some(close), None)
            if open == close && character.len_utf16() == 1 =>
        {
            i64::from(u32::from(character))
        }
        _ => numeric_literal::parse(body)?,
    };
    Some(if negative { value.wrapping_neg() } else { value })
}

fn is_stack_pointer(register: &str) -> bool {
    is_any_ignore_case(register, &["ESP", "RSP"])
}

fn infer_bit_size(value: Option<i64>) -> u32 {
    match value {
        None => 0,
        Some(-128..=255) => 8,
        Some(-32_768..=65_535) => 16,
        Some(-2_147_483_648..=0xFFFF_FFFF) => 32,
        Some(_) => 64,
    }
}

/// The sum of an expression made only of numbers and signs, or `None` when it names a symbol.
fn evaluate_constant_expression(tokens: &[Token<'_>]) -> Option<i64> {
    let mut sum = 0i64;
    let mut negative = false;
    for token in tokens {
        match token.kind {
            TokenType::Plus => negative = false,
            TokenType::Minus => negative = true,
            TokenType::Number => {
                let value = parse_numeric_literal(token.text)?;
                sum = sum.wrapping_add(if negative { value.wrapping_neg() } else { value });
            }
            _ => return None,
        }
    }
    Some(sum)
}
