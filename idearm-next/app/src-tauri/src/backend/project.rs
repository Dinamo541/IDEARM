//! Opening a project, reading and writing its files, and the recent items.

use std::path::Path;
use std::sync::{Arc, Mutex};

use idearm_application::recent_items::ManageRecentItems;
use idearm_application::{ManageBreakpoints, ManageDocuments, ManageProjectFiles, sources_after_rename};
use idearm_contract::{
    CommandError, Deletion, EntryKind, FileContent, FileEntry, NameCheck, ProjectSummary, RecentItem, RecentKind,
    RenamedEntry, SessionDocument, SessionState, TextPosition,
};
use idearm_domain::CodedError;
use idearm_domain::files::absolute_normalized;
use idearm_domain::model;
use idearm_domain::port::ProjectRepository;

use super::{Backend, locked, wire};

/// One change of the recent items at a time: each one reads the list, changes it and writes it back.
static RECENT_ITEMS: Mutex<()> = Mutex::new(());

impl Backend {
    pub fn open_project(&self, root: String) -> Result<ProjectSummary, CommandError> {
        let project = self.load_project(Path::new(&root)).map_err(wire::error)?;
        // Its sources are read again by the next editor query, in case they changed while it was closed.
        self.forget_symbols(&root);
        Ok(summary(root, project))
    }

    /// Reads the description of a project and remembers it for [`Self::last_read`].
    pub(super) fn load_project(&self, root: &Path) -> Result<model::Project, CodedError> {
        let project = self.services.projects.load(root)?;
        self.remember_project(root, &project);
        Ok(project)
    }

    pub(super) fn remember_project(&self, root: &Path, project: &model::Project) {
        locked(&self.descriptions).insert(absolute_normalized(root), project.clone());
    }

    /// The description of the project as it was last read or written in this session.
    pub(super) fn last_read(&self, root: &Path) -> Option<model::Project> {
        locked(&self.descriptions).get(&absolute_normalized(root)).cloned()
    }

    pub fn list_directory(&self, project_root: &str, path: &str) -> Result<Vec<FileEntry>, CommandError> {
        let root = Path::new(project_root);
        let children = ManageProjectFiles::new(&self.services.files)
            .children(root, &root.join(path))
            .map_err(wire::error)?;
        Ok(children
            .iter()
            .map(|entry| file_entry(root, &entry.path, entry.directory))
            .collect())
    }

