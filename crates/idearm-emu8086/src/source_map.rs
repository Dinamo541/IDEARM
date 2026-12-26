//! Which source line each instruction came from, read from an assembler listing (`.LST`).
//!
//! Two layouts are understood. TASM numbers every listing line (`     11\t0000  B8 0000s\t\t\t mov
//! ax, @DATA`), and those numbers drift from the source: lines of an include file and the
//! continuation lines of a long `DB` take numbers too. MASM prints no numbers at all
//! (` 0000  B8 ---- R\t\t    mov ax, @DATA`). Given the source text, each listing line is matched
//! to the source line it echoes, which is right for both; without it, TASM's own numbers are used.
//!
//! Instructions of a code segment and data definitions are kept apart: data and code segments
//! both start at offset 0000, and only code offsets are execution addresses. The data offsets
//! are where a variable's value is read while the program is stopped.

use std::collections::{BTreeMap, HashMap};

/// A line of a source file. The file is spelled as the map was told, usually project-relative.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct SourceLocation {
    pub file: String,
    pub line: u32,
}

impl SourceLocation {
    pub fn new(file: impl Into<String>, line: u32) -> Self {
        Self {
            file: file.into(),
            line,
        }
    }
}

/// How far past a mapped instruction an offset still belongs to its line.
const MAX_FLOOR_DISTANCE: u16 = 16;

/// How many source lines ahead a listing line is looked for. Without a limit, a line the
/// listing repeats (a macro expansion equal to a later source line) would skip everything in
/// between.
const ALIGNMENT_WINDOW: usize = 64;

#[derive(Debug, Clone, Default)]
pub struct SourceMap {
    by_offset: BTreeMap<u16, SourceLocation>,
    /// Data definitions and the offset of their first byte in the data segment.
    data: Vec<(SourceLocation, u16)>,
    /// The variables the listing names, in lower case: their offset in the data segment and whether they
    /// are defined in words instead of bytes.
    data_names: HashMap<String, (u16, bool)>,
}

impl SourceMap {
    pub fn new() -> Self {
        Self::default()
    }

    /// Maps the instruction at code offset `offset` to a source line. The first mapping of an
    /// offset stays.
    pub fn add_mapping(&mut self, file: &str, line: u32, offset: u16) {
        self.by_offset
            .entry(offset)
            .or_insert_with(|| SourceLocation::new(file, line));
    }

    /// Maps the data defined on a source line to its offset in the data segment. The first
    /// mapping of a line stays: a long definition continues on further listing lines.
    pub fn add_data_mapping(&mut self, file: &str, line: u32, offset: u16) {
        let location = SourceLocation::new(file, line);
        if !self.data.iter().any(|(known, _)| *known == location) {
            self.data.push((location, offset));
        }
    }

    /// Whether no instruction is mapped.
    pub fn is_empty(&self) -> bool {
        self.by_offset.is_empty()
    }

    /// The code offset of the instruction on `line` of `file`. Case and the kind of slash do not
    /// matter, and a path matches a longer one that ends with it (`MAIN.ASM` and `src/MAIN.ASM`).
    pub fn find_offset(&self, file: &str, line: u32) -> Option<u16> {
        self.by_offset
            .iter()
            .find(|(_, location)| location.line == line && same_file(&location.file, file))
            .map(|(&offset, _)| offset)
    }

    /// Names the data at `offset` of the data segment; `wide` for a definition in words. The first
    /// definition of a name stays.
    pub fn add_data_name(&mut self, name: &str, offset: u16, wide: bool) {
        self.data_names
            .entry(name.to_ascii_lowercase())
            .or_insert((offset, wide));
    }

    /// The data-segment offset of the variable of that name, under any letter case, and whether it is
    /// defined in words instead of bytes.
    pub fn find_data_name(&self, name: &str) -> Option<(u16, bool)> {
        self.data_names.get(&name.to_ascii_lowercase()).copied()
    }

