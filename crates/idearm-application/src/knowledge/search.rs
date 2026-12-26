//! Search across every kind of entity of the knowledge corpus: instructions, registers and flags, syntax,
//! interrupt services, CPU exceptions, concepts and learning paths.
//!
//! A query matches names, aliases and texts without regard to case or accents; punctuation such as `:` and `[`
//! is searched as written, and a few everyday words (`carry`, `pila`, `dos puntos`) find what they mean.

use std::cmp::Reverse;

use idearm_language::Language;
use idearm_language::knowledge::{
    ArchitectureBitness, ConceptEntry, Corpus, Dialect, InstructionEntry, LearningPathEntry, RegisterEntry,
    ServiceEntry, SyntaxItem, VectorStatus,
};
use unicode_normalization::UnicodeNormalization;

/// Kind of entity a search returns. The order is the order groups of equal relevance are listed in.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum KnowledgeEntityKind {
    Instruction,
    Register,
    Syntax,
    Service,
    /// A service the CPU itself raises, such as the divide error.
    Exception,
    Concept,
    Path,
}

impl KnowledgeEntityKind {
    pub const ALL: &'static [KnowledgeEntityKind] = &[
        Self::Instruction,
        Self::Register,
        Self::Syntax,
        Self::Service,
        Self::Exception,
        Self::Concept,
        Self::Path,
    ];

    /// The kind with this [`id`](Self::id).
    pub fn from_id(id: &str) -> Option<Self> {
        Self::ALL.iter().copied().find(|kind| kind.id() == id)
    }

    /// A stable name of the kind, for a front end to tell kinds apart.
    pub fn id(self) -> &'static str {
        match self {
            Self::Instruction => "instruction",
            Self::Register => "register",
            Self::Syntax => "syntax",
            Self::Service => "service",
            Self::Exception => "exception",
            Self::Concept => "concept",
            Self::Path => "path",
        }
    }

    pub fn label(self, language: Language) -> &'static str {
        match self {
            Self::Instruction => language.pick("Instruction", "Instrucción"),
            Self::Register => language.pick("Register / Flag", "Registro / Bandera"),
            Self::Syntax => language.pick("Syntax & Punctuation", "Sintaxis y Signos"),
            Self::Service => language.pick("Interrupt Service", "Servicio de Interrupción"),
            Self::Exception => language.pick("CPU Exception", "Excepción de CPU"),
            Self::Concept => language.pick("Concept", "Concepto"),
            Self::Path => language.pick("Learning Path", "Ruta de aprendizaje"),
        }
    }
}

