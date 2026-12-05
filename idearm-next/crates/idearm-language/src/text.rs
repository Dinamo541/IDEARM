//! Small text helpers shared by the modules of this crate.

use unicode_normalization::UnicodeNormalization;
use unicode_normalization::char::is_combining_mark;

/// The text without its accents, so `"año"` and `"ano"` compare equal.
pub(crate) fn strip_accents(text: &str) -> String {
    if text.is_ascii() {
        return text.to_owned();
    }
    text.nfd().filter(|c| !is_combining_mark(*c)).collect()
}

/// Lower case and without accents: the form two texts are compared in by a search.
pub(crate) fn fold(text: &str) -> String {
    strip_accents(text).to_lowercase()
}

/// Whether `text` equals one of `words`, ignoring ASCII case.
pub(crate) fn is_any_ignore_case(text: &str, words: &[&str]) -> bool {
    words.iter().any(|w| w.eq_ignore_ascii_case(text))
}

/// Calls `f` with the upper-case form of `word`. Short ASCII words, which is what source code is made of, are
/// converted on the stack, so classifying a token does not allocate.
pub(crate) fn with_upper<R>(word: &str, f: impl FnOnce(&str) -> R) -> R {
    let mut buffer = [0u8; 48];
    if word.is_ascii() && word.len() <= buffer.len() {
        let upper = &mut buffer[..word.len()];
        upper.copy_from_slice(word.as_bytes());
        upper.make_ascii_uppercase();
        f(std::str::from_utf8(upper).expect("ASCII is valid UTF-8"))
    } else {
        f(&word.to_uppercase())
    }
}

/// The length of `text` in UTF-16 code units, the unit columns are counted in.
pub(crate) fn utf16_len(text: &str) -> u32 {
    if text.is_ascii() {
        text.len() as u32
    } else {
        text.encode_utf16().count() as u32
    }
}

/// Splits a source text the way the Java reference does with `split("\\R", -1)`: every Unicode line break ends a
/// line, `\r\n` counts once, and a trailing break yields a final empty line.
pub(crate) fn lines(source: &str) -> impl Iterator<Item = &str> {
    let mut rest = Some(source);
    std::iter::from_fn(move || {
        let text = rest?;
        for (at, ch) in text.char_indices() {
            let break_len = match ch {
                '\r' if text[at + 1..].starts_with('\n') => 2,
                '\n' | '\r' | '\u{000B}' | '\u{000C}' | '\u{0085}' | '\u{2028}' | '\u{2029}' => ch.len_utf8(),
                _ => continue,
            };
            rest = Some(&text[at + break_len..]);
            return Some(&text[..at]);
        }
        rest = None;
        Some(text)
    })
}
