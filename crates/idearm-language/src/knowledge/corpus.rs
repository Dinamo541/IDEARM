//! The in-memory knowledge corpus and its query API.

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::sync::{LazyLock, OnceLock};

use super::loader::{self, CorpusError};
use super::types::*;
use super::views::{AnalysisView, CompletionView, DebugView, HoverView, ReferenceView};
use crate::Language;
use crate::catalog::InstructionCategory;

static EMPTY_SET: BTreeSet<String> = BTreeSet::new();

/// Entries in insertion order with a lookup by id. Adding an id again replaces the entry in place.
#[derive(Debug)]
struct Store<T> {
    items: Vec<T>,
    by_id: HashMap<String, usize>,
}

impl<T> Default for Store<T> {
    fn default() -> Self {
        Self {
            items: Vec::new(),
            by_id: HashMap::new(),
        }
    }
}

impl<T> Store<T> {
    fn put(&mut self, id: &str, item: T) -> usize {
        if let Some(&at) = self.by_id.get(id) {
            self.items[at] = item;
            at
        } else {
            self.items.push(item);
            self.by_id.insert(id.to_owned(), self.items.len() - 1);
            self.items.len() - 1
        }
    }

    fn get(&self, id: &str) -> Option<&T> {
        self.by_id.get(id).map(|&at| &self.items[at])
    }
}

/// The Academic Knowledge Corpus (ADR-013): every instruction, register, syntax item, interrupt service, concept
/// and learning path IDEARM knows, loaded once from the files embedded in this crate.
#[derive(Debug, Default)]
pub struct Corpus {
    instructions: Store<InstructionEntry>,
    first_by_mnemonic: HashMap<String, usize>,
    all_by_mnemonic: HashMap<String, Vec<usize>>,
    alias_to_mnemonic: HashMap<String, String>,
    known_mnemonics: BTreeSet<String>,
    assembler_mnemonics: BTreeMap<Dialect, BTreeSet<String>>,
    all_assembler_mnemonics: BTreeSet<String>,
    registers: Store<RegisterEntry>,
    registers_by_name: HashMap<String, usize>,
    register_names: BTreeSet<String>,
    syntax_items: Store<SyntaxItem>,
    syntax_items_by_token: HashMap<String, Vec<usize>>,
    services: Store<ServiceEntry>,
    services_by_vector: HashMap<String, Vec<usize>>,
    vector_index: Vec<VectorIndexEntry>,
    vectors_by_number: HashMap<i32, usize>,
    vectors_by_hex: HashMap<String, usize>,
    concepts: Store<ConceptEntry>,
    learning_paths: Store<LearningPathEntry>,
    examples: Store<ExampleEntry>,
    sources: Store<SourceReference>,
    /// Source text to its (English, Spanish) pair.
    translations: HashMap<String, (String, String)>,
    pub(super) recognized_mnemonics_cache: [OnceLock<BTreeSet<String>>; Dialect::ALL.len()],
    pub(super) recognized_directives_cache: [OnceLock<BTreeSet<String>>; Dialect::ALL.len()],
}

static INSTANCE: LazyLock<Corpus> =
    LazyLock::new(|| Corpus::load().expect("the corpus embedded in idearm-language is valid"));

