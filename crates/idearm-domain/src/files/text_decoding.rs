//! Reads source text the way it was written, and writes it back the same way.
//!
//! Assembly sources come from many editors: UTF-8 from modern ones, Windows-1252
//! from Notepad or Notepad++ in "ANSI" mode, with or without a byte order mark,
//! with CRLF or LF line endings. Decoding every file as strict UTF-8 made files
//! with accents in their comments impossible to open. The text is decoded as
//! UTF-8 when it is valid UTF-8, and as Windows-1252 otherwise (a decision
//! recorded in docs/history/action-plan.md, D3); inside the editor every line ends in
//! `\n`, and saving restores the original charset, byte order mark and line
//! separator.

use std::fmt;

/// The encodings a source file can be read and written in.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Charset {
    Utf8,
    Utf16Le,
    Utf16Be,
    Windows1252,
    Cp437,
    Cp850,
}

impl Charset {
    /// What a non-UTF-8 source is read as.
    pub const FALLBACK: Charset = Charset::Windows1252;

    /// The encodings the editor offers when the user reopens a file with another one.
    pub const COMMON: [Charset; 4] = [Charset::Utf8, Charset::Windows1252, Charset::Cp437, Charset::Cp850];

    const ALL: [Charset; 6] = [
        Charset::Utf8,
        Charset::Utf16Le,
        Charset::Utf16Be,
        Charset::Windows1252,
        Charset::Cp437,
        Charset::Cp850,
    ];

    /// The encoding with this user-facing name, whatever its letter case.
    pub fn named(name: &str) -> Option<Charset> {
        Self::ALL
            .into_iter()
            .find(|charset| charset.display_name().eq_ignore_ascii_case(name.trim()))
    }

    /// User-facing name, e.g. "CP437" rather than "IBM437".
    pub fn display_name(self) -> &'static str {
        match self {
            Charset::Utf8 => "UTF-8",
            Charset::Utf16Le => "UTF-16LE",
            Charset::Utf16Be => "UTF-16BE",
            Charset::Windows1252 => "Windows-1252",
            Charset::Cp437 => "CP437",
            Charset::Cp850 => "CP850",
        }
    }

    fn is_unicode(self) -> bool {
        matches!(self, Charset::Utf8 | Charset::Utf16Le | Charset::Utf16Be)
    }

    fn bom(self) -> &'static [u8] {
        match self {
            Charset::Utf8 => &[0xEF, 0xBB, 0xBF],
            Charset::Utf16Le => &[0xFF, 0xFE],
            Charset::Utf16Be => &[0xFE, 0xFF],
            _ => &[],
        }
    }

    /// The characters of bytes 0x80-0xFF, for the single-byte encodings.
    fn high_half(self) -> Option<&'static str> {
        match self {
            Charset::Windows1252 => Some(WINDOWS_1252_HIGH),
            Charset::Cp437 => Some(CP437_HIGH),
            Charset::Cp850 => Some(CP850_HIGH),
            _ => None,
        }
    }
}

