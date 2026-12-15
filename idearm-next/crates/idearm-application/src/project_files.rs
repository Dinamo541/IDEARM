use std::path::{Path, PathBuf};

use idearm_domain::CodedError;
use idearm_domain::files::absolute_normalized;
use idearm_domain::files::entry_names::{self, Check, Kind, Severity};
use idearm_domain::model::Sources;
use idearm_domain::port::{Deletion, Entry, FileWatch, ProjectFiles};

use crate::paths::{self, fold};

/// The folder of a project where the IDE keeps its own files, such as the breakpoints.
const IDE_FOLDER: &str = ".idearm";

/// The explorer's file operations: what a folder shows, and creating, renaming and
/// deleting entries the way VS Code does, with IDEARM's naming rules on top
/// (lower-case extensions, DOS 8.3 warnings).
///
/// Every path must stay inside the project, and the project folder itself can be
/// neither renamed nor deleted.
pub struct ManageProjectFiles<'a> {
    files: &'a dyn ProjectFiles,
}

impl<'a> ManageProjectFiles<'a> {
    pub fn new(files: &'a dyn ProjectFiles) -> Self {
        Self { files }
    }

    /// Every child of a folder, hidden and tool files included, so the explorer
    /// shows what is on disk: folders first, then names in alphabetical order.
    /// The one entry left out is the project's `.idearm` folder, which holds
    /// what the IDE keeps for this machine and is not the student's to edit.
    pub fn children(&self, project_root: &Path, directory: &Path) -> Result<Vec<Entry>, CodedError> {
        let directory = inside(project_root, directory, true)?;
        let mut entries = self.files.list(&directory)?;
        if directory == absolute_normalized(project_root) {
            entries.retain(|entry| !(entry.directory && entry.name() == IDE_FOLDER));
        }
        entries.sort_by_cached_key(|entry| (!entry.directory, entry.name().to_lowercase(), entry.name()));
        Ok(entries)
    }

    /// Checks a name while it is typed. `renamed` is the entry being renamed, or `None` when creating.
    pub fn check(
        &self,
        project_root: &Path,
        parent: &Path,
        typed: &str,
        kind: Kind,
        dos_target: bool,
        renamed: Option<&Path>,
    ) -> Result<Check, CodedError> {
        let (kind, check) = match renamed {
            Some(_) => (kind, entry_names::check_rename(typed, kind, dos_target)),
            None => {
                let kind = entry_names::requested_kind(typed, kind);
                (kind, entry_names::check(typed, kind, dos_target))
            }
        };
        if check.blocking() {
            return Ok(check);
        }
        let root = absolute_normalized(project_root);
        let target = target_path(&inside(project_root, parent, true)?, typed, kind);
        if !target.starts_with(&root) {
            return Ok(Check::new(Severity::Error, "explorer.name.outside", Vec::new()));
        }
        let exists = |name: String| Check::new(Severity::Error, "explorer.name.exists", vec![name]);
        if let Some(renamed) = renamed {
            if target.file_name() == renamed.file_name() {
                return Ok(Check::ok());
            }
            if self.files.exists(&target) && !self.files.is_same_entry(renamed, &target) {
                return Ok(exists(name_of(&target)));
            }
        } else if self.files.exists(&target) {
            return Ok(exists(name_of(&target)));
        }
        // Windows and the DOS tools see Main.asm and main.asm as one file, so a project made on Linux must not
        // hold both, or it would not build or open elsewhere.
        if let Some(same_name) = self.same_name_ignoring_case(&target, renamed)? {
            return Ok(exists(same_name.name()));
        }
        Ok(check)
    }

    /// Another entry of the target's folder whose name differs only in letter case.
    fn same_name_ignoring_case(&self, target: &Path, renamed: Option<&Path>) -> Result<Option<Entry>, CodedError> {
        let Some(folder) = target.parent().filter(|folder| self.files.is_directory(folder)) else {
            return Ok(None);
        };
        let name = name_of(target).to_lowercase();
        let renamed = renamed.map(absolute_normalized);
        Ok(self
            .files
            .list(folder)?
            .into_iter()
            .find(|entry| entry.name().to_lowercase() == name && Some(absolute_normalized(&entry.path)) != renamed))
    }

