//! The recent projects and files, as a versioned UTF-8 JSON file.

use std::fs;
use std::io::{self, Write};
use std::path::{Path, PathBuf};

use idearm_domain::files::absolute_normalized;
use idearm_domain::model::{RecentItem, RecentKind};
use idearm_domain::port::RecentItemsStore;
use serde_json::{Value, json};

const MAX_FILE_BYTES: u64 = 1024 * 1024;

/// A failed write never replaces the previous complete file.
#[derive(Debug)]
pub struct FileRecentItemsStore {
    file: PathBuf,
}

impl FileRecentItemsStore {
    pub fn new(file: impl AsRef<Path>) -> Self {
        Self {
            file: absolute_normalized(file.as_ref()),
        }
    }
}

fn kind_name(kind: RecentKind) -> &'static str {
    match kind {
        RecentKind::Project => "PROJECT",
        RecentKind::File => "FILE",
    }
}

fn invalid(message: &str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, message)
}

fn entry(node: &Value) -> Option<RecentItem> {
    let path = Path::new(node.get("path")?.as_str()?);
    let kind = match node.get("kind")?.as_str()? {
        "PROJECT" => RecentKind::Project,
        "FILE" => RecentKind::File,
        _ => return None,
    };
    path.is_absolute().then(|| RecentItem::new(kind, path))
}

impl RecentItemsStore for FileRecentItemsStore {
    fn load(&self) -> io::Result<Vec<RecentItem>> {
        let size = match fs::metadata(&self.file) {
            Ok(metadata) => metadata.len(),
            Err(missing) if missing.kind() == io::ErrorKind::NotFound => return Ok(Vec::new()),
            Err(failure) => return Err(failure),
        };
        if size > MAX_FILE_BYTES {
            return Err(invalid("Recent history exceeds 1 MiB."));
        }
        let root: Value = serde_json::from_str(&fs::read_to_string(&self.file)?)?;
        let items = match (
            root.get("version").and_then(Value::as_i64),
            root.get("items").and_then(Value::as_array),
        ) {
            (Some(1), Some(items)) => items,
            _ => return Err(invalid("Unsupported or damaged recent history.")),
        };
        items
            .iter()
            .map(|node| entry(node).ok_or_else(|| invalid("Invalid recent history entry.")))
            .collect()
    }

    fn save(&self, items: &[RecentItem]) -> io::Result<()> {
        let entries: Vec<Value> = items
            .iter()
            .map(|item| json!({ "kind": kind_name(item.kind()), "path": item.path().to_string_lossy() }))
            .collect();
        let root = json!({ "version": 1, "items": entries });
        let folder = self
            .file
            .parent()
            .ok_or_else(|| invalid("The recent history needs a folder."))?;
        fs::create_dir_all(folder)?;
        // Written beside the file and moved over it; the temporary file is removed if anything fails.
        let mut temporary = tempfile::Builder::new()
            .prefix("recent-")
            .suffix(".tmp")
            .tempfile_in(folder)?;
        temporary.write_all(serde_json::to_string_pretty(&root)?.as_bytes())?;
        temporary.persist(&self.file).map_err(|failure| failure.error)?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::TempDir;

    #[test]
    fn round_trips_unicode_paths_order_and_kinds_across_instances() {
        let temp = TempDir::new();
        let file = temp.file("settings/recent.json");
        let items = [
            RecentItem::new(RecentKind::Project, temp.file("Mi proyecto \u{e1}")),
            RecentItem::new(RecentKind::File, temp.file("Mi proyecto \u{e1}/main.asm")),
        ];
        assert!(FileRecentItemsStore::new(&file).load().unwrap().is_empty());
        FileRecentItemsStore::new(&file).save(&items).unwrap();
        assert_eq!(FileRecentItemsStore::new(&file).load().unwrap(), items);
        assert_eq!(fs::read_dir(file.parent().unwrap()).unwrap().count(), 1);
    }

    #[test]
    fn clearing_history_does_not_delete_any_referenced_file() {
        let temp = TempDir::new();
        let source = temp.write("source.asm", "mov ax, 1");
        let store = FileRecentItemsStore::new(temp.file("recent.json"));
        store.save(&[RecentItem::new(RecentKind::File, &source)]).unwrap();
        store.save(&[]).unwrap();
        assert!(store.load().unwrap().is_empty());
        assert_eq!(fs::read_to_string(source).unwrap(), "mov ax, 1");
    }

    #[test]
    fn corrupt_and_future_data_are_reported_and_never_rewritten_by_loading() {
        let temp = TempDir::new();
        for content in [
            "broken json",
            "{\"version\":2,\"items\":[]}",
            "{\"version\":1,\"items\":[{\"kind\":\"FILE\",\"path\":\"relative.asm\"}]}",
        ] {
            let file = temp.write("recent.json", content);
            assert!(FileRecentItemsStore::new(&file).load().is_err());
            assert_eq!(fs::read_to_string(file).unwrap(), content);
        }
    }
}
