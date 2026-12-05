//! Opening and saving the documents of the editor.

use std::path::{Path, PathBuf};

use idearm_domain::CodedError;
use idearm_domain::files::absolute_normalized;
use idearm_domain::files::text_decoding::{self, Charset, DecodedText, TextFormat};
use idearm_domain::port::DocumentFiles;

/// Reads and writes documents as text.
///
/// A document of a project is named by its path relative to the project folder, and the file it really is
/// must lie inside that folder: neither `..`, nor another spelling of the path, nor a link inside the
/// project leads out of it. A document opened on its own (Open File, or Save As for a new file) has no
/// project to stay inside, so it is named by its absolute path and may be any file the user can reach.
pub struct ManageDocuments<'a> {
    files: &'a dyn DocumentFiles,
}

impl<'a> ManageDocuments<'a> {
    pub fn new(files: &'a dyn DocumentFiles) -> Self {
        Self { files }
    }

    /// The text of a document and how it is stored.
    pub fn read(&self, project_root: Option<&Path>, path: &str) -> Result<DecodedText, CodedError> {
        Ok(text_decoding::decode(
            &self.files.read(&self.location(project_root, path)?)?,
        ))
    }

    /// The text of a document read in the encoding with this name, whatever its bytes look like. An unknown
    /// name is refused, so a file is never shown in an encoding nobody chose.
    pub fn read_as(&self, project_root: Option<&Path>, path: &str, encoding: &str) -> Result<DecodedText, CodedError> {
        let charset = Charset::named(encoding).ok_or_else(|| {
            CodedError::new("file.encoding.unknown", format!("Unknown encoding: {encoding}")).with_arguments([encoding])
        })?;
        Ok(text_decoding::decode_as(
            &self.files.read(&self.location(project_root, path)?)?,
            charset,
        ))
    }

    /// Writes the text in the encoding with this name (UTF-8 when the name is unknown), keeping the byte
    /// order mark and the line separator the file had.
    pub fn write(&self, project_root: Option<&Path>, path: &str, text: &str, encoding: &str) -> Result<(), CodedError> {
        let file = self.location(project_root, path)?;
        let charset = Charset::named(encoding).unwrap_or(Charset::Utf8);
        // Only a file that is not there is a new one; one that cannot be read is not overwritten blindly.
        let stored = if self.files.exists(&file) {
            text_decoding::decode(&self.files.read(&file)?).format
        } else {
            TextFormat::default()
        };
        let bytes = text_decoding::encode(text, &stored.with_charset(charset)).map_err(|unmappable| {
            let character = unmappable.character.to_string();
            CodedError::new("file.write.unmappable", unmappable.to_string()).with_arguments([
                path.to_string(),
                character,
                charset.display_name().to_string(),
            ])
        })?;
        self.files.write(&file, &bytes)
    }

    /// The file a document really is, checked to lie inside its project when it has one.
    fn location(&self, project_root: Option<&Path>, path: &str) -> Result<PathBuf, CodedError> {
        let Some(root) = project_root else {
            let file = Path::new(path);
            if !file.is_absolute() {
                return Err(
                    CodedError::new("file.path.relative", format!("Not an absolute path: {path}"))
                        .with_arguments([path]),
                );
            }
            return self.files.resolve(&absolute_normalized(file));
        };
        let root = absolute_normalized(root);
        // Both are resolved, so they are compared as the file system spells them and with links followed.
        let file = self.files.resolve(&absolute_normalized(&root.join(path)))?;
        let root = self.files.resolve(&root)?;
        if !file.starts_with(&root) || file == root {
            return Err(
                CodedError::new("file.outside-project", format!("Not inside the project: {path}"))
                    .with_arguments([path]),
            );
        }
        Ok(file)
    }
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;
    use std::sync::Mutex;

    use super::*;

    /// Files in memory on a file system that ignores letter case, as Windows does: a path is resolved to
    /// lower case, and through the links it was given.
    #[derive(Default)]
    struct MemoryFiles {
        files: Mutex<HashMap<PathBuf, Vec<u8>>>,
        /// Folders that are links, with what they point to.
        links: Vec<(PathBuf, PathBuf)>,
        /// Files that are there and cannot be read.
        locked: Vec<PathBuf>,
    }

