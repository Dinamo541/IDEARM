//! The explorer's view of the local file system.
//!
//! Nothing here follows a link out of the project, nothing overwrites an existing
//! entry, and a deletion goes to the Recycle Bin unless the caller explicitly
//! asked for a permanent one.

use std::fs::{self, OpenOptions};
use std::io;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

use idearm_domain::CodedError;
use idearm_domain::files::absolute_normalized;
use idearm_domain::port::{Deletion, Entry, FileWatch, ProjectFiles};

use super::recycle_bin;
use super::watcher::ProjectTreeWatcher;
use crate::failure::reason;

#[derive(Debug, Default)]
pub struct LocalProjectFiles;

impl LocalProjectFiles {
    pub fn new() -> Self {
        Self
    }
}

fn name(path: &Path) -> String {
    match path.file_name() {
        Some(name) => name.to_string_lossy().into_owned(),
        None => path.to_string_lossy().into_owned(),
    }
}

fn already_exists(path: &Path) -> CodedError {
    CodedError::new("explorer.name.exists", format!("Already exists: {}", path.display())).with_arguments([name(path)])
}

fn gone(path: &Path) -> CodedError {
    CodedError::new(
        "explorer.entry.missing",
        format!("No longer exists: {}", path.display()),
    )
    .with_arguments([name(path)])
}

fn failure(code: &str, path: &Path, cause: impl std::fmt::Display) -> CodedError {
    let (name, reason) = (name(path), cause.to_string());
    CodedError::new(code, format!("{name}: {reason}")).with_arguments([name, reason])
}

/// Creates missing parent folders, refusing a parent that is a file or a link.
fn create_parents(entry: &Path) -> io::Result<()> {
    let Some(parent) = entry.parent() else {
        return Ok(());
    };
    for current in parent.ancestors() {
        match fs::symlink_metadata(current) {
            Ok(metadata) if metadata.file_type().is_symlink() => {
                return Err(reason(format!("path.link.disallowed: {}", current.display())));
            }
            Ok(metadata) if metadata.is_dir() => break,
            Ok(_) => {
                return Err(reason(format!(
                    "A file is in the way of the folder {}",
                    current.display()
                )));
            }
            Err(_) => {}
        }
    }
    fs::create_dir_all(parent)
}

/// A name no entry beside `source` has, for the middle step of a case-only rename.
fn temporary_sibling(source: &Path) -> PathBuf {
    static NEXT: AtomicU32 = AtomicU32::new(0);
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |elapsed| elapsed.as_nanos());
    let unique = format!(
        ".idearm-rename-{}-{nanos}-{}",
        std::process::id(),
        NEXT.fetch_add(1, Ordering::SeqCst)
    );
    source.with_file_name(unique)
}

/// Removes an entry and everything under it; a link is removed without touching what it points to.
fn delete_tree(target: &Path) -> io::Result<()> {
    let kind = fs::symlink_metadata(target)?.file_type();
    if kind.is_dir() {
        fs::remove_dir_all(target)
    } else {
        // On Windows a link to a folder is itself removed as a folder.
        fs::remove_file(target).or_else(|failure| fs::remove_dir(target).map_err(|_| failure))
    }
}

impl ProjectFiles for LocalProjectFiles {
    fn list(&self, directory: &Path) -> Result<Vec<Entry>, CodedError> {
        let children = match fs::read_dir(directory) {
            Ok(children) => children,
            Err(missing) if missing.kind() == io::ErrorKind::NotFound => return Ok(Vec::new()),
            Err(cause) => return Err(failure("explorer.list.failed", directory, cause)),
        };
        let mut entries = Vec::new();
        for child in children {
            let path = child
                .map_err(|cause| failure("explorer.list.failed", directory, cause))?
                .path();
            // A link to a folder is shown as a folder, as VS Code does; operations still never follow it.
            let directory = path.is_dir();
            entries.push(Entry { path, directory });
        }
        Ok(entries)
    }

    fn exists(&self, path: &Path) -> bool {
        fs::symlink_metadata(path).is_ok()
    }

    fn is_directory(&self, path: &Path) -> bool {
        fs::symlink_metadata(path).is_ok_and(|metadata| metadata.is_dir())
    }

    fn is_same_entry(&self, first: &Path, second: &Path) -> bool {
        if !self.exists(first) || !self.exists(second) {
            return absolute_normalized(first) == absolute_normalized(second);
        }
        // The canonical path spells an entry as the file system stores it, whatever case was typed.
        matches!((fs::canonicalize(first), fs::canonicalize(second)), (Ok(first), Ok(second)) if first == second)
    }

