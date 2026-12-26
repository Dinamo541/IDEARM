//! What the workbench showed and where its window was, each as a versioned UTF-8 JSON file in the
//! settings folder of the user.

use std::fs;
use std::io::{self, Write};
use std::path::{Path, PathBuf};

use idearm_domain::files::absolute_normalized;
use idearm_domain::model::{SessionDocument, WindowPlacement, WorkSession};
use serde_json::{Value, json};

const MAX_FILE_BYTES: u64 = 1024 * 1024;

fn invalid(message: &str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, message)
}

/// The content of a file written by [`write`], or `None` when there is no file yet. A file of another
/// version, or one that is not what was written, is an error.
fn read(file: &Path) -> io::Result<Option<Value>> {
    let size = match fs::metadata(file) {
        Ok(metadata) => metadata.len(),
        Err(missing) if missing.kind() == io::ErrorKind::NotFound => return Ok(None),
        Err(failure) => return Err(failure),
    };
    if size > MAX_FILE_BYTES {
        return Err(invalid("The file exceeds 1 MiB."));
    }
    let root: Value = serde_json::from_str(&fs::read_to_string(file)?)?;
    match root.get("version").and_then(Value::as_i64) {
        Some(1) => Ok(Some(root)),
        _ => Err(invalid("Unsupported or damaged file.")),
    }
}

/// A failed write never replaces the previous complete file.
fn write(file: &Path, mut root: Value) -> io::Result<()> {
    root["version"] = json!(1);
    let folder = file.parent().ok_or_else(|| invalid("The file needs a folder."))?;
    fs::create_dir_all(folder)?;
    // Written beside the file and moved over it; the temporary file is removed if anything fails.
    let mut temporary = tempfile::Builder::new()
        .prefix("session-")
        .suffix(".tmp")
        .tempfile_in(folder)?;
    temporary.write_all(serde_json::to_string_pretty(&root)?.as_bytes())?;
    temporary.persist(file).map_err(|failure| failure.error)?;
    Ok(())
}

fn text(node: &Value, field: &str) -> Option<String> {
    node.get(field)?.as_str().map(str::to_string)
}

fn number<T: TryFrom<i64>>(node: &Value, field: &str) -> Option<T> {
    T::try_from(node.get(field)?.as_i64()?).ok()
}

/// The folder, the documents and the carets of the last session.
#[derive(Debug)]
pub struct FileSessionStore {
    file: PathBuf,
}

impl FileSessionStore {
    pub fn new(file: impl AsRef<Path>) -> Self {
        Self {
            file: absolute_normalized(file.as_ref()),
        }
    }

    /// The session last saved; an empty one when none was.
    pub fn load(&self) -> io::Result<WorkSession> {
        let Some(root) = read(&self.file)? else {
            return Ok(WorkSession::default());
        };
        let document = |node: &Value| {
            Some(SessionDocument {
                project_root: text(node, "projectRoot"),
                path: text(node, "path")?,
                line: number(node, "line")?,
                column: number(node, "column")?,
            })
        };
        let documents = root
            .get("documents")
            .and_then(Value::as_array)
            .ok_or_else(|| invalid("No documents."))?;
        let documents: Vec<SessionDocument> = documents
            .iter()
            .map(|node| document(node).ok_or_else(|| invalid("Invalid document.")))
            .collect::<io::Result<_>>()?;
        let active = number::<usize>(&root, "active").filter(|active| *active < documents.len());
        Ok(WorkSession {
            folder: text(&root, "folder"),
            documents,
            active,
        })
    }

    pub fn save(&self, session: &WorkSession) -> io::Result<()> {
        let documents: Vec<Value> = session
            .documents
            .iter()
            .map(|document| {
                json!({
                    "projectRoot": document.project_root,
                    "path": document.path,
                    "line": document.line,
                    "column": document.column,
                })
            })
            .collect();
        write(
            &self.file,
            json!({ "folder": session.folder, "documents": documents, "active": session.active }),
        )
    }
}

/// Where the window was when it was last closed.
#[derive(Debug)]
pub struct FileWindowPlacementStore {
    file: PathBuf,
}

impl FileWindowPlacementStore {
    pub fn new(file: impl AsRef<Path>) -> Self {
        Self {
            file: absolute_normalized(file.as_ref()),
        }
    }

    /// The placement last saved, or `None` when none was.
    pub fn load(&self) -> io::Result<Option<WindowPlacement>> {
        let Some(root) = read(&self.file)? else {
            return Ok(None);
        };
        let placement = || {
            Some(WindowPlacement {
                x: number(&root, "x")?,
                y: number(&root, "y")?,
                width: number(&root, "width")?,
                height: number(&root, "height")?,
                maximized: root.get("maximized")?.as_bool()?,
            })
        };
        placement()
            .map(Some)
            .ok_or_else(|| invalid("Invalid window placement."))
    }