    fn folded(path: &Path) -> PathBuf {
        PathBuf::from(path.to_string_lossy().to_lowercase())
    }

    impl MemoryFiles {
        fn put(&self, file: &Path, bytes: &[u8]) {
            self.files.lock().unwrap().insert(folded(file), bytes.to_vec());
        }

        fn get(&self, file: &Path) -> Option<Vec<u8>> {
            self.files.lock().unwrap().get(&folded(file)).cloned()
        }
    }

    impl DocumentFiles for MemoryFiles {
        fn resolve(&self, file: &Path) -> Result<PathBuf, CodedError> {
            let file = folded(file);
            let through = self.links.iter().find_map(|(link, target)| {
                file.strip_prefix(folded(link))
                    .ok()
                    .map(|below| folded(target).join(below))
            });
            Ok(through.unwrap_or(file))
        }

        fn exists(&self, file: &Path) -> bool {
            self.get(file).is_some() || self.locked.contains(&folded(file))
        }

        fn read(&self, file: &Path) -> Result<Vec<u8>, CodedError> {
            if self.locked.contains(&folded(file)) {
                return Err(CodedError::new("file.read.failed", "permission denied"));
            }
            self.get(file)
                .ok_or_else(|| CodedError::new("file.read.failed", "missing"))
        }

        fn write(&self, file: &Path, bytes: &[u8]) -> Result<(), CodedError> {
            self.put(file, bytes);
            Ok(())
        }
    }

    fn root() -> PathBuf {
        absolute_normalized(&std::env::temp_dir().join("idearm-documents").join("Project"))
    }

    #[test]
    fn a_project_document_is_read_by_its_relative_path() {
        let files = MemoryFiles::default();
        files.put(&root().join("src").join("main.asm"), b"mov ax, 1\r\n");

        let document = ManageDocuments::new(&files)
            .read(Some(&root()), "src/main.asm")
            .unwrap();

        assert_eq!(document.text, "mov ax, 1\n");
        assert_eq!(document.format.charset, Charset::Utf8);
    }

    #[test]
    fn a_path_that_leaves_the_project_is_refused_before_any_file_is_touched() {
        let files = MemoryFiles::default();
        let outside = root().parent().unwrap().join("secret.txt");
        files.put(&outside, b"secret");
        let documents = ManageDocuments::new(&files);

        for path in ["../secret.txt", "src/../../secret.txt", outside.to_str().unwrap(), ""] {
            let read = documents.read(Some(&root()), path).unwrap_err();
            assert_eq!(read.code, "file.outside-project", "{path}");
            let written = documents.write(Some(&root()), path, "changed", "utf-8").unwrap_err();
            assert_eq!(written.code, "file.outside-project", "{path}");
        }
        assert_eq!(files.get(&outside).unwrap(), b"secret");
    }

    #[test]
    fn an_absolute_path_inside_the_project_is_accepted_whatever_its_letter_case() {
        let files = MemoryFiles::default();
        let file = root().join("src").join("main.asm");
        files.put(&file, b"nop\n");
        let documents = ManageDocuments::new(&files);
        let (lower, upper) = (folded(&root()), PathBuf::from(file.to_string_lossy().to_uppercase()));

        assert_eq!(
            documents.read(Some(&root()), file.to_str().unwrap()).unwrap().text,
            "nop\n"
        );
        assert_eq!(
            documents.read(Some(&lower), upper.to_str().unwrap()).unwrap().text,
            "nop\n"
        );
        assert_eq!(documents.read(Some(&lower), "SRC/Main.ASM").unwrap().text, "nop\n");
    }

