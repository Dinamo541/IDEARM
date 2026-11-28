//! Browsing the knowledge corpus layer by layer, the way the Academic Center lists it (ADR-016): every kind of
//! entity is a layer, and one set of filters narrows them all.
//!
//! The architecture and the dialect apply to every layer they mean something for. Each of the three layers of
//! the Java product also has a filter of its own (the category of an instruction, the group of a register, the
//! class of a syntax item), and the three are kept side by side, so changing layer does not lose them.

use idearm_language::Language;
use idearm_language::catalog::InstructionCategory;
use idearm_language::knowledge::{ArchitectureBitness, Corpus, Dialect, RegisterGroup, SyntaxClass};

use super::entry::{summary_of, title_of};
use super::search::{KnowledgeEntity, KnowledgeEntityKind, KnowledgeSearchResult, normalize};

/// What narrows the lists of the Academic Center. The default narrows nothing.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KnowledgeFilter {
    /// The text of the search box.
    pub query: String,
    pub bitness: ArchitectureBitness,
    /// `Dialect::Common` for every dialect.
    pub dialect: Dialect,
    pub category: Option<InstructionCategory>,
    pub register_group: Option<RegisterGroup>,
    pub syntax_class: Option<SyntaxClass>,
}

impl Default for KnowledgeFilter {
    fn default() -> Self {
        Self {
            query: String::new(),
            bitness: ArchitectureBitness::All,
            dialect: Dialect::Common,
            category: None,
            register_group: None,
            syntax_class: None,
        }
    }
}

impl KnowledgeFilter {
    /// Whether anything is narrowed.
    pub fn is_active(&self) -> bool {
        Self { query: self.query.trim().to_owned(), ..self.clone() } != Self::default()
    }

    /// Whether the list of its layer shows the entity under this filter.
    pub fn admits(&self, corpus: &Corpus, entity: KnowledgeEntity<'_>) -> bool {
        let any_dialect = self.dialect == Dialect::Common;
        let query = normalize(&self.query);
        let mentions = |texts: &[&str]| query.is_empty() || texts.iter().any(|text| normalize(text).contains(&query));
        match entity {
            KnowledgeEntity::Instruction(instruction) => {
                self.category.is_none_or(|category| instruction.category == category)
                    && self.bitness.supports_instruction(instruction)
                    && (any_dialect
                        || instruction.recognized_by.is_empty()
                        || instruction.recognized_by.contains(&self.dialect))
                    && instruction.matches(&self.query)
            }
            KnowledgeEntity::Register(register) => {
                self.register_group.is_none_or(|group| register.group == group)
                    && self.bitness.supports_register(register)
                    && (mentions(&[
                        &register.name,
                        &register.id,
                        corpus.localize(&register.conventional_use, Language::English),
                        corpus.localize(&register.conventional_use, Language::Spanish),
                    ]) || register.views.iter().any(|view| mentions(&[&view.name])))
            }
            KnowledgeEntity::Syntax(item) => {
                self.syntax_class.is_none_or(|class| item.syntax_class == class)
                    && self.bitness.supports_syntax_item(item)
                    && (any_dialect || item.supports_dialect(self.dialect))
                    && mentions(&[&item.token, &item.id, &item.summary_es, &item.summary_en])
            }
            // Real-mode interrupt services are not offered for 64-bit long mode, as in the search.
            KnowledgeEntity::Service(service) => {
                self.bitness != ArchitectureBitness::Bits64
                    && mentions(&[
                        &title_of(entity, Language::English),
                        &service.id,
                        &service.summary_en,
                        &service.summary_es,
                    ])
            }
            KnowledgeEntity::Concept(concept) => {
                mentions(&[&concept.id, &concept.title_en, &concept.title_es, &concept.summary_en, &concept.summary_es])
            }
            KnowledgeEntity::Path(path) => {
                mentions(&[&path.id, &path.title_en, &path.title_es, &path.objective_en, &path.objective_es])
            }
        }
    }

