//! One entity of the knowledge corpus as the Academic Center reads it: what it is, the parts that describe it,
//! the entities it points to and the sources it cites.
//!
//! An entry carries the texts of the corpus in the language asked for, and codes for what the corpus has no
//! text for: the kind of a section, the tag of an item, the status of a vector, a level, a topic, how an operand
//! is accessed. The front end titles those codes from its bundles. Three names are written in this crate and in
//! `idearm-language`, in both languages: the category of an instruction, the group of a register and the class
//! of a syntax item, which the lists also filter by. Names of products and of CPUs, mnemonics and the notation
//! of operands (`REG_MEM`) are shown as they are.

use idearm_language::Language;
use idearm_language::catalog::{FlagEffect, FlagSummary};
use idearm_language::knowledge::{
    ArchitectureBitness, Citation, ConceptEntry, Corpus, Dialect, InstructionEntry, InstructionForm, LearningPathEntry,
    Operand, RegisterEntry, ServiceEntry, SyntaxItem,
};

use super::search::{KnowledgeEntity, KnowledgeEntityKind};
use crate::editor;

/// What a section of an entry holds. The front end titles a section by the [`id`](Self::id) of its kind.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SectionKind {
    Syntax,
    Description,
    Forms,
    Flags,
    Pitfalls,
    Example,
    RegisterFamily,
    WriteSemantics,
    FlagFields,
    Dialects,
    Inputs,
    BufferFormat,
    Outputs,
    Effects,
    Availability,
    Prerequisites,
    Steps,
    Exercises,
}

impl SectionKind {
    pub const ALL: &'static [SectionKind] = &[
        Self::Syntax,
        Self::Description,
        Self::Forms,
        Self::Flags,
        Self::Pitfalls,
        Self::Example,
        Self::RegisterFamily,
        Self::WriteSemantics,
        Self::FlagFields,
        Self::Dialects,
        Self::Inputs,
        Self::BufferFormat,
        Self::Outputs,
        Self::Effects,
        Self::Availability,
        Self::Prerequisites,
        Self::Steps,
        Self::Exercises,
    ];

    pub fn id(self) -> &'static str {
        match self {
            Self::Syntax => "syntax",
            Self::Description => "description",
            Self::Forms => "forms",
            Self::Flags => "flags",
            Self::Pitfalls => "pitfalls",
            Self::Example => "example",
            Self::RegisterFamily => "registerFamily",
            Self::WriteSemantics => "writeSemantics",
            Self::FlagFields => "flagFields",
            Self::Dialects => "dialects",
            Self::Inputs => "inputs",
            Self::BufferFormat => "bufferFormat",
            Self::Outputs => "outputs",
            Self::Effects => "effects",
            Self::Availability => "availability",
            Self::Prerequisites => "prerequisites",
            Self::Steps => "steps",
            Self::Exercises => "exercises",
        }
    }
}

/// How an item is shown.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ItemTag {
    /// A paragraph: `text`.
    Text,
    /// Assembly source or a table, in a fixed-width face: `text`.
    Code,
    /// A line of a list: a `label` in a fixed-width face, a `text`, and a `link` when the label opens an entry.
    Row,
    /// A flag an instruction affects: `label` is its letter, `text` the symbol of the effect, `value` its code.
    Flag,
    /// A form of an instruction: `label` is what it does, `text` the CPU it needs, `items` its operands.
    Form,
    /// An explicit operand of a form: `label` is its place and its notation, `value` how it is accessed.
    Operand,
    /// An operand a form uses without naming it: `value` is how it is accessed and `text` a note about it.
    Implicit,
    /// An exercise of a learning path: `label` is its id, `items` its prompt, its starter code and its solution.
    Exercise,
    /// The solution of an exercise, which the reader opens: `items` are its code and its explanation.
    Solution,
    /// What the built-in emulator does differently: `text`.
    Caveat,
    /// A fact shown as a chip next to the title: `label` is its text and `value` its code. The tag of a badge
    /// names the fact instead: see [`KnowledgeEntry::badges`].
    Badge,
}

impl ItemTag {
    pub fn id(self) -> &'static str {
        match self {
            Self::Text => "text",
            Self::Code => "code",
            Self::Row => "row",
            Self::Flag => "flag",
            Self::Form => "form",
            Self::Operand => "operand",
            Self::Implicit => "implicit",
            Self::Exercise => "exercise",
            Self::Solution => "solution",
            Self::Caveat => "caveat",
            Self::Badge => "badge",
        }
    }
}

/// The facts an entry shows as badges. The front end titles a badge by its fact, and a click on a badge of a
/// filterable fact sets that filter.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum BadgeFact {
    Category,
    Cpu,
    /// `value` is 16, 32 or 64 and `text` says whether the entity is `valid` or `invalid` there.
    Bitness,
    Level,
    RegisterGroup,
    Size,
    SyntaxClass,
    /// `value` is `code` for what an assembler accepts and `notation` for what only explains.
    Assemblable,
    Dialect,
    /// `label` is the environment of a service, such as `DOS`, and `value` the status of its vector.
    Environment,
    /// `value` is the category of a concept, which the front end titles.
    Topic,
}

impl BadgeFact {
    pub fn id(self) -> &'static str {
        match self {
            Self::Category => "category",
            Self::Cpu => "cpu",
            Self::Bitness => "bitness",
            Self::Level => "level",
            Self::RegisterGroup => "registerGroup",
            Self::Size => "size",
            Self::SyntaxClass => "syntaxClass",
            Self::Assemblable => "assemblable",
            Self::Dialect => "dialect",
            Self::Environment => "environment",
            Self::Topic => "topic",
        }
    }
}

/// A piece of an entry. Which fields mean something depends on the tag.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KnowledgeItem {
    /// An [`ItemTag`] id, or a [`BadgeFact`] id for a badge.
    pub tag: &'static str,
    pub label: String,
    pub text: String,
    /// A code the front end reads, never a text to show.
    pub value: String,
    /// The id of the entry the item opens.
    pub link: Option<String>,
    pub items: Vec<KnowledgeItem>,
}

impl KnowledgeItem {
    fn new(tag: ItemTag) -> Self {
        Self {
            tag: tag.id(),
            label: String::new(),
            text: String::new(),
            value: String::new(),
            link: None,
            items: Vec::new(),
        }
    }

