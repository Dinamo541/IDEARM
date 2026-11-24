//! Opening a project and reading and writing its files.

use std::fs;
use std::path::{Path, PathBuf};

use idearm_application::ManageProjectFiles;
use idearm_contract::{CommandError, FileContent, FileEntry, ProjectSummary};
use idearm_domain::files::text_decoding::{self, Charset, TextFormat};
use idearm_domain::port::ProjectRepository;

use crate::{Shared, wire};

const CHARSETS: [Charset; 6] =
    [Charset::Utf8, Charset::Utf16Le, Charset::Utf16Be, Charset::Windows1252, Charset::Cp437, Charset::Cp850];

#[tauri::command]
pub fn open_project(backend: Shared<'_>, root: String) -> Result<ProjectSummary, CommandError> {
    let project = backend.services.projects.load(Path::new(&root)).map_err(wire::error)?;
    Ok(ProjectSummary {
        root,
        name: project.info.name,
        version: project.info.version,
        target_profile: project.target.profile,
        cpu: project.target.cpu,
        toolchain: project.toolchain.id,
        entry: project.sources.entry,
        configurations: project.build.into_keys().collect(),
    })
}

#[tauri::command]
pub fn list_directory(backend: Shared<'_>, project_root: String, path: String) -> Result<Vec<FileEntry>, CommandError> {
    let root = Path::new(&project_root);
    let children = ManageProjectFiles::new(&backend.services.files)
        .children(root, &root.join(&path))
        .map_err(wire::error)?;
    Ok(children
        .into_iter()
        .map(|entry| FileEntry {
            name: entry.name(),
            path: wire::path(entry.path.strip_prefix(root).unwrap_or(&entry.path)).replace('\\', "/"),
            directory: entry.directory,
        })
        .collect())
}

#[tauri::command]
pub fn read_file(project_root: Option<String>, path: String) -> Result<FileContent, CommandError> {
    let bytes = fs::read(location(project_root.as_deref(), &path)).map_err(|error| failure("file.read.failed", &path, error))?;
    let decoded = text_decoding::decode(&bytes);
    Ok(FileContent { path, text: decoded.text, encoding: decoded.format.charset.display_name().into() })
}

/// Writes the text in the given encoding, keeping the byte order mark and the line separator the file had.
#[tauri::command]
pub fn write_file(project_root: Option<String>, path: String, text: String, encoding: String) -> Result<(), CommandError> {
    let file = location(project_root.as_deref(), &path);
    let charset = CHARSETS
        .into_iter()
        .find(|charset| charset.display_name().eq_ignore_ascii_case(&encoding))
        .unwrap_or(Charset::Utf8);
    let stored = fs::read(&file).map_or_else(|_| TextFormat::default(), |bytes| text_decoding::decode(&bytes).format);
    let bytes = text_decoding::encode(&text, &stored.with_charset(charset)).map_err(|unmappable| CommandError {
        code: "file.write.unmappable".into(),
        message: unmappable.to_string(),
        arguments: vec![path.clone()],
    })?;
    fs::write(&file, bytes).map_err(|error| failure("file.write.failed", &path, error))
}

fn location(project_root: Option<&str>, path: &str) -> PathBuf {
    project_root.map_or_else(|| PathBuf::from(path), |root| Path::new(root).join(path))
}

fn failure(code: &str, path: &str, error: std::io::Error) -> CommandError {
    CommandError { code: code.into(), message: format!("{path}: {error}"), arguments: vec![path.into()] }
}