/// The corpus entry a result stands for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KnowledgeEntity<'a> {
    Instruction(&'a InstructionEntry),
    Register(&'a RegisterEntry),
    Syntax(&'a SyntaxItem),
    Service(&'a ServiceEntry),
    Concept(&'a ConceptEntry),
    Path(&'a LearningPathEntry),
}

impl<'a> KnowledgeEntity<'a> {
    pub fn kind(self) -> KnowledgeEntityKind {
        match self {
            Self::Instruction(_) => KnowledgeEntityKind::Instruction,
            Self::Register(_) => KnowledgeEntityKind::Register,
            Self::Syntax(_) => KnowledgeEntityKind::Syntax,
            Self::Service(service) if service.vector_status == VectorStatus::ArchitecturalCpu => {
                KnowledgeEntityKind::Exception
            }
            Self::Service(_) => KnowledgeEntityKind::Service,
            Self::Concept(_) => KnowledgeEntityKind::Concept,
            Self::Path(_) => KnowledgeEntityKind::Path,
        }
    }

    /// The id the corpus gives the entity.
    pub fn id(self) -> &'a str {
        match self {
            Self::Instruction(instruction) => &instruction.id,
            Self::Register(register) => &register.id,
            Self::Syntax(item) => &item.id,
            Self::Service(service) => &service.id,
            Self::Concept(concept) => &concept.id,
            Self::Path(path) => &path.id,
        }
    }
}

/// One matched entity. A higher score is a better match.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KnowledgeSearchResult<'a> {
    pub id: String,
    pub title: String,
    pub subtitle: String,
    /// A code the front end titles after the subtitle, such as `vectorStatus.DOS_KERNEL` or `level.BASIC`:
    /// what places the entity in its layer and has no text in the corpus.
    pub subtitle_code: Option<String>,
    pub summary: String,
    pub entity: KnowledgeEntity<'a>,
    pub score: u32,
}

impl KnowledgeSearchResult<'_> {
    pub fn kind(&self) -> KnowledgeEntityKind {
        self.entity.kind()
    }
}

/// The results of one kind, best first.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SearchResultGroup<'a> {
    pub kind: KnowledgeEntityKind,
    pub items: Vec<KnowledgeSearchResult<'a>>,
}

/// Searches the corpus, keeping what the bitness and the dialect have. The groups come ordered by their best
/// match, and so do the items of each. `ArchitectureBitness::All` and `Dialect::Common` filter nothing.
pub fn search<'a>(
    corpus: &'a Corpus,
    raw_query: &str,
    language: Language,
    bitness: ArchitectureBitness,
    dialect: Dialect,
) -> Vec<SearchResultGroup<'a>> {
    let text = raw_query.trim();
    if text.is_empty() {
        return Vec::new();
    }
    let query = Query {
        text,
        normalized: normalize(text),
        language,
        bitness,
        dialect,
    };

    let mut items = Vec::new();
    search_instructions(corpus, &query, &mut items);
    search_registers(corpus, &query, &mut items);
    search_syntax_items(corpus, &query, &mut items);
    search_services(corpus, &query, &mut items);
    search_concepts(corpus, &query, &mut items);
    search_learning_paths(corpus, &query, &mut items);
    best_first(&mut items);

    // The items are in order, so splitting them by kind keeps each group in order.
    let mut groups: Vec<SearchResultGroup<'a>> = Vec::new();
    for item in items {
        match groups.iter_mut().find(|group| group.kind == item.kind()) {
            Some(group) => group.items.push(item),
            None => groups.push(SearchResultGroup {
                kind: item.kind(),
                items: vec![item],
            }),
        }
    }
    groups.sort_by_key(|group| (Reverse(group.items[0].score), group.kind));
    groups
}

/// Every match of [`search`] in one list, best first.
pub fn search_flat<'a>(
    corpus: &'a Corpus,
    raw_query: &str,
    language: Language,
    bitness: ArchitectureBitness,
    dialect: Dialect,
) -> Vec<KnowledgeSearchResult<'a>> {
    let mut items: Vec<_> = search(corpus, raw_query, language, bitness, dialect)
        .into_iter()
        .flat_map(|group| group.items)
        .collect();
    best_first(&mut items);
    items
}

/// Lower case, without accents and without surrounding space: the form texts are compared in.
pub fn normalize(text: &str) -> String {
    let unaccented: String = text.nfd().filter(|c| !('\u{0300}'..='\u{036F}').contains(c)).collect();
    unaccented.to_lowercase().trim().to_owned()
}

struct Query<'q> {
    /// As typed, trimmed.
    text: &'q str,
    normalized: String,
    language: Language,
    bitness: ArchitectureBitness,
    dialect: Dialect,
}

impl Query<'_> {
    fn is(&self, words: &[&str]) -> bool {
        words.contains(&self.normalized.as_str())
    }

    fn equals(&self, text: &str) -> bool {
        same(text, self.text)
    }

    /// Whether `name`, which the corpus writes in upper case, starts with the query.
    fn starts(&self, name: &str) -> bool {
        name.starts_with(&self.text.to_uppercase())
    }

    fn appears_in(&self, text: &str) -> bool {
        normalize(text).contains(&self.normalized)
    }

    fn spanish(&self) -> bool {
        self.language == Language::Spanish
    }
}

/// Whether two texts are equal without regard to case.
fn same(a: &str, b: &str) -> bool {
    a.eq_ignore_ascii_case(b) || a.to_lowercase() == b.to_lowercase()
}