    fn text(text: &str) -> Self {
        Self {
            text: text.to_owned(),
            ..Self::new(ItemTag::Text)
        }
    }

    fn code(text: &str) -> Self {
        Self {
            text: text.to_owned(),
            ..Self::new(ItemTag::Code)
        }
    }

    fn row(label: impl Into<String>, text: impl Into<String>) -> Self {
        Self {
            label: label.into(),
            text: text.into(),
            ..Self::new(ItemTag::Row)
        }
    }

    fn badge(fact: BadgeFact, value: impl Into<String>, label: impl Into<String>) -> Self {
        Self {
            tag: fact.id(),
            value: value.into(),
            label: label.into(),
            ..Self::new(ItemTag::Badge)
        }
    }
}

/// A titled part of an entry, such as its syntax or an example.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KnowledgeSection {
    pub kind: SectionKind,
    pub items: Vec<KnowledgeItem>,
}

/// Another entry this one points to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KnowledgeLink {
    pub id: String,
    pub title: String,
}

/// A source an entry cites. Edition and page data come from the citation and from annex G, never from here.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KnowledgeSource {
    /// The citation as the corpus writes it.
    pub citation: String,
    /// The key of the reference work in the list of sources.
    pub work_key: String,
    /// The author, title and edition of the work when annex G records them; empty otherwise.
    pub work: String,
    /// How far annex G says the work was consulted; absent when the annex does not describe it.
    pub status: Option<&'static str>,
    /// Whether the link between the citation and the work is inferred from the identifier of the source,
    /// because annex G does not state it.
    pub inferred: bool,
    pub section: Option<String>,
    /// The printed page, when the citation gives one.
    pub page: Option<String>,
    /// What the citation names inside the section when it is not a page.
    pub detail: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KnowledgeEntry {
    pub id: String,
    pub title: String,
    pub kind: KnowledgeEntityKind,
    pub summary: String,
    /// Facts shown next to the title; the tag of each is a [`BadgeFact`] id.
    pub badges: Vec<KnowledgeItem>,
    pub sections: Vec<KnowledgeSection>,
    pub related: Vec<KnowledgeLink>,
    pub sources: Vec<KnowledgeSource>,
}

const DEEP_LINK_PREFIX: &str = "idearm://kb/";

/// The entity a reference names: an id of the corpus, with or without the `idearm://kb/` prefix of a deep link
/// and the `#form` of an instruction form, or a word as it is written in a source (a mnemonic or one of its
/// aliases, a directive, a register or one of its views). Letter case does not matter for a word.
pub fn find<'a>(corpus: &'a Corpus, reference: &str) -> Option<KnowledgeEntity<'a>> {
    let reference = reference.trim();
    let reference = reference.strip_prefix(DEEP_LINK_PREFIX).unwrap_or(reference);
    if reference.is_empty() {
        return None;
    }
    let lookup = |reference: &str| {
        None.or_else(|| corpus.find_instruction(reference).map(KnowledgeEntity::Instruction))
            .or_else(|| editor::find_syntax_item(corpus, reference).map(KnowledgeEntity::Syntax))
            .or_else(|| corpus.find_register(reference).map(KnowledgeEntity::Register))
            .or_else(|| corpus.find_service(reference).map(KnowledgeEntity::Service))
            .or_else(|| find_concept(corpus, reference).map(KnowledgeEntity::Concept))
            .or_else(|| find_path(corpus, reference).map(KnowledgeEntity::Path))
    };
    lookup(reference).or_else(|| lookup(reference.split_once('#')?.0))
}

/// The id of the entry that documents a word, for a link from the editor to the Academic Center.
pub fn entry_id<'a>(corpus: &'a Corpus, reference: &str) -> Option<&'a str> {
    find(corpus, reference).map(KnowledgeEntity::id)
}

/// The entry of a reference in the given language, or `None` when the corpus does not document it.
pub fn entry(corpus: &Corpus, reference: &str, language: Language) -> Option<KnowledgeEntry> {
    find(corpus, reference).map(|entity| entry_of(corpus, entity, language))
}

/// The entry of an entity of the corpus. Every kind of entity has one.
pub fn entry_of(corpus: &Corpus, entity: KnowledgeEntity<'_>, language: Language) -> KnowledgeEntry {
    let writer = Writer { corpus, language };
    let (title, summary, badges, sections, related, sources) = match entity {
        KnowledgeEntity::Instruction(instruction) => writer.instruction(instruction),
        KnowledgeEntity::Register(register) => writer.register(register),
        KnowledgeEntity::Syntax(item) => writer.syntax(item),
        KnowledgeEntity::Service(service) => writer.service(service),
        KnowledgeEntity::Concept(concept) => writer.concept(concept),
        KnowledgeEntity::Path(path) => writer.path(path),
    };
    KnowledgeEntry {
        id: entity.id().to_owned(),
        title,
        kind: entity.kind(),
        summary,
        badges,
        sections: sections.into_iter().flatten().collect(),
        related,
        sources: sources.iter().map(|citation| source(citation)).collect(),
    }
}

/// The name an entity is listed and linked by.
pub fn title_of(entity: KnowledgeEntity<'_>, language: Language) -> String {
    match entity {
        KnowledgeEntity::Instruction(instruction) => instruction.mnemonic.clone(),
        KnowledgeEntity::Register(register) => register.name.clone(),
        KnowledgeEntity::Syntax(item) => item.token.clone(),
        KnowledgeEntity::Service(service) => service_title(service),
        KnowledgeEntity::Concept(concept) => language.pick(&concept.title_en, &concept.title_es).to_owned(),
        KnowledgeEntity::Path(path) => language.pick(&path.title_en, &path.title_es).to_owned(),
    }
}

