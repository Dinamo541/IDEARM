//! The editor queries as an open document asks them: by a position in its text, for the target of its project.

use std::path::Path;

use idearm_domain::diagnostic::{Diagnostic, Location};
use idearm_domain::files::text_decoding::{self, Charset};
use idearm_domain::model::{Project, target_profiles};
use idearm_domain::port::{DocumentFiles, GENERATED_MARKER, ProjectFiles};
use idearm_language::Language;
use idearm_language::index::ProjectSymbolIndex;
use idearm_language::knowledge::{CompatibilityContext, CpuGeneration};

use super::{
    CompletionItem, ExplainRequest, HoverInfo, LintSource, VariableEvaluator, complete, definition, explain, hover,
    references,
};
use crate::compatibility_context;

/// The CPU a document outside a project is written for.
const DEFAULT_CPU: &str = "8086";

/// The word a position touches, and the part of it before the position. Lines and columns are 1-based, and
/// columns count UTF-16 code units, as the editor does. A word is a name as Assembly writes it, with the `.`
/// of a directive, the `%` of a NASM one and the `@` and `$` of predefined symbols.
pub fn word_at(text: &str, line: u32, column: u32) -> Option<(&str, &str)> {
    let source = text.lines().nth(line.checked_sub(1)? as usize)?;
    let wanted = column.checked_sub(1)?;
    // The byte the column stands before; a column past the end stands at the end.
    let mut units = 0;
    let at = source
        .char_indices()
        .find(|(_, character)| {
            let before = units;
            units += character.len_utf16() as u32;
            before >= wanted
        })
        .map_or(source.len(), |(index, _)| index);
    let in_word = |character: char| character.is_alphanumeric() || "_@$?.%".contains(character);
    let start = source[..at].rfind(|character| !in_word(character)).map_or(0, |index| {
        index + source[index..].chars().next().map_or(1, char::len_utf8)
    });
    let end = source[at..]
        .find(|character| !in_word(character))
        .map_or(source.len(), |index| at + index);
    (start < end).then(|| (&source[start..end], &source[start..at]))
}

/// The symbols of every source of a project: its `.asm` and `.inc` files, outside the folders the IDE
/// generates. Paths are relative to the project, with forward slashes. What cannot be read is left out.
pub fn index_project(
    files: &dyn ProjectFiles,
    documents: &dyn DocumentFiles,
    project_root: &Path,
) -> ProjectSymbolIndex {
    let mut index = ProjectSymbolIndex::default();
    let mut pending = vec![project_root.to_path_buf()];
    while let Some(folder) = pending.pop() {
        if folder != project_root && files.exists(&folder.join(GENERATED_MARKER)) {
            continue;
        }
        for entry in files.list(&folder).unwrap_or_default() {
            if entry.directory {
                pending.push(entry.path);
                continue;
            }
            let name = entry.name().to_lowercase();
            let source = name.ends_with(".asm") || name.ends_with(".inc");
            let (Ok(relative), true) = (entry.path.strip_prefix(project_root), source) else {
                continue;
            };
            if let Ok(bytes) = documents.read(&entry.path) {
                index.update_file(&relative.to_string_lossy(), &text_decoding::decode(&bytes).text);
            }
        }
    }
    index
}

/// A document and what its queries are answered with.
pub struct DocumentQuery<'a> {
    /// The text in the editor, saved or not.
    pub text: &'a str,
    /// The path the document is reported with: relative to its project, or its tab name when it has none.
    pub path: &'a str,
    /// The project the document belongs to, which decides the target.
    pub project: Option<&'a Project>,
    /// The symbols the document can refer to, the document's own included.
    pub index: &'a ProjectSymbolIndex,
    pub language: Language,
}