    pub fn save(&self, placement: &WindowPlacement) -> io::Result<()> {
        let WindowPlacement {
            x,
            y,
            width,
            height,
            maximized,
        } = *placement;
        write(
            &self.file,
            json!({ "x": x, "y": y, "width": width, "height": height, "maximized": maximized }),
        )
    }
}

/// The colour behind the page of the theme in use, so the next start can paint the window with it before
/// the page has loaded.
#[derive(Debug)]
pub struct FileWindowBackgroundStore {
    file: PathBuf,
}

impl FileWindowBackgroundStore {
    pub fn new(file: impl AsRef<Path>) -> Self {
        Self {
            file: absolute_normalized(file.as_ref()),
        }
    }

    /// The colour last saved as red, green and blue; `None` when none was or what is there is not one.
    pub fn load(&self) -> Option<[u8; 3]> {
        let root = read(&self.file).ok().flatten()?;
        parse_color(&text(&root, "background")?)
    }

    pub fn save(&self, color: [u8; 3]) -> io::Result<()> {
        let [red, green, blue] = color;
        write(
            &self.file,
            json!({ "background": format!("#{red:02x}{green:02x}{blue:02x}") }),
        )
    }
}

/// A colour written as `#rrggbb`, the way the themes of the page write theirs.
pub fn parse_color(text: &str) -> Option<[u8; 3]> {
    let digits = text.trim().strip_prefix('#')?;
    if digits.len() != 6 || !digits.is_ascii() {
        return None;
    }
    let part = |at: usize| u8::from_str_radix(&digits[at..at + 2], 16).ok();
    Some([part(0)?, part(2)?, part(4)?])
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::TempDir;

    fn session() -> WorkSession {
        let document = |project_root: Option<&str>, path: &str, line| SessionDocument {
            project_root: project_root.map(str::to_string),
            path: path.to_string(),
            line,
            column: 5,
        };
        WorkSession {
            folder: Some("C:/Cursos/Mi proyecto \u{e1}".into()),
            documents: vec![
                document(Some("C:/Cursos/Mi proyecto \u{e1}"), "src/main.asm", 12),
                document(None, "C:/x/a.asm", 1),
            ],
            active: Some(1),
        }
    }

    #[test]
    fn a_session_round_trips_across_instances_and_leaves_one_file() {
        let temp = TempDir::new();
        let file = temp.file("settings/session.json");
        assert_eq!(FileSessionStore::new(&file).load().unwrap(), WorkSession::default());
        FileSessionStore::new(&file).save(&session()).unwrap();
        assert_eq!(FileSessionStore::new(&file).load().unwrap(), session());
        assert_eq!(fs::read_dir(file.parent().unwrap()).unwrap().count(), 1);
    }

    #[test]
    fn a_damaged_session_is_an_error_and_an_active_tab_out_of_range_is_dropped() {
        let temp = TempDir::new();
        let store = FileSessionStore::new(temp.write("session.json", "{ not json"));
        assert!(store.load().is_err());
        let newer = FileSessionStore::new(temp.write("newer.json", r#"{"version": 2, "documents": []}"#));
        assert!(newer.load().is_err());
        let beyond =
            FileSessionStore::new(temp.write("beyond.json", r#"{"version": 1, "documents": [], "active": 3}"#));
        assert_eq!(beyond.load().unwrap(), WorkSession::default());
    }

    #[test]
    fn the_window_background_round_trips_and_anything_else_is_no_colour() {
        let temp = TempDir::new();
        let store = FileWindowBackgroundStore::new(temp.file("window-background.json"));
        assert_eq!(store.load(), None);
        store.save([0x1f, 0x1f, 0x1f]).unwrap();
        assert_eq!(store.load(), Some([0x1f, 0x1f, 0x1f]));
        assert_eq!(parse_color(" #F8f8F8 "), Some([0xf8, 0xf8, 0xf8]));
        for wrong in ["", "#fff", "1f1f1f", "#1f1f1g", "rgb(1, 2, 3)", "#1f1f1f00", "#ééé"] {
            assert_eq!(parse_color(wrong), None, "{wrong}");
        }
        fs::write(
            temp.file("window-background.json"),
            r#"{"version": 1, "background": "red"}"#,
        )
        .unwrap();
        assert_eq!(store.load(), None);
    }

    #[test]
    fn a_window_placement_round_trips_with_negative_coordinates() {
        let temp = TempDir::new();
        let store = FileWindowPlacementStore::new(temp.file("window.json"));
        assert_eq!(store.load().unwrap(), None);
        let placement = WindowPlacement {
            x: -1280,
            y: 40,
            width: 1100,
            height: 700,
            maximized: true,
        };
        store.save(&placement).unwrap();
        assert_eq!(store.load().unwrap(), Some(placement));
        fs::write(temp.file("window.json"), r#"{"version": 1, "x": 0}"#).unwrap();
        assert!(store.load().is_err());
    }
}