    /// Smart filter retention (ADR-016 §4): the filter to keep when an entity is opened from outside the lists,
    /// by a link from the editor or from another entry. A filter that already shows the entity stays as it is;
    /// one that hides it is reset, so the entity is visible in its layer.
    pub fn retained_for(self, corpus: &Corpus, entity: KnowledgeEntity<'_>) -> Self {
        if self.admits(corpus, entity) { self } else { Self::default() }
    }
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
            .map(|category| Facet { value: category.name(), label: category.display_name(language) })
            .collect(),
        KnowledgeEntityKind::Register => RegisterGroup::ALL
            .iter()
            .map(|group| Facet { value: group.name(), label: group.display_name(language) })
            .collect(),
        KnowledgeEntityKind::Syntax => SyntaxClass::ALL
            .iter()
            .map(|class| Facet { value: class.name(), label: class.display_name(language) })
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
    KnowledgeCatalog { items, facets: facets(kind, language), total }
}

/// An entity as a list shows it: its name, what places it in its layer and its one-line summary.
fn listed<'a>(corpus: &'a Corpus, entity: KnowledgeEntity<'a>, language: Language) -> KnowledgeSearchResult<'a> {
    let subtitle = match entity {
        KnowledgeEntity::Instruction(instruction) => instruction.category.display_name(language).to_owned(),
        KnowledgeEntity::Register(register) => {
            format!("{} · {} bits", register.group.display_name(language), register.size_bits)
        }
        KnowledgeEntity::Syntax(item) => item.syntax_class.display_name(language).to_owned(),
        KnowledgeEntity::Service(service) => format!("{} · {}", service.environment, service.vector_status.description()),
        KnowledgeEntity::Concept(concept) => concept.category.clone(),
        KnowledgeEntity::Path(path) => path.level.name().to_owned(),
    };
    KnowledgeSearchResult {
        id: entity.id().to_owned(),
        title: title_of(entity, language),
        subtitle,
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
        browse(Corpus::get(), kind, filter, Language::English).items.into_iter().map(|item| item.title).collect()
    }

    fn has(titles: &[String], title: &str) -> bool {
        titles.iter().any(|candidate| candidate.eq_ignore_ascii_case(title))
    }

    fn with_bitness(bitness: ArchitectureBitness) -> KnowledgeFilter {
        KnowledgeFilter { bitness, ..KnowledgeFilter::default() }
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
        assert!(position("RAX") < position("EAX") && position("EAX") < position("AX"), "widest first");
    }

    // AcademicCenterViewTest: theSpecialOperandsLayerCarriesTheSignsAStudentAsksAbout.
    #[test]
    fn the_syntax_layer_carries_the_signs_a_student_asks_about() {
        let tokens = listing(KnowledgeEntityKind::Syntax, &KnowledgeFilter::default());
        assert!(tokens.iter().any(|token| token.contains(':')), "the colon is missing: {tokens:?}");
        assert!(tokens.iter().any(|token| token.contains('[')), "the brackets are missing: {tokens:?}");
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
                assert!(!has(&instructions, mnemonic), "{mnemonic} must not be listed in {bitness:?}");
            }
        };

        expect(ArchitectureBitness::All, &["MOV", "AAA", "SYSCALL"], &[]);
        expect(ArchitectureBitness::Bits16, &["MOV", "AAA", "PUSHA"], &["BSF", "CQO", "SYSCALL"]);
        expect(ArchitectureBitness::Bits32, &["MOV", "AAA", "PUSHA", "BSF"], &["CQO", "SYSCALL"]);
        expect(ArchitectureBitness::Bits64, &["MOV", "BSF", "CQO", "SYSCALL"], &["AAA", "PUSHA"]);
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
        let filter = KnowledgeFilter { register_group: Some(RegisterGroup::Segment), ..KnowledgeFilter::default() };
        let catalog = browse(Corpus::get(), KnowledgeEntityKind::Register, &filter, Language::English);

        assert!(!catalog.items.is_empty() && catalog.items.len() < catalog.total);
        for item in &catalog.items {
            let KnowledgeEntity::Register(register) = item.entity else { panic!("{} is not a register", item.id) };
            assert_eq!(register.group, RegisterGroup::Segment);
        }
    }

    // KnowledgeViewModelTest: filtersSyntaxItemsBySyntaxClass and filtersSyntaxItemsByDialect.
    #[test]
    fn filters_syntax_items_by_class_and_by_dialect() {
        let corpus = Corpus::get();
        let by_class = KnowledgeFilter { syntax_class: Some(SyntaxClass::Directive), ..KnowledgeFilter::default() };
        let directives = browse(corpus, KnowledgeEntityKind::Syntax, &by_class, Language::English).items;
        assert!(!directives.is_empty());
        for item in &directives {
            let KnowledgeEntity::Syntax(syntax) = item.entity else { panic!("{} is not syntax", item.id) };
            assert_eq!(syntax.syntax_class, SyntaxClass::Directive);
        }

        let by_dialect = KnowledgeFilter { dialect: Dialect::Masm, ..KnowledgeFilter::default() };
        let masm = browse(corpus, KnowledgeEntityKind::Syntax, &by_dialect, Language::English);
        assert!(!masm.items.is_empty() && masm.items.len() < masm.total);
        for item in &masm.items {
            let KnowledgeEntity::Syntax(syntax) = item.entity else { panic!("{} is not syntax", item.id) };
            assert!(syntax.supports_dialect(Dialect::Masm), "{}", item.id);
        }
    }

    #[test]
    fn filters_instructions_by_category_and_by_the_text_of_the_search_box() {
        let strings = KnowledgeFilter { category: Some(InstructionCategory::Strings), ..KnowledgeFilter::default() };
        let listed = listing(KnowledgeEntityKind::Instruction, &strings);
        assert!(has(&listed, "MOVSB") && !has(&listed, "MOV"), "{listed:?}");

        let typed = KnowledgeFilter { query: "xchg".into(), ..KnowledgeFilter::default() };
        assert!(has(&listing(KnowledgeEntityKind::Instruction, &typed), "XCHG"));
        assert!(!has(&listing(KnowledgeEntityKind::Instruction, &typed), "AAA"));
        // Without regard to accents, as the Java lists.
        let accented = KnowledgeFilter { query: "dirección".into(), ..KnowledgeFilter::default() };
        let plain = KnowledgeFilter { query: "direccion".into(), ..KnowledgeFilter::default() };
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
        let only_groups = KnowledgeFilter { register_group: Some(RegisterGroup::General), ..KnowledgeFilter::default() };
        let count = |kind, filter: &KnowledgeFilter| listing(kind, filter).len();

        assert_eq!(count(KnowledgeEntityKind::Instruction, &only_groups), count(KnowledgeEntityKind::Instruction, &all));
        assert_eq!(count(KnowledgeEntityKind::Syntax, &only_groups), count(KnowledgeEntityKind::Syntax, &all));
        for kind in [KnowledgeEntityKind::Instruction, KnowledgeEntityKind::Register, KnowledgeEntityKind::Syntax] {
            assert!(count(kind, &three) < count(kind, &all), "{} keeps its own filter", kind.id());
            assert!(count(kind, &three) > 0, "{}", kind.id());
        }
        assert_eq!(count(KnowledgeEntityKind::Concept, &three), count(KnowledgeEntityKind::Concept, &all));
    }

    #[test]
    fn each_filterable_layer_offers_the_values_of_its_filter_in_the_language_asked_for() {
        let values = |kind| facets(kind, Language::Spanish).iter().map(|facet| facet.value).collect::<Vec<_>>();

        assert_eq!(values(KnowledgeEntityKind::Instruction).len(), InstructionCategory::ALL.len());
        assert!(values(KnowledgeEntityKind::Register).contains(&"G3_SEGMENT"));
        assert!(values(KnowledgeEntityKind::Syntax).contains(&"DIRECTIVE"));
        assert!(values(KnowledgeEntityKind::Concept).is_empty());
        let segment = facets(KnowledgeEntityKind::Register, Language::Spanish)[2];
        assert_eq!((segment.value, segment.label), ("G3_SEGMENT", "Registros de segmento"));
        assert_eq!(facets(KnowledgeEntityKind::Register, Language::English)[2].label, "Segment registers");
    }

    #[test]
    fn interrupt_services_are_not_offered_for_64_bits() {
        let long_mode = with_bitness(ArchitectureBitness::Bits64);
        assert!(listing(KnowledgeEntityKind::Service, &long_mode).is_empty());
        assert!(listing(KnowledgeEntityKind::Exception, &long_mode).is_empty());
        assert!(!listing(KnowledgeEntityKind::Service, &with_bitness(ArchitectureBitness::Bits16)).is_empty());
        assert!(!listing(KnowledgeEntityKind::Concept, &long_mode).is_empty());
    }

    // KnowledgeViewModelTest: resetFiltersRestoresAllFilters. AcademicCenterViewTest:
    // resetFiltersRestoresAllFiltersAndBitnessToNeutral.
    #[test]
    fn the_default_filter_narrows_nothing_and_any_change_makes_it_active() {
        assert!(!KnowledgeFilter::default().is_active());
        assert!(!KnowledgeFilter { query: "   ".into(), ..KnowledgeFilter::default() }.is_active());

        let changed = [
            KnowledgeFilter { query: "test".into(), ..KnowledgeFilter::default() },
            with_bitness(ArchitectureBitness::Bits64),
            KnowledgeFilter { dialect: Dialect::Nasm, ..KnowledgeFilter::default() },
            KnowledgeFilter { category: Some(InstructionCategory::Strings), ..KnowledgeFilter::default() },
            KnowledgeFilter { register_group: Some(RegisterGroup::General), ..KnowledgeFilter::default() },
            KnowledgeFilter { syntax_class: Some(SyntaxClass::Directive), ..KnowledgeFilter::default() },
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

        assert_eq!(sixteen.clone().retained_for(corpus, entity("AX")), sixteen);
        assert_eq!(sixteen.clone().retained_for(corpus, entity("ADD")), sixteen);
        // The filters of the other layers do not hide an entity of this one.
        assert_eq!(sixteen.clone().retained_for(corpus, entity("DB")), sixteen);
        assert_eq!(sixteen.clone().retained_for(corpus, entity("concept.proc.stack_frame")), sixteen);
    }

    #[test]
    fn a_filter_that_hides_the_opened_entity_is_reset() {
        let corpus = Corpus::get();
        let neutral = KnowledgeFilter::default();
        let sixteen = with_bitness(ArchitectureBitness::Bits16);
        let segments = KnowledgeFilter { register_group: Some(RegisterGroup::Segment), ..KnowledgeFilter::default() };
        let nasm = KnowledgeFilter { dialect: Dialect::Nasm, ..KnowledgeFilter::default() };
        let typed = KnowledgeFilter { query: "xchg".into(), ..KnowledgeFilter::default() };

        assert_eq!(sixteen.clone().retained_for(corpus, entity("RAX")), neutral, "RAX is not a 16-bit register");
        assert_eq!(sixteen.retained_for(corpus, entity("SYSCALL")), neutral);
        assert_eq!(with_bitness(ArchitectureBitness::Bits64).retained_for(corpus, entity("AAA")), neutral);
        assert_eq!(segments.clone().retained_for(corpus, entity("AX")), neutral, "AX is not a segment register");
        assert_eq!(segments.clone().retained_for(corpus, entity("DS")), segments);
        assert_eq!(nasm.clone().retained_for(corpus, entity("syntax.masm.op.offset")), neutral);
        assert_eq!(nasm.clone().retained_for(corpus, entity("MOV")), nasm);
        assert_eq!(typed.clone().retained_for(corpus, entity("XCHG")), typed);
        assert_eq!(typed.retained_for(corpus, entity("MOV")), neutral, "the search text hides MOV");
        assert_eq!(
            with_bitness(ArchitectureBitness::Bits64).retained_for(corpus, entity("dos.int21.09h")),
            neutral,
            "DOS services are hidden in 64 bits"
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
}
