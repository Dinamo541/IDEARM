//! Browsing the knowledge corpus layer by layer, the way the Academic Center lists it (ADR-016): every kind of
//! entity is a layer, and one set of filters narrows them all.
//!
//! A filter has three parts, and what the Academic Center lists decides which of them apply:
//!
//! - the **context** (architecture, CPU, dialect and execution backend, the compatibility context of ADR-014)
//!   applies to every list, the layers and the search results alike;
//! - the **layer filter** (the category of an instruction, the group of a register, the class of a syntax item)
//!   narrows the list of its own layer only. The three are kept side by side, so changing layer does not lose
//!   them, and none of them applies to the search, which crosses every layer;
//! - the **text** of the search box replaces the lists by what the search finds for it.

use idearm_language::Language;
use idearm_language::catalog::{CpuLevel, InstructionCategory};
use idearm_language::knowledge::{ArchitectureBitness, VectorStatus};
use idearm_language::knowledge::{Availability, BackendAvailability, Corpus, Dialect, RegisterGroup, SyntaxClass};

use super::entry::{summary_of, title_of};
use super::search::{KnowledgeEntity, KnowledgeEntityKind, KnowledgeSearchResult, normalize, search_flat};

/// The CPUs the filter offers, oldest first.
pub const CPU_LEVELS: &[CpuLevel] = &[
    CpuLevel::Cpu8086,
    CpuLevel::Cpu80186,
    CpuLevel::Cpu80286,
    CpuLevel::Cpu80386,
    CpuLevel::Cpu80486,
    CpuLevel::Pentium,
    CpuLevel::P6,
    CpuLevel::X86_64,
];

/// The execution backends the filter offers: those the corpus says cannot run something. For any other backend
/// the corpus only records what is available, and what is not recorded is unknown, never unavailable (ADR-014).
pub const BACKENDS: &[&str] = &["emu8086"];

/// The CPU level with this display name, such as `80386` or `x86-64`.
pub fn cpu_level(name: &str) -> Option<CpuLevel> {
    CPU_LEVELS
        .iter()
        .copied()
        .find(|level| level.display_name().eq_ignore_ascii_case(name.trim()))
}

/// What narrows the lists of the Academic Center. The default narrows nothing.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KnowledgeFilter {
    /// The text of the search box.
    pub query: String,
    pub bitness: ArchitectureBitness,
    /// The CPU the instructions must run on: one that needs a later CPU is not listed.
    pub cpu: Option<CpuLevel>,
    /// `Dialect::Common` for every dialect.
    pub dialect: Dialect,
    /// The execution backend, such as `emu8086`: what the corpus says it cannot run is not listed.
    pub backend: Option<String>,
    pub category: Option<InstructionCategory>,
    pub register_group: Option<RegisterGroup>,
    pub syntax_class: Option<SyntaxClass>,
}

impl Default for KnowledgeFilter {
    fn default() -> Self {
        Self {
            query: String::new(),
            bitness: ArchitectureBitness::All,
            cpu: None,
            dialect: Dialect::Common,
            backend: None,
            category: None,
            register_group: None,
            syntax_class: None,
        }
    }
}

/// Whether the corpus says the backend cannot run what these availabilities belong to.
fn unavailable_on(availability: &[BackendAvailability], backend: &str) -> bool {
    availability
        .iter()
        .any(|a| a.backend.eq_ignore_ascii_case(backend) && a.status == Availability::Unavailable)
}

impl KnowledgeFilter {
    /// Whether anything is narrowed.
    pub fn is_active(&self) -> bool {
        Self {
            query: self.query.trim().to_owned(),
            ..self.clone()
        } != Self::default()
    }

    fn is_searching(&self) -> bool {
        !self.query.trim().is_empty()
    }

    /// Whether the entity exists in the context of the filter: its architecture, CPU, dialect and backend.
    pub fn in_context(&self, entity: KnowledgeEntity<'_>) -> bool {
        let any_dialect = self.dialect == Dialect::Common;
        let backend = self.backend.as_deref().filter(|backend| !backend.trim().is_empty());
        match entity {
            KnowledgeEntity::Instruction(instruction) => {
                self.bitness.supports_instruction(instruction)
                    && self.cpu.is_none_or(|cpu| instruction.min_cpu_gen.to_cpu_level() <= cpu)
                    && (any_dialect
                        || instruction.recognized_by.is_empty()
                        || instruction.recognized_by.contains(&self.dialect))
                    // An instruction is out when the backend runs none of its forms.
                    && backend.is_none_or(|backend| {
                        instruction.forms.is_empty()
                            || !instruction.forms.iter().all(|form| unavailable_on(&form.availability, backend))
                    })
            }
            KnowledgeEntity::Register(register) => self.bitness.supports_register(register),
            KnowledgeEntity::Syntax(item) => {
                self.bitness.supports_syntax_item(item) && (any_dialect || item.supports_dialect(self.dialect))
            }
            // Real-mode DOS and BIOS services do not exist in 64-bit long mode; the exceptions of the CPU do.
            KnowledgeEntity::Service(service) => {
                (self.bitness != ArchitectureBitness::Bits64 || service.vector_status == VectorStatus::ArchitecturalCpu)
                    && backend.is_none_or(|backend| !unavailable_on(&service.availability, backend))
            }
            KnowledgeEntity::Concept(_) | KnowledgeEntity::Path(_) => true,
        }
    }