/// The one-line summary of an entity, as a list shows it.
pub fn summary_of(corpus: &Corpus, entity: KnowledgeEntity<'_>, language: Language) -> String {
    match entity {
        KnowledgeEntity::Instruction(instruction) => instruction.summary(language),
        KnowledgeEntity::Register(register) => corpus.localize(&register.conventional_use, language),
        KnowledgeEntity::Syntax(item) => language.pick(&item.summary_en, &item.summary_es),
        KnowledgeEntity::Service(service) => language.pick(&service.summary_en, &service.summary_es),
        KnowledgeEntity::Concept(concept) => language.pick(&concept.summary_en, &concept.summary_es),
        KnowledgeEntity::Path(path) => language.pick(&path.objective_en, &path.objective_es),
    }
    .to_owned()
}

/// A service as a program calls it, such as `INT 21h AH=09h`. A vector the CPU raises has no selector.
pub(super) fn service_title(service: &ServiceEntry) -> String {
    let selector = &service.selector;
    let register = selector.register.trim();
    if selector.value.trim().is_empty() || register.is_empty() || register.eq_ignore_ascii_case("NONE") {
        format!("INT {}", service.vector)
    } else {
        format!("INT {} {register}={}", service.vector, selector.value)
    }
}

/// A citation of the corpus with the work annex G records for it.
pub fn source(citation: &str) -> KnowledgeSource {
    let parsed = Citation::parse(citation);
    let annex = parsed.work();
    let work = annex.map_or_else(String::new, |work| {
        [work.author, work.title, work.edition, work.revision]
            .into_iter()
            .filter(|part| !part.is_empty())
            .collect::<Vec<_>>()
            .join(", ")
    });
    KnowledgeSource {
        citation: parsed.text.to_owned(),
        work_key: parsed.work_key().to_owned(),
        work,
        status: annex.map(|work| work.status.id()),
        inferred: annex.is_some_and(|work| work.inferred),
        section: parsed.section.map(str::to_owned),
        page: parsed.page.map(str::to_owned),
        detail: parsed.detail.map(str::to_owned),
    }
}

/// A concept by its id, or by the last part of it, as a hover names it.
fn find_concept<'a>(corpus: &'a Corpus, reference: &str) -> Option<&'a ConceptEntry> {
    let suffix = format!(".{}", reference.to_lowercase());
    corpus
        .concepts()
        .iter()
        .find(|concept| concept.id.eq_ignore_ascii_case(reference) || concept.id.ends_with(&suffix))
}

fn find_path<'a>(corpus: &'a Corpus, reference: &str) -> Option<&'a LearningPathEntry> {
    corpus
        .learning_paths()
        .iter()
        .find(|path| path.id.eq_ignore_ascii_case(reference))
}

fn flag_effect_code(effect: FlagEffect) -> &'static str {
    match effect {
        FlagEffect::Modified => "MODIFIED",
        FlagEffect::Cleared => "CLEARED",
        FlagEffect::Set => "SET",
        FlagEffect::Undefined => "UNDEFINED",
        FlagEffect::Unaffected => "UNAFFECTED",
    }
}

/// The codes an instruction's flag can carry, for a front end to check it titles them all.
pub const FLAG_EFFECT_CODES: &[&str] = &["MODIFIED", "CLEARED", "SET", "UNDEFINED", "UNAFFECTED"];

type Parts<'a> = (
    String,
    String,
    Vec<KnowledgeItem>,
    Vec<Option<KnowledgeSection>>,
    Vec<KnowledgeLink>,
    &'a [String],
);

/// Writes the entry of each kind of entity in one language.
struct Writer<'c> {
    corpus: &'c Corpus,
    language: Language,
}

