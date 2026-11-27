//! One entity of the knowledge corpus as the Academic Center reads it: what it is, the parts that describe it
//! and the entities it points to.

use idearm_language::Language;
use idearm_language::knowledge::{ConceptEntry, Corpus};

use super::search::{KnowledgeEntity, KnowledgeEntityKind};
use crate::editor::{self, HoverInfo};

/// A titled part of an entry, such as its syntax or an example.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KnowledgeSection {
    pub title: String,
    pub text: String,
    /// The text is Assembly source or a table, to be shown in a fixed-width face.
    pub code: bool,
}

/// Another entry this one points to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KnowledgeLink {
    pub id: String,
    pub title: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KnowledgeEntry {
    pub id: String,
    pub title: String,
    pub subtitle: String,
    pub kind: KnowledgeEntityKind,
    pub summary: String,
    pub sections: Vec<KnowledgeSection>,
    pub related: Vec<KnowledgeLink>,
}

/// The entity a reference names: an id of the corpus, or a word as it is written in a source (a mnemonic or
/// one of its aliases, a directive, a register or one of its views). Letter case does not matter for a word.
pub fn find<'a>(corpus: &'a Corpus, reference: &str) -> Option<KnowledgeEntity<'a>> {
    let reference = reference.trim();
    if reference.is_empty() {
        return None;
    }
    None.or_else(|| corpus.find_instruction(reference).map(KnowledgeEntity::Instruction))
        .or_else(|| editor::find_syntax_item(corpus, reference).map(KnowledgeEntity::Syntax))
        .or_else(|| corpus.find_register(reference).map(KnowledgeEntity::Register))
        .or_else(|| corpus.find_service(reference).map(KnowledgeEntity::Service))
        .or_else(|| find_concept(corpus, reference).map(KnowledgeEntity::Concept))
}

/// The id of the entry that documents a word, for a link from the editor to the Academic Center.
pub fn entry_id<'a>(corpus: &'a Corpus, reference: &str) -> Option<&'a str> {
    Some(match find(corpus, reference)? {
        KnowledgeEntity::Instruction(instruction) => &instruction.id,
        KnowledgeEntity::Register(register) => &register.id,
        KnowledgeEntity::Syntax(item) => &item.id,
        KnowledgeEntity::Service(service) => &service.id,
        KnowledgeEntity::Concept(concept) => &concept.id,
    })
}

/// The entry of a reference in the given language, or `None` when the corpus does not document it.
pub fn entry(corpus: &Corpus, reference: &str, language: Language) -> Option<KnowledgeEntry> {
    let title = |english: &str, spanish: &str| language.pick(english, spanish).to_owned();
    let section = |title: String, text: &str, code: bool| {
        (!text.trim().is_empty()).then(|| KnowledgeSection { title, text: text.to_owned(), code })
    };
    let syntax = |text: &str| section(title("Syntax", "Sintaxis"), text, true);
    let description = |text: &str| section(title("Description", "Descripción"), text, false);
    let example = |text: &str| section(title("Example", "Ejemplo"), text, true);
    // Registers and syntax items are described by the text the editor shows for them.
    let from_hover = |hover: Option<HoverInfo>| {
        let hover = hover?;
        Some([
            syntax(hover.syntax.as_deref().unwrap_or_default()),
            description(hover.description.as_deref().unwrap_or_default()),
            example(hover.example.as_deref().unwrap_or_default()),
        ])
    };
    let sections = |parts: Option<[Option<KnowledgeSection>; 3]>| parts.into_iter().flatten().flatten().collect();
    // The corpus points to an instruction by its mnemonic and to anything else by its id.
    let link = |reference: &str| {
        let title = match find(corpus, reference)? {
            KnowledgeEntity::Instruction(instruction) => instruction.mnemonic.clone(),
            KnowledgeEntity::Register(register) => register.name.clone(),
            KnowledgeEntity::Syntax(item) => item.token.clone(),
            KnowledgeEntity::Service(service) => service_title(&service.vector, &service.selector.value),
            KnowledgeEntity::Concept(concept) => title(&concept.title_en, &concept.title_es),
        };
        Some(KnowledgeLink { id: entry_id(corpus, reference)?.to_owned(), title })
    };

    let entity = find(corpus, reference)?;
    let kind = match entity {
        KnowledgeEntity::Instruction(_) => KnowledgeEntityKind::Instruction,
        KnowledgeEntity::Register(_) => KnowledgeEntityKind::Register,
        KnowledgeEntity::Syntax(_) => KnowledgeEntityKind::Syntax,
        KnowledgeEntity::Service(_) => KnowledgeEntityKind::Service,
        KnowledgeEntity::Concept(_) => KnowledgeEntityKind::Concept,
    };
    Some(match entity {
        KnowledgeEntity::Instruction(instruction) => KnowledgeEntry {
            id: instruction.id.clone(),
            title: instruction.mnemonic.clone(),
            subtitle: instruction.category.display_name(language).to_owned(),
            kind,
            summary: instruction.summary(language).to_owned(),
            sections: [
                syntax(&instruction.syntax_variants.join("\n")),
                description(instruction.description(language)),
                section(title("Flags", "Banderas"), &instruction.flag_summary.format_table(), true),
                example(&instruction.example),
            ]
            .into_iter()
            .flatten()
            .collect(),
            related: instruction.related.iter().filter_map(|related| link(&related.id)).collect(),
        },
        KnowledgeEntity::Register(register) => KnowledgeEntry {
            id: register.id.clone(),
            title: register.name.clone(),
            subtitle: register.group.description().to_owned(),
            kind,
            summary: corpus.localize(&register.conventional_use, language).to_owned(),
            sections: sections(from_hover(editor::hover(&register.name, language, None, None))),
            related: Vec::new(),
        },
        KnowledgeEntity::Syntax(item) => KnowledgeEntry {
            id: item.id.clone(),
            title: item.token.clone(),
            subtitle: item.syntax_class.name().to_owned(),
            kind,
            summary: title(&item.summary_en, &item.summary_es),
            sections: sections(Some([
                None,
                description(language.pick(&item.description_en, &item.description_es)),
                example(&item.example),
            ])),
            related: Vec::new(),
        },
        KnowledgeEntity::Service(service) => KnowledgeEntry {
            id: service.id.clone(),
            title: service_title(&service.vector, &service.selector.value),
            subtitle: format!("{} {}", service.environment, service.vector_status.description()),
            kind,
            summary: title(&service.summary_en, &service.summary_es),
            sections: sections(Some([
                None,
                description(language.pick(&service.description_en, &service.description_es)),
                example(&service.example),
            ])),
            related: Vec::new(),
        },
        KnowledgeEntity::Concept(concept) => KnowledgeEntry {
            id: concept.id.clone(),
            title: title(&concept.title_en, &concept.title_es),
            subtitle: concept.category.clone(),
            kind,
            summary: title(&concept.summary_en, &concept.summary_es),
            sections: sections(Some([
                None,
                description(language.pick(&concept.content_en, &concept.content_es)),
                None,
            ])),
            related: concept
                .related_instructions
                .iter()
                .chain(&concept.related_concepts)
                .filter_map(|id| link(id))
                .collect(),
        },
    })
}