    /// The data-segment offset of the variable defined on `line` of `file`, matched as
    /// [`Self::find_offset`] matches files. A line that defines no data has none.
    pub fn find_data_offset(&self, file: &str, line: u32) -> Option<u16> {
        self.data
            .iter()
            .find(|(location, _)| location.line == line && same_file(&location.file, file))
            .map(|&(_, offset)| offset)
    }

    /// The source line of the instruction at `offset`, or of the closest one before it: an
    /// offset in the middle of an instruction or of a macro expansion belongs to that line. An
    /// offset far from every mapped instruction, such as another module's code, has no line.
    pub fn find_location(&self, offset: u16) -> Option<&SourceLocation> {
        let (&start, location) = self.by_offset.range(..=offset).next_back()?;
        (offset - start <= MAX_FLOOR_DISTANCE).then_some(location)
    }

    /// Reads a listing using the line numbers it prints. Right for TASM listings of a source
    /// with no includes and no wrapped data lines; prefer [`Self::parse_listing_with_source`].
    pub fn parse_listing(file: &str, listing: &str) -> SourceMap {
        parse(file, listing, None)
    }

    /// Reads a listing, matching each line to the source line it echoes.
    pub fn parse_listing_with_source<S: AsRef<str>>(file: &str, listing: &str, source_lines: &[S]) -> SourceMap {
        let normalized: Vec<String> = source_lines
            .iter()
            .map(|line| collapse_whitespace(line.as_ref()))
            .collect();
        parse(file, listing, Some(&normalized))
    }
}

fn same_file(known: &str, asked: &str) -> bool {
    let known = known.replace('\\', "/").to_lowercase();
    let asked = asked.replace('\\', "/").to_lowercase();
    let ends_with_path = |long: &str, short: &str| {
        long.strip_suffix(short)
            .is_some_and(|parent| parent.is_empty() || parent.ends_with('/'))
    };
    ends_with_path(&known, &asked) || ends_with_path(&asked, &known)
}

/// TASM rewrites runs of spaces as tabs in the source it echoes, even inside string literals,
/// so text is compared with whitespace collapsed.
fn collapse_whitespace(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// One line of a listing, taken apart.
struct ListingLine<'a> {
    /// The number TASM printed in front of the line.
    number: Option<u32>,
    offset: Option<u16>,
    /// Whether machine code or data bytes follow the offset.
    has_bytes: bool,
    /// The echoed source text.
    text: &'a str,
}

fn parse(file: &str, listing: &str, source: Option<&[String]>) -> SourceMap {
    let numbered = is_numbered(listing);
    let mut map = SourceMap::new();
    let mut in_code = true;
    let mut open_segment: Option<String> = None;
    let mut next_source_line = 0;

    for raw in listing.lines() {
        let trimmed = raw.trim_matches(|c: char| c.is_whitespace() || c == '\x0C');
        // What follows the program is the symbol table, which has nothing to map.
        if trimmed == "Symbol Table" || trimmed.starts_with("Segments and Groups:") {
            break;
        }
        let Some(line) = (if numbered {
            numbered_line(raw)
        } else {
            unnumbered_line(raw)
        }) else {
            continue;
        };
        if line.text.is_empty() {
            continue;
        }

        // A line that echoes nothing of this file is a macro expansion or a continuation line.
        let source_line = match source {
            Some(source) => {
                let text = collapse_whitespace(line.text);
                let window = &source[next_source_line..source.len().min(next_source_line + ALIGNMENT_WINDOW)];
                window.iter().position(|candidate| *candidate == text).map(|found| {
                    next_source_line += found + 1;
                    next_source_line as u32
                })
            }
            None => line.number,
        };

        if let Some(code) = segment_change(line.text, &mut open_segment) {
            in_code = code;
            continue;
        }
        if let (true, Some(offset), Some(source_line)) = (line.has_bytes, line.offset, source_line) {
            if in_code {
                map.add_mapping(file, source_line, offset);
            } else {
                map.add_data_mapping(file, source_line, offset);
                if let Some((name, wide)) = data_definition(line.text) {
                    map.add_data_name(name, offset, wide);
                }
            }
        }
    }
    map
}