/// By score, then by title without regard to case; equal items keep their order.
fn best_first(items: &mut [KnowledgeSearchResult<'_>]) {
    items.sort_by_cached_key(|item| (Reverse(item.score), item.title.to_uppercase().to_lowercase()));
}

fn search_syntax_items<'a>(corpus: &'a Corpus, query: &Query<'_>, found: &mut Vec<KnowledgeSearchResult<'a>>) {
    let colon = query.text == ":" || query.is(&["dos puntos", "dospuntos", "colon"]);
    let brackets =
        matches!(query.text, "[" | "]" | "[]") || query.is(&["corchetes", "corchete", "brackets", "bracket"]);

    for item in corpus.syntax_items() {
        if !query.bitness.supports_syntax_item(item) {
            continue;
        }
        if query.dialect != Dialect::Common && !item.supports_dialect(query.dialect) {
            continue;
        }
        let summary = query.language.pick(&item.summary_en, &item.summary_es);
        let description = query.language.pick(&item.description_en, &item.description_es);
        let (token, id) = (item.token.as_str(), item.id.as_str());

        let score = if (colon && (token == ":" || id.contains("colon")))
            || (brackets && (token.contains('[') || token.contains(']') || id.contains("bracket")))
            || query.equals(token)
        {
            100
        } else if token.starts_with(query.text) {
            85
        } else if query.appears_in(id) {
            75
        } else if query.appears_in(summary) || query.appears_in(description) {
            60
        } else {
            continue;
        };
        found.push(KnowledgeSearchResult {
            id: item.id.clone(),
            title: item.token.clone(),
            subtitle: item.syntax_class.display_name(query.language).to_owned(),
            subtitle_code: None,
            summary: summary.to_owned(),
            entity: KnowledgeEntity::Syntax(item),
            score,
        });
    }
}

fn search_registers<'a>(corpus: &'a Corpus, query: &Query<'_>, found: &mut Vec<KnowledgeSearchResult<'a>>) {
    let carry = query.is(&["acarreo", "carry"]);
    let extra_segment = query.is(&["segmento extra", "extra segment"]);
    let stack = query.is(&["stack", "pila"]);
    let carry_flag = || {
        query
            .language
            .pick("Carry Flag (CF)", "Bandera de acarreo (CF)")
            .to_owned()
    };

    for register in corpus.registers() {
        if !query.bitness.supports_register(register) {
            continue;
        }
        let name = register.name.as_str();
        let summary = corpus.localize(&register.conventional_use, query.language);
        let mut subtitle = register.group.display_name(query.language).to_owned();
        let mut score = if query.equals(name) {
            100
        } else if query.starts(name) {
            80
        } else {
            0
        };

        // A narrower view of the register, such as AH or AL.
        for view in &register.views {
            if query.equals(&view.name) {
                score = score.max(95);
                let part = query.language.pick("bits, part of", "bits, parte de");
                subtitle = format!("{} ({} {part} {name})", view.name, view.size_bits);
            }
        }
        // A flag of the register, such as CF.
        for field in &register.fields {
            if query.equals(&field.name) || query.equals(&field.id) {
                score = score.max(95);
                let flag = query.language.pick("Flag", "Bandera");
                subtitle = format!(
                    "{flag} {} ({})",
                    field.name,
                    corpus.localize(&field.meaning, query.language)
                );
            }
            if carry && (field.name.eq_ignore_ascii_case("CF") || field.id.to_lowercase().contains("cf")) {
                score = score.max(95);
                subtitle = carry_flag();
            }
        }
        if carry && (["FLAGS", "EFLAGS", "RFLAGS"].iter().any(|flags| same(name, flags)) || summary.contains("CF")) {
            score = score.max(95);
            subtitle = carry_flag();
        }
        if extra_segment && (same(name, "ES") || register.id.to_lowercase().contains("es")) {
            score = score.max(95);
            subtitle = query
                .language
                .pick("Extra Segment Register", "Registro de segmento extra")
                .to_owned();
        }
        if stack
            && ["SS", "SP", "BP"]
                .iter()
                .any(|stack_register| same(name, stack_register))
        {
            score = score.max(90);
            subtitle = if query.spanish() {
                format!("Registro de pila ({name})")
            } else {
                format!("Stack Register ({name})")
            };
        }
        if score == 0 && query.appears_in(summary) {
            score = 55;
        }
        if score > 0 {
            found.push(KnowledgeSearchResult {
                id: register.id.clone(),
                title: register.name.clone(),
                subtitle,
                subtitle_code: None,
                summary: summary.to_owned(),
                entity: KnowledgeEntity::Register(register),
                score,
            });
        }
    }
}

