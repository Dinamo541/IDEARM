//! One line of GDB Machine Interface (MI) output, parsed.

use std::collections::BTreeMap;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum MiKind {
    /// `^done`, `^running`, `^error`, `^exit`.
    Result,
    /// `*stopped`, `*running`.
    ExecAsync,
    /// `+download` and the like.
    StatusAsync,
    /// `=thread-group-added`, `=breakpoint-modified` and the like.
    NotifyAsync,
    /// `~"..."`.
    ConsoleStream,
    /// `@"..."`.
    TargetStream,
    /// `&"..."`.
    LogStream,
    /// `(gdb)`.
    Prompt,
    Unknown,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum MiValue {
    Text(String),
    Tuple(BTreeMap<String, MiValue>),
    List(Vec<MiValue>),
}

impl MiValue {
    pub(crate) fn as_str(&self) -> Option<&str> {
        match self {
            MiValue::Text(text) => Some(text),
            _ => None,
        }
    }

    pub(crate) fn as_tuple(&self) -> Option<&BTreeMap<String, MiValue>> {
        match self {
            MiValue::Tuple(tuple) => Some(tuple),
            _ => None,
        }
    }

    /// A text field of a tuple.
    pub(crate) fn field(&self, name: &str) -> Option<&str> {
        self.as_tuple()?.get(name)?.as_str()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct MiRecord {
    pub(crate) kind: MiKind,
    pub(crate) token: Option<u64>,
    /// `done`, `stopped`, `running`...; `stream` and `prompt` for the records without one.
    pub(crate) class: String,
    pub(crate) results: BTreeMap<String, MiValue>,
    pub(crate) stream_message: String,
    pub(crate) raw: String,
}

impl MiRecord {
    fn new(kind: MiKind, token: Option<u64>, class: &str, raw: &str) -> Self {
        Self {
            kind,
            token,
            class: class.into(),
            results: BTreeMap::new(),
            stream_message: String::new(),
            raw: raw.into(),
        }
    }

    pub(crate) fn is_done(&self) -> bool {
        self.class.eq_ignore_ascii_case("done")
    }

    pub(crate) fn is_running(&self) -> bool {
        self.class.eq_ignore_ascii_case("running")
    }

    pub(crate) fn is_stopped(&self) -> bool {
        self.class.eq_ignore_ascii_case("stopped")
    }

    pub(crate) fn text(&self, key: &str) -> Option<&str> {
        self.results.get(key)?.as_str()
    }

    pub(crate) fn tuple(&self, key: &str) -> Option<&MiValue> {
        self.results.get(key).filter(|value| value.as_tuple().is_some())
    }

    pub(crate) fn list(&self, key: &str) -> Option<&[MiValue]> {
        match self.results.get(key)? {
            MiValue::List(list) => Some(list),
            _ => None,
        }
    }
}

/// Parses one line; a blank line is nothing.
pub(crate) fn parse(line: &str) -> Option<MiRecord> {
    let raw = line.trim();
    if raw.is_empty() {
        return None;
    }
    if raw.starts_with("(gdb)") {
        return Some(MiRecord::new(MiKind::Prompt, None, "prompt", raw));
    }
    let stream = match raw.chars().next() {
        Some('~') => Some(MiKind::ConsoleStream),
        Some('@') => Some(MiKind::TargetStream),
        Some('&') => Some(MiKind::LogStream),
        _ => None,
    };
    if let Some(kind) = stream {
        let text = raw[1..].trim();
        let quoted = text.len() >= 2 && text.starts_with('"') && text.ends_with('"');
        let message = if quoted {
            Cursor::new(text).read_c_string()
        } else {
            text.to_string()
        };
        return Some(MiRecord {
            stream_message: message,
            ..MiRecord::new(kind, None, "stream", raw)
        });
    }

    let mut cursor = Cursor::new(raw);
    let token = cursor.read_token();
    let kind = match cursor.peek() {
        Some('^') => MiKind::Result,
        Some('*') => MiKind::ExecAsync,
        Some('+') => MiKind::StatusAsync,
        Some('=') => MiKind::NotifyAsync,
        _ => return Some(MiRecord::new(MiKind::Unknown, token, "unknown", raw)),
    };
    cursor.next();
    let class = cursor.read_word();
    let results = cursor.read_results(None);
    Some(MiRecord {
        results,
        ..MiRecord::new(kind, token, &class, raw)
    })
}

struct Cursor {
    characters: Vec<char>,
    position: usize,
}

impl Cursor {
    fn new(text: &str) -> Self {
        Self {
            characters: text.chars().collect(),
            position: 0,
        }
    }

    fn peek(&self) -> Option<char> {
        self.characters.get(self.position).copied()
    }

    fn next(&mut self) -> Option<char> {
        let next = self.peek();
        self.position += usize::from(next.is_some());
        next
    }

    /// The characters from here on that `accept`, consumed.
    fn take_while(&mut self, accept: impl Fn(char) -> bool) -> String {
        let start = self.position;
        while self.peek().is_some_and(&accept) {
            self.position += 1;
        }
        self.characters[start..self.position].iter().collect()
    }

    fn skip_whitespace(&mut self) {
        self.take_while(char::is_whitespace);
    }

    fn read_token(&mut self) -> Option<u64> {
        self.take_while(|c| c.is_ascii_digit()).parse().ok()
    }

    fn read_word(&mut self) -> String {
        self.take_while(|c| c != ',' && c != '=' && !c.is_whitespace())
    }

    fn read_key(&mut self) -> String {
        self.take_while(|c| c.is_alphanumeric() || c == '-' || c == '_')
    }

    /// `key=value` pairs separated by commas, up to `close` or the end of the line.
    fn read_results(&mut self, close: Option<char>) -> BTreeMap<String, MiValue> {
        let mut results = BTreeMap::new();
        loop {
            self.skip_whitespace();
            match self.peek() {
                None => break,
                Some(c) if Some(c) == close => {
                    self.next();
                    break;
                }
                Some(',') => {
                    self.next();
                    continue;
                }
                Some(_) => {}
            }
            let start = self.position;
            let key = self.read_key();
            if !key.is_empty() {
                self.skip_whitespace();
                let value = if self.peek() == Some('=') {
                    self.next();
                    self.read_value()
                } else {
                    MiValue::Text(String::new())
                };
                results.insert(key, value);
            }
            // Something that is neither a key nor a separator is skipped, so a malformed line still ends.
            if self.position == start {
                self.next();
            }
        }
        results
    }

    fn read_value(&mut self) -> MiValue {
        self.skip_whitespace();
        match self.peek() {
            None => MiValue::Text(String::new()),
            Some('"') => MiValue::Text(self.read_c_string()),
            Some('{') => {
                self.next();
                MiValue::Tuple(self.read_results(Some('}')))
            }
            Some('[') => MiValue::List(self.read_list()),
            Some(_) => MiValue::Text(self.take_while(|c| c != ',' && c != '}' && c != ']' && !c.is_whitespace())),
        }
    }

    fn read_c_string(&mut self) -> String {
        if self.peek() != Some('"') {
            return String::new();
        }
        self.next();
        let mut text = String::new();
        while let Some(c) = self.next() {
            if c == '"' {
                break;
            }
            if c != '\\' {
                text.push(c);
                continue;
            }
            let Some(escape) = self.next() else {
                text.push(c);
                break;
            };
            match escape {
                'n' => text.push('\n'),
                'r' => text.push('\r'),
                't' => text.push('\t'),
                'b' => text.push('\u{8}'),
                'f' => text.push('\u{c}'),
                '0'..='7' => {
                    let mut octal = escape.to_digit(8).unwrap_or(0);
                    let mut digits = 1;
                    while let Some(digit) = self.peek().and_then(|c| c.to_digit(8)).filter(|_| digits < 3) {
                        octal = (octal << 3) + digit;
                        digits += 1;
                        self.next();
                    }
                    text.push(char::from_u32(octal).unwrap_or(char::REPLACEMENT_CHARACTER));
                }
                other => text.push(other),
            }
        }
        text
    }

    /// A list of values, or of `key=value` results, each of which becomes a one-entry tuple.
    fn read_list(&mut self) -> Vec<MiValue> {
        self.next();
        let mut list = Vec::new();
        loop {
            self.skip_whitespace();
            match self.peek() {
                None => break,
                Some(']') => {
                    self.next();
                    break;
                }
                Some(',') => {
                    self.next();
                    continue;
                }
                Some(_) => {}
            }
            let start = self.position;
            if matches!(self.peek(), Some('{' | '[' | '"')) {
                list.push(self.read_value());
            } else {
                let key = self.read_key();
                self.skip_whitespace();
                if !key.is_empty() && self.peek() == Some('=') {
                    self.next();
                    list.push(MiValue::Tuple(BTreeMap::from([(key, self.read_value())])));
                } else if !key.is_empty() {
                    list.push(MiValue::Text(key));
                }
            }
            if self.position == start {
                self.next();
            }
        }
        list
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn record(line: &str) -> MiRecord {
        parse(line).unwrap()
    }

    #[test]
    fn parses_the_prompt() {
        assert_eq!(record("(gdb)").kind, MiKind::Prompt);
        assert_eq!(record("(gdb) ").kind, MiKind::Prompt);
        assert_eq!(parse("   "), None);
    }

    #[test]
    fn parses_a_console_stream() {
        let record = record("~\"Breakpoint 1 at 0x401000: file main.asm, line 14.\\n\"");
        assert_eq!(record.kind, MiKind::ConsoleStream);
        assert_eq!(
            record.stream_message,
            "Breakpoint 1 at 0x401000: file main.asm, line 14.\n"
        );
    }

    #[test]
    fn parses_simple_results() {
        let done = record("^done");
        assert_eq!((done.kind, done.token), (MiKind::Result, None));
        assert!(done.is_done());

        let running = record("42^running");
        assert_eq!((running.kind, running.token), (MiKind::Result, Some(42)));
        assert!(running.is_running());

        let error = record("^error,msg=\"No symbol table is loaded.\"");
        assert_eq!((error.kind, error.class.as_str()), (MiKind::Result, "error"));
        assert_eq!(error.text("msg"), Some("No symbol table is loaded."));
    }

    #[test]
    fn parses_a_register_names_list() {
        let record = record("^done,register-names=[\"rax\",\"rbx\",\"rcx\",\"rdx\"]");
        assert!(record.is_done());

        let names: Vec<&str> = record
            .list("register-names")
            .unwrap()
            .iter()
            .filter_map(MiValue::as_str)
            .collect();
        assert_eq!(names, ["rax", "rbx", "rcx", "rdx"]);
    }

    #[test]
    fn parses_a_register_values_list() {
        let record = record(concat!(
            "100^done,register-values=[{number=\"0\",value=\"0x0000000000401000\"},",
            "{number=\"1\",value=\"0x10\"}]"
        ));
        assert_eq!(record.token, Some(100));
        assert!(record.is_done());

        let values = record.list("register-values").unwrap();
        assert_eq!(values.len(), 2);
        assert_eq!(
            (values[0].field("number"), values[0].field("value")),
            (Some("0"), Some("0x0000000000401000"))
        );
        assert_eq!(
            (values[1].field("number"), values[1].field("value")),
            (Some("1"), Some("0x10"))
        );
    }

    #[test]
    fn parses_a_stop_at_a_breakpoint() {
        let record = record(concat!(
            "*stopped,reason=\"breakpoint-hit\",disp=\"keep\",bkptno=\"1\",frame={addr=\"0x0000000000401000\",",
            "func=\"main\",args=[],file=\"main.asm\",fullname=\"C:\\\\code\\\\main.asm\",line=\"14\",",
            "arch=\"i386:x86-64\"},thread-id=\"1\",stopped-threads=\"all\""
        ));
        assert_eq!(record.kind, MiKind::ExecAsync);
        assert!(record.is_stopped());
        assert_eq!(record.text("reason"), Some("breakpoint-hit"));
        assert_eq!(record.text("bkptno"), Some("1"));
        assert_eq!(record.text("stopped-threads"), Some("all"));

        let frame = record.tuple("frame").unwrap();
        assert_eq!(frame.field("func"), Some("main"));
        assert_eq!(frame.field("file"), Some("main.asm"));
        assert_eq!(frame.field("line"), Some("14"));
        assert_eq!(frame.field("addr"), Some("0x0000000000401000"));
        assert_eq!(frame.field("fullname"), Some("C:\\code\\main.asm"));
    }

    #[test]
    fn parses_a_normal_exit() {
        let record = record("*stopped,reason=\"exited-normally\"");
        assert_eq!(record.kind, MiKind::ExecAsync);
        assert!(record.is_stopped());
        assert_eq!(record.text("reason"), Some("exited-normally"));
    }

    #[test]
    fn a_list_of_results_keeps_every_entry() {
        let record = record("1^done,stack=[frame={level=\"0\",func=\"main\"},frame={level=\"1\",func=\"start\"}]");
        let levels: Vec<Option<&str>> = record
            .list("stack")
            .unwrap()
            .iter()
            .map(|entry| {
                entry
                    .as_tuple()
                    .and_then(|entry| entry.get("frame"))
                    .and_then(|frame| frame.field("level"))
            })
            .collect();
        assert_eq!(levels, [Some("0"), Some("1")]);
    }

    #[test]
    fn a_line_that_is_not_mi_is_unknown_and_octal_escapes_are_decoded() {
        let plain = record("Hello from the program");
        assert_eq!(
            (plain.kind, plain.token, plain.raw.as_str()),
            (MiKind::Unknown, None, "Hello from the program")
        );
        assert_eq!(record("~\"a\\101\\tb\"").stream_message, "aA\tb");
    }
}