    /// Whether the filter of the entity's own layer lets it through.
    fn in_layer_filter(&self, entity: KnowledgeEntity<'_>) -> bool {
        match entity {
            KnowledgeEntity::Instruction(instruction) => {
                self.category.is_none_or(|category| instruction.category == category)
            }
            KnowledgeEntity::Register(register) => self.register_group.is_none_or(|group| register.group == group),
            KnowledgeEntity::Syntax(item) => self.syntax_class.is_none_or(|class| item.syntax_class == class),
            _ => true,
        }
    }

    /// Whether the text of the filter is found in what a list shows of the entity.
    fn mentions(&self, corpus: &Corpus, entity: KnowledgeEntity<'_>) -> bool {
        let query = normalize(&self.query);
        let found = |texts: &[&str]| query.is_empty() || texts.iter().any(|text| normalize(text).contains(&query));
        match entity {
            KnowledgeEntity::Instruction(instruction) => instruction.matches(&self.query),
            KnowledgeEntity::Register(register) => {
                found(&[
                    &register.name,
                    &register.id,
                    corpus.localize(&register.conventional_use, Language::English),
                    corpus.localize(&register.conventional_use, Language::Spanish),
                ]) || register.views.iter().any(|view| found(&[&view.name]))
            }
            KnowledgeEntity::Syntax(item) => found(&[&item.token, &item.id, &item.summary_es, &item.summary_en]),
            KnowledgeEntity::Service(service) => found(&[
                &title_of(entity, Language::English),
                &service.id,
                &service.summary_en,
                &service.summary_es,
            ]),
            KnowledgeEntity::Concept(concept) => found(&[
                &concept.id,
                &concept.title_en,
                &concept.title_es,
                &concept.summary_en,
                &concept.summary_es,
            ]),
            KnowledgeEntity::Path(path) => found(&[
                &path.id,
                &path.title_en,
                &path.title_es,
                &path.objective_en,
                &path.objective_es,
            ]),
        }
    }

    /// Whether the list of its layer has the entity under this filter: context, layer filter and text.
    pub fn admits(&self, corpus: &Corpus, entity: KnowledgeEntity<'_>) -> bool {
        self.in_context(entity) && self.in_layer_filter(entity) && self.mentions(corpus, entity)
    }

    /// Whether the Academic Center is showing the entity under this filter. With an empty search box that is
    /// the list of its layer; with a text it is the search results, which cross every layer, so the layer
    /// filters do not count and the text is matched the way the search matches it.
    pub fn shows(&self, corpus: &Corpus, entity: KnowledgeEntity<'_>, language: Language) -> bool {
        if !self.is_searching() {
            return self.admits(corpus, entity);
        }
        self.in_context(entity)
            && search_in_context(corpus, self, language)
                .iter()
                .any(|result| result.id == entity.id())
    }

    /// Smart filter retention (ADR-016 §4): the filter to keep when an entity is opened. A filter under which
    /// the Academic Center already shows the entity stays as it is, text included; one that hides it is reset,
    /// so the entity is visible in its layer.
    pub fn retained_for(self, corpus: &Corpus, entity: KnowledgeEntity<'_>, language: Language) -> Self {
        if self.shows(corpus, entity, language) {
            self
        } else {
            Self::default()
        }
    }
}

/// What the text of the filter finds across every layer, best first, in the context of the filter. The layer
/// filters do not apply: a search is not the list of one layer.
pub fn search_in_context<'a>(
    corpus: &'a Corpus,
    filter: &KnowledgeFilter,
    language: Language,
) -> Vec<KnowledgeSearchResult<'a>> {
    let mut found = search_flat(corpus, &filter.query, language, filter.bitness, filter.dialect);
    found.retain(|result| filter.in_context(result.entity));
    found
}

/// A value the filter of a layer can take, with its name in the language asked for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Facet {
    pub value: &'static str,
    pub label: &'static str,
}

/// A layer of the corpus under a filter.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KnowledgeCatalog<'a> {
    /// What the filter shows, in the order the layer is read in.
    pub items: Vec<KnowledgeSearchResult<'a>>,
    /// The values of the filter of the layer; empty for a layer that has none.
    pub facets: Vec<Facet>,
    /// How many entities the layer has without any filter.
    pub total: usize,
}

/// Every entity of a layer, in the order the layer is read in: instructions by mnemonic, registers by group and
/// then widest first, syntax by class, exceptions by vector, learning paths by their number.
pub fn layer(corpus: &Corpus, kind: KnowledgeEntityKind) -> Vec<KnowledgeEntity<'_>> {
    let services = |wanted| {
        let all = corpus.services().iter().map(KnowledgeEntity::Service);
        all.filter(move |service| service.kind() == wanted).collect::<Vec<_>>()
    };
    match kind {
        KnowledgeEntityKind::Instruction => {
            let mut instructions: Vec<_> = corpus.instructions().iter().collect();
            instructions.sort_by(|a, b| a.mnemonic.cmp(&b.mnemonic));
            instructions.into_iter().map(KnowledgeEntity::Instruction).collect()
        }
        KnowledgeEntityKind::Register => {
            let mut registers: Vec<_> = corpus.registers().iter().collect();
            registers.sort_by(|a, b| (a.group, -a.size_bits, &a.name).cmp(&(b.group, -b.size_bits, &b.name)));
            registers.into_iter().map(KnowledgeEntity::Register).collect()
        }
        KnowledgeEntityKind::Syntax => {
            let mut items: Vec<_> = corpus.syntax_items().iter().collect();
            items.sort_by(|a, b| (a.syntax_class, &a.token).cmp(&(b.syntax_class, &b.token)));
            items.into_iter().map(KnowledgeEntity::Syntax).collect()
        }
        KnowledgeEntityKind::Service | KnowledgeEntityKind::Exception => services(kind),
        KnowledgeEntityKind::Concept => corpus.concepts().iter().map(KnowledgeEntity::Concept).collect(),
        KnowledgeEntityKind::Path => {
            let mut paths: Vec<_> = corpus.learning_paths().iter().collect();
            paths.sort_by_key(|path| path.sequence_number);
            paths.into_iter().map(KnowledgeEntity::Path).collect()
        }
    }
}

