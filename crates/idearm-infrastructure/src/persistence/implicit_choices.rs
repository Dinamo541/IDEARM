//! The choices remembered for folders without a project description, as a versioned UTF-8 JSON file
//! beside the recent history (ADR-019): one record per folder, holding one answer per file. Nothing is
//! ever written into the folders themselves.

use std::fs;
use std::io::{self, Write};
use std::path::{Path, PathBuf};

use idearm_domain::files::absolute_normalized;
use idearm_domain::model::ImplicitChoice;
use idearm_domain::port::ImplicitChoiceStore;
use serde_json::{Value, json};

const MAX_FILE_BYTES: u64 = 1024 * 1024;

/// A failed write never replaces the previous complete file.
#[derive(Debug)]
pub struct FileImplicitChoiceStore {
    file: PathBuf,
}

impl FileImplicitChoiceStore {
    pub fn new(file: impl AsRef<Path>) -> Self {
        Self {
            file: absolute_normalized(file.as_ref()),
        }
    }
}

fn invalid(message: &str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, message)
}

/// The answers of one folder record; `None` when the record is not what this version writes.
fn record(node: &Value) -> Option<Vec<ImplicitChoice>> {
    let folder = Path::new(node.get("folder")?.as_str()?);
    if !folder.is_absolute() {
        return None;
    }
    let answer = |node: &Value| {
        let text = |key: &str| node.get(key)?.as_str();
        Some(ImplicitChoice::new(
            folder,
            text("file")?,
            text("toolchain")?,
            text("targetProfile")?,
        ))
    };
    node.get("files")?.as_array()?.iter().map(answer).collect()
}

impl ImplicitChoiceStore for FileImplicitChoiceStore {
    fn load(&self) -> io::Result<Vec<ImplicitChoice>> {
        let size = match fs::metadata(&self.file) {
            Ok(metadata) => metadata.len(),
            Err(missing) if missing.kind() == io::ErrorKind::NotFound => return Ok(Vec::new()),
            Err(failure) => return Err(failure),
        };
        if size > MAX_FILE_BYTES {
            return Err(invalid("The remembered choices exceed 1 MiB."));
        }
        let root: Value = serde_json::from_str(&fs::read_to_string(&self.file)?)?;
        let folders = match (
            root.get("version").and_then(Value::as_i64),
            root.get("folders").and_then(Value::as_array),
        ) {
            (Some(1), Some(folders)) => folders,
            _ => return Err(invalid("Unsupported or damaged remembered choices.")),
        };
        let mut choices = Vec::new();
        for node in folders {
            choices.extend(record(node).ok_or_else(|| invalid("Invalid remembered choice."))?);
        }
        Ok(choices)
    }

    fn save(&self, choices: &[ImplicitChoice]) -> io::Result<()> {
        // One record per folder, in the order each folder first appears, so the newest answers stay first.
        let mut records: Vec<(PathBuf, Vec<Value>)> = Vec::new();
        for choice in choices {
            let answer =
                json!({ "file": choice.file, "toolchain": choice.toolchain, "targetProfile": choice.target_profile });
            match records.iter_mut().find(|(folder, _)| folder == choice.folder()) {
                Some((_, answers)) => answers.push(answer),
                None => records.push((choice.folder().to_path_buf(), vec![answer])),
            }
        }
        let folders: Vec<Value> = records
            .into_iter()
            .map(|(folder, files)| json!({ "folder": folder.to_string_lossy(), "files": files }))
            .collect();
        let root = json!({ "version": 1, "folders": folders });
        let folder = self
            .file
            .parent()
            .ok_or_else(|| invalid("The remembered choices need a folder."))?;
        fs::create_dir_all(folder)?;
        // Written beside the file and moved over it; the temporary file is removed if anything fails.
        let mut temporary = tempfile::Builder::new()
            .prefix("implicit-")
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
    fn a_choice_survives_a_reload_and_is_kept_outside_the_folder_it_describes() {
        let temp = TempDir::new();
        let file = temp.file("settings/implicit-projects.json");
        let folder = temp.file("Tareas \u{e1}");
        fs::create_dir_all(&folder).unwrap();
        let other = temp.file("Otra");
        let choices = [
            ImplicitChoice::new(&folder, "b.asm", "nasm", "win-pe32-console"),
            ImplicitChoice::new(&other, "a.asm", "borland-tasm", "dos-exe-16"),
            ImplicitChoice::new(&folder, "a.asm", "microsoft-masm", "dos-exe-16"),
        ];

        assert!(FileImplicitChoiceStore::new(&file).load().unwrap().is_empty());
        FileImplicitChoiceStore::new(&file).save(&choices).unwrap();

        // Answers come back grouped by folder, each folder with the files answered for it.
        let loaded = FileImplicitChoiceStore::new(&file).load().unwrap();
        assert_eq!(loaded, [choices[0].clone(), choices[2].clone(), choices[1].clone()]);
        let stored: Value = serde_json::from_str(&fs::read_to_string(&file).unwrap()).unwrap();
        assert_eq!(
            stored["folders"].as_array().unwrap().len(),
            2,
            "the store is keyed by the folder path"
        );
        assert_eq!(stored["folders"][0]["files"][1]["file"], "a.asm");
        assert_eq!(
            fs::read_dir(&folder).unwrap().count(),
            0,
            "nothing is written into the folder"
        );
        assert_eq!(fs::read_dir(file.parent().unwrap()).unwrap().count(), 1);
    }

    #[test]
    fn damaged_or_future_data_is_reported_and_never_rewritten_by_loading() {
        let temp = TempDir::new();
        for content in [
            "broken json",
            "{\"version\":2,\"folders\":[]}",
            "{\"version\":1,\"folders\":[{\"folder\":\"relative\",\"files\":[]}]}",
            "{\"version\":1,\"folders\":[{\"folder\":\"C:\\\\x\",\"files\":[{\"file\":\"a.asm\"}]}]}",
        ] {
            let file = temp.write("implicit-projects.json", content);
            assert!(FileImplicitChoiceStore::new(&file).load().is_err());
            assert_eq!(fs::read_to_string(file).unwrap(), content);
        }
    }
}