/// U+FFFD marks the five bytes Windows-1252 leaves undefined.
const WINDOWS_1252_HIGH: &str = concat!(
    "\u{20AC}\u{FFFD}\u{201A}\u{0192}\u{201E}\u{2026}\u{2020}\u{2021}",
    "\u{02C6}\u{2030}\u{0160}\u{2039}\u{0152}\u{FFFD}\u{017D}\u{FFFD}",
    "\u{FFFD}\u{2018}\u{2019}\u{201C}\u{201D}\u{2022}\u{2013}\u{2014}",
    "\u{02DC}\u{2122}\u{0161}\u{203A}\u{0153}\u{FFFD}\u{017E}\u{0178}",
    "\u{A0}\u{A1}\u{A2}\u{A3}\u{A4}\u{A5}\u{A6}\u{A7}\u{A8}\u{A9}\u{AA}\u{AB}\u{AC}\u{AD}\u{AE}\u{AF}",
    "\u{B0}\u{B1}\u{B2}\u{B3}\u{B4}\u{B5}\u{B6}\u{B7}\u{B8}\u{B9}\u{BA}\u{BB}\u{BC}\u{BD}\u{BE}\u{BF}",
    "\u{C0}\u{C1}\u{C2}\u{C3}\u{C4}\u{C5}\u{C6}\u{C7}\u{C8}\u{C9}\u{CA}\u{CB}\u{CC}\u{CD}\u{CE}\u{CF}",
    "\u{D0}\u{D1}\u{D2}\u{D3}\u{D4}\u{D5}\u{D6}\u{D7}\u{D8}\u{D9}\u{DA}\u{DB}\u{DC}\u{DD}\u{DE}\u{DF}",
    "\u{E0}\u{E1}\u{E2}\u{E3}\u{E4}\u{E5}\u{E6}\u{E7}\u{E8}\u{E9}\u{EA}\u{EB}\u{EC}\u{ED}\u{EE}\u{EF}",
    "\u{F0}\u{F1}\u{F2}\u{F3}\u{F4}\u{F5}\u{F6}\u{F7}\u{F8}\u{F9}\u{FA}\u{FB}\u{FC}\u{FD}\u{FE}\u{FF}",
);

const CP437_HIGH: &str = concat!(
    "\u{C7}\u{FC}\u{E9}\u{E2}\u{E4}\u{E0}\u{E5}\u{E7}\u{EA}\u{EB}\u{E8}\u{EF}\u{EE}\u{EC}\u{C4}\u{C5}",
    "\u{C9}\u{E6}\u{C6}\u{F4}\u{F6}\u{F2}\u{FB}\u{F9}\u{FF}\u{D6}\u{DC}\u{A2}\u{A3}\u{A5}\u{20A7}\u{192}",
    "\u{E1}\u{ED}\u{F3}\u{FA}\u{F1}\u{D1}\u{AA}\u{BA}\u{BF}\u{2310}\u{AC}\u{BD}\u{BC}\u{A1}\u{AB}\u{BB}",
    "\u{2591}\u{2592}\u{2593}\u{2502}\u{2524}\u{2561}\u{2562}\u{2556}",
    "\u{2555}\u{2563}\u{2551}\u{2557}\u{255D}\u{255C}\u{255B}\u{2510}",
    "\u{2514}\u{2534}\u{252C}\u{251C}\u{2500}\u{253C}\u{255E}\u{255F}",
    "\u{255A}\u{2554}\u{2569}\u{2566}\u{2560}\u{2550}\u{256C}\u{2567}",
    "\u{2568}\u{2564}\u{2565}\u{2559}\u{2558}\u{2552}\u{2553}\u{256B}",
    "\u{256A}\u{2518}\u{250C}\u{2588}\u{2584}\u{258C}\u{2590}\u{2580}",
    "\u{3B1}\u{DF}\u{393}\u{3C0}\u{3A3}\u{3C3}\u{B5}\u{3C4}\u{3A6}\u{398}\u{3A9}\u{3B4}\u{221E}\u{3C6}\u{3B5}\u{2229}",
    "\u{2261}\u{B1}\u{2265}\u{2264}\u{2320}\u{2321}\u{F7}\u{2248}\u{B0}\u{2219}\u{B7}\u{221A}\u{207F}\u{B2}\u{25A0}\u{A0}",
);