/// The name a line gives to the data it defines, as in `message DB 'Hello'`, and whether it defines words
/// (`DW` and wider) instead of bytes. A line that continues a definition, or defines data without a name,
/// has none.
fn data_definition(text: &str) -> Option<(&str, bool)> {
    let mut words = text.split_whitespace();
    let name = words.next()?.trim_end_matches(':');
    let wide = match words.next()?.to_ascii_lowercase().as_str() {
        "db" => false,
        "dw" | "dd" | "dq" | "df" | "dp" | "dt" => true,
        _ => return None,
    };
    let named = name.starts_with(|c: char| c.is_ascii_alphabetic() || "_@?$".contains(c));
    named.then_some((name, wide))
}

/// Whether the listing numbers its lines, as TASM does.
fn is_numbered(listing: &str) -> bool {
    if listing.contains("Turbo Assembler") {
        return true;
    }
    if listing.contains("Microsoft (R) Macro Assembler") {
        return false;
    }
    listing.lines().any(|line| line.split_whitespace().next() == Some("1"))
}

/// A line of a TASM listing: number, then offset, bytes and source text, each optional.
fn numbered_line(raw: &str) -> Option<ListingLine<'_>> {
    let bytes = raw.as_bytes();
    // A digit in column 1 marks a line that came from an include file, which is another file's.
    if bytes.len() > 1 && bytes[0].is_ascii_digit() && matches!(bytes[1], b' ' | b'\t') {
        return None;
    }
    let rest = raw.trim_start();
    let digits = rest.bytes().take_while(u8::is_ascii_digit).count();
    let after = &rest[digits..];
    if digits == 0 || !(after.is_empty() || after.starts_with([' ', '\t'])) {
        return None;
    }
    let number = rest[..digits].parse().ok();

    // The offset column comes right after the number; source text sits several tabs further.
    let gap = after.len() - after.trim_start().len();
    let column = &after[gap..];
    if after[..gap].matches('\t').count() <= 1
        && let Some(offset) = leading_offset(column)
    {
        let (has_bytes, text) = bytes_and_text(&column[4..]);
        return Some(ListingLine {
            number,
            offset: Some(offset),
            has_bytes,
            text,
        });
    }
    Some(ListingLine {
        number,
        offset: None,
        has_bytes: false,
        text: after.trim(),
    })
}

/// A line of a MASM listing: the offset starts in column 2 when the line has one.
fn unnumbered_line(raw: &str) -> Option<ListingLine<'_>> {
    if let Some(column) = raw.strip_prefix(' ')
        && let Some(offset) = leading_offset(column)
    {
        let (has_bytes, text) = bytes_and_text(&column[4..]);
        return Some(ListingLine {
            number: None,
            offset: Some(offset),
            has_bytes,
            text,
        });
    }
    Some(ListingLine {
        number: None,
        offset: None,
        has_bytes: false,
        text: raw.trim(),
    })
}

/// Four upper-case hexadecimal digits followed by a blank or the end of the line.
fn leading_offset(column: &str) -> Option<u16> {
    let digits = column.get(..4)?;
    let after = &column[4..];
    if !digits.bytes().all(is_upper_hex) || !(after.is_empty() || after.starts_with([' ', '\t'])) {
        return None;
    }
    u16::from_str_radix(digits, 16).ok()
}

fn is_upper_hex(byte: u8) -> bool {
    byte.is_ascii_digit() || (b'A'..=b'F').contains(&byte)
}