/// The values the filter of a layer can take.
pub fn facets(kind: KnowledgeEntityKind, language: Language) -> Vec<Facet> {
    match kind {
        KnowledgeEntityKind::Instruction => InstructionCategory::ALL
            .iter()
            .map(|category| Facet {
                value: category.name(),
                label: category.display_name(language),
            })
            .collect(),
        KnowledgeEntityKind::Register => RegisterGroup::ALL
            .iter()
            .map(|group| Facet {
                value: group.name(),
                label: group.display_name(language),
            })
            .collect(),
        KnowledgeEntityKind::Syntax => SyntaxClass::ALL
            .iter()
            .map(|class| Facet {
                value: class.name(),
                label: class.display_name(language),
            })
            .collect(),
        _ => Vec::new(),
    }
}

/// A layer of the corpus as the filter leaves it, in the given language.
pub fn browse<'a>(
    corpus: &'a Corpus,
    kind: KnowledgeEntityKind,
    filter: &KnowledgeFilter,
    language: Language,
) -> KnowledgeCatalog<'a> {
    let all = layer(corpus, kind);
    let total = all.len();
    let items = all
        .into_iter()
        .filter(|entity| filter.admits(corpus, *entity))
        .map(|entity| listed(corpus, entity, language))
        .collect();
    KnowledgeCatalog {
        items,
        facets: facets(kind, language),
        total,
    }
}