const CP850_HIGH: &str = concat!(
    "\u{C7}\u{FC}\u{E9}\u{E2}\u{E4}\u{E0}\u{E5}\u{E7}\u{EA}\u{EB}\u{E8}\u{EF}\u{EE}\u{EC}\u{C4}\u{C5}",
    "\u{C9}\u{E6}\u{C6}\u{F4}\u{F6}\u{F2}\u{FB}\u{F9}\u{FF}\u{D6}\u{DC}\u{F8}\u{A3}\u{D8}\u{D7}\u{192}",
    "\u{E1}\u{ED}\u{F3}\u{FA}\u{F1}\u{D1}\u{AA}\u{BA}\u{BF}\u{AE}\u{AC}\u{BD}\u{BC}\u{A1}\u{AB}\u{BB}",
    "\u{2591}\u{2592}\u{2593}\u{2502}\u{2524}\u{C1}\u{C2}\u{C0}",
    "\u{A9}\u{2563}\u{2551}\u{2557}\u{255D}\u{A2}\u{A5}\u{2510}",
    "\u{2514}\u{2534}\u{252C}\u{251C}\u{2500}\u{253C}\u{E3}\u{C3}",
    "\u{255A}\u{2554}\u{2569}\u{2566}\u{2560}\u{2550}\u{256C}\u{A4}",
    "\u{F0}\u{D0}\u{CA}\u{CB}\u{C8}\u{131}\u{CD}\u{CE}",
    "\u{CF}\u{2518}\u{250C}\u{2588}\u{2584}\u{A6}\u{CC}\u{2580}",
    "\u{D3}\u{DF}\u{D4}\u{D2}\u{F5}\u{D5}\u{B5}\u{FE}\u{DE}\u{DA}\u{DB}\u{D9}\u{FD}\u{DD}\u{AF}\u{B4}",
    "\u{AD}\u{B1}\u{2017}\u{BE}\u{B6}\u{A7}\u{F7}\u{B8}\u{B0}\u{A8}\u{B7}\u{B9}\u{B3}\u{B2}\u{25A0}\u{A0}",
);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum LineSeparator {
    Lf,
    CrLf,
    Cr,
}

impl LineSeparator {
    pub fn as_str(self) -> &'static str {
        match self {
            LineSeparator::Lf => "\n",
            LineSeparator::CrLf => "\r\n",
            LineSeparator::Cr => "\r",
        }
    }

    /// "CRLF", "LF" or "CR", as editors show it.
    pub fn name(self) -> &'static str {
        match self {
            LineSeparator::Lf => "LF",
            LineSeparator::CrLf => "CRLF",
            LineSeparator::Cr => "CR",
        }
    }

    /// The separator of the first line; text without line breaks counts as LF.
    fn of(text: &str) -> Self {
        match text.find(['\r', '\n']) {
            Some(first) if text[first..].starts_with("\r\n") => LineSeparator::CrLf,
            Some(first) if text[first..].starts_with('\r') => LineSeparator::Cr,
            _ => LineSeparator::Lf,
        }
    }
}

/// How a file was stored: its charset, whether it began with a byte order mark, and its line separator.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TextFormat {
    pub charset: Charset,
    pub bom: bool,
    pub line_separator: LineSeparator,
}

impl Default for TextFormat {
    /// New files: UTF-8 without a byte order mark, one `\n` per line.
    fn default() -> Self {
        Self {
            charset: Charset::Utf8,
            bom: false,
            line_separator: LineSeparator::Lf,
        }
    }
}

impl TextFormat {
    /// The same format in another charset; only Unicode encodings keep a byte order mark.
    pub fn with_charset(self, charset: Charset) -> Self {
        Self {
            charset,
            bom: self.bom && charset.is_unicode(),
            ..self
        }
    }
}

/// The text with every line ending turned into `\n`, and the format needed to write it back.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DecodedText {
    pub text: String,
    pub format: TextFormat,
}

/// A character the format's charset cannot represent.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct UnmappableCharacter {
    pub character: char,
    pub charset: Charset,
}

impl fmt::Display for UnmappableCharacter {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "{:?} cannot be written in {}",
            self.character,
            self.charset.display_name()
        )
    }
}

impl std::error::Error for UnmappableCharacter {}

/// Decodes bytes of unknown origin: by their byte order mark, else as UTF-8 when
/// they are valid UTF-8, else as Windows-1252. It never fails.
pub fn decode(bytes: &[u8]) -> DecodedText {
    let marked = [Charset::Utf8, Charset::Utf16Le, Charset::Utf16Be]
        .into_iter()
        .find(|charset| bytes.starts_with(charset.bom()));
    let (charset, bom) = match marked {
        Some(charset) => (charset, true),
        None if std::str::from_utf8(bytes).is_ok() => (Charset::Utf8, false),
        None => (Charset::FALLBACK, false),
    };
    decoded(bytes, charset, bom)
}