fn search_instructions<'a>(corpus: &'a Corpus, query: &Query<'_>, found: &mut Vec<KnowledgeSearchResult<'a>>) {
    let carry = query.is(&["acarreo", "carry"]);
    let stack = query.is(&["stack", "pila"]);

    for instruction in corpus.instructions() {
        if !query.bitness.supports_instruction(instruction) {
            continue;
        }
        let recognized = &instruction.recognized_by;
        if query.dialect != Dialect::Common && !recognized.is_empty() && !recognized.contains(&query.dialect) {
            continue;
        }
        let mnemonic = instruction.mnemonic.as_str();
        let summary = instruction.summary(query.language);
        let is_any = |mnemonics: &[&str]| mnemonics.iter().any(|other| same(mnemonic, other));
        let mut subtitle = instruction.category.display_name(query.language).to_owned();
        let mut score = if query.equals(mnemonic) {
            100
        } else if query.starts(mnemonic) {
            80
        } else {
            0
        };

        for alias in &instruction.aliases {
            if query.equals(&alias.name) {
                score = score.max(95);
                subtitle = format!("{}{mnemonic}", query.language.pick("Alias for ", "Alias de "));
            } else if query.starts(&alias.name) {
                score = score.max(75);
            }
        }
        if carry && is_any(&["ADC", "SBB", "STC", "CLC", "CMC", "JC", "JNC"]) {
            score = score.max(85);
            subtitle = if query.spanish() {
                format!("Instrucción de acarreo ({mnemonic})")
            } else {
                format!("Carry instruction ({mnemonic})")
            };
        }
        if stack && is_any(&["PUSH", "POP", "PUSHF", "POPF", "ENTER", "LEAVE"]) {
            score = score.max(85);
            subtitle = if query.spanish() {
                format!("Instrucción de pila ({mnemonic})")
            } else {
                format!("Stack instruction ({mnemonic})")
            };
        }
        if score == 0 && (query.appears_in(summary) || query.appears_in(instruction.description(query.language))) {
            score = 50;
        }
        if score > 0 {
            found.push(KnowledgeSearchResult {
                id: instruction.id.clone(),
                title: instruction.mnemonic.clone(),
                subtitle,
                subtitle_code: None,
                summary: summary.to_owned(),
                entity: KnowledgeEntity::Instruction(instruction),
                score,
            });
        }
    }
}

fn search_services<'a>(corpus: &'a Corpus, query: &Query<'_>, found: &mut Vec<KnowledgeSearchResult<'a>>) {
    let has = |text: &str| query.normalized.contains(text);
    let int_21h =
        has("21h") || has("int 21") || has("int21") || ((has("interrupcion") || has("interrupt")) && has("21"));

    for service in corpus.services() {
        // Real-mode DOS and BIOS interrupt services do not exist in 64-bit long mode; the exceptions the CPU
        // raises do. The Java search hides both.
        if query.bitness == ArchitectureBitness::Bits64 && service.vector_status != VectorStatus::ArchitecturalCpu {
            continue;
        }
        let summary = query.language.pick(&service.summary_en, &service.summary_es);
        let description = query.language.pick(&service.description_en, &service.description_es);
        let selector = service.selector.value.as_str();

        let score = if int_21h && same(&service.vector, "21h") {
            90
        } else if query.equals(&service.vector) {
            85
        } else if query.equals(&service.id) {
            95
        } else if query.equals(selector) {
            80
        } else if query.appears_in(summary) || query.appears_in(description) {
            60
        } else {
            continue;
        };
        found.push(KnowledgeSearchResult {
            id: service.id.clone(),
            title: super::entry::service_title(service),
            subtitle: service.environment.clone(),
            subtitle_code: Some(format!("vectorStatus.{}", service.vector_status.name())),
            summary: summary.to_owned(),
            entity: KnowledgeEntity::Service(service),
            score,
        });
    }
}

fn search_concepts<'a>(corpus: &'a Corpus, query: &Query<'_>, found: &mut Vec<KnowledgeSearchResult<'a>>) {
    for concept in corpus.concepts() {
        let title = query.language.pick(&concept.title_en, &concept.title_es);
        let summary = query.language.pick(&concept.summary_en, &concept.summary_es);
        let content = query.language.pick(&concept.content_en, &concept.content_es);

        let normalized_title = normalize(title);
        let score = if normalized_title == query.normalized {
            95
        } else if normalized_title.contains(&query.normalized) {
            75
        } else if query.appears_in(summary) || query.appears_in(content) {
            50
        } else {
            continue;
        };
        found.push(KnowledgeSearchResult {
            id: concept.id.clone(),
            title: title.to_owned(),
            subtitle: String::new(),
            subtitle_code: Some(format!("topic.{}", concept.category)),
            summary: summary.to_owned(),
            entity: KnowledgeEntity::Concept(concept),
            score,
        });
    }
}