impl Writer<'_> {
    fn pick<'a>(&self, english: &'a str, spanish: &'a str) -> &'a str {
        self.language.pick(english, spanish)
    }

    /// A text of the corpus that has one language only, in the language of the entry.
    fn localized<'a>(&'a self, text: &'a str) -> &'a str {
        self.corpus.localize(text, self.language)
    }

    fn section(kind: SectionKind, items: Vec<KnowledgeItem>) -> Option<KnowledgeSection> {
        (!items.is_empty()).then_some(KnowledgeSection { kind, items })
    }

    fn prose(kind: SectionKind, text: &str) -> Option<KnowledgeSection> {
        Self::section(
            kind,
            if text.trim().is_empty() {
                Vec::new()
            } else {
                vec![KnowledgeItem::text(text)]
            },
        )
    }

    fn source_code(kind: SectionKind, text: &str) -> Option<KnowledgeSection> {
        Self::section(
            kind,
            if text.trim().is_empty() {
                Vec::new()
            } else {
                vec![KnowledgeItem::code(text)]
            },
        )
    }

    /// The corpus points to an instruction by its mnemonic and to anything else by its id; a concept may also
    /// name a register as `reg.sp` and an instruction as `inst.push`.
    fn link(&self, reference: &str) -> Option<KnowledgeLink> {
        let bare = reference
            .strip_prefix("reg.")
            .or_else(|| reference.strip_prefix("inst."));
        let entity = find(self.corpus, reference).or_else(|| find(self.corpus, bare?))?;
        Some(KnowledgeLink {
            id: entity.id().to_owned(),
            title: title_of(entity, self.language),
        })
    }

    fn links<'a>(&self, references: impl IntoIterator<Item = &'a String>) -> Vec<KnowledgeLink> {
        let mut links: Vec<KnowledgeLink> = Vec::new();
        for link in references.into_iter().filter_map(|reference| self.link(reference)) {
            if !links.contains(&link) {
                links.push(link);
            }
        }
        links
    }

    fn link_rows(&self, links: Vec<KnowledgeLink>) -> Vec<KnowledgeItem> {
        links
            .into_iter()
            .map(|link| {
                let entity = find(self.corpus, &link.id);
                let summary = entity
                    .map(|entity| summary_of(self.corpus, entity, self.language))
                    .unwrap_or_default();
                KnowledgeItem {
                    link: Some(link.id),
                    ..KnowledgeItem::row(link.title, summary)
                }
            })
            .collect()
    }

    fn instruction<'a>(&self, instruction: &'a InstructionEntry) -> Parts<'a> {
        let category = instruction.category;
        let mut badges = vec![
            KnowledgeItem::badge(
                BadgeFact::Category,
                category.name(),
                category.display_name(self.language),
            ),
            KnowledgeItem::badge(BadgeFact::Cpu, "", instruction.min_cpu_gen.display_name()),
        ];
        for bitness in [
            ArchitectureBitness::Bits16,
            ArchitectureBitness::Bits32,
            ArchitectureBitness::Bits64,
        ] {
            let validity = if bitness.supports_instruction(instruction) {
                "valid"
            } else {
                "invalid"
            };
            badges.push(KnowledgeItem {
                text: validity.to_owned(),
                ..KnowledgeItem::badge(BadgeFact::Bitness, bitness.code(), "")
            });
        }
        badges.push(KnowledgeItem::badge(
            BadgeFact::Level,
            instruction.pedagogical_level.name(),
            "",
        ));

        let pitfalls = instruction
            .pitfalls
            .iter()
            .map(|pitfall| KnowledgeItem::text(self.localized(pitfall)));
        let sections = vec![
            Self::source_code(SectionKind::Syntax, &instruction.syntax_variants.join("\n")),
            Self::prose(SectionKind::Description, instruction.description(self.language)),
            Self::section(
                SectionKind::Forms,
                instruction.forms.iter().map(|form| self.form(form)).collect(),
            ),
            // A section without items says that the instruction leaves every flag as it was.
            Some(KnowledgeSection {
                kind: SectionKind::Flags,
                items: flags(&instruction.flag_summary),
            }),
            Self::section(SectionKind::Pitfalls, pitfalls.collect()),
            Self::source_code(SectionKind::Example, &instruction.example),
        ];
        let related = self.links(instruction.related.iter().map(|related| &related.id));
        (
            instruction.mnemonic.clone(),
            instruction.summary(self.language).to_owned(),
            badges,
            sections,
            related,
            &instruction.sources,
        )
    }

    fn form(&self, form: &InstructionForm) -> KnowledgeItem {
        let written = form.syntax.first().map_or("", |syntax| syntax.text.as_str());
        let label = if form.operation_plain.trim().is_empty() {
            written
        } else {
            &form.operation_plain
        };
        let name = |operand: &Operand| {
            operand
                .register
                .clone()
                .unwrap_or_else(|| operand.kind.name().to_owned())
        };
        let explicit = form.operands.iter().map(|operand| KnowledgeItem {
            label: format!("#{} {}", operand.position, name(operand)),
            value: operand.access.name().to_owned(),
            ..KnowledgeItem::new(ItemTag::Operand)
        });
        let implicit = form.implicit_operands.iter().map(|operand| KnowledgeItem {
            label: name(operand),
            value: operand.access.name().to_owned(),
            text: operand
                .note
                .as_deref()
                .map(|note| self.localized(note))
                .unwrap_or_default()
                .to_owned(),
            ..KnowledgeItem::new(ItemTag::Implicit)
        });
        KnowledgeItem {
            label: label.to_owned(),
            text: form.requirement.min_generation.display_name().to_owned(),
            items: explicit.chain(implicit).collect(),
            ..KnowledgeItem::new(ItemTag::Form)
        }
    }

    fn register<'a>(&self, register: &'a RegisterEntry) -> Parts<'a> {
        let group = register.group;
        let badges = vec![
            KnowledgeItem::badge(
                BadgeFact::RegisterGroup,
                group.name(),
                group.display_name(self.language),
            ),
            KnowledgeItem::badge(
                BadgeFact::Size,
                register.size_bits.to_string(),
                format!("{} bits", register.size_bits),
            ),
        ];
        // The same storage at 64, 32, 16 and 8 bits. A width opens its own entry, except the one already open.
        let family = self.corpus.register_family_of(register).into_iter().map(|member| {
            let current = member.name.eq_ignore_ascii_case(&register.name);
            let high_bit = member.offset_bits + member.size_bits - 1;
            let own_entry = entry_id(self.corpus, &member.name).filter(|id| *id != register.id);
            KnowledgeItem {
                value: if current { "current".to_owned() } else { String::new() },
                link: if current { None } else { own_entry.map(str::to_owned) },
                ..KnowledgeItem::row(
                    member.name,
                    format!("{} bits · bits {}-{high_bit}", member.size_bits, member.offset_bits),
                )
            }
        });
        let fields = register.fields.iter().map(|field| {
            KnowledgeItem::row(
                format!("Bit {} [{}]", field.bit_position, field.name),
                self.localized(&field.meaning),
            )
        });
        let sections = vec![
            Self::section(SectionKind::RegisterFamily, family.collect()),
            Self::prose(SectionKind::WriteSemantics, self.localized(&register.write_semantics)),
            Self::section(SectionKind::FlagFields, fields.collect()),
        ];
        let related = self.links(
            register
                .architectural_use
                .iter()
                .map(|usage| &usage.instruction_mnemonic),
        );
        let summary = self.localized(&register.conventional_use).to_owned();
        (
            register.name.clone(),
            summary,
            badges,
            sections,
            related,
            &register.sources,
        )
    }

    fn syntax<'a>(&self, item: &'a SyntaxItem) -> Parts<'a> {
        let class = item.syntax_class;
        let mut badges = vec![
            KnowledgeItem::badge(BadgeFact::SyntaxClass, class.name(), class.display_name(self.language)),
            KnowledgeItem::badge(
                BadgeFact::Assemblable,
                if item.assemblable { "code" } else { "notation" },
                "",
            ),
        ];
        let dialects = || {
            item.dialects
                .iter()
                .filter(|support| support.dialect != Dialect::Common)
        };
        badges.extend(dialects().map(|support| {
            KnowledgeItem::badge(
                BadgeFact::Dialect,
                support.dialect.name(),
                support.dialect.display_name(),
            )
        }));
        // How each dialect has the item: the version it was checked on and what that dialect does differently.
        let per_dialect = dialects().map(|support| {
            let name = match &support.version {
                Some(version) => format!("{} {version}", support.dialect.name()),
                None => support.dialect.name().to_owned(),
            };
            KnowledgeItem {
                value: if support.assemblable { "code" } else { "notation" }.to_owned(),
                ..KnowledgeItem::row(
                    name,
                    support
                        .note
                        .as_deref()
                        .map(|note| self.localized(note))
                        .unwrap_or_default(),
                )
            }
        });
        let sections = vec![
            Self::prose(
                SectionKind::Description,
                self.pick(&item.description_en, &item.description_es),
            ),
            Self::section(SectionKind::Dialects, per_dialect.collect()),
            Self::source_code(SectionKind::Example, &item.example),
        ];
        let summary = self.pick(&item.summary_en, &item.summary_es).to_owned();
        (
            item.token.clone(),
            summary,
            badges,
            sections,
            self.links(&item.contrast_with),
            &item.sources,
        )
    }

    fn service<'a>(&self, service: &'a ServiceEntry) -> Parts<'a> {
        let status = service.vector_status.name();
        let badges = vec![KnowledgeItem::badge(
            BadgeFact::Environment,
            status,
            &service.environment,
        )];
        let inputs = service.inputs.iter().map(|input| {
            let value = self.localized(&input.value);
            let register = if value.trim().is_empty() {
                input.register.clone()
            } else {
                format!("{} = {value}", input.register)
            };
            KnowledgeItem::row(register, self.localized(&input.meaning))
        });
        let buffer = service.buffer_format.iter().map(|field| {
            let place = format!("+{} [{}] ({})", field.offset, field.size, field.direction);
            KnowledgeItem::row(place, self.localized(&field.meaning))
        });
        let outputs = service
            .outputs
            .iter()
            .map(|output| KnowledgeItem::row(&output.target, self.localized(&output.meaning)));
        let availability = service.availability.iter().map(|backend| KnowledgeItem {
            value: backend.status.name().to_owned(),
            ..KnowledgeItem::row(
                &backend.backend,
                backend.caveat.as_deref().map(|c| self.localized(c)).unwrap_or_default(),
            )
        });
        // What the emulator IDEARM ships does differently is said again, where it cannot be missed.
        let caveats = service
            .availability
            .iter()
            .filter(|backend| backend.backend.eq_ignore_ascii_case("emu8086"))
            .filter_map(|backend| backend.caveat.as_deref())
            .map(|caveat| KnowledgeItem {
                text: self.localized(caveat).to_owned(),
                ..KnowledgeItem::new(ItemTag::Caveat)
            });
        let sections = vec![
            Self::prose(
                SectionKind::Description,
                self.pick(&service.description_en, &service.description_es),
            ),
            Self::section(SectionKind::Inputs, inputs.collect()),
            Self::section(SectionKind::BufferFormat, buffer.collect()),
            Self::section(SectionKind::Outputs, outputs.collect()),
            Self::prose(SectionKind::Effects, self.localized(&service.flags_and_registers)),
            Self::section(SectionKind::Availability, availability.chain(caveats).collect()),
            Self::source_code(SectionKind::Example, &service.example),
        ];
        let summary = self.pick(&service.summary_en, &service.summary_es).to_owned();
        (
            service_title(service),
            summary,
            badges,
            sections,
            Vec::new(),
            &service.sources,
        )
    }

    fn concept<'a>(&self, concept: &'a ConceptEntry) -> Parts<'a> {
        let badges = vec![
            KnowledgeItem::badge(BadgeFact::Topic, &concept.category, ""),
            KnowledgeItem::badge(BadgeFact::Level, concept.level.name(), ""),
        ];
        let sections = vec![
            Self::prose(
                SectionKind::Description,
                self.pick(&concept.content_en, &concept.content_es),
            ),
            Self::section(
                SectionKind::Prerequisites,
                self.link_rows(self.links(&concept.prerequisites)),
            ),
        ];
        let related = self.links(concept.related_instructions.iter().chain(&concept.related_concepts));
        let title = self.pick(&concept.title_en, &concept.title_es).to_owned();
        let summary = self.pick(&concept.summary_en, &concept.summary_es).to_owned();
        (title, summary, badges, sections, related, &concept.sources)
    }

    fn path<'a>(&self, path: &'a LearningPathEntry) -> Parts<'a> {
        let badges = vec![KnowledgeItem::badge(BadgeFact::Level, path.level.name(), "")];
        let steps = self.links(path.step_concept_ids.iter().chain(&path.step_instruction_ids));
        let exercises = path.exercises.iter().map(|exercise| {
            let mut items = vec![KnowledgeItem::text(self.pick(&exercise.prompt_en, &exercise.prompt_es))];
            if !exercise.starter_code.trim().is_empty() {
                items.push(KnowledgeItem::code(&exercise.starter_code));
            }
            let explanation = self.pick(&exercise.solution_explanation_en, &exercise.solution_explanation_es);
            let solution: Vec<KnowledgeItem> = [
                (!exercise.solution_code.trim().is_empty()).then(|| KnowledgeItem::code(&exercise.solution_code)),
                (!explanation.trim().is_empty()).then(|| KnowledgeItem::text(explanation)),
            ]
            .into_iter()
            .flatten()
            .collect();
            if !solution.is_empty() {
                items.push(KnowledgeItem {
                    items: solution,
                    ..KnowledgeItem::new(ItemTag::Solution)
                });
            }
            KnowledgeItem {
                label: exercise.id.clone(),
                items,
                ..KnowledgeItem::new(ItemTag::Exercise)
            }
        });
        let sections = vec![
            Self::section(
                SectionKind::Prerequisites,
                self.link_rows(self.links(&path.prerequisites)),
            ),
            Self::section(SectionKind::Steps, self.link_rows(steps)),
            Self::section(SectionKind::Exercises, exercises.collect()),
        ];
        let title = format!(
            "{}. {}",
            path.sequence_number,
            self.pick(&path.title_en, &path.title_es)
        );
        let objective = self.pick(&path.objective_en, &path.objective_es).to_owned();
        (title, objective, badges, sections, Vec::new(), &path.sources)
    }
}

