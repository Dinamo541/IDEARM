//! The one-line JSON objects `--json` prints, with their fields in the order they are added.

use std::fmt::Display;

pub struct JsonObject(String);

impl JsonObject {
    pub fn new() -> Self {
        Self(String::new())
    }

    pub fn text(self, key: &str, value: &str) -> Self {
        self.raw(key, &quoted(value))
    }

    pub fn number(self, key: &str, value: impl Display) -> Self {
        self.raw(key, &value.to_string())
    }

    /// Adds a field whose value is already JSON.
    pub fn raw(mut self, key: &str, json: &str) -> Self {
        if !self.0.is_empty() {
            self.0.push(',');
        }
        self.0.push_str(&quoted(key));
        self.0.push(':');
        self.0.push_str(json);
        self
    }

    pub fn finish(self) -> String {
        format!("{{{}}}", self.0)
    }
}

pub fn array(items: impl IntoIterator<Item = String>) -> String {
    format!("[{}]", items.into_iter().collect::<Vec<_>>().join(","))
}

pub fn quoted(text: &str) -> String {
    serde_json::Value::from(text).to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fields_keep_their_order_and_strings_are_escaped() {
        let json = JsonObject::new()
            .text("status", "FAILED")
            .number("exitCode", -1)
            .raw("files", &array([quoted("C:\\a \"b\".exe"), quoted("line\nbreak")]))
            .finish();
        assert_eq!(
            json,
            r#"{"status":"FAILED","exitCode":-1,"files":["C:\\a \"b\".exe","line\nbreak"]}"#
        );
        assert!(serde_json::from_str::<serde_json::Value>(&json).is_ok());
    }

    #[test]
    fn an_object_or_an_array_can_be_empty() {
        assert_eq!(JsonObject::new().finish(), "{}");
        assert_eq!(array([]), "[]");
    }
}