/// Splits what follows the offset into the bytes column and the source text.
///
/// Byte groups sit one space apart, one or two spaces after the offset. A wider gap ends the
/// column, except in front of the group TASM marks with `+` when the bytes overflow it.
///
/// Repeated data has its own shapes. TASM writes `0A*(00)`, nested as `02*(03*(07))` and with
/// spaces between several values, `02*(01 02)`. MASM writes the count and `[`, `000A [`, and
/// the values on the lines below.
fn bytes_and_text(rest: &str) -> (bool, &str) {
    let mut has_bytes = false;
    let mut position = 0;
    loop {
        let remaining = &rest[position..];
        let gap = remaining.len() - remaining.trim_start().len();
        let token_start = position + gap;
        let token_length = repeat_length(&rest[token_start..]).unwrap_or_else(|| {
            rest[token_start..]
                .find([' ', '\t'])
                .unwrap_or(rest.len() - token_start)
        });
        if token_length == 0 {
            return (has_bytes, "");
        }
        let token = &rest[token_start..token_start + token_length];
        let gap = &remaining[..gap];

        let accepted = if !has_bytes {
            (gap == " " || gap == "  ") && is_byte_group(token)
        } else if gap == " " {
            is_byte_group(token) || matches!(token, "R" | "E" | "[")
        } else {
            token.ends_with('+') && is_byte_group(token)
        };
        if !accepted {
            return (has_bytes, rest[token_start..].trim_end());
        }
        has_bytes = true;
        position = token_start + token_length;
    }
}

/// The length of the TASM repeat group `text` starts with, such as `02*(01 02)`: a count, `*`
/// and the repeated groups in parentheses, which may nest and hold spaces.
fn repeat_length(text: &str) -> Option<usize> {
    let count = text.bytes().take_while(|&byte| is_upper_hex(byte)).count();
    if count < 2 || !text[count..].starts_with("*(") {
        return None;
    }
    let mut depth = 0;
    for (index, byte) in text.bytes().enumerate().skip(count + 1) {
        match byte {
            b'(' => depth += 1,
            b')' if depth == 1 => return Some(index + 1),
            b')' => depth -= 1,
            b' ' | b'*' | b'?' => {}
            _ if is_upper_hex(byte) => {}
            _ => return None,
        }
    }
    None
}

/// A group of the bytes column: hexadecimal digits, `??` for data without a value, `----` for
/// a segment the linker fills in, or a TASM repeat group; with an optional relocation,
/// continuation or segment-prefix marker.
fn is_byte_group(token: &str) -> bool {
    let digits = token.strip_suffix(['s', 'r', 'e', '+', ':']).unwrap_or(token);
    let even_run_of =
        |accepted: fn(u8) -> bool| digits.len() >= 2 && digits.len().is_multiple_of(2) && digits.bytes().all(accepted);
    digits == "----"
        || even_run_of(is_upper_hex)
        || even_run_of(|byte| byte == b'?')
        || repeat_length(token) == Some(token.len())
}

/// Whether a statement opens or closes a segment: `Some(true)` when what follows is code,
/// `Some(false)` when it is not, `None` when the statement is something else.
fn segment_change(text: &str, open_segment: &mut Option<String>) -> Option<bool> {
    let lower = text.to_ascii_lowercase();
    let mut words = lower.split_whitespace();
    let first = words.next()?;
    let second = words.next().unwrap_or("");

    if first == ".code" || first == "codeseg" {
        return Some(true);
    }
    if [
        ".data",
        ".data?",
        ".const",
        ".stack",
        ".fardata",
        ".fardata?",
        "dataseg",
    ]
    .contains(&first)
    {
        return Some(false);
    }
    if second == "segment" {
        *open_segment = Some(first.to_string());
        return Some(lower.contains("code") || first.contains("text"));
    }
    // `name ENDS` also closes a structure; only the segment that is open counts.
    if second == "ends" && open_segment.as_deref() == Some(first) {
        *open_segment = None;
        return Some(false);
    }
    None
}
