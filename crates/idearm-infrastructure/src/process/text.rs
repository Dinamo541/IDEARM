//! Text a process writes, decoded as it arrives.

/// Decodes UTF-8 that arrives in chunks: a character split between two reads is
/// kept until its remaining bytes come, and bytes that are not UTF-8 become U+FFFD.
#[derive(Default)]
pub(crate) struct Utf8Chunks {
    pending: Vec<u8>,
}

impl Utf8Chunks {
    pub(crate) fn push(&mut self, bytes: &[u8]) -> String {
        self.pending.extend_from_slice(bytes);
        let mut text = String::new();
        loop {
            let error = match std::str::from_utf8(&self.pending) {
                Ok(valid) => {
                    text.push_str(valid);
                    self.pending.clear();
                    return text;
                }
                Err(error) => error,
            };
            let valid = error.valid_up_to();
            text.push_str(&String::from_utf8_lossy(&self.pending[..valid]));
            match error.error_len() {
                Some(invalid) => {
                    text.push(char::REPLACEMENT_CHARACTER);
                    self.pending.drain(..valid + invalid);
                }
                // The last character is incomplete; the next chunk brings the rest.
                None => {
                    self.pending.drain(..valid);
                    return text;
                }
            }
        }
    }

    /// What is left when the stream ends in the middle of a character.
    pub(crate) fn finish(&mut self) -> String {
        let rest = String::from_utf8_lossy(&self.pending).into_owned();
        self.pending.clear();
        rest
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_character_split_between_two_chunks_is_decoded_once() {
        let mut chunks = Utf8Chunks::default();
        let bytes = "Jos\u{e9}!".as_bytes();
        assert_eq!(chunks.push(&bytes[..4]), "Jos");
        assert_eq!(chunks.push(&bytes[4..]), "\u{e9}!");
        assert_eq!(chunks.finish(), "");
    }

    #[test]
    fn bytes_that_are_not_utf8_are_replaced() {
        let mut chunks = Utf8Chunks::default();
        assert_eq!(chunks.push(b"a\xFFb"), "a\u{FFFD}b");
        assert_eq!(chunks.push(b"\xC3"), "");
        assert_eq!(chunks.finish(), "\u{FFFD}");
    }
}
