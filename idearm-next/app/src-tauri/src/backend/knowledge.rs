//! The knowledge base as the Academic Center asks for it: a layer under a filter, a search, an entry and the
//! reference works behind them. The texts come in the language of `locale`.

use idearm_application::knowledge::{self, KnowledgeEntityKind};
use idearm_contract as wire;
use idearm_language::Language;
use idearm_language::catalog::InstructionCategory;
use idearm_language::knowledge::{
    ArchitectureBitness, Corpus, Dialect, ReferenceWork, RegisterGroup, SyntaxClass, reference_works,
};

use super::Backend;

impl Backend {
    /// The best matches of the whole corpus in the context of the filter: its architecture, CPU, dialect and
    /// backend. The filter of a layer does not narrow a search.
    pub fn search_knowledge(
        &self,
        query: &str,
        limit: usize,
        locale: &str,
        filter: Option<&wire::KnowledgeFilter>,
    ) -> Vec<wire::KnowledgeSearchResult> {
        let filter = knowledge::KnowledgeFilter {
            query: query.to_owned(),
            ..filter.map(self::filter).unwrap_or_default()
        };
        let found = knowledge::search_in_context(Corpus::get(), &filter, Language::from_code(locale));
        found.into_iter().take(limit).map(search_result).collect()
    }

    /// One layer of the corpus as the filter leaves it. A kind the corpus does not have is an empty layer.
    pub fn browse_knowledge(&self, kind: &str, filter: &wire::KnowledgeFilter, locale: &str) -> wire::KnowledgeCatalog {
        let Some(kind) = KnowledgeEntityKind::from_id(kind) else {
            return wire::KnowledgeCatalog {
                items: Vec::new(),
                facets: Vec::new(),
                total: 0,
            };
        };
        let catalog = knowledge::browse(Corpus::get(), kind, &self::filter(filter), Language::from_code(locale));
        wire::KnowledgeCatalog {
            items: catalog.items.into_iter().map(search_result).collect(),
            facets: catalog
                .facets
                .into_iter()
                .map(|facet| wire::KnowledgeFacet {
                    value: facet.value.into(),
                    label: facet.label.into(),
                })
                .collect(),
            total: count(catalog.total),
        }
    }

    /// The entry an id or a word of a source names, and whether the Academic Center shows it under the filter:
    /// in the list of its layer, or in the search results when the filter has a text.
    pub fn knowledge_entry(
        &self,
        reference: &str,
        locale: &str,
        filter: Option<&wire::KnowledgeFilter>,
    ) -> Option<wire::KnowledgeEntry> {
        let corpus = Corpus::get();
        let language = Language::from_code(locale);
        let entity = knowledge::find(corpus, reference)?;
        let shown_by_filter = filter.is_none_or(|filter| self::filter(filter).shows(corpus, entity, language));
        Some(entry(knowledge::entry_of(corpus, entity, language), shown_by_filter))
    }

    /// The reference works of annex G and the works the corpus cites.
    pub fn knowledge_sources(&self) -> Vec<wire::ReferenceWork> {
        reference_works(Corpus::get()).into_iter().map(reference_work).collect()
    }
}

fn count(size: usize) -> u32 {
    u32::try_from(size).unwrap_or(u32::MAX)
}

/// The filter the UI holds. A name the corpus does not have filters nothing.
fn filter(filter: &wire::KnowledgeFilter) -> knowledge::KnowledgeFilter {
    let named = |name: &Option<String>| {
        name.as_deref()
            .map(str::trim)
            .filter(|name| !name.is_empty())
            .map(str::to_uppercase)
    };
    knowledge::KnowledgeFilter {
        query: filter.query.clone(),
        bitness: ArchitectureBitness::from_bits(filter.bitness),
        cpu: filter.cpu.as_deref().and_then(knowledge::cpu_level),
        backend: filter
            .backend
            .as_deref()
            .map(str::trim)
            .filter(|backend| !backend.is_empty())
            .map(str::to_lowercase),
        dialect: Dialect::from_name(filter.dialect.trim().to_uppercase().as_str()).unwrap_or(Dialect::Common),
        category: named(&filter.category).and_then(|name| InstructionCategory::parse(&name)),
        register_group: named(&filter.register_group).and_then(|name| RegisterGroup::from_name(&name)),
        syntax_class: named(&filter.syntax_class).and_then(|name| SyntaxClass::from_name(&name)),
    }
}