    /// Creates a file, and the folders a nested name asks for; a trailing slash creates a folder instead.
    pub fn create_file(
        &self,
        project_root: &Path,
        parent: &Path,
        typed: &str,
        dos_target: bool,
    ) -> Result<PathBuf, CodedError> {
        let kind = entry_names::requested_kind(typed, Kind::File);
        let target = self.target_for(project_root, parent, typed, kind, dos_target, None)?;
        match kind {
            Kind::Folder => self.files.create_directory(&target),
            Kind::File => self.files.create_file(&target),
        }
    }

    pub fn create_folder(
        &self,
        project_root: &Path,
        parent: &Path,
        typed: &str,
        dos_target: bool,
    ) -> Result<PathBuf, CodedError> {
        let target = self.target_for(project_root, parent, typed, Kind::Folder, dos_target, None)?;
        self.files.create_directory(&target)
    }

    /// Renames an entry in place; changing only the letter case is allowed.
    pub fn rename(
        &self,
        project_root: &Path,
        entry: &Path,
        typed: &str,
        dos_target: bool,
    ) -> Result<PathBuf, CodedError> {
        let source = inside(project_root, entry, false)?;
        let kind = if self.files.is_directory(&source) {
            Kind::Folder
        } else {
            Kind::File
        };
        let parent = source.parent().unwrap_or(&source);
        let target = self.target_for(project_root, parent, typed, kind, dos_target, Some(&source))?;
        if target.file_name() == source.file_name() {
            return Ok(source);
        }
        self.files.rename(&source, &target)
    }

    pub fn trash_available(&self) -> bool {
        self.files.trash_available()
    }

    pub fn delete(&self, project_root: &Path, entry: &Path, permanently: bool) -> Result<Deletion, CodedError> {
        self.files.delete(&inside(project_root, entry, false)?, permanently)
    }

    /// Watches the whole project; the explorer refreshes when `on_change` runs.
    pub fn watch(
        &self,
        project_root: &Path,
        on_change: Box<dyn Fn() + Send + Sync>,
    ) -> Result<Box<dyn FileWatch>, CodedError> {
        self.files.watch(&absolute_normalized(project_root), on_change)
    }

    fn target_for(
        &self,
        project_root: &Path,
        parent: &Path,
        typed: &str,
        kind: Kind,
        dos_target: bool,
        renamed: Option<&Path>,
    ) -> Result<PathBuf, CodedError> {
        let check = self.check(project_root, parent, typed, kind, dos_target, renamed)?;
        if check.blocking() {
            return Err(
                CodedError::new(check.code.clone(), format!("Invalid name '{typed}': {}", check.code))
                    .with_arguments(check.arguments),
            );
        }
        Ok(target_path(&inside(project_root, parent, true)?, typed, kind))
    }
}

/// The sources of a project after the explorer renamed `from` to `to` (project-relative paths), or `None`
/// when `idearm.toml` names nothing that moved. The entry source, the modules and the include folders follow
/// a renamed file or a renamed folder above them; otherwise the next build would not find them.
pub fn sources_after_rename(current: &Sources, from: &str, to: &str) -> Option<Sources> {
    let (from, to) = (slashed(from), slashed(to));
    let relocate = |path: &String| {
        let written = slashed(path);
        match written.get(..from.len()).zip(written.get(from.len()..)) {
            Some((head, below)) if fold(head) == fold(&from) && (below.is_empty() || below.starts_with('/')) => {
                format!("{to}{below}")
            }
            _ => path.clone(),
        }
    };
    let renamed = Sources {
        entry: relocate(&current.entry),
        modules: current.modules.iter().map(relocate).collect(),
        include: current.include.iter().map(relocate).collect(),
        exclude: current.exclude.clone(),
    };
    (renamed != *current).then_some(renamed)
}

fn slashed(path: &str) -> String {
    path.replace('\\', "/").trim().trim_matches('/').to_string()
}

fn target_path(parent: &Path, typed: &str, kind: Kind) -> PathBuf {
    absolute_normalized(&paths::resolve(parent, &entry_names::normalize(typed, kind)))
}

fn name_of(path: &Path) -> String {
    path.file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_default()
}