    fn create_file(&self, file: &Path) -> Result<PathBuf, CodedError> {
        let create = || {
            create_parents(file)?;
            OpenOptions::new().write(true).create_new(true).open(file)
        };
        match create() {
            Ok(_) => Ok(file.to_path_buf()),
            Err(exists) if exists.kind() == io::ErrorKind::AlreadyExists => Err(already_exists(file)),
            Err(cause) => Err(failure("explorer.create.failed", file, cause)),
        }
    }

    fn create_directory(&self, directory: &Path) -> Result<PathBuf, CodedError> {
        if self.exists(directory) {
            return Err(already_exists(directory));
        }
        match create_parents(directory).and_then(|()| fs::create_dir(directory)) {
            Ok(()) => Ok(directory.to_path_buf()),
            Err(exists) if exists.kind() == io::ErrorKind::AlreadyExists => Err(already_exists(directory)),
            Err(cause) => Err(failure("explorer.create.failed", directory, cause)),
        }
    }

    fn rename(&self, source: &Path, target: &Path) -> Result<PathBuf, CodedError> {
        if !self.exists(source) {
            return Err(gone(source));
        }
        let case_only = self.exists(target) && self.is_same_entry(source, target);
        if self.exists(target) && !case_only {
            return Err(already_exists(target));
        }
        let moved = if case_only {
            // Windows treats Main.asm and main.asm as the same file, and a direct rename would do nothing.
            let temporary = temporary_sibling(source);
            fs::rename(source, &temporary).and_then(|()| {
                fs::rename(&temporary, target).inspect_err(|_| {
                    let _ = fs::rename(&temporary, source);
                })
            })
        } else {
            create_parents(target).and_then(|()| fs::rename(source, target))
        };
        match moved {
            Ok(()) => Ok(target.to_path_buf()),
            Err(exists) if exists.kind() == io::ErrorKind::AlreadyExists => Err(already_exists(target)),
            Err(cause) => Err(failure("explorer.rename.failed", source, cause)),
        }
    }

    fn trash_available(&self) -> bool {
        recycle_bin::available()
    }

    fn delete(&self, target: &Path, permanently: bool) -> Result<Deletion, CodedError> {
        if !self.exists(target) {
            return Err(gone(target));
        }
        if permanently {
            delete_tree(target).map_err(|cause| failure("explorer.delete.failed", target, cause))?;
            return Ok(Deletion::DeletedPermanently);
        }
        if !self.trash_available() {
            return Err(CodedError::new(
                "explorer.trash.unavailable",
                "No recycle bin on this system.",
            ));
        }
        recycle_bin::move_to_trash(target).map_err(|cause| failure("explorer.trash.failed", target, cause))?;
        Ok(Deletion::MovedToTrash)
    }