    fn project_files(&self) -> ManageProjectFiles<'_> {
        ManageProjectFiles::new(&self.services.files)
    }

    /// Whether the project builds for DOS, whose tools only see 8.3 names. A project that cannot be read,
    /// or whose target is unknown, counts as one, as it does for the linter.
    fn dos_target(&self, root: &Path) -> bool {
        let project = self.services.projects.load(root).ok();
        project
            .and_then(|project| model::target_profiles::require(&project.target.profile).ok())
            .is_none_or(|profile| profile.is_dos())
    }

    /// Checks a name while it is typed in the explorer. `renamed` is the entry being renamed, or `None` when
    /// creating; it and `parent` are relative to the project.
    pub fn check_entry_name(
        &self,
        project_root: &str,
        parent: &str,
        name: &str,
        kind: EntryKind,
        renamed: Option<&str>,
    ) -> Result<Option<NameCheck>, CommandError> {
        let root = Path::new(project_root);
        let renamed = renamed.map(|path| root.join(path));
        let check = self
            .project_files()
            .check(
                root,
                &root.join(parent),
                name,
                wire::entry_kind(kind),
                self.dos_target(root),
                renamed.as_deref(),
            )
            .map_err(wire::error)?;
        Ok(wire::name_check(check))
    }

    /// Creates a file or a folder in `parent`. A file name that ends with a slash creates a folder.
    pub fn create_entry(
        &self,
        project_root: &str,
        parent: &str,
        name: &str,
        kind: EntryKind,
    ) -> Result<FileEntry, CommandError> {
        let root = Path::new(project_root);
        let (parent, dos_target) = (root.join(parent), self.dos_target(root));
        let created = match kind {
            EntryKind::File => self.project_files().create_file(root, &parent, name, dos_target),
            EntryKind::Folder => self.project_files().create_folder(root, &parent, name, dos_target),
        }
        .map_err(wire::error)?;
        Ok(file_entry(root, &created, created.is_dir()))
    }

    /// Renames an entry in place. Its breakpoints and the paths `idearm.toml` names follow it, as far as
    /// they can: the entry has its new name by then, so a failure there does not fail the rename.
    pub fn rename_entry(&self, project_root: &str, path: &str, name: &str) -> Result<RenamedEntry, CommandError> {
        let root = Path::new(project_root);
        let renamed = self
            .project_files()
            .rename(root, &root.join(path), name, self.dos_target(root))
            .map_err(wire::error)?;
        let entry = file_entry(root, &renamed, renamed.is_dir());
        let _ = ManageBreakpoints::new(&self.services.breakpoints).move_path(root, path, &entry.path);
        let project = self.follow_rename(project_root, path, &entry.path);
        self.forget_symbols(project_root);
        Ok(RenamedEntry { entry, project })
    }

    /// Rewrites `idearm.toml` when it names what was renamed. Returns the project after it.
    fn follow_rename(&self, project_root: &str, from: &str, to: &str) -> Option<ProjectSummary> {
        let root = Path::new(project_root);
        let mut project = self.services.projects.load(root).ok()?;
        project.sources = sources_after_rename(&project.sources, from, to)?;
        self.services.projects.save(root, &project).ok()?;
        self.remember_project(root, &project);
        Some(summary(project_root.into(), project))
    }

    pub fn trash_available(&self) -> bool {
        self.project_files().trash_available()
    }

    /// Moves an entry to the recycle bin, or destroys it when `permanently` says so. Its breakpoints go with it.
    pub fn delete_entry(&self, project_root: &str, path: &str, permanently: bool) -> Result<Deletion, CommandError> {
        let root = Path::new(project_root);
        let deletion = self
            .project_files()
            .delete(root, &root.join(path), permanently)
            .map_err(wire::error)?;
        let _ = ManageBreakpoints::new(&self.services.breakpoints).remove_path(root, path);
        self.forget_symbols(project_root);
        Ok(wire::deletion(deletion))
    }

    /// Follows the changes on disk of a project, in place of the one followed before. `on_change` runs once
    /// for each burst of them. Without a project it only stops.
    pub fn watch_project(
        self: &Arc<Self>,
        project_root: Option<&str>,
        on_change: Box<dyn Fn() + Send + Sync>,
    ) -> Result<(), CommandError> {
        let mut watch = locked(&self.watch);
        *watch = None;
        if let Some(root) = project_root {
            // A change on disk, made here or by another program, may add, move or remove a symbol: the next
            // editor query reads the sources again. The watch lives in the backend it tells, hence weakly.
            let (backend, changed) = (Arc::downgrade(self), root.to_string());
            let on_change: Box<dyn Fn() + Send + Sync> = Box::new(move || {
                if let Some(backend) = backend.upgrade() {
                    backend.forget_symbols(&changed);
                }
                on_change();
            });
            *watch = Some(
                self.project_files()
                    .watch(Path::new(root), on_change)
                    .map_err(wire::error)?,
            );
        }
        Ok(())
    }

    /// `path` is relative to the project, or absolute when there is none; it never leaves the project.
    /// With an `encoding` the file is read in it; without one the encoding is told from its bytes.
    pub fn read_file(
        &self,
        project_root: Option<&str>,
        path: String,
        encoding: Option<&str>,
    ) -> Result<FileContent, CommandError> {
        let documents = ManageDocuments::new(&self.services.documents);
        let root = project_root.map(Path::new);
        let decoded = match encoding {
            Some(encoding) => documents.read_as(root, &path, encoding),
            None => documents.read(root, &path),
        }
        .map_err(wire::error)?;
        Ok(FileContent {
            path,
            text: decoded.text,
            encoding: decoded.format.charset.display_name().into(),
            line_ending: decoded.format.line_separator.name().into(),
        })
    }

    /// Writes the text in the given encoding, keeping the byte order mark and the line separator the file had.
    pub fn write_file(
        &self,
        project_root: Option<&str>,
        path: &str,
        text: &str,
        encoding: &str,
    ) -> Result<(), CommandError> {
        ManageDocuments::new(&self.services.documents)
            .write(project_root.map(Path::new), path, text, encoding)
            .map_err(wire::error)
    }

    fn recent_items(&self) -> ManageRecentItems<'_> {
        ManageRecentItems::new(&self.services.recent_items)
    }

    /// The projects and files the user opened, most recent first. The ones that are no longer on disk are
    /// forgotten: a file that was renamed or deleted, a folder that is gone.
    pub fn list_recent_items(&self) -> Result<Vec<RecentItem>, CommandError> {
        let _one_at_a_time = RECENT_ITEMS.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        let on_disk = |item: &model::RecentItem| match item.kind() {
            model::RecentKind::Project => item.path().is_dir(),
            model::RecentKind::File => item.path().is_file(),
        };
        let items = self
            .recent_items()
            .list_existing(on_disk)
            .map_err(|cause| recent_failure("recent.load.failed", cause))?;
        Ok(items.iter().map(wire::recent_item).collect())
    }

    /// Returns the list after the change.
    pub fn add_recent_item(&self, kind: RecentKind, path: &str) -> Result<Vec<RecentItem>, CommandError> {
        let opened = model::RecentItem::new(wire::recent_kind(kind), path);
        let _one_at_a_time = RECENT_ITEMS.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        let items = self
            .recent_items()
            .add(opened)
            .map_err(|cause| recent_failure("recent.save.failed", cause))?;
        Ok(items.iter().map(wire::recent_item).collect())
    }

    /// Forgets one recent item. Returns the list after the change.
    pub fn remove_recent_item(&self, kind: RecentKind, path: &str) -> Result<Vec<RecentItem>, CommandError> {
        let forgotten = model::RecentItem::new(wire::recent_kind(kind), path);
        let _one_at_a_time = RECENT_ITEMS.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        let items = self
            .recent_items()
            .remove(&forgotten)
            .map_err(|cause| recent_failure("recent.save.failed", cause))?;
        Ok(items.iter().map(wire::recent_item).collect())
    }

    /// Remembers a file the user opened in the editor; `path` is as in [`Self::read_file`]. Reading a file
    /// for any other reason does not make it a recent item. Returns the list after the change.
    pub fn remember_opened_file(
        &self,
        project_root: Option<&str>,
        path: &str,
    ) -> Result<Vec<RecentItem>, CommandError> {
        let _one_at_a_time = RECENT_ITEMS.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        let items = self
            .recent_items()
            .add_file(project_root.map(Path::new), path)
            .map_err(|cause| recent_failure("recent.save.failed", cause))?;
        Ok(items.iter().map(wire::recent_item).collect())
    }

    pub fn clear_recent_items(&self) -> Result<(), CommandError> {
        self.recent_items()
            .clear()
            .map_err(|cause| recent_failure("recent.save.failed", cause))
    }

    /// What the workbench showed when it was last closed. A session that cannot be read is not worth
    /// stopping the start for: the workbench then opens empty, as the first time.
    pub fn load_session(&self) -> SessionState {
        let session = self.services.session.load().unwrap_or_default();
        SessionState {
            folder: session.folder,
            documents: session
                .documents
                .into_iter()
                .map(|document| SessionDocument {
                    project_root: document.project_root,
                    path: document.path,
                    caret: TextPosition {
                        line: document.line,
                        column: document.column,
                    },
                })
                .collect(),
            active: session.active.and_then(|active| u32::try_from(active).ok()),
        }
    }

    pub fn save_session(&self, session: SessionState) -> Result<(), CommandError> {
        let session = model::WorkSession {
            folder: session.folder,
            documents: session
                .documents
                .into_iter()
                .map(|document| model::SessionDocument {
                    project_root: document.project_root,
                    path: document.path,
                    line: document.caret.line,
                    column: document.caret.column,
                })
                .collect(),
            active: session.active.map(|active| active as usize),
        };
        self.services.session.save(&session).map_err(|cause| {
            let reason = cause.to_string();
            wire::error(
                CodedError::new(
                    "session.save.failed",
                    format!("The session could not be saved: {reason}"),
                )
                .with_arguments([reason]),
            )
        })
    }

    /// Where the window was when it was last closed; `None` the first time and when that cannot be read.
    pub fn window_placement(&self) -> Option<model::WindowPlacement> {
        self.services.window_placement.load().ok().flatten()
    }

    /// The colour the page had behind it when the app was last used; `None` the first time.
    pub fn window_background(&self) -> Option<[u8; 3]> {
        self.services.window_background.load()
    }

    /// Remembers the colour behind the page, written as `#rrggbb`, and returns it. Anything else is `None`.
    pub fn save_window_background(&self, color: &str) -> Option<[u8; 3]> {
        let color = idearm_infrastructure::persistence::parse_color(color)?;
        if self.window_background() != Some(color) {
            let _ = self.services.window_background.save(color);
        }
        Some(color)
    }

    /// Adds a line about the app itself to the session log, such as how long it took to start.
    pub fn log(&self, line: &str) {
        let _ = self.services.session_log.append(line);
    }

    /// Remembers where the window is. Nothing can be done about a failure while the window closes.
    pub fn save_window_placement(&self, placement: &model::WindowPlacement) {
        let _ = self.services.window_placement.save(placement);
    }
}