/// The path, checked to lie inside the project. `allow_root` says whether the
/// project folder itself is acceptable (it is a valid parent, never a target).
fn inside(project_root: &Path, path: &Path, allow_root: bool) -> Result<PathBuf, CodedError> {
    let root = absolute_normalized(project_root);
    let candidate = absolute_normalized(path);
    if !candidate.starts_with(&root) || (!allow_root && candidate == root) {
        let shown = candidate.to_string_lossy();
        return Err(
            CodedError::new("explorer.path.outside", format!("Not inside the project: {shown}"))
                .with_arguments([shown]),
        );
    }
    Ok(candidate)
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;
    use std::fs;

    use super::*;
    use crate::testing::TempDir;

    /// The port on the local disk, without the infrastructure layer (which this crate must not see).
    #[derive(Default)]
    struct DiskFiles {
        /// Answers `exists` by exact spelling, as a case-sensitive file system does.
        case_sensitive: bool,
    }

    fn failed(code: &str, failure: std::io::Error) -> CodedError {
        CodedError::new(code, failure.to_string())
    }

    impl ProjectFiles for DiskFiles {
        fn list(&self, directory: &Path) -> Result<Vec<Entry>, CodedError> {
            let entries = fs::read_dir(directory).map_err(|failure| failed("explorer.list.failed", failure))?;
            Ok(entries
                .filter_map(Result::ok)
                .map(|entry| Entry {
                    path: entry.path(),
                    directory: entry.path().is_dir(),
                })
                .collect())
        }

        fn exists(&self, path: &Path) -> bool {
            let on_disk = fs::symlink_metadata(path).is_ok();
            if !self.case_sensitive {
                return on_disk;
            }
            on_disk
                && path
                    .parent()
                    .and_then(|parent| self.list(parent).ok())
                    .is_some_and(|entries| entries.iter().any(|entry| entry.path.file_name() == path.file_name()))
        }

        fn is_directory(&self, path: &Path) -> bool {
            paths::is_directory(path)
        }

        fn is_same_entry(&self, first: &Path, second: &Path) -> bool {
            matches!((fs::canonicalize(first), fs::canonicalize(second)), (Ok(first), Ok(second)) if first == second)
        }

        fn create_file(&self, file: &Path) -> Result<PathBuf, CodedError> {
            let create = || {
                fs::create_dir_all(file.parent().unwrap_or(file))?;
                fs::File::create_new(file)
            };
            create()
                .map(|_| file.to_path_buf())
                .map_err(|failure| failed("explorer.create.failed", failure))
        }

        fn create_directory(&self, directory: &Path) -> Result<PathBuf, CodedError> {
            fs::create_dir_all(directory)
                .map(|()| directory.to_path_buf())
                .map_err(|failure| failed("explorer.create.failed", failure))
        }

        fn rename(&self, source: &Path, target: &Path) -> Result<PathBuf, CodedError> {
            // Through a temporary name, so a change of letter case works on a case-insensitive file system.
            let temporary = source.with_file_name("rename.tmp");
            fs::rename(source, &temporary)
                .and_then(|()| fs::rename(&temporary, target))
                .map(|()| target.to_path_buf())
                .map_err(|failure| failed("explorer.rename.failed", failure))
        }

        fn trash_available(&self) -> bool {
            false
        }

        fn delete(&self, target: &Path, _permanently: bool) -> Result<Deletion, CodedError> {
            let removed = if paths::is_directory(target) {
                fs::remove_dir_all(target)
            } else {
                fs::remove_file(target)
            };
            removed
                .map(|()| Deletion::DeletedPermanently)
                .map_err(|failure| failed("explorer.delete.failed", failure))
        }

        fn watch(
            &self,
            _root: &Path,
            _on_change: Box<dyn Fn() + Send + Sync>,
        ) -> Result<Box<dyn FileWatch>, CodedError> {
            struct NoWatch;
            impl FileWatch for NoWatch {}
            Ok(Box::new(NoWatch))
        }
    }

    fn project(tag: &str) -> TempDir {
        let root = TempDir::new(tag);
        root.write("src/main.asm", "; entry");
        root
    }

    fn stored(folder: &Path) -> BTreeSet<String> {
        fs::read_dir(folder)
            .unwrap()
            .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
            .collect()
    }

    #[test]
    fn shows_every_entry_on_disk_but_the_ide_folder_with_folders_first() {
        let root = project("explorer-children");
        for folder in [".git", ".idearm", "build", "src/.idearm"] {
            root.create_dir(folder);
        }
        for file in ["idearm.toml", "README.md", ".gitignore", "desktop.ini", "notes.TXT"] {
            root.write(file, "x");
        }
        let disk = DiskFiles::default();
        let children = ManageProjectFiles::new(&disk)
            .children(root.path(), root.path())
            .unwrap();
        // Like VS Code, hidden and tool files are shown. Only the IDE's own folder of the project is not.
        assert_eq!(
            children.iter().map(Entry::name).collect::<Vec<_>>(),
            [
                ".git",
                "build",
                "src",
                ".gitignore",
                "desktop.ini",
                "idearm.toml",
                "notes.TXT",
                "README.md"
            ]
        );
        // A folder of that name anywhere else is the student's.
        let nested = ManageProjectFiles::new(&disk)
            .children(root.path(), &root.file("src"))
            .unwrap();
        assert_eq!(
            nested.iter().map(Entry::name).collect::<Vec<_>>(),
            [".idearm", "main.asm"]
        );
    }

    #[test]
    fn creates_files_with_a_lower_case_extension_and_the_typed_name() {
        let root = project("explorer-create");
        let disk = DiskFiles::default();
        let created = ManageProjectFiles::new(&disk)
            .create_file(root.path(), &root.file("src"), "GameLoop.ASM", true)
            .unwrap();
        assert_eq!(created, root.file("src/GameLoop.asm"));
        assert_eq!(
            stored(&root.file("src")),
            BTreeSet::from(["GameLoop.asm".to_string(), "main.asm".to_string()])
        );
    }

    #[test]
    fn creates_the_folders_a_nested_name_asks_for() {
        let root = project("explorer-nested");
        let disk = DiskFiles::default();
        let created = ManageProjectFiles::new(&disk)
            .create_file(root.path(), &root.file("src"), "lib/io/disk.INC", true)
            .unwrap();
        assert_eq!(created, root.file("src/lib/io/disk.inc"));
        assert!(created.is_file());
    }

    #[test]
    fn a_trailing_slash_creates_a_folder() {
        let root = project("explorer-folder");
        let disk = DiskFiles::default();
        let created = ManageProjectFiles::new(&disk)
            .create_file(root.path(), root.path(), "assets/", true)
            .unwrap();
        assert!(created.is_dir());
        assert_eq!(created, root.file("assets"));
    }

    #[test]
    fn reports_an_existing_name_while_typing() {
        let root = project("explorer-exists");
        let disk = DiskFiles::default();
        let explorer = ManageProjectFiles::new(&disk);
        let check = explorer
            .check(root.path(), &root.file("src"), "MAIN.asm", Kind::File, true, None)
            .unwrap();
        assert_eq!(check.severity, Severity::Error);
        assert_eq!(check.code, "explorer.name.exists");
        let failure = explorer
            .create_file(root.path(), &root.file("src"), "main.asm", true)
            .unwrap_err();
        assert_eq!(failure.code, "explorer.name.exists");
    }

    /// On Linux main.asm and MAIN.asm are two files, but Windows and the DOS tools would see only one.
    #[test]
    fn a_name_that_differs_only_in_case_is_refused_on_a_case_sensitive_file_system() {
        let root = project("explorer-case");
        let disk = DiskFiles { case_sensitive: true };
        let linux = ManageProjectFiles::new(&disk);
        let check = linux
            .check(root.path(), &root.file("src"), "MAIN.asm", Kind::File, true, None)
            .unwrap();
        assert_eq!(check.severity, Severity::Error);
        assert_eq!(check.arguments, ["main.asm"]);
        // Changing the case of the entry itself is still a rename.
        let main = root.file("src/main.asm");
        let rename = linux
            .check(
                root.path(),
                &root.file("src"),
                "Main.asm",
                Kind::File,
                true,
                Some(&main),
            )
            .unwrap();
        assert!(!rename.blocking(), "{rename:?}");
    }

    #[test]
    fn warns_about_names_dos_tools_cannot_see() {
        let root = project("explorer-dos");
        let disk = DiskFiles::default();
        let explorer = ManageProjectFiles::new(&disk);
        let check = explorer
            .check(root.path(), &root.file("src"), "functions.asm", Kind::File, true, None)
            .unwrap();
        assert_eq!(check.severity, Severity::Warning);
        let created = explorer
            .create_file(root.path(), &root.file("src"), "functions.asm", true)
            .unwrap();
        assert_eq!(created, root.file("src/functions.asm"), "a warning does not block");
    }

    #[test]
    fn renames_to_a_different_case_only() {
        let root = project("explorer-rename-case");
        let disk = DiskFiles::default();
        let explorer = ManageProjectFiles::new(&disk);
        let file = explorer
            .create_file(root.path(), &root.file("src"), "Video.asm", false)
            .unwrap();
        let check = explorer
            .check(
                root.path(),
                &root.file("src"),
                "VIDEO.asm",
                Kind::File,
                false,
                Some(&file),
            )
            .unwrap();
        assert!(!check.blocking(), "{check:?}");
        let renamed = explorer.rename(root.path(), &file, "VIDEO.asm", false).unwrap();
        assert_eq!(renamed, root.file("src/VIDEO.asm"));
        assert!(stored(&root.file("src")).contains("VIDEO.asm"));
    }

    #[test]
    fn refuses_to_rename_onto_another_entry_or_to_move_it() {
        let root = project("explorer-rename-refused");
        let disk = DiskFiles::default();
        let explorer = ManageProjectFiles::new(&disk);
        let file = explorer
            .create_file(root.path(), &root.file("src"), "io.asm", false)
            .unwrap();
        assert_eq!(
            explorer.rename(root.path(), &file, "main.asm", false).unwrap_err().code,
            "explorer.name.exists"
        );
        assert_eq!(
            explorer
                .rename(root.path(), &file, "lib/io.asm", false)
                .unwrap_err()
                .code,
            "explorer.name.separator"
        );
    }

    #[test]
    fn the_project_folder_itself_can_neither_be_renamed_nor_deleted() {
        let root = project("explorer-root");
        let disk = DiskFiles::default();
        let explorer = ManageProjectFiles::new(&disk);
        assert_eq!(
            explorer
                .rename(root.path(), root.path(), "other", false)
                .unwrap_err()
                .code,
            "explorer.path.outside"
        );
        assert!(explorer.delete(root.path(), root.path(), true).is_err());
        assert!(
            explorer
                .delete(root.path(), root.path().parent().unwrap(), true)
                .is_err()
        );
        assert!(root.file("src/main.asm").is_file());
    }

    #[test]
    fn the_sources_follow_a_renamed_file_or_a_renamed_folder_above_them() {
        let sources = Sources {
            entry: "src/main.asm".into(),
            modules: vec!["src/*.asm".into(), "lib/io.asm".into()],
            include: vec!["src/include".into()],
            exclude: vec!["src/old.asm".into()],
        };

        let file = sources_after_rename(&sources, "SRC\\Main.asm", "src/game.asm").unwrap();
        assert_eq!(file.entry, "src/game.asm");
        assert_eq!(file.modules, sources.modules);

        let folder = sources_after_rename(&sources, "src", "code").unwrap();
        assert_eq!(folder.entry, "code/main.asm");
        assert_eq!(folder.modules, ["code/*.asm", "lib/io.asm"]);
        assert_eq!(folder.include, ["code/include"]);
        assert_eq!(folder.exclude, sources.exclude);

        // A name that only starts like the renamed one is another entry.
        assert_eq!(sources_after_rename(&sources, "sr", "x"), None);
        assert_eq!(sources_after_rename(&sources, "src/notes.txt", "src/readme.txt"), None);
    }

    #[test]
    fn deletes_entries_inside_the_project() {
        let root = project("explorer-delete");
        let disk = DiskFiles::default();
        let explorer = ManageProjectFiles::new(&disk);
        let folder = explorer
            .create_folder(root.path(), root.path(), "scratch", false)
            .unwrap();
        assert_eq!(
            explorer.delete(root.path(), &folder, true).unwrap(),
            Deletion::DeletedPermanently
        );
        assert!(!folder.exists());
    }
}
