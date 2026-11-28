//! The choices remembered for folders without a project description, as a versioned UTF-8 JSON file
//! beside the recent history (ADR-019). Nothing is ever written into the folders themselves.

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
        Self { file: absolute_normalized(file.as_ref()) }
    }
}

fn invalid(message: &str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, message)
}

fn entry(node: &Value) -> Option<ImplicitChoice> {
    let folder = Path::new(node.get("folder")?.as_str()?);
    let toolchain = node.get("toolchain")?.as_str()?;
    let target_profile = node.get("targetProfile")?.as_str()?;
    folder.is_absolute().then(|| ImplicitChoice::new(folder, toolchain, target_profile))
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
        let folders = match (root.get("version").and_then(Value::as_i64), root.get("folders").and_then(Value::as_array))
        {
            (Some(1), Some(folders)) => folders,
            _ => return Err(invalid("Unsupported or damaged remembered choices.")),
        };
        folders.iter().map(|node| entry(node).ok_or_else(|| invalid("Invalid remembered choice."))).collect()
    }

    fn save(&self, choices: &[ImplicitChoice]) -> io::Result<()> {
        let entries: Vec<Value> = choices
            .iter()
            .map(|choice| {
                json!({
                    "folder": choice.folder().to_string_lossy(),
                    "toolchain": choice.toolchain,
                    "targetProfile": choice.target_profile,
                })
            })
            .collect();
        let root = json!({ "version": 1, "folders": entries });
        let folder = self.file.parent().ok_or_else(|| invalid("The remembered choices need a folder."))?;
        fs::create_dir_all(folder)?;
        // Written beside the file and moved over it; the temporary file is removed if anything fails.
        let mut temporary = tempfile::Builder::new().prefix("implicit-").suffix(".tmp").tempfile_in(folder)?;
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
        let choices = [ImplicitChoice::new(&folder, "microsoft-masm", "dos-exe-16")];

        assert!(FileImplicitChoiceStore::new(&file).load().unwrap().is_empty());
        FileImplicitChoiceStore::new(&file).save(&choices).unwrap();

        assert_eq!(FileImplicitChoiceStore::new(&file).load().unwrap(), choices);
        assert_eq!(fs::read_dir(&folder).unwrap().count(), 0, "nothing is written into the folder");
        assert_eq!(fs::read_dir(file.parent().unwrap()).unwrap().count(), 1);
    }

    #[test]
    fn damaged_or_future_data_is_reported_and_never_rewritten_by_loading() {
        let temp = TempDir::new();
        for content in [
            "broken json",
            "{\"version\":2,\"folders\":[]}",
            "{\"version\":1,\"folders\":[{\"folder\":\"relative\",\"toolchain\":\"nasm\",\"targetProfile\":\"x\"}]}",
        ] {
            let file = temp.write("implicit-projects.json", content);
            assert!(FileImplicitChoiceStore::new(&file).load().is_err());
            assert_eq!(fs::read_to_string(file).unwrap(), content);
        }
    }
}