/// An entity as a list shows it: its name, what places it in its layer and its one-line summary. What places
/// it is a text of the corpus or of this crate in the language asked for, or a code the front end titles.
fn listed<'a>(corpus: &'a Corpus, entity: KnowledgeEntity<'a>, language: Language) -> KnowledgeSearchResult<'a> {
    let (subtitle, subtitle_code) = match entity {
        KnowledgeEntity::Instruction(instruction) => (instruction.category.display_name(language).to_owned(), None),
        KnowledgeEntity::Register(register) => (
            format!(
                "{} · {} bits",
                register.group.display_name(language),
                register.size_bits
            ),
            None,
        ),
        KnowledgeEntity::Syntax(item) => (item.syntax_class.display_name(language).to_owned(), None),
        KnowledgeEntity::Service(service) => (
            service.environment.clone(),
            Some(format!("vectorStatus.{}", service.vector_status.name())),
        ),
        KnowledgeEntity::Concept(concept) => (String::new(), Some(format!("topic.{}", concept.category))),
        KnowledgeEntity::Path(path) => (String::new(), Some(format!("level.{}", path.level.name()))),
    };
    KnowledgeSearchResult {
        id: entity.id().to_owned(),
        title: title_of(entity, language),
        subtitle,
        subtitle_code,
        summary: summary_of(corpus, entity, language),
        entity,
        score: 0,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::knowledge::{entry, find};

    fn listing(kind: KnowledgeEntityKind, filter: &KnowledgeFilter) -> Vec<String> {
        browse(Corpus::get(), kind, filter, Language::English)
            .items
            .into_iter()
            .map(|item| item.title)
            .collect()
    }

    fn has(titles: &[String], title: &str) -> bool {
        titles.iter().any(|candidate| candidate.eq_ignore_ascii_case(title))
    }

    fn with_bitness(bitness: ArchitectureBitness) -> KnowledgeFilter {
        KnowledgeFilter {
            bitness,
            ..KnowledgeFilter::default()
        }
    }

    fn entity(reference: &str) -> KnowledgeEntity<'static> {
        find(Corpus::get(), reference).unwrap_or_else(|| panic!("no entity for '{reference}'"))
    }

    // AcademicCenterViewTest: eachLayerListsItsOwnEntitiesAndNoneIsEmpty, extended to the layers the Rust
    // Academic Center adds.
    #[test]
    fn each_layer_lists_its_own_entities_and_none_is_empty() {
        let none = KnowledgeFilter::default();
        let count = |kind| browse(Corpus::get(), kind, &none, Language::Spanish);

        assert!(count(KnowledgeEntityKind::Instruction).items.len() > 200);
        assert!(count(KnowledgeEntityKind::Register).items.len() > 40);
        assert!(count(KnowledgeEntityKind::Syntax).items.len() > 10);
        for kind in KnowledgeEntityKind::ALL {
            let catalog = count(*kind);
            assert!(!catalog.items.is_empty(), "the {} layer is empty", kind.id());
            assert_eq!(catalog.items.len(), catalog.total, "{}", kind.id());
            assert!(catalog.items.iter().all(|item| item.kind() == *kind), "{}", kind.id());
        }
    }

    #[test]
    fn every_listed_item_opens_an_entry_with_its_id() {
        let corpus = Corpus::get();
        for kind in KnowledgeEntityKind::ALL {
            for item in browse(corpus, *kind, &KnowledgeFilter::default(), Language::English).items {
                assert!(!item.title.is_empty() && !item.summary.is_empty(), "{}", item.id);
                let opened = entry(corpus, &item.id, Language::English).map(|entry| (entry.id, entry.kind));
                assert_eq!(opened, Some((item.id.clone(), *kind)));
            }
        }
    }

    // AcademicCenterViewTest: theRegistersLayerCarriesTheThreeWidthsAsBrowsableEntries.
    #[test]
    fn the_registers_layer_carries_the_three_widths() {
        let registers = listing(KnowledgeEntityKind::Register, &KnowledgeFilter::default());
        for name in ["AX", "EAX", "RAX"] {
            assert!(has(&registers, name), "the registers layer lacks {name}");
        }
        let position = |name: &str| registers.iter().position(|register| register == name).unwrap();
        assert!(
            position("RAX") < position("EAX") && position("EAX") < position("AX"),
            "widest first"
        );
    }

    // AcademicCenterViewTest: theSpecialOperandsLayerCarriesTheSignsAStudentAsksAbout.
    #[test]
    fn the_syntax_layer_carries_the_signs_a_student_asks_about() {
        let tokens = listing(KnowledgeEntityKind::Syntax, &KnowledgeFilter::default());
        assert!(
            tokens.iter().any(|token| token.contains(':')),
            "the colon is missing: {tokens:?}"
        );
        assert!(
            tokens.iter().any(|token| token.contains('[')),
            "the brackets are missing: {tokens:?}"
        );
    }

    // KnowledgeViewModelTest: filtersInstructionsByBitness. AcademicCenterViewTest:
    // filteringBy64BitExcludesInvalidLegacyInstructions.
    #[test]
    fn filters_instructions_by_bitness() {
        let listed = |bitness| listing(KnowledgeEntityKind::Instruction, &with_bitness(bitness));
        let expect = |bitness, present: &[&str], absent: &[&str]| {
            let instructions = listed(bitness);
            for mnemonic in present {
                assert!(has(&instructions, mnemonic), "{mnemonic} is missing in {bitness:?}");
            }
            for mnemonic in absent {
                assert!(
                    !has(&instructions, mnemonic),
                    "{mnemonic} must not be listed in {bitness:?}"
                );
            }
        };

        expect(ArchitectureBitness::All, &["MOV", "AAA", "SYSCALL"], &[]);
        expect(
            ArchitectureBitness::Bits16,
            &["MOV", "AAA", "PUSHA"],
            &["BSF", "CQO", "SYSCALL"],
        );
        expect(
            ArchitectureBitness::Bits32,
            &["MOV", "AAA", "PUSHA", "BSF"],
            &["CQO", "SYSCALL"],
        );
        expect(
            ArchitectureBitness::Bits64,
            &["MOV", "BSF", "CQO", "SYSCALL"],
            &["AAA", "PUSHA"],
        );
    }

    // KnowledgeViewModelTest: filtersRegistersByBitness. AcademicCenterViewTest: filteringBy16BitExcludes64BitRegisters.
    #[test]
    fn filters_registers_by_bitness() {
        let expect = |bitness, present: &[&str], absent: &[&str]| {
            let registers = listing(KnowledgeEntityKind::Register, &with_bitness(bitness));
            for name in present {
                assert!(has(&registers, name), "{name} is missing in {bitness:?}");
            }
            for name in absent {
                assert!(!has(&registers, name), "{name} must not be listed in {bitness:?}");
            }
        };

        expect(ArchitectureBitness::All, &["AX", "EAX", "RAX"], &[]);
        expect(ArchitectureBitness::Bits16, &["AX"], &["EAX", "RAX", "R8"]);
        expect(ArchitectureBitness::Bits32, &["EAX"], &["AX", "RAX", "R8"]);
        expect(ArchitectureBitness::Bits64, &["RAX", "R8"], &["EAX", "AX"]);
    }

    // KnowledgeViewModelTest: filtersRegistersByGroup.
    #[test]
    fn filters_registers_by_group() {
        let filter = KnowledgeFilter {
            register_group: Some(RegisterGroup::Segment),
            ..KnowledgeFilter::default()
        };
        let catalog = browse(Corpus::get(), KnowledgeEntityKind::Register, &filter, Language::English);

        assert!(!catalog.items.is_empty() && catalog.items.len() < catalog.total);
        for item in &catalog.items {
            let KnowledgeEntity::Register(register) = item.entity else {
                panic!("{} is not a register", item.id)
            };
            assert_eq!(register.group, RegisterGroup::Segment);
        }
    }

    // KnowledgeViewModelTest: filtersSyntaxItemsBySyntaxClass and filtersSyntaxItemsByDialect.
    #[test]
    fn filters_syntax_items_by_class_and_by_dialect() {
        let corpus = Corpus::get();
        let by_class = KnowledgeFilter {
            syntax_class: Some(SyntaxClass::Directive),
            ..KnowledgeFilter::default()
        };
        let directives = browse(corpus, KnowledgeEntityKind::Syntax, &by_class, Language::English).items;
        assert!(!directives.is_empty());
        for item in &directives {
            let KnowledgeEntity::Syntax(syntax) = item.entity else {
                panic!("{} is not syntax", item.id)
            };
            assert_eq!(syntax.syntax_class, SyntaxClass::Directive);
        }

        let by_dialect = KnowledgeFilter {
            dialect: Dialect::Masm,
            ..KnowledgeFilter::default()
        };
        let masm = browse(corpus, KnowledgeEntityKind::Syntax, &by_dialect, Language::English);
        assert!(!masm.items.is_empty() && masm.items.len() < masm.total);
        for item in &masm.items {
            let KnowledgeEntity::Syntax(syntax) = item.entity else {
                panic!("{} is not syntax", item.id)
            };
            assert!(syntax.supports_dialect(Dialect::Masm), "{}", item.id);
        }
    }

    #[test]
    fn filters_instructions_by_category_and_by_the_text_of_the_search_box() {
        let strings = KnowledgeFilter {
            category: Some(InstructionCategory::Strings),
            ..KnowledgeFilter::default()
        };
        let listed = listing(KnowledgeEntityKind::Instruction, &strings);
        assert!(has(&listed, "MOVSB") && !has(&listed, "MOV"), "{listed:?}");

        let typed = KnowledgeFilter {
            query: "xchg".into(),
            ..KnowledgeFilter::default()
        };
        assert!(has(&listing(KnowledgeEntityKind::Instruction, &typed), "XCHG"));
        assert!(!has(&listing(KnowledgeEntityKind::Instruction, &typed), "AAA"));
        // Without regard to accents, as the Java lists.
        let accented = KnowledgeFilter {
            query: "dirección".into(),
            ..KnowledgeFilter::default()
        };
        let plain = KnowledgeFilter {
            query: "direccion".into(),
            ..KnowledgeFilter::default()
        };
        let registers = listing(KnowledgeEntityKind::Register, &plain);
        assert!(!registers.is_empty());
        assert_eq!(registers, listing(KnowledgeEntityKind::Register, &accented));
    }

    // AcademicCenterViewTest: browsingRegistersDoesNotFilterTheMnemonicLayer, switchingTabsAdaptsCategoryFilterContextually
    // and switchingTabsAdaptsCategoryComboValues: the filter of one layer never narrows another.
    #[test]
    fn the_filter_of_one_layer_does_not_narrow_the_others() {
        let all = KnowledgeFilter::default();
        let three = KnowledgeFilter {
            category: Some(InstructionCategory::Arithmetic),
            register_group: Some(RegisterGroup::General),
            syntax_class: Some(SyntaxClass::Directive),
            ..KnowledgeFilter::default()
        };
        let only_groups = KnowledgeFilter {
            register_group: Some(RegisterGroup::General),
            ..KnowledgeFilter::default()
        };
        let count = |kind, filter: &KnowledgeFilter| listing(kind, filter).len();

        assert_eq!(
            count(KnowledgeEntityKind::Instruction, &only_groups),
            count(KnowledgeEntityKind::Instruction, &all)
        );
        assert_eq!(
            count(KnowledgeEntityKind::Syntax, &only_groups),
            count(KnowledgeEntityKind::Syntax, &all)
        );
        for kind in [
            KnowledgeEntityKind::Instruction,
            KnowledgeEntityKind::Register,
            KnowledgeEntityKind::Syntax,
        ] {
            assert!(
                count(kind, &three) < count(kind, &all),
                "{} keeps its own filter",
                kind.id()
            );
            assert!(count(kind, &three) > 0, "{}", kind.id());
        }
        assert_eq!(
            count(KnowledgeEntityKind::Concept, &three),
            count(KnowledgeEntityKind::Concept, &all)
        );
    }

    #[test]
    fn each_filterable_layer_offers_the_values_of_its_filter_in_the_language_asked_for() {
        let values = |kind| {
            facets(kind, Language::Spanish)
                .iter()
                .map(|facet| facet.value)
                .collect::<Vec<_>>()
        };

        assert_eq!(
            values(KnowledgeEntityKind::Instruction).len(),
            InstructionCategory::ALL.len()
        );
        assert!(values(KnowledgeEntityKind::Register).contains(&"G3_SEGMENT"));
        assert!(values(KnowledgeEntityKind::Syntax).contains(&"DIRECTIVE"));
        assert!(values(KnowledgeEntityKind::Concept).is_empty());
        let segment = facets(KnowledgeEntityKind::Register, Language::Spanish)[2];
        assert_eq!((segment.value, segment.label), ("G3_SEGMENT", "Registros de segmento"));
        assert_eq!(
            facets(KnowledgeEntityKind::Register, Language::English)[2].label,
            "Segment registers"
        );
    }

    #[test]
    fn dos_and_bios_services_are_not_offered_for_64_bits_and_cpu_exceptions_are() {
        let long_mode = with_bitness(ArchitectureBitness::Bits64);
        assert!(listing(KnowledgeEntityKind::Service, &long_mode).is_empty());
        assert_eq!(
            listing(KnowledgeEntityKind::Exception, &long_mode),
            listing(KnowledgeEntityKind::Exception, &KnowledgeFilter::default())
        );
        assert!(!listing(KnowledgeEntityKind::Service, &with_bitness(ArchitectureBitness::Bits16)).is_empty());
        assert!(!listing(KnowledgeEntityKind::Concept, &long_mode).is_empty());
    }

    // The CPU filter of the Java view: `info.minCpu().level() <= cpu.level()`.
    #[test]
    fn filters_instructions_by_the_cpu_they_need() {
        let on = |cpu| {
            listing(
                KnowledgeEntityKind::Instruction,
                &KnowledgeFilter {
                    cpu: Some(cpu),
                    ..KnowledgeFilter::default()
                },
            )
        };

        let original = on(CpuLevel::Cpu8086);
        assert!(has(&original, "MOV") && has(&original, "AAA"));
        for later in ["PUSHA", "BSF", "CPUID", "SYSCALL"] {
            assert!(!has(&original, later), "{later} needs a later CPU than the 8086");
        }
        assert!(has(&on(CpuLevel::Cpu80186), "PUSHA") && !has(&on(CpuLevel::Cpu80186), "BSF"));
        assert!(has(&on(CpuLevel::Cpu80386), "BSF") && !has(&on(CpuLevel::Cpu80386), "SYSCALL"));
        assert_eq!(
            on(CpuLevel::X86_64).len(),
            listing(KnowledgeEntityKind::Instruction, &KnowledgeFilter::default()).len()
        );
        // The CPU is about instructions: the other layers are as they were.
        let old = KnowledgeFilter {
            cpu: Some(CpuLevel::Cpu8086),
            ..KnowledgeFilter::default()
        };
        assert_eq!(
            listing(KnowledgeEntityKind::Concept, &old),
            listing(KnowledgeEntityKind::Concept, &KnowledgeFilter::default())
        );
    }

    #[test]
    fn every_cpu_the_filter_offers_is_read_back_from_its_name() {
        for level in CPU_LEVELS {
            assert_eq!(cpu_level(level.display_name()), Some(*level));
        }
        assert_eq!(cpu_level(" X86-64 "), Some(CpuLevel::X86_64));
        assert_eq!(cpu_level("Z80"), None);
    }

    // ADR-014: the execution backend is part of the compatibility context. The corpus says what the built-in
    // emulator cannot run; what it does not say is unknown and stays listed.
    #[test]
    fn filters_by_what_the_execution_backend_cannot_run() {
        let corpus = Corpus::get();
        let emulator = KnowledgeFilter {
            backend: Some("emu8086".into()),
            ..KnowledgeFilter::default()
        };
        let all = KnowledgeFilter::default();

        let services = listing(KnowledgeEntityKind::Service, &emulator);
        let hidden: Vec<_> = corpus
            .services()
            .iter()
            .filter(|service| unavailable_on(&service.availability, "emu8086"))
            .map(|service| title_of(KnowledgeEntity::Service(service), Language::English))
            .collect();
        assert!(!hidden.is_empty() && !services.is_empty());
        assert_eq!(
            services.len() + hidden.len(),
            listing(KnowledgeEntityKind::Service, &all).len()
        );
        assert!(hidden.iter().all(|title| !services.contains(title)), "{hidden:?}");

        let instructions = listing(KnowledgeEntityKind::Instruction, &emulator);
        assert!(has(&instructions, "MOV"));
        assert!(instructions.len() < listing(KnowledgeEntityKind::Instruction, &all).len());
        // A backend the corpus says nothing against hides nothing: unknown is never unavailable.
        let other = KnowledgeFilter {
            backend: Some("gdb".into()),
            ..KnowledgeFilter::default()
        };
        for kind in KnowledgeEntityKind::ALL {
            assert_eq!(listing(*kind, &other), listing(*kind, &all), "{}", kind.id());
        }
    }

    #[test]
    fn the_backends_the_filter_offers_are_the_ones_the_corpus_declares_something_unavailable_for() {
        let corpus = Corpus::get();
        let forms = corpus
            .instructions()
            .iter()
            .flat_map(|instruction| &instruction.forms)
            .flat_map(|form| &form.availability);
        let services = corpus.services().iter().flat_map(|service| &service.availability);
        let mut declared: Vec<String> = forms
            .chain(services)
            .filter(|availability| availability.status == Availability::Unavailable)
            .map(|availability| availability.backend.to_lowercase())
            .collect();
        declared.sort();
        declared.dedup();

        assert_eq!(declared, BACKENDS);
    }

    // Review point 1: while the search box has text the Academic Center shows the search results, so the
    // filter of a layer does not hide what the search found, and the search text is matched as the search does.
    #[test]
    fn a_search_hit_is_shown_by_the_filter_that_found_it() {
        let corpus = Corpus::get();
        let strings_mov = KnowledgeFilter {
            query: "mov".into(),
            category: Some(InstructionCategory::Strings),
            dialect: Dialect::Masm,
            ..with_bitness(ArchitectureBitness::Bits16)
        };
        // MOV is not a string instruction, but the search does not list one layer.
        assert!(strings_mov.shows(corpus, entity("MOV"), Language::English));
        assert_eq!(
            strings_mov
                .clone()
                .retained_for(corpus, entity("MOV"), Language::English),
            strings_mov
        );
        // The list of the layer, with the search box empty, does apply its filter.
        let strings = KnowledgeFilter {
            query: String::new(),
            ..strings_mov.clone()
        };
        assert!(!strings.shows(corpus, entity("MOV"), Language::English));

        // The search finds FLAGS by the name of one of its fields, which the list of registers does not match.
        let flag = KnowledgeFilter {
            query: "CF".into(),
            ..with_bitness(ArchitectureBitness::Bits16)
        };
        assert!(flag.shows(corpus, entity("FLAGS"), Language::English));
        // The search is broader than the lists: it finds entities the list of their layer would not match.
        let carry = KnowledgeFilter {
            query: "carry".into(),
            ..KnowledgeFilter::default()
        };
        let found = search_in_context(corpus, &carry, Language::English);
        assert!(
            found.iter().any(|result| !carry.admits(corpus, result.entity)),
            "the search matches as the lists do"
        );
        assert!(
            found
                .iter()
                .all(|result| carry.shows(corpus, result.entity, Language::English))
        );
        assert_eq!(
            flag.clone().retained_for(corpus, entity("FLAGS"), Language::English),
            flag
        );
    }

    #[test]
    fn every_search_result_is_shown_by_its_filter_and_is_in_its_context() {
        let corpus = Corpus::get();
        let filters = [
            KnowledgeFilter {
                query: "mov".into(),
                category: Some(InstructionCategory::Strings),
                ..KnowledgeFilter::default()
            },
            KnowledgeFilter {
                query: "carry".into(),
                ..with_bitness(ArchitectureBitness::Bits16)
            },
            KnowledgeFilter {
                query: "int".into(),
                backend: Some("emu8086".into()),
                ..KnowledgeFilter::default()
            },
            KnowledgeFilter {
                query: "push".into(),
                cpu: Some(CpuLevel::Cpu8086),
                ..KnowledgeFilter::default()
            },
            KnowledgeFilter {
                query: "segment".into(),
                dialect: Dialect::Nasm,
                ..with_bitness(ArchitectureBitness::Bits64)
            },
        ];
        for filter in filters {
            let results = search_in_context(corpus, &filter, Language::English);
            assert!(!results.is_empty(), "{filter:?}");
            for result in results {
                assert!(
                    filter.in_context(result.entity),
                    "{} is out of the context of {filter:?}",
                    result.id
                );
                assert!(
                    filter.shows(corpus, result.entity, Language::English),
                    "{} with {filter:?}",
                    result.id
                );
            }
        }
        let old = KnowledgeFilter {
            query: "push".into(),
            cpu: Some(CpuLevel::Cpu8086),
            ..KnowledgeFilter::default()
        };
        let titles: Vec<_> = search_in_context(corpus, &old, Language::English)
            .into_iter()
            .map(|result| result.title)
            .collect();
        assert!(has(&titles, "PUSH") && !has(&titles, "PUSHA"), "{titles:?}");
    }

    #[test]
    fn a_search_text_that_does_not_find_the_opened_entity_is_reset() {
        let corpus = Corpus::get();
        let typed = KnowledgeFilter {
            query: "xchg".into(),
            ..KnowledgeFilter::default()
        };

        assert!(!typed.shows(corpus, entity("AAA"), Language::English));
        assert_eq!(
            typed.retained_for(corpus, entity("AAA"), Language::English),
            KnowledgeFilter::default()
        );
        // Out of the context, even when the search text matches.
        let long = KnowledgeFilter {
            query: "aaa".into(),
            ..with_bitness(ArchitectureBitness::Bits64)
        };
        assert!(!long.shows(corpus, entity("AAA"), Language::English));
    }

    // KnowledgeViewModelTest: resetFiltersRestoresAllFilters. AcademicCenterViewTest:
    // resetFiltersRestoresAllFiltersAndBitnessToNeutral.
    #[test]
    fn the_default_filter_narrows_nothing_and_any_change_makes_it_active() {
        assert!(!KnowledgeFilter::default().is_active());
        assert!(
            !KnowledgeFilter {
                query: "   ".into(),
                ..KnowledgeFilter::default()
            }
            .is_active()
        );

        let changed = [
            KnowledgeFilter {
                query: "test".into(),
                ..KnowledgeFilter::default()
            },
            with_bitness(ArchitectureBitness::Bits64),
            KnowledgeFilter {
                dialect: Dialect::Nasm,
                ..KnowledgeFilter::default()
            },
            KnowledgeFilter {
                cpu: Some(CpuLevel::Cpu8086),
                ..KnowledgeFilter::default()
            },
            KnowledgeFilter {
                backend: Some("emu8086".into()),
                ..KnowledgeFilter::default()
            },
            KnowledgeFilter {
                category: Some(InstructionCategory::Strings),
                ..KnowledgeFilter::default()
            },
            KnowledgeFilter {
                register_group: Some(RegisterGroup::General),
                ..KnowledgeFilter::default()
            },
            KnowledgeFilter {
                syntax_class: Some(SyntaxClass::Directive),
                ..KnowledgeFilter::default()
            },
        ];
        for filter in changed {
            assert!(filter.is_active(), "{filter:?}");
        }
    }

    // ADR-016 §4, as AcademicCenterView.selectRegister, selectSyntaxItem and selectMnemonic apply it.
    #[test]
    fn a_filter_that_shows_the_opened_entity_is_kept() {
        let corpus = Corpus::get();
        let sixteen = KnowledgeFilter {
            register_group: Some(RegisterGroup::General),
            category: Some(InstructionCategory::Arithmetic),
            ..with_bitness(ArchitectureBitness::Bits16)
        };

        assert_eq!(
            sixteen.clone().retained_for(corpus, entity("AX"), Language::English),
            sixteen
        );
        assert_eq!(
            sixteen.clone().retained_for(corpus, entity("ADD"), Language::English),
            sixteen
        );
        // The filters of the other layers do not hide an entity of this one.
        assert_eq!(
            sixteen.clone().retained_for(corpus, entity("DB"), Language::English),
            sixteen
        );
        assert_eq!(
            sixteen
                .clone()
                .retained_for(corpus, entity("concept.proc.stack_frame"), Language::English),
            sixteen
        );
    }

    #[test]
    fn a_filter_that_hides_the_opened_entity_is_reset() {
        let corpus = Corpus::get();
        let neutral = KnowledgeFilter::default();
        let sixteen = with_bitness(ArchitectureBitness::Bits16);
        let segments = KnowledgeFilter {
            register_group: Some(RegisterGroup::Segment),
            ..KnowledgeFilter::default()
        };
        let nasm = KnowledgeFilter {
            dialect: Dialect::Nasm,
            ..KnowledgeFilter::default()
        };
        let typed = KnowledgeFilter {
            query: "xchg".into(),
            ..KnowledgeFilter::default()
        };

        assert_eq!(
            sixteen.clone().retained_for(corpus, entity("RAX"), Language::English),
            neutral,
            "RAX is not a 16-bit register"
        );
        assert_eq!(
            sixteen.retained_for(corpus, entity("SYSCALL"), Language::English),
            neutral
        );
        assert_eq!(
            with_bitness(ArchitectureBitness::Bits64).retained_for(corpus, entity("AAA"), Language::English),
            neutral
        );
        assert_eq!(
            segments.clone().retained_for(corpus, entity("AX"), Language::English),
            neutral,
            "AX is not a segment register"
        );
        assert_eq!(
            segments.clone().retained_for(corpus, entity("DS"), Language::English),
            segments
        );
        assert_eq!(
            nasm.clone()
                .retained_for(corpus, entity("syntax.masm.op.offset"), Language::English),
            neutral
        );
        assert_eq!(
            nasm.clone().retained_for(corpus, entity("MOV"), Language::English),
            nasm
        );
        let original = KnowledgeFilter {
            cpu: Some(CpuLevel::Cpu8086),
            ..KnowledgeFilter::default()
        };
        assert_eq!(
            original.clone().retained_for(corpus, entity("BSF"), Language::English),
            neutral,
            "BSF needs a 386"
        );
        assert_eq!(
            original.clone().retained_for(corpus, entity("MOV"), Language::English),
            original
        );
        let emulator = KnowledgeFilter {
            backend: Some("emu8086".into()),
            ..KnowledgeFilter::default()
        };
        let unsupported = corpus
            .services()
            .iter()
            .find(|service| unavailable_on(&service.availability, "emu8086"))
            .unwrap();
        assert_eq!(
            emulator
                .clone()
                .retained_for(corpus, entity(&unsupported.id), Language::English),
            neutral
        );
        assert_eq!(
            emulator
                .clone()
                .retained_for(corpus, entity("dos.int21.09h"), Language::English),
            emulator
        );
        assert_eq!(
            typed.clone().retained_for(corpus, entity("XCHG"), Language::English),
            typed
        );
        assert_eq!(
            typed.retained_for(corpus, entity("AAA"), Language::English),
            neutral,
            "the search does not find AAA"
        );
        let long = with_bitness(ArchitectureBitness::Bits64);
        assert_eq!(
            long.clone()
                .retained_for(corpus, entity("dos.int21.09h"), Language::English),
            neutral,
            "no DOS in 64 bits"
        );
        assert_eq!(
            long.clone()
                .retained_for(corpus, entity("cpu.exc.00h"), Language::English),
            long
        );
    }

    // AcademicCenterViewTest: selectEntityNavigatesToRegister, selectEntityNavigatesToSyntaxItem and
    // selectEntityNavigatesToInstruction: a word opens the entity of its layer.
    #[test]
    fn a_word_from_the_editor_opens_the_entity_of_its_layer() {
        assert_eq!(entity("EAX").kind(), KnowledgeEntityKind::Register);
        assert_eq!(entity("DB").kind(), KnowledgeEntityKind::Syntax);
        assert_eq!(entity("MOV").kind(), KnowledgeEntityKind::Instruction);
        assert_eq!(entity("eax").id(), "x86.reg.eax");
    }

    // The change of tab of the same three scenarios, for every kind of entity: Java selected the tab of the
    // entity, and here the kind of the opened entity names the one layer whose list carries it.
    #[test]
    fn an_opened_entity_of_any_kind_lands_on_the_list_of_its_own_layer() {
        let corpus = Corpus::get();
        let opened = [
            ("MOV", KnowledgeEntityKind::Instruction),
            ("EAX", KnowledgeEntityKind::Register),
            ("DB", KnowledgeEntityKind::Syntax),
            ("dos.int21.09h", KnowledgeEntityKind::Service),
            ("cpu.exc.00h", KnowledgeEntityKind::Exception),
            ("concept.proc.stack_frame", KnowledgeEntityKind::Concept),
            ("path.r1.read_instruction", KnowledgeEntityKind::Path),
        ];
        assert_eq!(opened.len(), KnowledgeEntityKind::ALL.len());

        for (reference, kind) in opened {
            let entity = entity(reference);
            assert_eq!(entity.kind(), kind, "{reference}");
            assert_eq!(
                entry(corpus, reference, Language::English).map(|entry| entry.kind),
                Some(kind),
                "{reference}"
            );
            let filter = KnowledgeFilter::default().retained_for(corpus, entity, Language::English);
            for layer in KnowledgeEntityKind::ALL {
                let listed = browse(corpus, *layer, &filter, Language::English)
                    .items
                    .iter()
                    .any(|item| item.id == entity.id());
                assert_eq!(listed, *layer == kind, "{reference} in the {} layer", layer.id());
            }
        }
    }

    // AcademicCenterViewTest: setTargetBitnessUpdatesSelectedBitnessProperty, for the three architectures a
    // project can have: the bitness stays selected while it shows the opened entity, and the lists follow it.
    #[test]
    fn the_architecture_of_a_project_stays_selected_for_16_32_and_64_bits() {
        let corpus = Corpus::get();
        let targets = [
            (16, ArchitectureBitness::Bits16, ["AX", "PUSHA"], ["RAX", "SYSCALL"]),
            (32, ArchitectureBitness::Bits32, ["EAX", "BSF"], ["RAX", "CQO"]),
            (64, ArchitectureBitness::Bits64, ["RAX", "SYSCALL"], ["EAX", "AAA"]),
        ];

        for (bits, bitness, shown, hidden) in targets {
            let target = with_bitness(ArchitectureBitness::from_bits(bits));
            assert_eq!(target.bitness, bitness);
            assert!(target.is_active(), "{bits} bits");
            for word in shown {
                let opened = entity(word);
                let kept = target.clone().retained_for(corpus, opened, Language::English);
                assert_eq!(kept.bitness, bitness, "{word} in {bits} bits");
                assert!(has(&listing(opened.kind(), &kept), word), "{word} in {bits} bits");
            }
            for word in hidden {
                let opened = entity(word);
                assert!(!has(&listing(opened.kind(), &target), word), "{word} in {bits} bits");
                assert_eq!(
                    target.clone().retained_for(corpus, opened, Language::English),
                    KnowledgeFilter::default(),
                    "{word} in {bits} bits"
                );
            }
        }
    }
}
