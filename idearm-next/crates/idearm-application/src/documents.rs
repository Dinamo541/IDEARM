//! Opening and saving the documents of the editor.

use std::path::{Path, PathBuf};

use idearm_domain::CodedError;
use idearm_domain::files::absolute_normalized;
use idearm_domain::files::text_decoding::{self, Charset, DecodedText, TextFormat};
use idearm_domain::port::DocumentFiles;

const CHARSETS: [Charset; 6] =
    [Charset::Utf8, Charset::Utf16Le, Charset::Utf16Be, Charset::Windows1252, Charset::Cp437, Charset::Cp850];

/// Reads and writes documents as text. A document of a project is named by its path relative to the
/// project folder and must lie inside it; a document opened on its own is named by its absolute path.
pub struct ManageDocuments<'a> {
    files: &'a dyn DocumentFiles,
}

impl<'a> ManageDocuments<'a> {
    pub fn new(files: &'a dyn DocumentFiles) -> Self {
        Self { files }
    }

    /// The text of a document and how it is stored.
    pub fn read(&self, project_root: Option<&Path>, path: &str) -> Result<DecodedText, CodedError> {
        Ok(text_decoding::decode(&self.files.read(&location(project_root, path)?)?))
    }

    /// Writes the text in the encoding with this name (UTF-8 when the name is unknown), keeping the byte
    /// order mark and the line separator the file had.
    pub fn write(
        &self,
        project_root: Option<&Path>,
        path: &str,
        text: &str,
        encoding: &str,
    ) -> Result<(), CodedError> {
        let file = location(project_root, path)?;
        let charset = CHARSETS
            .into_iter()
            .find(|charset| charset.display_name().eq_ignore_ascii_case(encoding.trim()))
            .unwrap_or(Charset::Utf8);
        // A file that cannot be read yet is a new one.
        let stored = match self.files.read(&file) {
            Ok(bytes) => text_decoding::decode(&bytes).format,
            Err(_) => TextFormat::default(),
        };
        let bytes = text_decoding::encode(text, &stored.with_charset(charset)).map_err(|unmappable| {
            let character = unmappable.character.to_string();
            CodedError::new("file.write.unmappable", unmappable.to_string())
                .with_arguments([path.to_string(), character, charset.display_name().to_string()])
        })?;
        self.files.write(&file, &bytes)
    }
}

/// Where a document is, checked to lie inside its project.
fn location(project_root: Option<&Path>, path: &str) -> Result<PathBuf, CodedError> {
    let Some(root) = project_root else {
        let file = Path::new(path);
        if !file.is_absolute() {
            return Err(CodedError::new("file.path.relative", format!("Not an absolute path: {path}"))
                .with_arguments([path]));
        }
        return Ok(absolute_normalized(file));
    };
    let root = absolute_normalized(root);
    let file = absolute_normalized(&root.join(path));
    if !file.starts_with(&root) || file == root {
        return Err(CodedError::new("file.outside-project", format!("Not inside the project: {path}"))
            .with_arguments([path]));
    }
    Ok(file)
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;
    use std::sync::Mutex;

    use super::*;

    /// Files in memory, by path.
    #[derive(Default)]
    struct MemoryFiles(Mutex<HashMap<PathBuf, Vec<u8>>>);

    impl DocumentFiles for MemoryFiles {
        fn read(&self, file: &Path) -> Result<Vec<u8>, CodedError> {
            let files = self.0.lock().unwrap();
            files.get(file).cloned().ok_or_else(|| CodedError::new("file.read.failed", "missing"))
        }

        fn write(&self, file: &Path, bytes: &[u8]) -> Result<(), CodedError> {
            self.0.lock().unwrap().insert(file.to_path_buf(), bytes.to_vec());
            Ok(())
        }
    }

    fn root() -> PathBuf {
        absolute_normalized(&std::env::temp_dir().join("idearm-documents").join("project"))
    }

    #[test]
    fn a_project_document_is_read_by_its_relative_path() {
        let files = MemoryFiles::default();
        files.write(&root().join("src").join("main.asm"), b"mov ax, 1\r\n").unwrap();

        let document = ManageDocuments::new(&files).read(Some(&root()), "src/main.asm").unwrap();

        assert_eq!(document.text, "mov ax, 1\n");
        assert_eq!(document.format.charset, Charset::Utf8);
    }

    #[test]
    fn a_path_that_leaves_the_project_is_refused_before_any_file_is_touched() {
        let files = MemoryFiles::default();
        let outside = root().parent().unwrap().join("secret.txt");
        files.write(&outside, b"secret").unwrap();
        let documents = ManageDocuments::new(&files);

        for path in ["../secret.txt", "src/../../secret.txt", outside.to_str().unwrap(), ""] {
            let read = documents.read(Some(&root()), path).unwrap_err();
            assert_eq!(read.code, "file.outside-project", "{path}");
            let written = documents.write(Some(&root()), path, "changed", "utf-8").unwrap_err();
            assert_eq!(written.code, "file.outside-project", "{path}");
        }
        assert_eq!(files.read(&outside).unwrap(), b"secret");
    }

    #[test]
    fn an_absolute_path_inside_the_project_is_accepted() {
        let files = MemoryFiles::default();
        let file = root().join("main.asm");
        files.write(&file, b"nop\n").unwrap();

        let document = ManageDocuments::new(&files).read(Some(&root()), file.to_str().unwrap()).unwrap();

        assert_eq!(document.text, "nop\n");
    }

    #[test]
    fn a_document_without_a_project_needs_an_absolute_path() {
        let files = MemoryFiles::default();
        let file = root().join("alone.asm");
        let documents = ManageDocuments::new(&files);

        documents.write(None, file.to_str().unwrap(), "nop\n", "utf-8").unwrap();

        assert_eq!(documents.read(None, file.to_str().unwrap()).unwrap().text, "nop\n");
        assert_eq!(documents.read(None, "alone.asm").unwrap_err().code, "file.path.relative");
    }

    #[test]
    fn saving_keeps_the_line_separator_and_changes_the_encoding() {
        let files = MemoryFiles::default();
        let file = root().join("main.asm");
        files.write(&file, b"; a\r\n").unwrap();

        ManageDocuments::new(&files).write(Some(&root()), "main.asm", "; \u{f1}\n", "cp437").unwrap();

        assert_eq!(files.read(&file).unwrap(), b"; \xA4\r\n");
    }

    #[test]
    fn a_character_the_encoding_lacks_is_reported_and_nothing_is_written() {
        let files = MemoryFiles::default();

        let failure = ManageDocuments::new(&files).write(Some(&root()), "main.asm", "\u{4e2d}", "cp437").unwrap_err();

        assert_eq!(failure.code, "file.write.unmappable");
        assert!(files.0.lock().unwrap().is_empty());
    }
}