/// The nine flags with what the instruction does to each, or nothing when it leaves them all as they were.
fn flags(summary: &FlagSummary) -> Vec<KnowledgeItem> {
    if !summary.is_any_affected() {
        return Vec::new();
    }
    let effects = [
        summary.o, summary.d, summary.i, summary.t, summary.s, summary.z, summary.a, summary.p, summary.c,
    ];
    ["O", "D", "I", "T", "S", "Z", "A", "P", "C"]
        .into_iter()
        .zip(effects)
        .map(|(flag, effect)| KnowledgeItem {
            label: flag.to_owned(),
            text: effect.symbol().to_owned(),
            value: flag_effect_code(effect).to_owned(),
            ..KnowledgeItem::new(ItemTag::Flag)
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry_of_reference(reference: &str, language: Language) -> KnowledgeEntry {
        entry(Corpus::get(), reference, language).unwrap_or_else(|| panic!("no entry for '{reference}'"))
    }

    fn section(entry: &KnowledgeEntry, kind: SectionKind) -> &[KnowledgeItem] {
        entry
            .sections
            .iter()
            .find(|section| section.kind == kind)
            .map_or(&[][..], |section| section.items.as_slice())
    }

    fn labels(items: &[KnowledgeItem]) -> Vec<&str> {
        items.iter().map(|item| item.label.as_str()).collect()
    }

    fn badge<'a>(entry: &'a KnowledgeEntry, fact: BadgeFact, value: &str) -> &'a KnowledgeItem {
        let found = entry
            .badges
            .iter()
            .find(|badge| badge.tag == fact.id() && (value.is_empty() || badge.value == value));
        found.unwrap_or_else(|| panic!("{} has no {} badge '{value}'", entry.id, fact.id()))
    }

    /// Every text an entry shows, to look for a word in it.
    fn texts(entry: &KnowledgeEntry) -> String {
        fn collect(items: &[KnowledgeItem], out: &mut String) {
            for item in items {
                out.push_str(&format!("{} {}\n", item.label, item.text));
                collect(&item.items, out);
            }
        }
        let mut out = format!("{}\n{}\n", entry.title, entry.summary);
        entry
            .sections
            .iter()
            .for_each(|section| collect(&section.items, &mut out));
        out
    }

    #[test]
    fn a_mnemonic_in_any_case_opens_its_instruction() {
        let mov = entry_of_reference("mov", Language::English);

        assert_eq!(mov.title, "MOV");
        assert_eq!(mov.kind, KnowledgeEntityKind::Instruction);
        assert!(!mov.summary.is_empty());
        for kind in [
            SectionKind::Syntax,
            SectionKind::Description,
            SectionKind::Forms,
            SectionKind::Example,
        ] {
            assert!(!section(&mov, kind).is_empty(), "MOV has no {}", kind.id());
        }
        assert_eq!(badge(&mov, BadgeFact::Category, "").value, "DATA_TRANSFER");
        assert_eq!(badge(&mov, BadgeFact::Category, "").label, "Data Transfer");
    }

    #[test]
    fn the_id_of_an_entry_opens_the_same_entry_and_so_does_its_deep_link() {
        let by_word = entry_of_reference("MOV", Language::English);

        assert_eq!(entry_id(Corpus::get(), "mov"), Some(by_word.id.as_str()));
        assert_eq!(entry_of_reference(&by_word.id, Language::English), by_word);
        assert_eq!(
            entry_of_reference(&format!("idearm://kb/{}", by_word.id), Language::English),
            by_word
        );
        assert_eq!(
            entry_of_reference(&format!("{}#form.r_rm", by_word.id), Language::English),
            by_word
        );
    }

    #[test]
    fn an_entry_is_written_in_the_language_asked_for() {
        let english = entry_of_reference("MOV", Language::English);
        let spanish = entry_of_reference("MOV", Language::Spanish);

        assert_ne!(english.summary, spanish.summary);
        assert_ne!(
            section(&english, SectionKind::Description),
            section(&spanish, SectionKind::Description)
        );
        assert_eq!(badge(&spanish, BadgeFact::Category, "").label, "Transferencia de Datos");
        // What is not prose is the same in both: the codes, the syntax and the example.
        assert_eq!(
            section(&english, SectionKind::Example),
            section(&spanish, SectionKind::Example)
        );
        assert_eq!(english.sources, spanish.sources);
    }

    #[test]
    fn an_instruction_tells_the_architectures_it_is_valid_in() {
        let aaa = entry_of_reference("AAA", Language::English);
        assert_eq!(badge(&aaa, BadgeFact::Bitness, "16").text, "valid");
        assert_eq!(badge(&aaa, BadgeFact::Bitness, "64").text, "invalid");

        let syscall = entry_of_reference("SYSCALL", Language::English);
        assert_eq!(badge(&syscall, BadgeFact::Bitness, "16").text, "invalid");
        assert_eq!(badge(&syscall, BadgeFact::Bitness, "64").text, "valid");
    }

    #[test]
    fn an_instruction_shows_its_nine_flags_or_none_when_it_changes_none() {
        let add = entry_of_reference("ADD", Language::English);
        let flags = section(&add, SectionKind::Flags);
        assert_eq!(labels(flags), ["O", "D", "I", "T", "S", "Z", "A", "P", "C"]);
        assert_eq!((flags[0].text.as_str(), flags[0].value.as_str()), ("M", "MODIFIED"));
        assert_eq!((flags[1].text.as_str(), flags[1].value.as_str()), ("-", "UNAFFECTED"));
        assert!(
            flags
                .iter()
                .all(|flag| FLAG_EFFECT_CODES.contains(&flag.value.as_str()))
        );

        let mov = entry_of_reference("MOV", Language::English);
        assert!(
            mov.sections
                .iter()
                .any(|section| section.kind == SectionKind::Flags && section.items.is_empty())
        );
    }

    #[test]
    fn a_form_lists_its_operands_and_the_ones_it_uses_without_naming_them() {
        let div = entry_of_reference("DIV", Language::English);
        let forms = section(&div, SectionKind::Forms);

        assert!(
            forms
                .iter()
                .all(|form| form.tag == "form" && !form.label.is_empty() && !form.text.is_empty())
        );
        assert!(
            forms
                .iter()
                .flat_map(|form| &form.items)
                .any(|operand| operand.tag == "operand")
        );
        // How an operand is accessed is a code the front end titles, never an upper-case word in the text.
        for operand in forms.iter().flat_map(|form| &form.items) {
            assert!(
                ["READ", "WRITE", "READ_WRITE"].contains(&operand.value.as_str()),
                "{operand:?}"
            );
            assert!(
                !operand.text.contains("READ") && !operand.text.contains("EXPLICIT"),
                "{operand:?}"
            );
        }
        assert!(
            forms
                .iter()
                .flat_map(|form| &form.items)
                .any(|operand| operand.tag == "implicit"),
            "{forms:?}"
        );
    }

    // AcademicCenterViewTest: openingOneWidthShowsTheOtherWidthsOfTheSameRegister,
    // the64BitRegisterAlsoShowsItsNarrowerWidths and theWidthAlreadyOpenIsNotClickable.
    #[test]
    fn a_register_shows_every_width_of_its_storage_and_only_the_others_open() {
        for name in ["AX", "RAX"] {
            let register = entry_of_reference(name, Language::Spanish);
            let family = section(&register, SectionKind::RegisterFamily);

            assert_eq!(register.kind, KnowledgeEntityKind::Register);
            for member in ["RAX", "EAX", "AX", "AH", "AL"] {
                assert!(
                    labels(family).contains(&member),
                    "the width family of {name} lacks {member}"
                );
            }
            for member in family {
                let current = member.label == name;
                assert_eq!(member.value == "current", current, "{}", member.label);
                assert_eq!(
                    member.link.is_none(),
                    current,
                    "{} in the family of {name}",
                    member.label
                );
            }
            let eax = family.iter().find(|member| member.label == "EAX").unwrap();
            assert_eq!(eax.link.as_deref(), Some("x86.reg.eax"));
            assert_eq!(eax.text, "32 bits · bits 0-31");
        }
    }

    // AcademicCenterViewTest: theRegisterCardExplainsWhatAPartialWriteDoes.
    #[test]
    fn the_64_bit_register_explains_what_a_partial_write_does() {
        let spanish = texts(&entry_of_reference("RAX", Language::Spanish)).to_lowercase();
        let english = texts(&entry_of_reference("RAX", Language::English)).to_lowercase();

        assert!(spanish.contains("cero"), "{spanish}");
        assert!(english.contains("zero") || english.contains("clear"), "{english}");
    }

    #[test]
    fn the_flags_register_lists_its_fields() {
        let flags = entry_of_reference("FLAGS", Language::English);
        let fields = section(&flags, SectionKind::FlagFields);

        assert!(
            fields.iter().any(|field| field.label.contains("[CF]")),
            "{:?}",
            labels(fields)
        );
        assert!(fields.iter().all(|field| !field.text.is_empty()));
    }

    #[test]
    fn a_syntax_item_tells_its_class_and_the_dialects_that_have_it() {
        let offset = entry_of_reference("OFFSET", Language::Spanish);

        assert_eq!(offset.kind, KnowledgeEntityKind::Syntax);
        assert_eq!(badge(&offset, BadgeFact::SyntaxClass, "OPERATOR").label, "Operador");
        assert_eq!(badge(&offset, BadgeFact::Assemblable, "").value, "code");
        assert_eq!(
            badge(&offset, BadgeFact::Dialect, "MASM").label,
            "Microsoft Macro Assembler"
        );
        assert_eq!(
            labels(section(&offset, SectionKind::Dialects)),
            ["MASM 6.11", "TASM 4.1"]
        );
        assert!(offset.related.iter().any(|link| link.id == "syntax.masm.op.ptr"));
        assert_eq!(
            entry_of_reference(".model", Language::English).kind,
            KnowledgeEntityKind::Syntax
        );
    }

    #[test]
    fn a_dos_function_shows_its_contract() {
        let print = entry_of_reference("dos.int21.09h", Language::English);

        assert_eq!(print.kind, KnowledgeEntityKind::Service);
        assert_eq!(print.title, "INT 21h AH=09h");
        let environment = badge(&print, BadgeFact::Environment, "");
        assert_eq!(
            (environment.label.as_str(), environment.value.as_str()),
            ("DOS", "DOS_KERNEL")
        );
        assert!(!section(&print, SectionKind::Inputs).is_empty());
        assert!(!section(&print, SectionKind::Availability).is_empty());
        assert!(
            section(&print, SectionKind::Availability)
                .iter()
                .any(|row| row.value == "AVAILABLE")
        );
    }

    #[test]
    fn a_cpu_exception_is_an_entry_of_its_own_kind_without_a_selector() {
        let divide = entry_of_reference("cpu.exc.00h", Language::Spanish);

        assert_eq!(divide.kind, KnowledgeEntityKind::Exception);
        assert_eq!(divide.title, "INT 00h");
        assert!(divide.summary.contains("#DE"));
        assert!(!section(&divide, SectionKind::Outputs).is_empty());
        assert!(!section(&divide, SectionKind::Example).is_empty());
    }

    #[test]
    fn a_concept_links_what_it_builds_on_and_what_it_relates_to() {
        let frame = entry_of_reference("concept.proc.stack_frame", Language::English);

        assert_eq!(frame.kind, KnowledgeEntityKind::Concept);
        assert_eq!(badge(&frame, BadgeFact::Topic, "").value, "PROCEDURES");
        let prerequisites = section(&frame, SectionKind::Prerequisites);
        assert!(
            prerequisites
                .iter()
                .any(|row| row.link.as_deref() == Some("x86.reg.sp")),
            "{prerequisites:?}"
        );
        assert!(frame.related.iter().any(|link| link.title == "CALL"));
        assert!(
            frame
                .related
                .iter()
                .any(|link| link.id == "concept.proc.calling_conventions")
        );
    }

    #[test]
    fn a_learning_path_shows_its_steps_and_its_exercises_with_their_solution() {
        let path = entry_of_reference("path.r2.data_and_registers", Language::Spanish);

        assert_eq!(path.kind, KnowledgeEntityKind::Path);
        assert!(path.title.starts_with("2. "), "{}", path.title);
        assert!(!path.summary.is_empty());
        let prerequisites = section(&path, SectionKind::Prerequisites);
        assert_eq!(prerequisites[0].link.as_deref(), Some("path.r1.read_instruction"));
        let steps = section(&path, SectionKind::Steps);
        assert!(steps.iter().any(|step| step.label == "MOV") && steps.iter().all(|step| step.link.is_some()));
        let exercise = &section(&path, SectionKind::Exercises)[0];
        assert_eq!(exercise.tag, "exercise");
        assert_eq!(exercise.items[0].tag, "text");
        assert!(
            exercise
                .items
                .iter()
                .any(|item| item.tag == "solution" && !item.items.is_empty())
        );
    }

    /// Fails when an entity of the corpus cannot be turned into an entry, whatever its kind.
    #[test]
    fn every_entity_of_the_corpus_has_an_entry_in_both_languages() {
        let corpus = Corpus::get();
        let entities = (corpus.instructions().iter().map(KnowledgeEntity::Instruction))
            .chain(corpus.registers().iter().map(KnowledgeEntity::Register))
            .chain(corpus.syntax_items().iter().map(KnowledgeEntity::Syntax))
            .chain(corpus.services().iter().map(KnowledgeEntity::Service))
            .chain(corpus.concepts().iter().map(KnowledgeEntity::Concept))
            .chain(corpus.learning_paths().iter().map(KnowledgeEntity::Path));

        let mut kinds = std::collections::HashSet::new();
        let mut count = 0;
        for entity in entities {
            for language in [Language::English, Language::Spanish] {
                let entry = entry_of(corpus, entity, language);
                assert_eq!(entry.id, entity.id());
                assert!(!entry.title.trim().is_empty(), "{} has no title", entry.id);
                assert!(!entry.summary.trim().is_empty(), "{} has no summary", entry.id);
                assert!(!entry.badges.is_empty(), "{} has no badge", entry.id);
                assert!(!entry.sections.is_empty(), "{} has no section", entry.id);
                // The id of an entry opens that entry, so a link to it never breaks.
                let reopened = find(corpus, &entry.id).map(KnowledgeEntity::id);
                assert_eq!(reopened, Some(entity.id()), "the id {} opens another entry", entry.id);
                kinds.insert(entry.kind);
            }
            count += 1;
        }
        assert!(count > 500, "{count}");
        assert_eq!(
            kinds.len(),
            KnowledgeEntityKind::ALL.len(),
            "a kind of the corpus has no entry: {kinds:?}"
        );
    }

    #[test]
    fn every_link_of_every_entry_opens_an_entry() {
        fn links(items: &[KnowledgeItem], out: &mut Vec<String>) {
            for item in items {
                out.extend(item.link.clone());
                links(&item.items, out);
            }
        }
        let corpus = Corpus::get();
        for concept in corpus.concepts() {
            let entry = entry_of(corpus, KnowledgeEntity::Concept(concept), Language::English);
            let mut ids: Vec<String> = entry.related.iter().map(|link| link.id.clone()).collect();
            entry
                .sections
                .iter()
                .for_each(|section| links(&section.items, &mut ids));
            assert!(!ids.is_empty(), "{} links nothing", entry.id);
            for id in ids {
                assert_eq!(entry_id(corpus, &id), Some(id.as_str()));
            }
        }
    }

    #[test]
    fn an_entry_shows_the_sources_the_corpus_cites_for_it() {
        let corpus = Corpus::get();
        let div = entry_of_reference("DIV", Language::English);
        let cited = &corpus.find_instruction("DIV").unwrap().sources;

        assert!(!cited.is_empty());
        assert_eq!(
            div.sources.iter().map(|source| &source.citation).collect::<Vec<_>>(),
            cited.iter().collect::<Vec<_>>()
        );
        let irvine = div
            .sources
            .iter()
            .find(|source| source.work_key == "src.irvine.5e-es")
            .expect("Irvine");
        assert!(
            irvine.work.starts_with("Kip R. Irvine, Lenguaje ensamblador"),
            "{}",
            irvine.work
        );
        assert!(irvine.work.ends_with("5th ed."), "{}", irvine.work);
    }

    #[test]
    fn every_entity_of_the_corpus_shows_a_source() {
        let corpus = Corpus::get();
        let entities = (corpus.instructions().iter().map(KnowledgeEntity::Instruction))
            .chain(corpus.registers().iter().map(KnowledgeEntity::Register))
            .chain(corpus.syntax_items().iter().map(KnowledgeEntity::Syntax))
            .chain(corpus.services().iter().map(KnowledgeEntity::Service))
            .chain(corpus.concepts().iter().map(KnowledgeEntity::Concept))
            .chain(corpus.learning_paths().iter().map(KnowledgeEntity::Path));

        let unsourced: Vec<&str> = entities
            .filter(|entity| {
                let sources = entry_of(corpus, *entity, Language::English).sources;
                sources.is_empty() || sources.iter().any(|source| source.citation.trim().is_empty())
            })
            .map(KnowledgeEntity::id)
            .collect();
        assert!(
            unsourced.is_empty(),
            "{} entities show no source: {unsourced:?}",
            unsourced.len()
        );
    }

    #[test]
    fn a_source_gives_a_page_only_when_its_citation_does() {
        let paged = source("src.irvine.5e-es#7.4.2:205");
        assert_eq!(
            (paged.section.as_deref(), paged.page.as_deref()),
            (Some("7.4.2"), Some("205"))
        );

        let named = source("src.intel-sdm.093#vol2:MOV");
        assert_eq!((named.page, named.detail.as_deref()), (None, Some("MOV")));
        // The volume 2 of the Intel manual is the row annex G did not consult, linked by inference.
        assert_eq!(
            (named.work.as_str(), named.status, named.inferred),
            ("Intel SDM, volume 2 (PDF)", Some("pending"), true)
        );
        assert_eq!((paged.status, paged.inferred), (Some("consulted"), false));
        let other_volume = source("src.intel-sdm.093#vol1:3.4.1");
        assert_eq!(
            (other_volume.work.as_str(), other_volume.status, other_volume.inferred),
            ("", None, false)
        );
        assert!(source("src.nasm.3.02#3.3").inferred);

        let free = source("Mano Digital Design §1.2: Binary Numbers");
        assert_eq!(
            (free.work.as_str(), free.section, free.page, free.status),
            ("", None, None, None)
        );
        assert_eq!(free.citation, "Mano Digital Design §1.2: Binary Numbers");
    }

    #[test]
    fn what_the_corpus_does_not_document_has_no_entry() {
        assert_eq!(entry(Corpus::get(), "my_label", Language::English), None);
        assert_eq!(entry(Corpus::get(), "  ", Language::English), None);
        assert_eq!(entry_id(Corpus::get(), "0Ah"), None);
    }
}
