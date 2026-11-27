//! The editor queries and the knowledge base. Each query sees the unsaved text of its document, and the
//! symbols of the project the document belongs to.

use std::path::Path;
use std::sync::{Arc, Mutex};

use idearm_application::editor::{self as queries, DocumentQuery, LintSource, VariableEvaluator, index_project};
use idearm_application::knowledge;
use idearm_contract::{
    CompletionItem, Diagnostic, DocumentRef, HoverInfo, KnowledgeEntry, KnowledgeSearchResult, Location, OutlineItem,
    TextPosition,
};
use idearm_domain::files::text_decoding::Charset;
use idearm_domain::port::ProjectRepository;
use idearm_language::Language;
use idearm_language::index::ProjectSymbolIndex;
use idearm_language::knowledge::{ArchitectureBitness, Corpus, Dialect};

use super::{Backend, locked, wire};

impl Backend {
    /// The symbols of a project, read from its sources the first time they are asked for.
    fn symbols_of(&self, project_root: &str) -> Arc<Mutex<ProjectSymbolIndex>> {
        let mut indexes = locked(&self.symbols);
        let index = indexes.entry(project_root.to_string()).or_insert_with(|| {
            let services = &self.services;
            Arc::new(Mutex::new(index_project(&services.files, &services.documents, Path::new(project_root))))
        });
        Arc::clone(index)
    }

    pub(super) fn forget_symbols(&self, project_root: &str) {
        locked(&self.symbols).remove(project_root);
    }

    /// Answers a query about a document, in the language of `locale`.
    fn query<T>(&self, document: &DocumentRef, locale: &str, answer: impl FnOnce(&DocumentQuery<'_>) -> T) -> T {
        // An unsaved document is known by the name on its tab.
        let path = document.path.as_deref().unwrap_or(&document.name);
        let language = Language::from_code(locale);
        let text = document.text.as_str();
        let Some(root) = document.project_root.as_deref() else {
            let mut index = ProjectSymbolIndex::default();
            index.update_file(path, text);
            return answer(&DocumentQuery { text, path, project: None, index: &index, language });
        };
        // A project that cannot be read still gets answers, as a document without one.
        let project = self.services.projects.load(Path::new(root)).ok();
        let symbols = self.symbols_of(root);
        let mut index = locked(&symbols);
        index.update_file(path, text);
        answer(&DocumentQuery { text, path, project: project.as_ref(), index: &index, language })
    }

    /// The text is checked as the editor holds it, so how the file is stored on disk is not known here.
    pub fn lint_document(&self, document: &DocumentRef) -> Vec<Diagnostic> {
        wire::diagnostics(self.query(document, "", |query| query.lint(&LintSource::default(), Charset::Utf8)))
    }

    pub fn complete(&self, document: &DocumentRef, position: TextPosition, locale: &str) -> Vec<CompletionItem> {
        let items = self.query(document, locale, |query| query.complete(position.line, position.column));
        items.into_iter().map(wire::completion).collect()
    }

    /// A variable shows its current value while a debug session of the project is running.
    pub fn hover(&self, document: &DocumentRef, position: TextPosition, locale: &str) -> Option<HoverInfo> {
        let session = document.project_root.as_deref().and_then(|root| self.tasks.debug_sessions_of(root).pop());
        let evaluate: &VariableEvaluator<'_> = &|file, line, size| {
            session.as_ref()?.evaluate_variable(file, line, size as usize).map(|value| value as i64)
        };
        self.query(document, locale, |query| query.hover(position.line, position.column, Some(evaluate)))
            .map(wire::hover)
    }

    pub fn outline(&self, document: &DocumentRef) -> Vec<OutlineItem> {
        queries::outline(&document.text).into_iter().map(wire::outline_item).collect()
    }

    pub fn definition(&self, document: &DocumentRef, position: TextPosition) -> Option<Location> {
        self.query(document, "", |query| query.definition(position.line, position.column)).map(wire::location)
    }

    pub fn references(&self, document: &DocumentRef, position: TextPosition) -> Vec<Location> {
        let found = self.query(document, "", |query| query.references(position.line, position.column));
        found.into_iter().map(wire::location).collect()
    }

    /// The best matches of the whole corpus, in the language of `locale`.
    pub fn search_knowledge(&self, query: &str, limit: usize, locale: &str) -> Vec<KnowledgeSearchResult> {
        let language = Language::from_code(locale);
        let found = knowledge::search_flat(Corpus::get(), query, language, ArchitectureBitness::All, Dialect::Common);
        found.into_iter().take(limit).map(wire::search_result).collect()
    }

    /// The entry an id or a word of a source names, in the language of `locale`.
    pub fn knowledge_entry(&self, reference: &str, locale: &str) -> Option<KnowledgeEntry> {
        knowledge::entry(Corpus::get(), reference, Language::from_code(locale)).map(wire::knowledge_entry)
    }
}