impl Corpus {
    /// The shared corpus, loaded on first use.
    ///
    /// # Panics
    /// If the embedded corpus files are malformed, which the tests of this crate rule out.
    pub fn get() -> &'static Corpus {
        &INSTANCE
    }

    /// Reads a fresh corpus from the embedded files. Most callers want [`Corpus::get`].
    pub fn load() -> Result<Corpus, CorpusError> {
        loader::load()
    }

    // --- Builders for the loader ---

    pub(super) fn add_instruction(&mut self, entry: InstructionEntry) {
        let mnemonic = entry.mnemonic.to_uppercase();
        self.known_mnemonics.insert(mnemonic.clone());
        for alias in &entry.aliases {
            let alias = alias.name.to_uppercase();
            self.alias_to_mnemonic.insert(alias.clone(), mnemonic.clone());
            self.known_mnemonics.insert(alias);
        }
        let id = entry.id.clone();
        let at = self.instructions.put(&id, entry);
        self.first_by_mnemonic.entry(mnemonic.clone()).or_insert(at);
        let all = self.all_by_mnemonic.entry(mnemonic).or_default();
        if !all.contains(&at) {
            all.push(at);
        }
    }

    pub(super) fn add_recognized_assembler_mnemonic(&mut self, dialect: Dialect, mnemonic: &str) {
        if mnemonic.trim().is_empty() {
            return;
        }
        let upper = mnemonic.to_uppercase();
        self.all_assembler_mnemonics.insert(upper.clone());
        self.assembler_mnemonics.entry(dialect).or_default().insert(upper);
    }

    pub(super) fn add_register(&mut self, register: RegisterEntry) {
        let name = register.name.to_uppercase();
        let views: Vec<String> = register.views.iter().map(|view| view.name.to_uppercase()).collect();
        let id = register.id.clone();
        let at = self.registers.put(&id, register);
        self.registers_by_name.insert(name.clone(), at);
        self.register_names.insert(name);
        for view in views {
            self.registers_by_name.entry(view.clone()).or_insert(at);
            self.register_names.insert(view);
        }
    }

    pub(super) fn add_syntax_item(&mut self, item: SyntaxItem) {
        let token = item.token.to_uppercase();
        let id = item.id.clone();
        let at = self.syntax_items.put(&id, item);
        let all = self.syntax_items_by_token.entry(token).or_default();
        if !all.contains(&at) {
            all.push(at);
        }
    }

    pub(super) fn add_service(&mut self, service: ServiceEntry) {
        let vector = service.vector.to_uppercase();
        let id = service.id.clone();
        let at = self.services.put(&id, service);
        let all = self.services_by_vector.entry(vector).or_default();
        if !all.contains(&at) {
            all.push(at);
        }
    }

    pub(super) fn add_vector_index_entry(&mut self, entry: VectorIndexEntry) {
        let at = self.vector_index.len();
        self.vectors_by_number.insert(entry.vector_number, at);
        self.vectors_by_hex.insert(entry.vector.to_uppercase(), at);
        self.vector_index.push(entry);
    }

    pub(super) fn add_concept(&mut self, concept: ConceptEntry) {
        let id = concept.id.clone();
        self.concepts.put(&id, concept);
    }

    pub(super) fn add_learning_path(&mut self, path: LearningPathEntry) {
        let id = path.id.clone();
        self.learning_paths.put(&id, path);
    }

    pub(super) fn add_translation(&mut self, source: &str, english: String, spanish: String) {
        if !source.trim().is_empty() {
            self.translations.insert(source.to_owned(), (english, spanish));
        }
    }

    // --- Translations ---

    /// The given corpus text in the requested language. Fields such as a register's conventional use, a flag's
    /// meaning or a service's inputs hold a single text, written in whichever language its author used; the
    /// translation table in `text/translations.json` is keyed by that text and gives both languages. A text the
    /// table does not know is returned as it is, so an untranslated entry still shows something.
    pub fn localize<'a>(&'a self, text: &'a str, language: Language) -> &'a str {
        match self.translations.get(text) {
            Some((english, spanish)) => {
                let chosen = language.pick(english, spanish);
                if chosen.trim().is_empty() { text } else { chosen }
            }
            None => text,
        }
    }

    /// Whether the translation table has an entry for this exact text.
    pub fn has_translation(&self, text: &str) -> bool {
        self.translations.contains_key(text)
    }

    // --- Instructions ---

    /// Finds an instruction by id, mnemonic or alias. Mnemonics and aliases ignore case and surrounding space.
    pub fn find_instruction(&self, mnemonic: &str) -> Option<&InstructionEntry> {
        if mnemonic.trim().is_empty() {
            return None;
        }
        if let Some(entry) = self.instructions.get(mnemonic) {
            return Some(entry);
        }
        let upper = mnemonic.trim().to_uppercase();
        let at = self.first_by_mnemonic.get(&upper).or_else(|| {
            self.alias_to_mnemonic
                .get(&upper)
                .and_then(|target| self.first_by_mnemonic.get(target))
        })?;
        Some(&self.instructions.items[*at])
    }

    /// Every entry that shares a mnemonic (MOVSD is both a string and an SSE2 instruction), resolving aliases.
    pub fn find_all_by_mnemonic(&self, mnemonic: &str) -> Vec<&InstructionEntry> {
        let upper = mnemonic.trim().to_uppercase();
        let indexes = self
            .all_by_mnemonic
            .get(&upper)
            .filter(|list| !list.is_empty())
            .or_else(|| {
                self.alias_to_mnemonic
                    .get(&upper)
                    .and_then(|target| self.all_by_mnemonic.get(target))
            });
        indexes
            .map(|list| list.iter().map(|&at| &self.instructions.items[at]).collect())
            .unwrap_or_default()
    }

    pub fn is_known_instruction(&self, mnemonic: &str) -> bool {
        self.find_instruction(mnemonic).is_some()
    }

    /// Every instruction, in corpus order.
    pub fn instructions(&self) -> &[InstructionEntry] {
        &self.instructions.items
    }

    /// Every primary mnemonic and alias, upper case, in alphabetical order.
    pub fn known_mnemonics(&self) -> &BTreeSet<String> {
        &self.known_mnemonics
    }

    /// The mnemonics an assembler accepts beyond the documented entries. An unspecific dialect gets the union.
    pub fn recognized_assembler_mnemonics(&self, dialect: Dialect) -> &BTreeSet<String> {
        if dialect.is_unspecific() {
            &self.all_assembler_mnemonics
        } else {
            self.assembler_mnemonics.get(&dialect).unwrap_or(&EMPTY_SET)
        }
    }

    /// The instructions of a category, or all of them for `None`.
    pub fn by_category(&self, category: Option<InstructionCategory>) -> Vec<&InstructionEntry> {
        self.instructions()
            .iter()
            .filter(|entry| category.is_none_or(|c| entry.category == c))
            .collect()
    }

    /// The instructions a CPU can run. A blank or unrecognised CPU name returns all of them.
    pub fn for_cpu(&self, target_cpu: &str) -> Vec<&InstructionEntry> {
        let target = CpuGeneration::parse(target_cpu);
        self.instructions()
            .iter()
            .filter(|entry| target == CpuGeneration::Unknown || entry.min_cpu_gen.is_supported_on(target))
            .collect()
    }

    /// The instructions whose mnemonic or one of whose aliases starts with the prefix, ignoring case.
    pub fn search_starting_with(&self, prefix: &str) -> Vec<&InstructionEntry> {
        let upper = prefix.trim().to_uppercase();
        self.instructions()
            .iter()
            .filter(|entry| {
                entry.mnemonic.starts_with(&upper) || entry.aliases.iter().any(|a| a.name.starts_with(&upper))
            })
            .collect()
    }

    /// Filters by category, CPU compatibility and an accent-insensitive text search. `None` skips a criterion.
    pub fn filter(
        &self,
        category: Option<InstructionCategory>,
        target_cpu: Option<&str>,
        search: Option<&str>,
    ) -> Vec<&InstructionEntry> {
        let target = target_cpu
            .filter(|cpu| !cpu.trim().is_empty())
            .map(CpuGeneration::parse);
        self.instructions()
            .iter()
            .filter(|entry| category.is_none_or(|c| entry.category == c))
            .filter(|entry| target.is_none_or(|t| t == CpuGeneration::Unknown || entry.min_cpu_gen.is_supported_on(t)))
            .filter(|entry| search.is_none_or(|query| entry.matches(query)))
            .collect()
    }

    /// Up to three known mnemonics within a small edit distance of a misspelling, closest first. Empty when the
    /// word is already known.
    pub fn suggest(&self, mnemonic: &str) -> Vec<String> {
        let word = mnemonic.trim().to_uppercase();
        if word.is_empty() || self.known_mnemonics.contains(&word) {
            return Vec::new();
        }
        let word: Vec<char> = word.chars().collect();
        let threshold = if word.len() <= 4 { 1 } else { 2 };
        let mut close: Vec<(usize, &String)> = self
            .known_mnemonics
            .iter()
            .filter_map(|candidate| {
                let candidate_chars: Vec<char> = candidate.chars().collect();
                edit_distance(&word, &candidate_chars)
                    .filter(|d| *d <= threshold)
                    .map(|d| (d, candidate))
            })
            .collect();
        // The candidates are already alphabetical and the sort is stable, so ties stay alphabetical.
        close.sort_by_key(|(distance, _)| *distance);
        close.into_iter().take(3).map(|(_, name)| name.clone()).collect()
    }

    // --- Registers ---

    /// Finds a register by name (its own or one of its views), ignoring case, or by id.
    pub fn find_register(&self, name_or_id: &str) -> Option<&RegisterEntry> {
        let trimmed = name_or_id.trim();
        if trimmed.is_empty() {
            return None;
        }
        match self.registers_by_name.get(&trimmed.to_uppercase()) {
            Some(&at) => Some(&self.registers.items[at]),
            None => self.registers.get(trimmed),
        }
    }

    pub fn registers(&self) -> &[RegisterEntry] {
        &self.registers.items
    }

    /// The whole width family of a register, widest first: the 64-bit container, then its 32, 16 and 8-bit views.
    ///
    /// A student who opens AX must be able to see that the same storage is called RAX at 64 bits, EAX at 32 and
    /// AH/AL at 8, so the family is resolved from whichever member is asked for: the chain of parents is walked
    /// up to the widest register, and that one contributes itself plus its declared views.
    ///
    /// The result is empty only when the register is unknown. A register with no wider container and no views,
    /// such as a segment register, is a family of one.
    pub fn register_family(&self, name_or_id: &str) -> Vec<RegisterView> {
        self.find_register(name_or_id)
            .map(|register| self.register_family_of(register))
            .unwrap_or_default()
    }

    /// The width family of this register; see [`Corpus::register_family`].
    pub fn register_family_of(&self, register: &RegisterEntry) -> Vec<RegisterView> {
        let root = self.widest_of(register);
        let mut family = vec![RegisterView {
            id: root.id.clone(),
            name: root.name.clone(),
            size_bits: root.size_bits,
            offset_bits: 0,
        }];
        for view in &root.views {
            if !family.iter().any(|existing| existing.id == view.id) {
                family.push(view.clone());
            }
        }
        // Widest first, and within one width the high half before the low one, the way a register is drawn.
        family.sort_by(|a, b| b.size_bits.cmp(&a.size_bits).then(b.offset_bits.cmp(&a.offset_bits)));
        family
    }

    /// The widest register that contains this one: RAX for AL, AX or EAX. Follows the parent chain and stops on
    /// a register with no parent, on an unknown parent, or on a cycle in the data.
    pub fn widest_of<'a>(&'a self, register: &'a RegisterEntry) -> &'a RegisterEntry {
        let mut current = register;
        let mut seen = HashSet::from([current.id.as_str()]);
        while let Some(parent_id) = current.parent_id.as_deref().filter(|id| !id.trim().is_empty()) {
            match self.registers.get(parent_id) {
                Some(parent) if seen.insert(parent.id.as_str()) => current = parent,
                _ => break,
            }
        }
        current
    }

    /// The name of every register and register view, upper case, in alphabetical order.
    pub fn register_names(&self) -> &BTreeSet<String> {
        &self.register_names
    }

    // --- Syntax items ---

    /// Finds a syntax item by id, or the first one with this token, ignoring case.
    pub fn find_syntax_item(&self, token_or_id: &str) -> Option<&SyntaxItem> {
        let trimmed = token_or_id.trim();
        if trimmed.is_empty() {
            return None;
        }
        self.syntax_items
            .get(trimmed)
            .or_else(|| self.find_syntax_items_by_token(trimmed).into_iter().next())
    }

    /// Every item with this token: the same directive is often documented once per dialect.
    pub fn find_syntax_items_by_token(&self, token: &str) -> Vec<&SyntaxItem> {
        self.syntax_items_by_token
            .get(&token.trim().to_uppercase())
            .map(|list| list.iter().map(|&at| &self.syntax_items.items[at]).collect())
            .unwrap_or_default()
    }

    pub fn syntax_items(&self) -> &[SyntaxItem] {
        &self.syntax_items.items
    }

    // --- Services and vectors ---

    pub fn services(&self) -> &[ServiceEntry] {
        &self.services.items
    }

    pub fn find_service(&self, id: &str) -> Option<&ServiceEntry> {
        self.services.get(id)
    }

    /// The service of a vector that a selector value picks, such as `("21h", "09h")`. Ignores case.
    pub fn find_service_by_selector(&self, vector: &str, selector_value: &str) -> Option<&ServiceEntry> {
        let wanted = selector_value.trim().to_uppercase();
        self.find_services_by_vector(vector)
            .into_iter()
            .find(|service| service.selector.value.to_uppercase() == wanted)
    }

    pub fn find_services_by_vector(&self, vector: &str) -> Vec<&ServiceEntry> {
        self.services_by_vector
            .get(&vector.trim().to_uppercase())
            .map(|list| list.iter().map(|&at| &self.services.items[at]).collect())
            .unwrap_or_default()
    }

    pub fn vector_index(&self) -> &[VectorIndexEntry] {
        &self.vector_index
    }

    pub fn find_vector(&self, number: i32) -> Option<&VectorIndexEntry> {
        self.vectors_by_number.get(&number).map(|&at| &self.vector_index[at])
    }

    /// Finds a vector by its hexadecimal name, such as `"21h"`. Ignores case.
    pub fn find_vector_by_hex(&self, vector: &str) -> Option<&VectorIndexEntry> {
        self.vectors_by_hex
            .get(&vector.trim().to_uppercase())
            .map(|&at| &self.vector_index[at])
    }

    // --- Concepts, paths, examples and sources ---

    pub fn concepts(&self) -> &[ConceptEntry] {
        &self.concepts.items
    }

    pub fn find_concept(&self, id: &str) -> Option<&ConceptEntry> {
        self.concepts.get(id)
    }

    pub fn learning_paths(&self) -> &[LearningPathEntry] {
        &self.learning_paths.items
    }

    /// Standalone examples. The corpus ships none yet: every example lives inside its instruction or service.
    pub fn examples(&self) -> &[ExampleEntry] {
        &self.examples.items
    }

    /// The bibliography that entries cite by id. The corpus ships no `semantic/sources.json` yet, so it is empty.
    pub fn sources(&self) -> &[SourceReference] {
        &self.sources.items
    }

    // --- Views ---

    pub fn reference_view(&self) -> ReferenceView<'_> {
        ReferenceView::new(self)
    }

    pub fn hover_view(&self) -> HoverView<'_> {
        HoverView::new(self)
    }

    pub fn completion_view(&self) -> CompletionView<'_> {
        CompletionView::new(self)
    }

    pub fn analysis_view(&self) -> AnalysisView<'_> {
        AnalysisView::new(self)
    }

    pub fn debug_view(&self) -> DebugView<'_> {
        DebugView::new(self)
    }
}

/// The optimal string alignment distance (insertions, deletions, substitutions and adjacent transpositions), or
/// `None` when the lengths alone put the words more than two edits apart.
fn edit_distance(a: &[char], b: &[char]) -> Option<usize> {
    if a.len().abs_diff(b.len()) > 2 {
        return None;
    }
    let mut distance = vec![vec![0usize; b.len() + 1]; a.len() + 1];
    for (i, row) in distance.iter_mut().enumerate() {
        row[0] = i;
    }
    for (j, cell) in distance[0].iter_mut().enumerate() {
        *cell = j;
    }
    for i in 1..=a.len() {
        for j in 1..=b.len() {
            let substitution = usize::from(a[i - 1] != b[j - 1]);
            let mut best = (distance[i - 1][j] + 1)
                .min(distance[i][j - 1] + 1)
                .min(distance[i - 1][j - 1] + substitution);
            if i > 1 && j > 1 && a[i - 1] == b[j - 2] && a[i - 2] == b[j - 1] {
                best = best.min(distance[i - 2][j - 2] + 1);
            }
            distance[i][j] = best;
        }
    }
    Some(distance[a.len()][b.len()])
}
