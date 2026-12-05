use std::path::Path;

use idearm_domain::CodedError;
use idearm_domain::debug::Breakpoint;
use idearm_domain::port::BreakpointStore;

/// Manages the editor and debugger breakpoints of a project. Paths are
/// project-relative and compared without regard to letter case.
pub struct ManageBreakpoints<'a> {
    store: &'a dyn BreakpointStore,
}

impl<'a> ManageBreakpoints<'a> {
    pub fn new(store: &'a dyn BreakpointStore) -> Self {
        Self { store }
    }

    pub fn breakpoints(&self, project_root: &Path) -> Result<Vec<Breakpoint>, CodedError> {
        self.store.load_breakpoints(project_root)
    }

    pub fn breakpoints_for_file(
        &self,
        project_root: &Path,
        relative_path: &str,
    ) -> Result<Vec<Breakpoint>, CodedError> {
        let file = normalize(relative_path);
        let all = self.store.load_breakpoints(project_root)?;
        Ok(all
            .into_iter()
            .filter(|breakpoint| same_path(breakpoint.path(), &file))
            .collect())
    }

    /// Toggles a breakpoint on a file line: removes it if present, adds it if
    /// absent. Returns the added breakpoint, or `None` if it was removed.
    pub fn toggle_breakpoint(
        &self,
        project_root: &Path,
        relative_path: &str,
        line: u32,
    ) -> Result<Option<Breakpoint>, CodedError> {
        let file = normalize(relative_path);
        let mut breakpoints = self.store.load_breakpoints(project_root)?;
        let existing = breakpoints.iter().position(|breakpoint| at(breakpoint, &file, line));
        let created = match existing {
            Some(index) => {
                breakpoints.remove(index);
                None
            }
            None => {
                let created = Breakpoint::new(&file, line, true)
                    .map_err(|invalid| CodedError::new("breakpoint.invalid", invalid.0))?;
                breakpoints.push(created.clone());
                Some(created)
            }
        };
        self.store.save_breakpoints(project_root, &breakpoints)?;
        Ok(created)
    }

    pub fn set_breakpoint_enabled(
        &self,
        project_root: &Path,
        relative_path: &str,
        line: u32,
        enabled: bool,
    ) -> Result<(), CodedError> {
        let file = normalize(relative_path);
        let mut breakpoints = self.store.load_breakpoints(project_root)?;
        let Some(breakpoint) = breakpoints.iter_mut().find(|breakpoint| at(breakpoint, &file, line)) else {
            return Ok(());
        };
        breakpoint.enabled = enabled;
        self.store.save_breakpoints(project_root, &breakpoints)
    }

    pub fn clear_breakpoints(&self, project_root: &Path) -> Result<(), CodedError> {
        self.store.save_breakpoints(project_root, &[])
    }

    /// Keeps breakpoints attached to their lines when a file, or a folder above it, is renamed in the explorer.
    pub fn move_path(&self, project_root: &Path, from_relative: &str, to_relative: &str) -> Result<(), CodedError> {
        let (from, to) = (normalize(from_relative), normalize(to_relative));
        let breakpoints = self.store.load_breakpoints(project_root)?;
        let moved: Vec<Breakpoint> = breakpoints
            .iter()
            .map(|breakpoint| {
                if !within(breakpoint.path(), &from) {
                    return Ok(breakpoint.clone());
                }
                let below: String = breakpoint.path().chars().skip(from.chars().count()).collect();
                Breakpoint::new(&format!("{to}{below}"), breakpoint.line(), breakpoint.enabled)
                    .map_err(|invalid| CodedError::new("breakpoint.invalid", invalid.0))
            })
            .collect::<Result<_, _>>()?;
        if moved != breakpoints {
            self.store.save_breakpoints(project_root, &moved)?;
        }
        Ok(())
    }

    /// Drops the breakpoints of a deleted file, or of every file under a deleted folder.
    pub fn remove_path(&self, project_root: &Path, relative: &str) -> Result<(), CodedError> {
        let removed = normalize(relative);
        let breakpoints = self.store.load_breakpoints(project_root)?;
        let kept: Vec<Breakpoint> = breakpoints
            .iter()
            .filter(|breakpoint| !within(breakpoint.path(), &removed))
            .cloned()
            .collect();
        if kept.len() != breakpoints.len() {
            self.store.save_breakpoints(project_root, &kept)?;
        }
        Ok(())
    }
}

fn at(breakpoint: &Breakpoint, file: &str, line: u32) -> bool {
    breakpoint.line() == line && same_path(breakpoint.path(), file)
}

fn same_path(first: &str, second: &str) -> bool {
    first.to_lowercase() == second.to_lowercase()
}

/// Whether `path` is the file or folder itself, or lies below the folder.
fn within(path: &str, folder_or_file: &str) -> bool {
    let (path, folder_or_file) = (path.to_lowercase(), folder_or_file.to_lowercase());
    path.strip_prefix(&folder_or_file)
        .is_some_and(|below| below.is_empty() || below.starts_with('/'))
}

fn normalize(path: &str) -> String {
    let slashed = path.replace('\\', "/");
    let trimmed = slashed.trim();
    trimmed.strip_prefix('/').unwrap_or(trimmed).to_string()
}

