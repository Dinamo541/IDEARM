//! Reverses DOS drive paths to original project paths without depending on the
//! staging folder's lifetime.

use std::collections::HashMap;
use std::path::Path;
use std::sync::Arc;

use idearm_domain::build::SourcePathMapper;

use crate::support::resolve;

#[derive(Debug, Clone)]
pub struct PathMapper {
    sources: HashMap<String, String>,
}

impl PathMapper {
    /// Maps `S:\<source>` for every logical source; with `drive_s`, also the
    /// host path of its staged copy, which is what a host-executed tool prints.
    pub fn new(project_root: &Path, logical_sources: &[String], drive_s: Option<&Path>) -> Self {
        let mut sources = HashMap::new();
        for source in logical_sources {
            let target = resolve(project_root, source).to_string_lossy().into_owned();
            sources.insert(normalize(&format!("S:\\{source}")), target.clone());
            if let Some(drive_s) = drive_s {
                sources.insert(normalize(&format!("{}\\{source}", drive_s.display())), target);
            }
        }
        Self { sources }
    }

    /// The project file a printed path stands for, or the path itself when it is not a staged source.
    pub fn map(&self, dos_path: &str) -> String {
        self.sources
            .get(&normalize(dos_path))
            .cloned()
            .unwrap_or_else(|| dos_path.to_string())
    }

    pub fn into_source_paths(self) -> SourcePathMapper {
        Arc::new(move |path: &str| self.map(path))
    }
}

fn normalize(path: &str) -> String {
    path.replace('/', "\\").to_uppercase()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sources(values: &[&str]) -> Vec<String> {
        values.iter().map(|value| value.to_string()).collect()
    }

    #[test]
    fn maps_dos_source_path_to_host_path() {
        let root = Path::new("C:\\MyProject");
        let mapper = PathMapper::new(root, &sources(&["src/main.asm", "utils.inc"]), None);
        let expected = root.join("src").join("main.asm").to_string_lossy().into_owned();
        assert_eq!(mapper.map("S:\\src\\main.asm"), expected);
        assert_eq!(mapper.map("S:\\SRC\\MAIN.ASM"), expected);
    }

    #[test]
    fn preserves_unknown_path() {
        let mapper = PathMapper::new(Path::new("C:\\MyProject"), &sources(&["src/main.asm"]), None);
        assert_eq!(mapper.map("C:\\UNKNOWN.ASM"), "C:\\UNKNOWN.ASM");
    }

    #[test]
    fn maps_the_staged_copy_a_host_tool_prints() {
        let root = Path::new("project");
        let drive_s = Path::new("staging").join("H1").join("S");
        let mapper = PathMapper::new(root, &sources(&["src/main.asm"]), Some(&drive_s));
        let printed = drive_s.join("SRC").join("MAIN.ASM");
        assert_eq!(
            mapper.map(&printed.to_string_lossy()),
            root.join("src").join("main.asm").to_string_lossy()
        );
    }
}