/// Learning paths are not searched by the Java product; a path is found by its title or its objective.
fn search_learning_paths<'a>(corpus: &'a Corpus, query: &Query<'_>, found: &mut Vec<KnowledgeSearchResult<'a>>) {
    for path in corpus.learning_paths() {
        let title = query.language.pick(&path.title_en, &path.title_es);
        let objective = query.language.pick(&path.objective_en, &path.objective_es);
        let score = if normalize(title) == query.normalized {
            95
        } else if query.appears_in(title) {
            75
        } else if query.appears_in(objective) {
            50
        } else {
            continue;
        };
        found.push(KnowledgeSearchResult {
            id: path.id.clone(),
            title: title.to_owned(),
            subtitle: String::new(),
            subtitle_code: Some(format!("level.{}", path.level.name())),
            summary: objective.to_owned(),
            entity: KnowledgeEntity::Path(path),
            score,
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn groups(query: &str, language: Language) -> Vec<SearchResultGroup<'static>> {
        let found = search(
            Corpus::get(),
            query,
            language,
            ArchitectureBitness::All,
            Dialect::Common,
        );
        assert!(!found.is_empty(), "no results for '{query}'");
        found
    }

    fn of_kind<'a>(
        groups: &'a [SearchResultGroup<'static>],
        kind: KnowledgeEntityKind,
    ) -> &'a [KnowledgeSearchResult<'static>] {
        groups
            .iter()
            .find(|group| group.kind == kind)
            .map_or(&[][..], |group| group.items.as_slice())
    }

    fn titled(items: &[KnowledgeSearchResult<'_>], titles: &[&str]) -> bool {
        items
            .iter()
            .any(|item| titles.iter().any(|title| item.title.eq_ignore_ascii_case(title)))
    }

    #[test]
    fn dos_puntos_and_a_colon_find_the_syntax_entries_of_the_colon() {
        for query in ["dos puntos", ":"] {
            let found = groups(query, Language::Spanish);
            assert_eq!(found[0].kind, KnowledgeEntityKind::Syntax, "top group for '{query}'");
            assert!(
                found[0]
                    .items
                    .iter()
                    .any(|item| item.id.starts_with("syntax.common.colon")),
                "'{query}'"
            );
        }
    }

    #[test]
    fn corchetes_and_a_bracket_find_the_syntax_entries_of_brackets() {
        let named = groups("corchetes", Language::Spanish);
        assert_eq!(named[0].kind, KnowledgeEntityKind::Syntax);
        assert!(named[0].items.iter().any(|item| item.id.contains("bracket")));

        assert_eq!(groups("[", Language::Spanish)[0].kind, KnowledgeEntityKind::Syntax);
    }

    #[test]
    fn acarreo_and_carry_find_the_carry_flag_and_the_carry_instructions() {
        for query in ["acarreo", "carry"] {
            let found = groups(query, Language::Spanish);
            let flag = of_kind(&found, KnowledgeEntityKind::Register).iter().any(|item| {
                let subtitle = item.subtitle.to_lowercase();
                titled(std::slice::from_ref(item), &["FLAGS", "EFLAGS"])
                    || subtitle.contains("cf")
                    || subtitle.contains("acarreo")
            });
            assert!(flag, "'{query}' must find the CF flag or the FLAGS register");
            assert!(
                titled(
                    of_kind(&found, KnowledgeEntityKind::Instruction),
                    &["ADC", "SBB", "STC", "CLC"]
                ),
                "'{query}' must find the carry instructions"
            );
        }
    }

    #[test]
    fn segmento_extra_finds_the_es_register() {
        let found = groups("segmento extra", Language::Spanish);
        assert!(titled(of_kind(&found, KnowledgeEntityKind::Register), &["ES"]));
    }

    #[test]
    fn stack_finds_the_stack_registers_and_instructions() {
        let found = groups("stack", Language::English);
        assert!(titled(
            of_kind(&found, KnowledgeEntityKind::Register),
            &["SS", "SP", "BP"]
        ));
        assert!(titled(
            of_kind(&found, KnowledgeEntityKind::Instruction),
            &["PUSH", "POP"]
        ));
    }

    #[test]
    fn interrupcion_21h_finds_the_dos_services() {
        let found = groups("interrupción 21h", Language::Spanish);
        let services = of_kind(&found, KnowledgeEntityKind::Service);
        assert!(
            services.iter().any(|item| item.id.starts_with("dos.int21")),
            "{services:?}"
        );
    }

    #[test]
    fn an_alias_finds_the_instruction_it_stands_for() {
        let found = groups("sal", Language::Spanish);
        assert!(titled(of_kind(&found, KnowledgeEntityKind::Instruction), &["SHL"]));
    }

    #[test]
    fn the_flat_list_is_ordered_by_score_and_a_blank_query_finds_nothing() {
        let corpus = Corpus::get();
        let flat = search_flat(
            corpus,
            "carry",
            Language::English,
            ArchitectureBitness::All,
            Dialect::Common,
        );
        assert!(!flat.is_empty());
        assert!(flat.windows(2).all(|pair| pair[0].score >= pair[1].score));
        assert!(
            search(
                corpus,
                "  ",
                Language::English,
                ArchitectureBitness::All,
                Dialect::Common
            )
            .is_empty()
        );
    }

    #[test]
    fn a_cpu_exception_is_found_as_an_exception_and_a_dos_function_as_a_service() {
        let found = groups("divide error", Language::English);
        assert!(
            of_kind(&found, KnowledgeEntityKind::Exception)
                .iter()
                .any(|item| item.id == "cpu.exc.00h")
        );

        let dos = groups("interrupt 21h", Language::English);
        assert!(of_kind(&dos, KnowledgeEntityKind::Exception).is_empty());
        assert!(!of_kind(&dos, KnowledgeEntityKind::Service).is_empty());
    }

    // Not as Java: its search hides every interrupt service in 64 bits, CPU exceptions included.
    #[test]
    fn long_mode_hides_the_dos_and_bios_services_and_keeps_the_cpu_exceptions() {
        let corpus = Corpus::get();
        let long = |query| {
            search_flat(
                corpus,
                query,
                Language::English,
                ArchitectureBitness::Bits64,
                Dialect::Common,
            )
        };

        assert!(long("divide error").iter().any(|item| item.id == "cpu.exc.00h"));
        assert!(
            long("interrupt 21h")
                .iter()
                .all(|item| item.kind() != KnowledgeEntityKind::Service)
        );
    }

    #[test]
    fn what_places_a_result_in_its_layer_is_a_text_in_the_language_asked_for_or_a_code() {
        let corpus = Corpus::get();
        let find = |query, language| search_flat(corpus, query, language, ArchitectureBitness::All, Dialect::Common);

        let ah = find("ah", Language::Spanish)
            .into_iter()
            .find(|item| item.title == "AX")
            .expect("AX");
        assert!(ah.subtitle.contains("parte de AX"), "{}", ah.subtitle);
        let offset = find("offset", Language::Spanish)
            .into_iter()
            .find(|item| item.title == "OFFSET")
            .expect("OFFSET");
        assert_eq!(offset.subtitle, "Operador");
        let dos = find("interrupt 21h", Language::Spanish)
            .into_iter()
            .find(|item| item.id == "dos.int21.09h")
            .unwrap();
        assert_eq!(
            (dos.subtitle.as_str(), dos.subtitle_code.as_deref()),
            ("DOS", Some("vectorStatus.DOS_KERNEL"))
        );
        let path = find("leer una instrucción", Language::Spanish).remove(0);
        assert_eq!(
            (path.subtitle.as_str(), path.subtitle_code.as_deref()),
            ("", Some("level.BASIC"))
        );
    }

    #[test]
    fn a_learning_path_is_found_by_its_title_in_the_language_asked_for() {
        let english = groups("reading an instruction", Language::English);
        assert_eq!(
            of_kind(&english, KnowledgeEntityKind::Path)[0].id,
            "path.r1.read_instruction"
        );

        let spanish = groups("leer una instrucción", Language::Spanish);
        assert_eq!(
            of_kind(&spanish, KnowledgeEntityKind::Path)[0].title,
            "Leer una instrucción"
        );
    }

    #[test]
    fn every_kind_has_an_id_that_names_it_back() {
        for kind in KnowledgeEntityKind::ALL {
            assert_eq!(KnowledgeEntityKind::from_id(kind.id()), Some(*kind));
            assert!(!kind.label(Language::Spanish).is_empty());
        }
    }

    #[test]
    fn normalizes_case_accents_and_surrounding_space() {
        assert_eq!(normalize("  Interrupción "), "interrupcion");
    }
}