    fn watch(&self, root: &Path, on_change: Box<dyn Fn() + Send + Sync>) -> Result<Box<dyn FileWatch>, CodedError> {
        match ProjectTreeWatcher::start(root, on_change) {
            Ok(watcher) => Ok(Box::new(watcher)),
            Err(cause) => Err(failure("explorer.watch.failed", root, cause)),
        }
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;
    use std::sync::mpsc;
    use std::time::Duration;

    use super::*;
    use crate::testing::TempDir;

    fn names(folder: &Path) -> BTreeSet<String> {
        fs::read_dir(folder)
            .unwrap()
            .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
            .collect()
    }

    fn set(names: &[&str]) -> BTreeSet<String> {
        names.iter().map(|name| name.to_string()).collect()
    }

    /// A watch that reports every notification on a channel.
    fn watch(files: &LocalProjectFiles, root: &Path) -> (Box<dyn FileWatch>, mpsc::Receiver<()>) {
        let (sender, changes) = mpsc::channel();
        let sender = std::sync::Mutex::new(sender);
        let notify = move || {
            let _ = sender.lock().unwrap().send(());
        };
        let watch = files.watch(root, Box::new(notify)).unwrap();
        (watch, changes)
    }

    #[test]
    fn creates_nested_files_and_lists_children() {
        let project = TempDir::new();
        let files = LocalProjectFiles::new();

        let created = files.create_file(&project.file("src/lib/io.asm")).unwrap();

        assert!(created.is_file());
        assert_eq!(names(&project.file("src")), set(&["lib"]));
        assert!(files.list(&project.file("src")).unwrap()[0].directory);
        assert!(files.list(&project.file("missing")).unwrap().is_empty());
    }

    #[test]
    fn never_overwrites_an_existing_entry() {
        let project = TempDir::new();
        let files = LocalProjectFiles::new();
        let existing = project.write("main.asm", "keep me");

        assert_eq!(files.create_file(&existing).unwrap_err().code, "explorer.name.exists");
        assert_eq!(
            files.create_directory(&existing).unwrap_err().code,
            "explorer.name.exists"
        );
        assert_eq!(fs::read_to_string(existing).unwrap(), "keep me");
    }

    #[test]
    fn refuses_to_create_through_a_file() {
        let project = TempDir::new();
        project.write("notes", "a file");

        let failure = LocalProjectFiles::new()
            .create_file(&project.file("notes/inner.asm"))
            .unwrap_err();
        assert_eq!(failure.code, "explorer.create.failed");
    }

    #[test]
    fn renames_and_refuses_to_replace_another_entry() {
        let project = TempDir::new();
        let files = LocalProjectFiles::new();
        let source = project.write("old.asm", "code");
        project.write("taken.asm", "other");

        let renamed = files.rename(&source, &project.file("new.asm")).unwrap();

        assert_eq!(names(project.path()), set(&["new.asm", "taken.asm"]));
        assert_eq!(fs::read_to_string(&renamed).unwrap(), "code");
        assert_eq!(
            files.rename(&renamed, &project.file("taken.asm")).unwrap_err().code,
            "explorer.name.exists"
        );
        assert_eq!(
            files.rename(&source, &project.file("other.asm")).unwrap_err().code,
            "explorer.entry.missing"
        );
    }

    #[test]
    fn changes_only_the_letter_case() {
        let project = TempDir::new();
        let source = project.write("MAIN.ASM", "code");

        LocalProjectFiles::new()
            .rename(&source, &project.file("MAIN.asm"))
            .unwrap();

        // Compared as stored: on Windows both spellings name the same file.
        assert_eq!(names(project.path()), set(&["MAIN.asm"]));
    }

    #[test]
    fn deletes_a_folder_tree_permanently_when_asked() {
        let project = TempDir::new();
        let files = LocalProjectFiles::new();
        project.write("assets/sprites/hero.spr", "x");

        assert_eq!(
            files.delete(&project.file("assets"), true).unwrap(),
            Deletion::DeletedPermanently
        );
        assert!(!project.file("assets").exists());
        assert_eq!(
            files.delete(&project.file("assets"), true).unwrap_err().code,
            "explorer.entry.missing"
        );
    }

    #[test]
    fn reports_changes_anywhere_in_the_project() {
        let project = TempDir::new();
        project.create_dir("src/lib");
        let (_watch, changes) = watch(&LocalProjectFiles::new(), project.path());

        project.write("src/lib/new.asm", "x");

        assert!(
            changes.recv_timeout(Duration::from_secs(10)).is_ok(),
            "A nested change must be reported"
        );
    }

    #[test]
    fn lists_hidden_and_tool_entries_too() {
        let project = TempDir::new();
        let files = LocalProjectFiles::new();
        project.create_dir(".idearm");
        project.write(".gitignore", "build/");

        let listed: BTreeSet<String> = files.list(project.path()).unwrap().iter().map(Entry::name).collect();
        assert_eq!(listed, set(&[".idearm", ".gitignore"]));

        let (_watch, changes) = watch(&files, project.path());
        project.write(".idearm/workspace.json", "{}");
        assert!(
            changes.recv_timeout(Duration::from_secs(10)).is_ok(),
            "Changes in a hidden folder are shown too"
        );
    }

    #[test]
    fn a_closed_watch_reports_nothing_more() {
        let project = TempDir::new();
        let (watch, changes) = watch(&LocalProjectFiles::new(), project.path());
        drop(watch);

        project.write("late.asm", "x");

        assert!(changes.recv_timeout(Duration::from_millis(800)).is_err());
    }

    #[test]
    fn a_watched_project_can_still_be_rebuilt() {
        // A build deletes build/debug and creates it again straight away (FileBuildWorkspace::invalidate).
        let project = TempDir::new();
        let files = LocalProjectFiles::new();
        project.write("build/debug/bin/main.exe", "MZ");
        let (_watch, _changes) = watch(&files, project.path());

        for round in 0..5 {
            files.delete(&project.file("build/debug"), true).unwrap();
            project.write("build/debug/bin/main.exe", format!("MZ{round}"));
        }
        assert_eq!(
            fs::read_to_string(project.file("build/debug/bin/main.exe")).unwrap(),
            "MZ4"
        );
    }

    #[test]
    fn the_recycle_bin_is_offered_on_windows_only() {
        assert_eq!(LocalProjectFiles::new().trash_available(), cfg!(windows));
    }

    /// Sends a real file to the Recycle Bin, so it only runs on request:
    /// `cargo test -p idearm-infrastructure -- --ignored recycle_bin`.
    #[test]
    #[ignore = "sends a real file to the Recycle Bin"]
    #[cfg(windows)]
    fn moves_entries_to_the_recycle_bin() {
        let project = TempDir::new();
        let file = project.write("idearm-recycle-bin-check.txt", "safe to delete");

        assert_eq!(
            LocalProjectFiles::new().delete(&file, false).unwrap(),
            Deletion::MovedToTrash
        );
        assert!(!file.exists());
    }
}
