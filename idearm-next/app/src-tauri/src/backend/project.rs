//! Opening a project, reading and writing its files, and the recent items.

use std::path::Path;
use std::sync::Mutex;

use idearm_application::recent_items::ManageRecentItems;
use idearm_application::{ManageDocuments, ManageProjectFiles};
use idearm_contract::{CommandError, FileContent, FileEntry, ProjectSummary, RecentItem, RecentKind};
use idearm_domain::CodedError;
use idearm_domain::model;
use idearm_domain::port::ProjectRepository;

use super::{Backend, wire};

/// One change of the recent items at a time: each one reads the list, changes it and writes it back.
static RECENT_ITEMS: Mutex<()> = Mutex::new(());

impl Backend {
    pub fn open_project(&self, root: String) -> Result<ProjectSummary, CommandError> {
        let project = self.services.projects.load(Path::new(&root)).map_err(wire::error)?;
        // Its sources are read again by the next editor query, in case they changed while it was closed.
        self.forget_symbols(&root);
        Ok(ProjectSummary {
            root,
            name: project.info.name,
            version: project.info.version,
            code_mode: model::target_profiles::require(&project.target.profile).map_or(0, |profile| profile.code_mode),
            target_profile: project.target.profile,
            cpu: project.target.cpu,
            toolchain: project.toolchain.id,
            entry: project.sources.entry,
            configurations: project.build.into_keys().collect(),
        })
    }

    pub fn list_directory(&self, project_root: &str, path: &str) -> Result<Vec<FileEntry>, CommandError> {
        let root = Path::new(project_root);
        let children =
            ManageProjectFiles::new(&self.services.files).children(root, &root.join(path)).map_err(wire::error)?;
        Ok(children
            .into_iter()
            .map(|entry| FileEntry {
                name: entry.name(),
                path: wire::path(entry.path.strip_prefix(root).unwrap_or(&entry.path)).replace('\\', "/"),
                directory: entry.directory,
            })
            .collect())
    }

    /// `path` is relative to the project, or absolute when there is none; it never leaves the project.
    pub fn read_file(&self, project_root: Option<&str>, path: String) -> Result<FileContent, CommandError> {
        let decoded = ManageDocuments::new(&self.services.documents)
            .read(project_root.map(Path::new), &path)
            .map_err(wire::error)?;
        Ok(FileContent { path, text: decoded.text, encoding: decoded.format.charset.display_name().into() })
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

    /// The projects and files the user opened, most recent first.
    pub fn list_recent_items(&self) -> Result<Vec<RecentItem>, CommandError> {
        let items = self.recent_items().list().map_err(|cause| recent_failure("recent.load.failed", cause))?;
        Ok(items.iter().map(wire::recent_item).collect())
    }

    /// Returns the list after the change.
    pub fn add_recent_item(&self, kind: RecentKind, path: &str) -> Result<Vec<RecentItem>, CommandError> {
        let opened = model::RecentItem::new(wire::recent_kind(kind), path);
        let _one_at_a_time = RECENT_ITEMS.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        let items = self.recent_items().add(opened).map_err(|cause| recent_failure("recent.save.failed", cause))?;
        Ok(items.iter().map(wire::recent_item).collect())
    }

    /// Remembers a file the user opened in the editor; `path` is as in [`Self::read_file`]. Reading a file
    /// for any other reason does not make it a recent item. Returns the list after the change.
    pub fn remember_opened_file(&self, project_root: Option<&str>, path: &str) -> Result<Vec<RecentItem>, CommandError> {
        let _one_at_a_time = RECENT_ITEMS.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        let items = self
            .recent_items()
            .add_file(project_root.map(Path::new), path)
            .map_err(|cause| recent_failure("recent.save.failed", cause))?;
        Ok(items.iter().map(wire::recent_item).collect())
    }

    pub fn clear_recent_items(&self) -> Result<(), CommandError> {
        self.recent_items().clear().map_err(|cause| recent_failure("recent.save.failed", cause))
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