pub(super) fn summary(root: String, project: model::Project) -> ProjectSummary {
    ProjectSummary {
        root,
        name: project.info.name,
        version: project.info.version,
        code_mode: model::target_profiles::require(&project.target.profile).map_or(0, |profile| profile.code_mode),
        target_profile: project.target.profile,
        cpu: project.target.cpu,
        toolchain: project.toolchain.id,
        entry: project.sources.entry,
        configurations: project.build.into_keys().collect(),
    }
}

/// An entry as the explorer names it: by its path below the project, with forward slashes.
fn file_entry(root: &Path, path: &Path, directory: bool) -> FileEntry {
    let relative = path
        .strip_prefix(root)
        .or_else(|_| path.strip_prefix(absolute_normalized(root)))
        .unwrap_or(path);
    FileEntry {
        name: path
            .file_name()
            .map(|name| name.to_string_lossy().into_owned())
            .unwrap_or_default(),
        path: wire::path(relative).replace('\\', "/"),
        directory,
    }
}

/// The code is what the window shows in its own language; the message is the English fallback.
fn recent_failure(code: &str, cause: std::io::Error) -> CommandError {
    let action = if code == "recent.load.failed" { "read" } else { "saved" };
    wire::error(
        CodedError::new(code, format!("The recent items could not be {action}: {cause}"))
            .with_arguments([cause.to_string()]),
    )
}