    #[test]
    fn a_link_inside_the_project_that_points_outside_it_is_refused() {
        let outside = root().parent().unwrap().join("elsewhere");
        let files = MemoryFiles {
            links: vec![(root().join("shared"), outside.clone())],
            ..MemoryFiles::default()
        };
        files.put(&outside.join("secret.txt"), b"secret");
        let documents = ManageDocuments::new(&files);

        assert_eq!(
            documents.read(Some(&root()), "shared/secret.txt").unwrap_err().code,
            "file.outside-project"
        );
        // A file that does not exist yet is judged by where its folder really is.
        let written = documents
            .write(Some(&root()), "shared/new.asm", "nop\n", "utf-8")
            .unwrap_err();
        assert_eq!(written.code, "file.outside-project");
        assert_eq!(files.get(&outside.join("new.asm")), None);
    }

    #[test]
    fn a_link_that_stays_inside_the_project_is_followed() {
        let files = MemoryFiles {
            links: vec![(root().join("alias"), root().join("src"))],
            ..MemoryFiles::default()
        };
        files.put(&root().join("src").join("main.asm"), b"nop\n");

        assert_eq!(
            ManageDocuments::new(&files)
                .read(Some(&root()), "alias/main.asm")
                .unwrap()
                .text,
            "nop\n"
        );
    }

    /// Open File and Save As work on a file that belongs to no project, wherever it is.
    #[test]
    fn a_document_without_a_project_is_any_file_named_by_its_absolute_path() {
        let files = MemoryFiles::default();
        let file = root().parent().unwrap().join("alone.asm");
        let documents = ManageDocuments::new(&files);

        documents.write(None, file.to_str().unwrap(), "nop\n", "utf-8").unwrap();

        assert_eq!(documents.read(None, file.to_str().unwrap()).unwrap().text, "nop\n");
        assert_eq!(
            documents.read(None, "alone.asm").unwrap_err().code,
            "file.path.relative"
        );
        assert_eq!(
            documents
                .write(None, "../alone.asm", "nop\n", "utf-8")
                .unwrap_err()
                .code,
            "file.path.relative"
        );
    }

    #[test]
    fn saving_keeps_the_line_separator_and_changes_the_encoding() {
        let files = MemoryFiles::default();
        let file = root().join("main.asm");
        files.put(&file, b"; a\r\n");

        ManageDocuments::new(&files)
            .write(Some(&root()), "main.asm", "; \u{f1}\n", "cp437")
            .unwrap();

        assert_eq!(files.get(&file).unwrap(), b"; \xA4\r\n");
    }

    #[test]
    fn a_file_is_reopened_in_the_encoding_the_user_names() {
        let files = MemoryFiles::default();
        // 0xA4 is U+00F1 in CP437 and U+00A4 in Windows-1252, the guess for bytes that are not UTF-8.
        files.put(&root().join("main.asm"), b"; a\xA4o\r\n");
        let documents = ManageDocuments::new(&files);

        assert_eq!(documents.read(Some(&root()), "main.asm").unwrap().text, "; a\u{a4}o\n");
        let reopened = documents.read_as(Some(&root()), "main.asm", "cp437").unwrap();
        assert_eq!(reopened.text, "; a\u{f1}o\n");
        assert_eq!(reopened.format.charset, Charset::Cp437);
        assert_eq!(reopened.format.line_separator.name(), "CRLF");
        assert_eq!(
            documents
                .read_as(Some(&root()), "main.asm", "klingon")
                .unwrap_err()
                .code,
            "file.encoding.unknown"
        );
    }

    #[test]
    fn a_file_that_is_there_and_cannot_be_read_is_not_saved_as_if_it_were_new() {
        let file = root().join("main.asm");
        let files = MemoryFiles {
            locked: vec![folded(&file)],
            ..MemoryFiles::default()
        };

        let failure = ManageDocuments::new(&files)
            .write(Some(&root()), "main.asm", "nop\n", "utf-8")
            .unwrap_err();

        assert_eq!(failure.code, "file.read.failed");
        assert_eq!(files.get(&file), None);
    }

    #[test]
    fn a_character_the_encoding_lacks_is_reported_and_nothing_is_written() {
        let files = MemoryFiles::default();

        let failure = ManageDocuments::new(&files)
            .write(Some(&root()), "main.asm", "\u{4e2d}", "cp437")
            .unwrap_err();

        assert_eq!(failure.code, "file.write.unmappable");
        assert!(files.files.lock().unwrap().is_empty());
    }
}