/// A service as a program calls it, such as `INT 21h AH=09h`.
pub(super) fn service_title(vector: &str, selector: &str) -> String {
    let function = if selector.trim().is_empty() { String::new() } else { format!(" AH={selector}") };
    format!("INT {vector}{function}")
}

/// A concept by its id, or by the last part of it, as a hover names it.
fn find_concept<'a>(corpus: &'a Corpus, reference: &str) -> Option<&'a ConceptEntry> {
    let suffix = format!(".{}", reference.to_lowercase());
    corpus.concepts().iter().find(|concept| concept.id.eq_ignore_ascii_case(reference) || concept.id.ends_with(&suffix))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry_of(reference: &str, language: Language) -> KnowledgeEntry {
        entry(Corpus::get(), reference, language).unwrap_or_else(|| panic!("no entry for '{reference}'"))
    }

    #[test]
    fn a_mnemonic_in_any_case_opens_its_instruction() {
        let mov = entry_of("mov", Language::English);

        assert_eq!(mov.title, "MOV");
        assert_eq!(mov.kind, KnowledgeEntityKind::Instruction);
        assert!(!mov.summary.is_empty());
        let titles: Vec<&str> = mov.sections.iter().map(|section| section.title.as_str()).collect();
        assert!(titles.contains(&"Syntax") && titles.contains(&"Description"), "{titles:?}");
        assert!(mov.sections.iter().all(|section| !section.text.trim().is_empty()));
    }

    #[test]
    fn the_id_of_an_entry_opens_the_same_entry() {
        let by_word = entry_of("MOV", Language::English);

        assert_eq!(entry_id(Corpus::get(), "mov"), Some(by_word.id.as_str()));
        assert_eq!(entry_of(&by_word.id, Language::English), by_word);
    }

    #[test]
    fn an_entry_is_written_in_the_language_asked_for() {
        let english = entry_of("MOV", Language::English);
        let spanish = entry_of("MOV", Language::Spanish);

        assert_ne!(english.summary, spanish.summary);
        assert!(spanish.sections.iter().any(|section| section.title == "Sintaxis"));
    }

    #[test]
    fn registers_their_views_and_directives_have_entries() {
        assert_eq!(entry_of("ax", Language::English).kind, KnowledgeEntityKind::Register);
        assert_eq!(entry_of("ah", Language::English).title, "AH");
        assert_eq!(entry_of(".model", Language::English).kind, KnowledgeEntityKind::Syntax);
    }

    #[test]
    fn every_search_result_opens_an_entry_with_its_id() {
        use idearm_language::knowledge::{ArchitectureBitness, Dialect};

        let corpus = Corpus::get();
        for query in ["mov", "ax", "segment", "21h", "stack"] {
            let results =
                super::super::search_flat(corpus, query, Language::English, ArchitectureBitness::All, Dialect::Common);
            assert!(!results.is_empty(), "{query}");
            for result in results {
                let found = entry(corpus, &result.id, Language::English);
                assert_eq!(found.map(|entry| entry.id), Some(result.id.clone()), "{query}");
            }
        }
    }

    #[test]
    fn related_entries_are_links_that_open() {
        let corpus = Corpus::get();
        let with_links = corpus
            .concepts()
            .iter()
            .filter_map(|concept| entry(corpus, &concept.id, Language::English))
            .find(|entry| !entry.related.is_empty())
            .expect("some concept has related entries");

        for link in &with_links.related {
            assert!(!link.title.is_empty());
            let opened = entry(corpus, &link.id, Language::English).map(|entry| entry.id);
            assert_eq!(opened.as_deref(), Some(link.id.as_str()));
        }
    }

    #[test]
    fn what_the_corpus_does_not_document_has_no_entry() {
        assert_eq!(entry(Corpus::get(), "my_label", Language::English), None);
        assert_eq!(entry(Corpus::get(), "  ", Language::English), None);
        assert_eq!(entry_id(Corpus::get(), "0Ah"), None);
    }
}