impl DocumentQuery<'_> {
    fn cpu(&self) -> &str {
        self.project.map_or(DEFAULT_CPU, |project| project.target.cpu.as_str())
    }

    /// What the document is written for. Outside a project that is DOS real mode on an 8086.
    fn context(&self) -> CompatibilityContext {
        match self.project {
            Some(project) => compatibility_context(
                target_profiles::require(&project.target.profile).ok().as_ref(),
                Some(&project.target.cpu),
                Some(&project.toolchain),
                Some(&project.debug),
                None,
            ),
            None => CompatibilityContext::for_cpu(CpuGeneration::parse(DEFAULT_CPU)),
        }
    }

    /// The educational warnings of the document. `charset` is how it is stored.
    pub fn lint(&self, linter: &LintSource, charset: Charset) -> Vec<Diagnostic> {
        // A document outside a project, or of a project whose target is unknown, is checked as a DOS program.
        let dos_target = self
            .project
            .and_then(|project| target_profiles::require(&project.target.profile).ok())
            .is_none_or(|profile| profile.is_dos());
        linter.execute(
            self.text,
            self.path,
            Some(self.cpu()),
            Some(self.index),
            dos_target,
            charset,
        )
    }

    /// What can be written at the position, given what was typed of the word before it.
    pub fn complete(&self, line: u32, column: u32) -> Vec<CompletionItem> {
        let prefix = word_at(self.text, line, column).map_or("", |(_, prefix)| prefix);
        complete(prefix, Some(&self.context()), self.language, Some(self.index))
    }

    /// What is known about the word at the position. `evaluator` reads a variable of a paused debug session.
    pub fn hover(&self, line: u32, column: u32, evaluator: Option<&VariableEvaluator<'_>>) -> Option<HoverInfo> {
        let (word, _) = word_at(self.text, line, column)?;
        hover(word, self.language, Some(self.index), evaluator).or_else(|| {
            let context = self.context();
            let request = ExplainRequest {
                text: word,
                line: 1,
                column: 1,
                language: self.language,
                context: Some(&context),
                symbol_index: Some(self.index),
            };
            explain(&request).map(|explanation| explanation.to_hover_info())
        })
    }

    /// Where the symbol at the position is defined.
    pub fn definition(&self, line: u32, column: u32) -> Option<Location> {
        definition(word_at(self.text, line, column)?.0, self.index)
    }

    /// Every place that mentions the symbol at the position.
    pub fn references(&self, line: u32, column: u32) -> Vec<Location> {
        word_at(self.text, line, column).map_or_else(Vec::new, |(word, _)| references(word, self.index))
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;
    use std::path::PathBuf;

    use super::*;
    use crate::editor::HoverKind;
    use idearm_domain::CodedError;
    use idearm_domain::model::TargetSelection;
    use idearm_domain::port::{Deletion, Entry, FileWatch};

    const PROGRAM: &str = "\
.model small
.data
counter dw 0
.code
main proc
    mov ax, 10h
    call do_work
    mov ax, 4c00h
    int 21h
main endp
end main
";

    fn index_of(path: &str, text: &str) -> ProjectSymbolIndex {
        let mut index = ProjectSymbolIndex::default();
        index.update_file(path, text);
        index
    }

    fn query<'a>(index: &'a ProjectSymbolIndex, project: Option<&'a Project>, language: Language) -> DocumentQuery<'a> {
        DocumentQuery {
            text: PROGRAM,
            path: "src/main.asm",
            project,
            index,
            language,
        }
    }

    #[test]
    fn the_word_at_a_position_and_what_was_typed_of_it() {
        assert_eq!(word_at("    mov ax, 10h", 1, 6), Some(("mov", "m")));
        assert_eq!(word_at("    mov ax, 10h", 1, 8), Some(("mov", "mov")));
        assert_eq!(word_at("    mov ax, 10h", 1, 5), Some(("mov", "")));
        assert_eq!(word_at(".model small", 1, 3), Some((".model", ".m")));
        assert_eq!(word_at("mov ax, @data", 1, 14), Some(("@data", "@data")));
        assert_eq!(word_at("a\nmov ax, 1", 2, 2), Some(("mov", "m")));
    }

    #[test]
    fn a_position_outside_a_word_has_none() {
        assert_eq!(word_at("mov ax, 10h", 1, 8), None);
        assert_eq!(word_at("mov", 2, 1), None);
        assert_eq!(word_at("mov", 0, 1), None);
        assert_eq!(word_at("mov", 1, 0), None);
        assert_eq!(word_at("", 1, 1), None);
    }

    #[test]
    fn columns_count_utf16_units() {
        // The emoji is two UTF-16 units and four UTF-8 bytes; the accented letter is one unit and two bytes.
        let line = "; \u{1F600} a\u{f1}o mov";
        assert_eq!(word_at(line, 1, 6), Some(("a\u{f1}o", "")));
        assert_eq!(word_at(line, 1, 11), Some(("mov", "m")));
        assert_eq!(word_at(line, 1, 40), Some(("mov", "mov")));
    }

    #[test]
    fn hover_reads_the_word_under_the_cursor_in_the_language_asked_for() {
        let index = index_of("src/main.asm", PROGRAM);

        let english = query(&index, None, Language::English).hover(6, 6, None).unwrap();
        let spanish = query(&index, None, Language::Spanish).hover(6, 6, None).unwrap();

        assert_eq!(english.kind, HoverKind::Instruction);
        assert!(english.title.starts_with("MOV"));
        assert_ne!(english.description, spanish.description);
        let entry = crate::knowledge::entry_id(idearm_language::knowledge::Corpus::get(), "MOV");
        assert_eq!(english.knowledge_id.as_deref(), entry);
    }

    #[test]
    fn hover_on_a_symbol_says_where_it_is_defined_and_links_nothing() {
        let index = index_of("src/main.asm", PROGRAM);

        let hover = query(&index, None, Language::English).hover(3, 2, None).unwrap();

        assert_eq!(hover.kind, HoverKind::SymbolInfo);
        assert_eq!(hover.symbol.unwrap().line, 3);
        assert_eq!(hover.knowledge_id, None);
    }

    #[test]
    fn hover_on_blank_space_is_nothing() {
        let index = index_of("src/main.asm", PROGRAM);
        assert_eq!(query(&index, None, Language::English).hover(6, 2, None), None);
    }

    #[test]
    fn completion_uses_the_typed_prefix_the_symbols_and_the_language() {
        let index = index_of("src/main.asm", "counter dw 0\n    mov ax, cou\n");
        let text = "counter dw 0\n    mov ax, cou\n    mo";
        let complete = |language| DocumentQuery {
            text,
            path: "src/main.asm",
            project: None,
            index: &index,
            language,
        };

        let symbols = complete(Language::English).complete(2, 16);
        assert!(symbols.iter().any(|item| item.label == "counter"), "{symbols:?}");

        let detail = |language| {
            let items = complete(language).complete(3, 7);
            items
                .into_iter()
                .find(|item| item.label.eq_ignore_ascii_case("MOV"))
                .unwrap()
                .detail
                .unwrap()
        };
        assert_ne!(detail(Language::English), detail(Language::Spanish));
    }

    #[test]
    fn completion_leaves_out_what_the_target_of_the_project_lacks() {
        let index = ProjectSymbolIndex::default();
        let offers_rax = |project: Option<&Project>| {
            let language = Language::English;
            let query = DocumentQuery {
                text: "ra",
                path: "main.asm",
                project,
                index: &index,
                language,
            };
            query
                .complete(1, 3)
                .iter()
                .any(|item| item.label.eq_ignore_ascii_case("RAX"))
        };
        let win64 = Project {
            target: TargetSelection::new("win-pe64-console", "x86-64"),
            ..Project::hello("NATIVE")
        };

        assert!(offers_rax(Some(&win64)));
        assert!(!offers_rax(Some(&Project::hello("DOS"))));
        assert!(!offers_rax(None));
    }

    #[test]
    fn definition_and_references_follow_the_symbol_under_the_cursor() {
        let mut index = index_of("src/main.asm", PROGRAM);
        index.update_file("src/work.asm", "do_work proc\n    inc counter\n    ret\ndo_work endp\n");
        let query = query(&index, None, Language::English);

        let definition = query.definition(7, 12).unwrap();
        assert_eq!((definition.path.as_str(), definition.line), ("src/work.asm", Some(1)));
        let references = query.references(3, 1);
        assert!(
            references
                .iter()
                .any(|found| found.path == "src/work.asm" && found.line == Some(2)),
            "{references:?}"
        );
        assert_eq!(query.definition(6, 6), None);
    }

    #[test]
    fn a_dos_document_is_warned_about_a_missing_exit_and_a_native_one_is_not() {
        let text = ".model small\n.code\nmain proc\n  mov ax, @data\nmain endp\nend main\n";
        let index = index_of("main.asm", text);
        let codes = |project: Option<&Project>| {
            let query = DocumentQuery {
                text,
                path: "main.asm",
                project,
                index: &index,
                language: Language::English,
            };
            let found = query.lint(&LintSource::default(), Charset::Utf8);
            found.into_iter().map(|diagnostic| diagnostic.code).collect::<Vec<_>>()
        };
        let win64 = Project {
            target: TargetSelection::new("win-pe64-console", "x86-64"),
            ..Project::hello("NATIVE")
        };

        assert!(codes(None).contains(&"lint.missing-exit".to_string()));
        assert!(codes(Some(&Project::hello("DOS"))).contains(&"lint.missing-exit".to_string()));
        assert!(!codes(Some(&win64)).contains(&"lint.missing-exit".to_string()));
    }

    /// A project tree in memory: folders by path with their entries, and the bytes of each file.
    #[derive(Default)]
    struct Tree {
        folders: BTreeMap<PathBuf, Vec<Entry>>,
        files: BTreeMap<PathBuf, Vec<u8>>,
    }

    impl Tree {
        fn with(root: &Path, files: &[(&str, &str)]) -> Self {
            let mut tree = Self::default();
            for (relative, text) in files {
                let file = crate::paths::resolve(root, relative);
                tree.files.insert(file.clone(), text.as_bytes().to_vec());
                let mut child = file;
                let mut directory = false;
                while let Some(parent) = child.parent().filter(|_| child != root).map(Path::to_path_buf) {
                    let entries = tree.folders.entry(parent.clone()).or_default();
                    if !entries.iter().any(|entry| entry.path == child) {
                        entries.push(Entry { path: child, directory });
                    }
                    (child, directory) = (parent, true);
                }
            }
            tree
        }
    }

    impl DocumentFiles for Tree {
        fn resolve(&self, file: &Path) -> Result<PathBuf, CodedError> {
            Ok(file.to_path_buf())
        }

        fn exists(&self, file: &Path) -> bool {
            self.files.contains_key(file)
        }

        fn read(&self, file: &Path) -> Result<Vec<u8>, CodedError> {
            self.files
                .get(file)
                .cloned()
                .ok_or_else(|| CodedError::new("file.read.failed", "missing"))
        }

        fn write(&self, _file: &Path, _bytes: &[u8]) -> Result<(), CodedError> {
            unreachable!("indexing never writes")
        }
    }

    impl ProjectFiles for Tree {
        fn list(&self, directory: &Path) -> Result<Vec<Entry>, CodedError> {
            Ok(self.folders.get(directory).cloned().unwrap_or_default())
        }

        fn exists(&self, path: &Path) -> bool {
            self.files.contains_key(path) || self.folders.contains_key(path)
        }

        fn is_directory(&self, path: &Path) -> bool {
            self.folders.contains_key(path)
        }

        fn is_same_entry(&self, first: &Path, second: &Path) -> bool {
            first == second
        }

        fn create_file(&self, _file: &Path) -> Result<PathBuf, CodedError> {
            unreachable!("indexing never writes")
        }

        fn create_directory(&self, _directory: &Path) -> Result<PathBuf, CodedError> {
            unreachable!("indexing never writes")
        }

        fn rename(&self, _source: &Path, _target: &Path) -> Result<PathBuf, CodedError> {
            unreachable!("indexing never writes")
        }

        fn trash_available(&self) -> bool {
            false
        }

        fn delete(&self, _target: &Path, _permanently: bool) -> Result<Deletion, CodedError> {
            unreachable!("indexing never writes")
        }

        fn watch(
            &self,
            _root: &Path,
            _on_change: Box<dyn Fn() + Send + Sync>,
        ) -> Result<Box<dyn FileWatch>, CodedError> {
            unreachable!("indexing never watches")
        }
    }

    #[test]
    fn a_project_index_holds_its_sources_and_skips_generated_folders() {
        let root = Path::new("project");
        let tree = Tree::with(
            root,
            &[
                ("src/main.asm", "main proc\nmain endp\n"),
                ("src/lib/macros.INC", "show macro\nendm\n"),
                ("notes.txt", "helper proc\n"),
                ("build/.idearm-generated", "IDEARM generated directory\n"),
                ("build/debug/copy.asm", "stale proc\nstale endp\n"),
            ],
        );

        let index = index_project(&tree, &tree, root);

        assert_eq!(
            index.find_definition("main").map(|found| found.file_path.as_str()),
            Some("src/main.asm")
        );
        assert_eq!(
            index.find_definition("show").map(|found| found.file_path.as_str()),
            Some("src/lib/macros.INC")
        );
        assert!(index.find_definition("helper").is_none() && index.find_definition("stale").is_none());
        assert_eq!(index.file_count(), 2);
    }
}