#[cfg(test)]
mod tests {
    use std::sync::Mutex;

    use super::*;

    #[derive(Default)]
    struct FakeStore {
        breakpoints: Mutex<Vec<Breakpoint>>,
        saves: Mutex<usize>,
    }

    impl FakeStore {
        fn paths(&self) -> Vec<String> {
            self.breakpoints
                .lock()
                .unwrap()
                .iter()
                .map(|breakpoint| breakpoint.path().to_string())
                .collect()
        }
    }

    impl BreakpointStore for FakeStore {
        fn load_breakpoints(&self, _project_root: &Path) -> Result<Vec<Breakpoint>, CodedError> {
            Ok(self.breakpoints.lock().unwrap().clone())
        }

        fn save_breakpoints(&self, _project_root: &Path, breakpoints: &[Breakpoint]) -> Result<(), CodedError> {
            *self.breakpoints.lock().unwrap() = breakpoints.to_vec();
            *self.saves.lock().unwrap() += 1;
            Ok(())
        }
    }

    #[test]
    fn toggles_breakpoint_on_and_off() {
        let store = FakeStore::default();
        let breakpoints = ManageBreakpoints::new(&store);
        let root = Path::new("project");

        let added = breakpoints
            .toggle_breakpoint(root, "src/main.asm", 15)
            .unwrap()
            .unwrap();
        assert_eq!((added.path(), added.line(), added.enabled), ("src/main.asm", 15, true));
        assert_eq!(breakpoints.breakpoints(root).unwrap().len(), 1);

        assert_eq!(
            breakpoints.toggle_breakpoint(root, "\\SRC\\MAIN.ASM", 15).unwrap(),
            None
        );
        assert!(breakpoints.breakpoints(root).unwrap().is_empty());
    }

    #[test]
    fn filters_by_file_and_updates_enabled() {
        let store = FakeStore::default();
        let breakpoints = ManageBreakpoints::new(&store);
        let root = Path::new("project");
        breakpoints.toggle_breakpoint(root, "src/main.asm", 10).unwrap();
        breakpoints.toggle_breakpoint(root, "src/main.asm", 20).unwrap();
        breakpoints.toggle_breakpoint(root, "src/UTILS.ASM", 30).unwrap();

        assert_eq!(breakpoints.breakpoints_for_file(root, "src/main.asm").unwrap().len(), 2);
        assert_eq!(
            breakpoints.breakpoints_for_file(root, "src/UTILS.ASM").unwrap().len(),
            1
        );

        breakpoints
            .set_breakpoint_enabled(root, "src/main.asm", 10, false)
            .unwrap();
        let in_main = breakpoints.breakpoints_for_file(root, "src/main.asm").unwrap();
        assert!(
            !in_main
                .iter()
                .find(|breakpoint| breakpoint.line() == 10)
                .unwrap()
                .enabled
        );
        assert!(
            in_main
                .iter()
                .find(|breakpoint| breakpoint.line() == 20)
                .unwrap()
                .enabled
        );

        breakpoints.clear_breakpoints(root).unwrap();
        assert!(breakpoints.breakpoints(root).unwrap().is_empty());
    }

    #[test]
    fn breakpoints_follow_a_renamed_file_or_folder_and_leave_with_a_deleted_one() {
        let store = FakeStore::default();
        let breakpoints = ManageBreakpoints::new(&store);
        let root = Path::new("project");
        breakpoints.toggle_breakpoint(root, "src/main.asm", 3).unwrap();
        breakpoints.toggle_breakpoint(root, "src/lib/io.asm", 7).unwrap();
        breakpoints.toggle_breakpoint(root, "src/library.asm", 9).unwrap();

        breakpoints.move_path(root, "src/lib", "src/disk").unwrap();
        breakpoints.move_path(root, "src/main.asm", "src/game.asm").unwrap();
        assert_eq!(
            store.paths(),
            ["src/game.asm", "src/disk/io.asm", "src/library.asm"],
            "src/library.asm is not inside src/lib"
        );

        breakpoints.remove_path(root, "src/disk").unwrap();
        assert_eq!(store.paths(), ["src/game.asm", "src/library.asm"]);
    }

    #[test]
    fn nothing_is_saved_when_a_rename_or_deletion_touches_no_breakpoint() {
        let store = FakeStore::default();
        let breakpoints = ManageBreakpoints::new(&store);
        let root = Path::new("project");
        breakpoints.toggle_breakpoint(root, "src/main.asm", 3).unwrap();

        breakpoints.move_path(root, "docs", "notes").unwrap();
        breakpoints.remove_path(root, "docs").unwrap();
        breakpoints
            .set_breakpoint_enabled(root, "src/main.asm", 99, false)
            .unwrap();

        assert_eq!(*store.saves.lock().unwrap(), 1);
    }

    #[test]
    fn a_breakpoint_on_line_zero_is_refused() {
        let store = FakeStore::default();
        let failure = ManageBreakpoints::new(&store).toggle_breakpoint(Path::new("project"), "src/main.asm", 0);
        assert_eq!(failure.unwrap_err().code, "breakpoint.invalid");
    }
}
