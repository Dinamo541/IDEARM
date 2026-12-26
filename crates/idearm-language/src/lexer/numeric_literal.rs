//! The integer literals the lexer, the operand parser and hover all agree on.
//!
//! MASM/TASM suffix forms (`0Ah`, `1010b`, `17o`, `17q`, `10d`) and NASM prefix forms (`0x1F`, `0h1F`, `0b101`,
//! `0o17`, `0q17`, `0d10`) are accepted. A literal always starts with a digit, so registers such as `AH` and
//! labels such as `beach` are never numbers. Values are read as unsigned 64-bit, so `0FFFFFFFFFFFFFFFFh` is `-1`.

/// Whether `text` has the shape of a numeric literal (its value may still overflow 64 bits).
pub fn is_literal(text: &str) -> bool {
    shape(text.trim()).is_some()
}

/// The value of `text` read as unsigned 64-bit, or `None` when it is not a literal or does not fit.
pub fn parse(text: &str) -> Option<i64> {
    let (radix, digits) = shape(text.trim())?;
    u64::from_str_radix(digits, radix).ok().map(|value| value as i64)
}

/// The radix and the digits of a literal. Suffix forms win, as in MASM (`0bh` is 11).
fn shape(s: &str) -> Option<(u32, &str)> {
    let bytes = s.as_bytes();
    if !bytes.first()?.is_ascii_digit() || !s.is_ascii() {
        return None;
    }
    let last = bytes[bytes.len() - 1].to_ascii_lowercase();
    let body = &s[..s.len() - 1];
    // The marker of a prefix form (`x` in `0x1F`) and what follows it; a prefix form needs at least one digit.
    let prefixed = (bytes[0] == b'0' && bytes.len() > 2).then(|| (bytes[1].to_ascii_lowercase(), &s[2..]));
    let all = |digits: &str, radix: u32| digits.bytes().all(|b| (b as char).is_digit(radix));
    let suffix = |markers: &[u8], radix: u32| markers.contains(&last) && !body.is_empty() && all(body, radix);
    let prefix = |markers: &[u8], radix: u32| prefixed.filter(|(m, rest)| markers.contains(m) && all(rest, radix));

    if suffix(b"h", 16) {
        Some((16, body))
    } else if let Some((_, rest)) = prefix(b"xh", 16) {
        Some((16, rest))
    } else if suffix(b"b", 2) {
        Some((2, body))
    } else if let Some((_, rest)) = prefix(b"b", 2) {
        Some((2, rest))
    } else if suffix(b"oq", 8) {
        Some((8, body))
    } else if let Some((_, rest)) = prefix(b"oq", 8) {
        Some((8, rest))
    } else if all(s, 10) {
        Some((10, s))
    } else if let Some((_, rest)) = prefix(b"d", 10) {
        Some((10, rest))
    } else if suffix(b"d", 10) {
        Some((10, body))
    } else {
        None
    }
}