fn search_result(result: knowledge::KnowledgeSearchResult<'_>) -> wire::KnowledgeSearchResult {
    wire::KnowledgeSearchResult {
        kind: result.kind().id().into(),
        id: result.id,
        title: result.title,
        subtitle: result.subtitle,
        subtitle_code: result.subtitle_code,
        summary: result.summary,
        score: i32::try_from(result.score).unwrap_or(i32::MAX),
    }
}

fn item(item: knowledge::KnowledgeItem) -> wire::KnowledgeItem {
    wire::KnowledgeItem {
        tag: item.tag.into(),
        label: item.label,
        text: item.text,
        value: item.value,
        link: item.link,
        items: item.items.into_iter().map(self::item).collect(),
    }
}

fn entry(entry: knowledge::KnowledgeEntry, shown_by_filter: bool) -> wire::KnowledgeEntry {
    wire::KnowledgeEntry {
        id: entry.id,
        title: entry.title,
        kind: entry.kind.id().into(),
        summary: entry.summary,
        badges: entry.badges.into_iter().map(item).collect(),
        sections: entry
            .sections
            .into_iter()
            .map(|section| wire::KnowledgeSection {
                kind: section.kind.id().into(),
                items: section.items.into_iter().map(item).collect(),
            })
            .collect(),
        related: entry
            .related
            .into_iter()
            .map(|link| wire::KnowledgeLink {
                id: link.id,
                title: link.title,
            })
            .collect(),
        sources: entry
            .sources
            .into_iter()
            .map(|source| wire::KnowledgeSource {
                citation: source.citation,
                work_key: source.work_key,
                work: source.work,
                status: source.status.map(str::to_owned),
                inferred: source.inferred,
                section: source.section,
                page: source.page,
                detail: source.detail,
            })
            .collect(),
        shown_by_filter,
    }
}

