//! Breakpoints of a project, kept in `.idearm/breakpoints.json`.

use std::fs;
use std::path::{Path, PathBuf};

use idearm_domain::CodedError;
use idearm_domain::debug::Breakpoint;
use idearm_domain::port::BreakpointStore;
use serde_json::{Value, json};

const IDEARM_DIR: &str = ".idearm";
const BREAKPOINTS_FILE: &str = "breakpoints.json";

#[derive(Debug, Default)]
pub struct FileBreakpointStore;

impl FileBreakpointStore {
    pub fn new() -> Self {
        Self
    }
}

fn file(project_root: &Path) -> PathBuf {
    project_root.join(IDEARM_DIR).join(BREAKPOINTS_FILE)
}

impl BreakpointStore for FileBreakpointStore {
    /// A missing or damaged file means no breakpoints: losing them must not stop the workbench.
    fn load_breakpoints(&self, project_root: &Path) -> Result<Vec<Breakpoint>, CodedError> {
        let Ok(text) = fs::read_to_string(file(project_root)) else {
            return Ok(Vec::new());
        };
        let Ok(Value::Array(entries)) = serde_json::from_str::<Value>(&text) else {
            return Ok(Vec::new());
        };
        let breakpoints = entries.iter().filter_map(|entry| {
            let path = entry.get("path")?.as_str()?;
            let line = u32::try_from(entry.get("line")?.as_u64()?).ok()?;
            let enabled = entry.get("enabled").and_then(Value::as_bool).unwrap_or(false);
            Breakpoint::new(path, line, enabled).ok()
        });
        Ok(breakpoints.collect())
    }

    fn save_breakpoints(&self, project_root: &Path, breakpoints: &[Breakpoint]) -> Result<(), CodedError> {
        let file = file(project_root);
        let entries: Vec<Value> = breakpoints
            .iter()
            .map(|breakpoint| {
                json!({ "path": breakpoint.path(), "line": breakpoint.line(), "enabled": breakpoint.enabled })
            })
            .collect();
        let write = || -> std::io::Result<()> {
            fs::create_dir_all(project_root.join(IDEARM_DIR))?;
            fs::write(&file, serde_json::to_string_pretty(&entries)?)
        };
        write().map_err(|failure| {
            let file = file.display().to_string();
            CodedError::new(
                "breakpoints.save.failed",
                format!("Cannot save the breakpoints to {file}: {failure}"),
            )
            .with_arguments([file, failure.to_string()])
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::TempDir;

    #[test]
    fn returns_an_empty_list_when_the_file_does_not_exist() {
        let temp = TempDir::new();
        assert!(
            FileBreakpointStore::new()
                .load_breakpoints(temp.path())
                .unwrap()
                .is_empty()
        );
    }

    #[test]
    fn saves_and_loads_breakpoints_round_trip() {
        let temp = TempDir::new();
        let store = FileBreakpointStore::new();
        let original = [
            Breakpoint::new("src/MAIN.ASM", 10, true).unwrap(),
            Breakpoint::new("src/UTILS.ASM", 45, false).unwrap(),
        ];

        store.save_breakpoints(temp.path(), &original).unwrap();
        assert!(temp.file(".idearm/breakpoints.json").is_file());

        assert_eq!(store.load_breakpoints(temp.path()).unwrap(), original);
    }

    #[test]
    fn a_damaged_file_holds_no_breakpoints() {
        let temp = TempDir::new();
        temp.write(
            ".idearm/breakpoints.json",
            "[{\"path\":\"a.asm\",\"line\":0,\"enabled\":true}, broken",
        );
        assert!(
            FileBreakpointStore::new()
                .load_breakpoints(temp.path())
                .unwrap()
                .is_empty()
        );

        temp.write(
            ".idearm/breakpoints.json",
            "[{\"path\":\"a.asm\",\"line\":0},{\"path\":\"b.asm\",\"line\":3}]",
        );
        let loaded = FileBreakpointStore::new().load_breakpoints(temp.path()).unwrap();
        assert_eq!(loaded, [Breakpoint::new("b.asm", 3, false).unwrap()]);
    }
}