/// Decodes text in the charset the user chose, skipping a byte order mark only when it is that charset's.
pub fn decode_as(bytes: &[u8], charset: Charset) -> DecodedText {
    let bom = charset.is_unicode() && bytes.starts_with(charset.bom());
    decoded(bytes, charset, bom)
}

fn decoded(bytes: &[u8], charset: Charset, bom: bool) -> DecodedText {
    let body = if bom { &bytes[charset.bom().len()..] } else { bytes };
    let raw = decode_body(body, charset);
    DecodedText {
        format: TextFormat {
            charset,
            bom,
            line_separator: LineSeparator::of(&raw),
        },
        text: normalize_line_endings(&raw),
    }
}

/// Malformed input becomes U+FFFD instead of an error, so any file opens.
fn decode_body(bytes: &[u8], charset: Charset) -> String {
    match charset {
        Charset::Utf8 => String::from_utf8_lossy(bytes).into_owned(),
        Charset::Utf16Le | Charset::Utf16Be => {
            let units = bytes.chunks(2).map(|pair| match (pair, charset) {
                ([low, high], Charset::Utf16Le) => u16::from_le_bytes([*low, *high]),
                ([high, low], _) => u16::from_be_bytes([*high, *low]),
                // A lone trailing byte is half a unit: an unpaired surrogate decodes to U+FFFD.
                _ => 0xDC00,
            });
            char::decode_utf16(units)
                .map(|unit| unit.unwrap_or(char::REPLACEMENT_CHARACTER))
                .collect()
        }
        Charset::Windows1252 | Charset::Cp437 | Charset::Cp850 => {
            let high: Vec<char> = charset.high_half().unwrap_or_default().chars().collect();
            bytes
                .iter()
                .map(|&byte| {
                    if byte < 0x80 {
                        byte as char
                    } else {
                        high[usize::from(byte) - 0x80]
                    }
                })
                .collect()
        }
    }
}

/// The bytes to store `text` (whose lines end in `\n`) in the given format.
pub fn encode(text: &str, format: &TextFormat) -> Result<Vec<u8>, UnmappableCharacter> {
    let stored = normalize_line_endings(text).replace('\n', format.line_separator.as_str());
    let charset = format.charset;
    let mut bytes = if format.bom { charset.bom().to_vec() } else { Vec::new() };
    match charset {
        Charset::Utf8 => bytes.extend_from_slice(stored.as_bytes()),
        Charset::Utf16Le => bytes.extend(stored.encode_utf16().flat_map(u16::to_le_bytes)),
        Charset::Utf16Be => bytes.extend(stored.encode_utf16().flat_map(u16::to_be_bytes)),
        Charset::Windows1252 | Charset::Cp437 | Charset::Cp850 => {
            let high = charset.high_half().unwrap_or_default();
            for character in stored.chars() {
                let byte = if character.is_ascii() {
                    character as u8
                } else {
                    let index = high
                        .chars()
                        .position(|candidate| candidate == character && candidate != char::REPLACEMENT_CHARACTER)
                        .ok_or(UnmappableCharacter { character, charset })?;
                    0x80 + index as u8
                };
                bytes.push(byte);
            }
        }
    }
    Ok(bytes)
}