fn reference_work(work: ReferenceWork) -> wire::ReferenceWork {
    let annex = work.annex;
    let datum = |read: fn(&idearm_language::knowledge::AnnexWork) -> &'static str| {
        annex.map(read).unwrap_or_default().to_owned()
    };
    wire::ReferenceWork {
        key: work.key,
        annex_section: annex.map(|annex| annex.annex_section.to_owned()),
        author: datum(|annex| annex.author),
        title: datum(|annex| annex.title),
        original_title: datum(|annex| annex.original_title),
        edition: datum(|annex| annex.edition),
        pages: datum(|annex| annex.pages),
        url: datum(|annex| annex.url),
        revision: datum(|annex| annex.revision),
        note: datum(|annex| annex.note),
        status: annex.map(|annex| annex.status.id().to_owned()),
        inferred: annex.is_some_and(|annex| annex.inferred),
        citation_count: count(work.citation_count),
        citations: work.citations,
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;
    use std::time::Duration;

    use idearm_application::knowledge::{BACKENDS, CPU_LEVELS, FLAG_EFFECT_CODES, SectionKind};
    use idearm_language::knowledge::{
        ANNEX_WORKS, Availability, OperandAccess, PedagogicalLevel, SourceStatus, VectorStatus, corpus_citations,
    };

    use super::*;
    use crate::backend::composition::Composition;

    fn backend() -> Backend {
        let settings = std::env::temp_dir().join(format!("idearm-knowledge-{}", std::process::id()));
        Backend::new(Composition::with(&settings, Duration::from_secs(60)))
    }

    fn neutral() -> wire::KnowledgeFilter {
        wire::KnowledgeFilter {
            query: String::new(),
            bitness: 0,
            cpu: None,
            dialect: "COMMON".into(),
            backend: None,
            category: None,
            register_group: None,
            syntax_class: None,
        }
    }

    fn titles(catalog: &wire::KnowledgeCatalog) -> Vec<&str> {
        catalog.items.iter().map(|item| item.title.as_str()).collect()
    }

    #[test]
    fn every_layer_is_browsed_and_each_of_its_items_opens_an_entry_of_that_kind() {
        let backend = backend();
        for kind in KnowledgeEntityKind::ALL {
            let catalog = backend.browse_knowledge(kind.id(), &neutral(), "es");
            assert!(!catalog.items.is_empty(), "the {} layer is empty", kind.id());
            assert_eq!(catalog.total as usize, catalog.items.len());
            let first = &catalog.items[0];
            let entry = backend.knowledge_entry(&first.id, "es", None).expect("an entry");
            assert_eq!((entry.id.as_str(), entry.kind.as_str()), (first.id.as_str(), kind.id()));
            assert!(entry.shown_by_filter);
        }
        assert!(
            backend
                .browse_knowledge("no-such-layer", &neutral(), "en")
                .items
                .is_empty()
        );
    }

    #[test]
    fn the_filter_of_the_ui_narrows_a_layer_and_names_its_values_in_the_language_asked_for() {
        let backend = backend();
        let sixteen = wire::KnowledgeFilter {
            bitness: 16,
            register_group: Some("G1_GENERAL".into()),
            ..neutral()
        };

        let registers = backend.browse_knowledge("register", &sixteen, "es");
        assert!(
            titles(&registers).contains(&"AX") && !titles(&registers).contains(&"RAX"),
            "{:?}",
            titles(&registers)
        );
        assert!(!titles(&registers).contains(&"DS"), "DS is a segment register");
        assert!(
            registers
                .facets
                .iter()
                .any(|facet| facet.value == "G3_SEGMENT" && facet.label == "Registros de segmento")
        );
        let masm = wire::KnowledgeFilter {
            dialect: "masm".into(),
            ..neutral()
        };
        assert!(
            backend.browse_knowledge("syntax", &masm, "en").items.len()
                < backend.browse_knowledge("syntax", &neutral(), "en").items.len()
        );
        let unknown = wire::KnowledgeFilter {
            category: Some("NO_SUCH".into()),
            dialect: "?".into(),
            ..neutral()
        };
        assert_eq!(
            backend.browse_knowledge("instruction", &unknown, "en").items.len(),
            backend.browse_knowledge("instruction", &neutral(), "en").items.len()
        );
    }

    #[test]
    fn the_search_keeps_the_architecture_and_the_dialect_of_the_filter() {
        let backend = backend();
        let found = |filter: Option<&wire::KnowledgeFilter>| backend.search_knowledge("rax", 20, "en", filter);

        assert!(found(None).iter().any(|result| result.title == "RAX"));
        assert!(found(Some(&neutral())).iter().any(|result| result.title == "RAX"));
        let sixteen = wire::KnowledgeFilter {
            bitness: 16,
            ..neutral()
        };
        assert!(found(Some(&sixteen)).iter().all(|result| result.title != "RAX"));
    }

    // Review point 1: a search does not list one layer, and what it finds never resets the filters.
    #[test]
    fn a_search_ignores_the_filter_of_a_layer_and_every_hit_is_shown_by_its_filter() {
        let backend = backend();
        let strings = wire::KnowledgeFilter {
            category: Some("STRINGS".into()),
            bitness: 16,
            dialect: "MASM".into(),
            ..neutral()
        };
        let found = backend.search_knowledge("mov", 60, "en", Some(&strings));
        assert!(
            found.iter().any(|result| result.title == "MOV"),
            "MOV is not a string instruction, and is found"
        );

        for (query, filter) in [
            ("mov", strings),
            (
                "CF",
                wire::KnowledgeFilter {
                    bitness: 16,
                    ..neutral()
                },
            ),
        ] {
            let typed = wire::KnowledgeFilter {
                query: query.into(),
                ..filter
            };
            let hits = backend.search_knowledge(query, 60, "en", Some(&typed));
            assert!(!hits.is_empty(), "{query}");
            for hit in hits {
                let entry = backend.knowledge_entry(&hit.id, "en", Some(&typed)).unwrap();
                assert!(
                    entry.shown_by_filter,
                    "opening {} from the search for '{query}' would reset the filters",
                    hit.id
                );
            }
        }
        let flags = wire::KnowledgeFilter {
            query: "CF".into(),
            bitness: 16,
            ..neutral()
        };
        assert!(
            backend
                .search_knowledge("CF", 60, "en", Some(&flags))
                .iter()
                .any(|result| result.title == "FLAGS")
        );
    }

    #[test]
    fn the_cpu_and_the_backend_of_the_filter_narrow_the_lists_and_the_search() {
        let backend = backend();
        let old = wire::KnowledgeFilter {
            cpu: Some("8086".into()),
            ..neutral()
        };
        let instructions = backend.browse_knowledge("instruction", &old, "en");
        assert!(titles(&instructions).contains(&"MOV") && !titles(&instructions).contains(&"BSF"));
        assert!(
            backend
                .search_knowledge("push", 60, "en", Some(&old))
                .iter()
                .all(|result| result.title != "PUSHA")
        );
        assert!(
            !backend
                .knowledge_entry("BSF", "en", Some(&old))
                .unwrap()
                .shown_by_filter
        );
        assert!(
            backend
                .knowledge_entry("MOV", "en", Some(&old))
                .unwrap()
                .shown_by_filter
        );

        let emulator = wire::KnowledgeFilter {
            backend: Some("emu8086".into()),
            ..neutral()
        };
        let all = backend.browse_knowledge("service", &neutral(), "en");
        let run = backend.browse_knowledge("service", &emulator, "en");
        assert!(!run.items.is_empty() && run.items.len() < all.items.len());
        let hidden = all.items.iter().find(|item| !run.items.contains(item)).unwrap();
        assert!(
            !backend
                .knowledge_entry(&hidden.id, "en", Some(&emulator))
                .unwrap()
                .shown_by_filter
        );
    }

    /// The UI offers the CPUs and the backends by name: each one it offers is one the backend reads.
    #[test]
    fn the_ui_offers_the_cpus_and_the_backends_the_backend_reads() {
        let center = include_str!("../../../src/academic/center.ts");
        let listed = |name: &str| -> Vec<String> {
            let list = center
                .split(&format!("export const {name} = ["))
                .nth(1)
                .and_then(|rest| rest.split(']').next());
            let list = list.unwrap_or_else(|| panic!("center.ts has no {name}"));
            list.split(',')
                .map(|item| item.trim().trim_matches('"').to_owned())
                .filter(|item| !item.is_empty())
                .collect()
        };
        assert_eq!(
            listed("CPUS"),
            CPU_LEVELS.iter().map(|level| level.display_name()).collect::<Vec<_>>()
        );
        assert_eq!(listed("BACKENDS"), BACKENDS);
    }

    #[test]
    fn a_project_tells_the_width_of_the_code_its_target_assembles() {
        let example = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../examples/hello");
        let project = backend().open_project(example.to_string_lossy().into_owned()).unwrap();
        assert_eq!((project.target_profile.as_str(), project.code_mode), ("dos-exe-16", 16));
    }

    #[test]
    fn an_entry_says_whether_the_filter_of_the_lists_shows_it() {
        let backend = backend();
        let sixteen = wire::KnowledgeFilter {
            bitness: 16,
            ..neutral()
        };
        let shown = |reference: &str| {
            backend
                .knowledge_entry(reference, "en", Some(&sixteen))
                .unwrap()
                .shown_by_filter
        };

        assert!(shown("AX"));
        assert!(!shown("RAX"));
        assert!(!shown("SYSCALL"));
        assert!(backend.knowledge_entry("RAX", "en", None).unwrap().shown_by_filter);
    }

    #[test]
    fn an_entry_carries_its_sections_its_badges_and_its_sources() {
        let backend = backend();
        let div = backend.knowledge_entry("div", "es", None).unwrap();

        assert_eq!((div.title.as_str(), div.kind.as_str()), ("DIV", "instruction"));
        assert!(
            div.badges
                .iter()
                .any(|badge| badge.tag == "category" && badge.label == "Aritmética")
        );
        assert!(
            div.sections
                .iter()
                .any(|section| section.kind == "forms" && !section.items[0].items.is_empty())
        );
        let irvine = div
            .sources
            .iter()
            .find(|source| source.work_key == "src.irvine.5e-es")
            .expect("Irvine");
        assert!(irvine.work.contains("5th ed.") && irvine.page.is_some(), "{irvine:?}");
        let json = serde_json::to_value(&div).unwrap();
        assert!(json["shownByFilter"].as_bool().unwrap());
        assert!(json["sources"][0]["workKey"].is_string());
    }

    /// Every work of the Sources page comes from annex G or from a citation of the corpus, with the annex's data
    /// unchanged; the language crate checks those data against the annex itself.
    #[test]
    fn the_sources_page_lists_the_works_of_annex_g_and_the_works_the_corpus_cites() {
        let works = backend().knowledge_sources();
        let cited: BTreeSet<&str> = corpus_citations(Corpus::get()).into_iter().collect();

        for annex in ANNEX_WORKS {
            let listed = works
                .iter()
                .find(|work| work.annex_section.is_some() && work.key == annex.key());
            let listed = listed.unwrap_or_else(|| panic!("{} is not listed", annex.title));
            assert_eq!(
                (
                    listed.author.as_str(),
                    listed.edition.as_str(),
                    listed.pages.as_str(),
                    listed.revision.as_str()
                ),
                (annex.author, annex.edition, annex.pages, annex.revision)
            );
            assert_eq!(listed.status.as_deref(), Some(annex.status.id()));
            assert_eq!((listed.inferred, listed.note.as_str()), (annex.inferred, annex.note));
        }
        // Review point 4: the volume 2 of the Intel manual is the row the annex did not consult, the links the
        // annex does not state are marked, and the citations of the other volumes carry no status.
        let by_key = |key: &str| {
            works
                .iter()
                .find(|work| work.key == key)
                .unwrap_or_else(|| panic!("{key} is not listed"))
        };
        let volume_2 = by_key("src.intel-sdm.093#vol2");
        assert_eq!(
            (volume_2.title.as_str(), volume_2.status.as_deref(), volume_2.inferred),
            ("Intel SDM, volume 2 (PDF)", Some("pending"), true)
        );
        assert!(volume_2.citation_count > 300 && volume_2.citations.iter().all(|citation| citation.contains("#vol2")));
        assert_eq!(
            (
                by_key("src.intel-sdm.093").status.as_deref(),
                by_key("src.intel-sdm.093").inferred
            ),
            (None, false)
        );
        assert_eq!(by_key("Intel SDM (official page)").citation_count, 0);
        assert!(by_key("src.stallings.7e-es").inferred && by_key("src.nasm.3.02").inferred);
        assert!(!by_key("src.irvine.5e-es").inferred);
        for work in works.iter().filter(|work| work.inferred) {
            assert!(!work.citations.is_empty(), "{} marks a link it does not have", work.key);
        }
        for work in &works {
            assert!(
                work.annex_section.is_some() || !work.citations.is_empty(),
                "{} has no origin",
                work.key
            );
            if work.annex_section.is_none() {
                let data = [
                    &work.author,
                    &work.title,
                    &work.edition,
                    &work.pages,
                    &work.url,
                    &work.revision,
                ];
                assert!(
                    data.iter().all(|datum| datum.is_empty()),
                    "{} has data no file gives",
                    work.key
                );
            }
            assert!(
                work.citations.iter().all(|citation| cited.contains(citation.as_str())),
                "{}",
                work.key
            );
        }
        assert_eq!(
            works.iter().map(|work| work.citation_count as usize).sum::<usize>(),
            corpus_citations(Corpus::get()).len()
        );
    }

    /// The UI titles the codes the backend sends: a code without a text in both bundles fails here.
    #[test]
    fn every_code_an_entry_carries_has_a_text_in_both_languages() {
        let bundles = [
            ("en", include_str!("../../../src/i18n/en.json")),
            ("es", include_str!("../../../src/i18n/es.json")),
        ];
        let mut keys: Vec<String> = Vec::new();
        let mut add = |prefix: &str, codes: &mut dyn Iterator<Item = &str>| {
            keys.extend(codes.map(|code| format!("academic.{prefix}.{code}")));
        };
        add("kind", &mut KnowledgeEntityKind::ALL.iter().map(|kind| kind.id()));
        add("layer", &mut KnowledgeEntityKind::ALL.iter().map(|kind| kind.id()));
        add("section", &mut SectionKind::ALL.iter().map(|kind| kind.id()));
        add("level", &mut PedagogicalLevel::ALL.iter().map(|level| level.name()));
        add(
            "availability",
            &mut Availability::ALL.iter().map(|status| status.name()),
        );
        add("flag.effect", &mut FLAG_EFFECT_CODES.iter().copied());
        add(
            "flag.full",
            &mut ["O", "D", "I", "T", "S", "Z", "A", "P", "C"].into_iter(),
        );
        add(
            "bitness",
            &mut ArchitectureBitness::ALL.iter().map(|bitness| bitness.code()),
        );
        add(
            "sources.status",
            &mut SourceStatus::ALL.iter().map(|status| status.id()),
        );
        add(
            "vectorStatus",
            &mut VectorStatus::ALL.iter().map(|status| status.name()),
        );
        add("access", &mut OperandAccess::ALL.iter().map(|access| access.name()));
        add("backend", &mut BACKENDS.iter().copied());
        // The categories of the concepts are free codes of the corpus: each one in use needs its text.
        let topics: BTreeSet<&str> = Corpus::get()
            .concepts()
            .iter()
            .map(|concept| concept.category.as_str())
            .collect();
        add("topic", &mut topics.into_iter());

        for (language, bundle) in bundles {
            let texts: serde_json::Value = serde_json::from_str(bundle).unwrap();
            for key in &keys {
                assert!(
                    texts[key].as_str().is_some_and(|text| !text.trim().is_empty()),
                    "{language}.json lacks {key}"
                );
            }
        }
    }
}