/// Every line ending (`\r\n`, `\r`) as `\n`.
pub fn normalize_line_endings(text: &str) -> String {
    text.replace("\r\n", "\n").replace('\r', "\n")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn with_utf8_bom(text: &str) -> Vec<u8> {
        [&[0xEF, 0xBB, 0xBF], text.as_bytes()].concat()
    }

    fn ansi(text: &str) -> Vec<u8> {
        let format = TextFormat {
            charset: Charset::Windows1252,
            ..TextFormat::default()
        };
        encode(text, &format).unwrap()
    }

    #[test]
    fn an_ansi_file_with_accents_opens_as_windows_1252() {
        let decoded = decode(b"; C\xE1lculo del a\xF1o\r\nmov ax, 1\r\n");
        assert_eq!(decoded.text, "; Cálculo del año\nmov ax, 1\n");
        assert_eq!(decoded.format.charset, Charset::FALLBACK);
        assert_eq!(decoded.format.line_separator.name(), "CRLF");
        assert!(!decoded.format.bom);
    }

    #[test]
    fn valid_utf8_stays_utf8() {
        let decoded = decode("; año\nmov ax, 1\n".as_bytes());
        assert_eq!(decoded.format.charset, Charset::Utf8);
        assert_eq!(decoded.format.line_separator.name(), "LF");
        assert_eq!(decoded.text, "; año\nmov ax, 1\n");
    }

    #[test]
    fn an_unchanged_file_is_written_back_byte_for_byte() {
        let files: [Vec<u8>; 5] = [
            ansi("; Cálculo\r\nmov ax, 1\r\n"),
            "; año\nmov ax, 1".as_bytes().to_vec(),
            with_utf8_bom("mov ax, 1\r\nint 21h\r\n"),
            b"mov ax, 1\rint 21h\r".to_vec(),
            Vec::new(),
        ];
        for file in files {
            let decoded = decode(&file);
            assert_eq!(encode(&decoded.text, &decoded.format).unwrap(), file);
        }
    }

    #[test]
    fn a_byte_order_mark_is_remembered_and_not_shown() {
        let decoded = decode(&with_utf8_bom("mov ax, 1\r\n"));
        assert!(decoded.format.bom);
        assert_eq!(decoded.text, "mov ax, 1\n");
    }

    #[test]
    fn utf16_with_a_byte_order_mark_round_trips() {
        for charset in [Charset::Utf16Le, Charset::Utf16Be] {
            let format = TextFormat {
                charset,
                bom: true,
                line_separator: LineSeparator::CrLf,
            };
            let bytes = encode("; año\nret\n", &format).unwrap();
            let decoded = decode(&bytes);
            assert_eq!(decoded.format, format);
            assert_eq!(decoded.text, "; año\nret\n");
        }
    }

    #[test]
    fn malformed_bytes_never_fail_to_open() {
        let decoded = decode(&[0xC3, 0x28, 0xFF, b'a']);
        assert_eq!(decoded.format.charset, Charset::FALLBACK);
        assert_eq!(decoded.text.chars().count(), 4);
    }

    #[test]
    fn a_character_the_charset_cannot_hold_is_reported_instead_of_lost() {
        let ansi = TextFormat {
            charset: Charset::FALLBACK,
            bom: false,
            line_separator: LineSeparator::CrLf,
        };
        let failure = encode("π = 3.14", &ansi).unwrap_err();
        assert_eq!(failure.character, 'π');
    }

    #[test]
    fn edited_text_keeps_the_file_line_separator() {
        let crlf = TextFormat {
            line_separator: LineSeparator::CrLf,
            ..TextFormat::default()
        };
        assert_eq!(encode("a\nb\n", &crlf).unwrap(), b"a\r\nb\r\n");
    }

    #[test]
    fn explicit_cp437_decodes_and_encodes_dos_accents_correctly() {
        // In CP437: 'ñ' is 0xA4 and '¿' is 0xA8.
        let cp437_bytes = [0xA8, b'a', 0xA4, b'o', b'?'];
        let decoded = decode_as(&cp437_bytes, Charset::Cp437);
        assert_eq!(decoded.text, "¿año?");
        assert_eq!(decoded.format.charset, Charset::Cp437);
        assert!(!decoded.format.bom);
        assert_eq!(encode(&decoded.text, &decoded.format).unwrap(), cp437_bytes);
    }

    #[test]
    fn explicit_cp850_decodes_and_encodes_correctly() {
        let cp850_bytes = [0xAD, b'H', b'o', b'l', b'a', b'!'];
        let decoded = decode_as(&cp850_bytes, Charset::Cp850);
        assert_eq!(decoded.text, "¡Hola!");
        assert_eq!(decoded.format.charset, Charset::Cp850);
        assert_eq!(encode(&decoded.text, &decoded.format).unwrap(), cp850_bytes);
    }

    #[test]
    fn explicit_utf8_skips_bom_while_other_encodings_keep_raw_bytes() {
        let with_bom = with_utf8_bom("test");
        let as_utf8 = decode_as(&with_bom, Charset::Utf8);
        assert!(as_utf8.format.bom);
        assert_eq!(as_utf8.text, "test");

        let as_ansi = decode_as(&with_bom, Charset::Windows1252);
        assert!(!as_ansi.format.bom);
        assert_eq!(as_ansi.text, "ï»¿test");
    }

    #[test]
    fn display_name_formats_common_encodings() {
        let names: Vec<&str> = Charset::COMMON.iter().map(|charset| charset.display_name()).collect();
        assert_eq!(names, ["UTF-8", "Windows-1252", "CP437", "CP850"]);
    }

    #[test]
    fn every_single_byte_table_covers_the_high_half_once() {
        for charset in [Charset::Windows1252, Charset::Cp437, Charset::Cp850] {
            let high: Vec<char> = charset.high_half().unwrap().chars().collect();
            assert_eq!(high.len(), 128, "{charset:?}");
            let mut defined: Vec<char> = high.into_iter().filter(|c| *c != char::REPLACEMENT_CHARACTER).collect();
            let count = defined.len();
            defined.sort_unstable();
            defined.dedup();
            assert_eq!(defined.len(), count, "{charset:?} maps a character twice");
        }
    }

    #[test]
    fn the_box_drawing_and_accent_bytes_of_the_dos_code_pages_are_where_dos_puts_them() {
        assert_eq!(
            decode_as(&[0xC9, 0xCD, 0xBB, 0xBA, 0xC8, 0xBC], Charset::Cp437).text,
            "╔═╗║╚╝"
        );
        assert_eq!(decode_as(&[0x80, 0x9B, 0xE1, 0xFD, 0xFE], Charset::Cp437).text, "Ç¢ß²■");
        assert_eq!(decode_as(&[0xB5, 0xC6, 0xD5, 0xE0, 0xF3], Charset::Cp850).text, "ÁãıÓ¾");
    }

    // Bytes 0x80-0xFF as the JDK decodes them (`new String(bytes, Charset.forName(...))` on
    // OpenJDK 25), which is what the Java IDE relies on; Python's `cp1252`, `cp437` and `cp850`
    // codecs give the same characters. FFFD is a byte the charset leaves undefined.
    const JDK_WINDOWS_1252: &str = "
        20AC FFFD 201A 0192 201E 2026 2020 2021 02C6 2030 0160 2039 0152 FFFD 017D FFFD
        FFFD 2018 2019 201C 201D 2022 2013 2014 02DC 2122 0161 203A 0153 FFFD 017E 0178
        00A0 00A1 00A2 00A3 00A4 00A5 00A6 00A7 00A8 00A9 00AA 00AB 00AC 00AD 00AE 00AF
        00B0 00B1 00B2 00B3 00B4 00B5 00B6 00B7 00B8 00B9 00BA 00BB 00BC 00BD 00BE 00BF
        00C0 00C1 00C2 00C3 00C4 00C5 00C6 00C7 00C8 00C9 00CA 00CB 00CC 00CD 00CE 00CF
        00D0 00D1 00D2 00D3 00D4 00D5 00D6 00D7 00D8 00D9 00DA 00DB 00DC 00DD 00DE 00DF
        00E0 00E1 00E2 00E3 00E4 00E5 00E6 00E7 00E8 00E9 00EA 00EB 00EC 00ED 00EE 00EF
        00F0 00F1 00F2 00F3 00F4 00F5 00F6 00F7 00F8 00F9 00FA 00FB 00FC 00FD 00FE 00FF
    ";
    const JDK_IBM437: &str = "
        00C7 00FC 00E9 00E2 00E4 00E0 00E5 00E7 00EA 00EB 00E8 00EF 00EE 00EC 00C4 00C5
        00C9 00E6 00C6 00F4 00F6 00F2 00FB 00F9 00FF 00D6 00DC 00A2 00A3 00A5 20A7 0192
        00E1 00ED 00F3 00FA 00F1 00D1 00AA 00BA 00BF 2310 00AC 00BD 00BC 00A1 00AB 00BB
        2591 2592 2593 2502 2524 2561 2562 2556 2555 2563 2551 2557 255D 255C 255B 2510
        2514 2534 252C 251C 2500 253C 255E 255F 255A 2554 2569 2566 2560 2550 256C 2567
        2568 2564 2565 2559 2558 2552 2553 256B 256A 2518 250C 2588 2584 258C 2590 2580
        03B1 00DF 0393 03C0 03A3 03C3 00B5 03C4 03A6 0398 03A9 03B4 221E 03C6 03B5 2229
        2261 00B1 2265 2264 2320 2321 00F7 2248 00B0 2219 00B7 221A 207F 00B2 25A0 00A0
    ";
    const JDK_IBM850: &str = "
        00C7 00FC 00E9 00E2 00E4 00E0 00E5 00E7 00EA 00EB 00E8 00EF 00EE 00EC 00C4 00C5
        00C9 00E6 00C6 00F4 00F6 00F2 00FB 00F9 00FF 00D6 00DC 00F8 00A3 00D8 00D7 0192
        00E1 00ED 00F3 00FA 00F1 00D1 00AA 00BA 00BF 00AE 00AC 00BD 00BC 00A1 00AB 00BB
        2591 2592 2593 2502 2524 00C1 00C2 00C0 00A9 2563 2551 2557 255D 00A2 00A5 2510
        2514 2534 252C 251C 2500 253C 00E3 00C3 255A 2554 2569 2566 2560 2550 256C 00A4
        00F0 00D0 00CA 00CB 00C8 0131 00CD 00CE 00CF 2518 250C 2588 2584 00A6 00CC 2580
        00D3 00DF 00D4 00D2 00F5 00D5 00B5 00FE 00DE 00DA 00DB 00D9 00FD 00DD 00AF 00B4
        00AD 00B1 2017 00BE 00B6 00A7 00F7 00B8 00B0 00A8 00B7 00B9 00B3 00B2 25A0 00A0
    ";

    #[test]
    fn the_single_byte_tables_are_the_ones_java_uses() {
        let references = [
            (Charset::Windows1252, JDK_WINDOWS_1252),
            (Charset::Cp437, JDK_IBM437),
            (Charset::Cp850, JDK_IBM850),
        ];
        for (charset, reference) in references {
            let expected: String = reference
                .split_whitespace()
                .map(|code| char::from_u32(u32::from_str_radix(code, 16).unwrap()).unwrap())
                .collect();
            assert_eq!(expected.chars().count(), 128, "{charset:?}");
            let high: Vec<u8> = (0x80..=0xFF).collect();
            assert_eq!(decode_as(&high, charset).text, expected, "{charset:?}");

            // Every defined character is written back as the byte it was read from.
            let defined: Vec<u8> = high
                .iter()
                .zip(expected.chars())
                .filter(|(_, character)| *character != char::REPLACEMENT_CHARACTER)
                .map(|(byte, _)| *byte)
                .collect();
            let decoded = decode_as(&defined, charset);
            assert_eq!(encode(&decoded.text, &decoded.format).unwrap(), defined, "{charset:?}");
        }
    }

    #[test]
    fn changing_to_a_non_unicode_charset_drops_the_byte_order_mark() {
        let marked = TextFormat {
            bom: true,
            ..TextFormat::default()
        };
        assert!(!marked.with_charset(Charset::Cp437).bom);
        assert!(marked.with_charset(Charset::Utf16Le).bom);
    }
}
