//! Purpose-specific views of the corpus (ADR-013, Annex D §D.7). Each consumer sees only what it needs: the
//! analysis view is the strict boundary for the lexer and the linter, the others serve the editor and the
//! Academic Center.

use std::collections::{BTreeSet, HashSet};

use super::compatibility::{CompatibilityContext, resolve_requirement};
use super::corpus::Corpus;
use super::types::*;
use crate::Language;
use crate::catalog::InstructionCategory;
use crate::lexer;

/// Strict boundary view for the lexer, the highlighter and the lint rules.
///
/// It only exposes the mnemonics and directives the active assembler dialect recognises, so academic entries of
/// another dialect never make user code look right or wrong.
#[derive(Debug, Clone, Copy)]
pub struct AnalysisView<'a> {
    corpus: &'a Corpus,
}

impl<'a> AnalysisView<'a> {
    pub(super) fn new(corpus: &'a Corpus) -> Self {
        Self { corpus }
    }

    /// The mnemonics the dialect accepts, upper case. An unspecific dialect accepts those of every dialect.
    pub fn recognized_mnemonics(&self, dialect: Dialect) -> &'a BTreeSet<String> {
        self.corpus.recognized_mnemonics_cache[dialect as usize].get_or_init(|| self.compute_mnemonics(dialect))
    }

    fn compute_mnemonics(&self, dialect: Dialect) -> BTreeSet<String> {
        let any = dialect == Dialect::Unknown;
        let mut result = BTreeSet::new();
        for entry in self.corpus.instructions() {
            let recognized = entry.recognized_by.is_empty()
                || any
                || entry.recognized_by.contains(&Dialect::Common)
                || entry.recognized_by.contains(&dialect);
            if !recognized {
                continue;
            }
            result.insert(entry.mnemonic.to_uppercase());
            for alias in &entry.aliases {
                if any || alias.dialect == Dialect::Common || alias.dialect == dialect {
                    result.insert(alias.name.to_uppercase());
                }
            }
        }
        result.extend(self.corpus.recognized_assembler_mnemonics(dialect).iter().cloned());
        result
    }

    /// Whether the word is a mnemonic of the dialect, ignoring case and surrounding space.
    pub fn is_recognized(&self, word: &str, dialect: Dialect) -> bool {
        contains_upper(self.recognized_mnemonics(dialect), word)
    }

    /// The directives, operators and preprocessor words of the dialect, upper case.
    pub fn recognized_directives(&self, dialect: Dialect) -> &'a BTreeSet<String> {
        self.corpus.recognized_directives_cache[dialect as usize].get_or_init(|| self.compute_directives(dialect))
    }

    fn compute_directives(&self, dialect: Dialect) -> BTreeSet<String> {
        let mut result: BTreeSet<String> = lexer::base_directives(dialect)
            .iter()
            .map(|word| (*word).to_owned())
            .collect();
        for item in self.corpus.syntax_items() {
            let is_directive_like = matches!(
                item.syntax_class,
                SyntaxClass::Directive | SyntaxClass::Preprocessor | SyntaxClass::Operator
            );
            if is_directive_like && item.supports_dialect(dialect) {
                result.insert(item.token.to_uppercase());
            }
        }
        result
    }

    /// Whether the word is a directive of the dialect, ignoring case and surrounding space.
    pub fn is_directive(&self, word: &str, dialect: Dialect) -> bool {
        contains_upper(self.recognized_directives(dialect), word)
    }
}

fn contains_upper(set: &BTreeSet<String>, word: &str) -> bool {
    let word = word.trim();
    !word.is_empty() && crate::text::with_upper(word, |upper| set.contains(upper))
}

/// What the editor shows when the pointer rests on a word.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HoverResult {
    pub id: String,
    pub title: String,
    /// `"Instruction"`, `"Register"` or the name of a [`SyntaxClass`].
    pub kind: String,
    pub summary: String,
    pub description: String,
    pub primary_form: String,
    pub flags_summary: Option<String>,
    pub availability_note: Option<String>,
    pub is_user_symbol: bool,
}

/// View for the editor's hover and quick info.
#[derive(Debug, Clone, Copy)]
pub struct HoverView<'a> {
    corpus: &'a Corpus,
}

impl<'a> HoverView<'a> {
    pub(super) fn new(corpus: &'a Corpus) -> Self {
        Self { corpus }
    }

    /// Describes an instruction, a register or a syntax item, in that order of preference.
    pub fn resolve(&self, token: &str, language: Language) -> Option<HoverResult> {
        if token.trim().is_empty() {
            return None;
        }
        let upper = token.trim().to_uppercase();

        if let Some(instruction) = self.corpus.find_instruction(&upper) {
            let primary_form = instruction
                .forms
                .first()
                .and_then(|form| form.syntax.first())
                .map_or(&instruction.mnemonic, |syntax| &syntax.text);
            return Some(HoverResult {
                id: instruction.id.clone(),
                title: instruction.mnemonic.clone(),
                kind: "Instruction".to_owned(),
                summary: instruction.summary(language).to_owned(),
                description: instruction.description(language).to_owned(),
                primary_form: primary_form.clone(),
                flags_summary: Some(instruction.flag_summary.format_table()),
                availability_note: None,
                is_user_symbol: false,
            });
        }

        if let Some(register) = self.corpus.find_register(&upper) {
            return Some(HoverResult {
                id: register.id.clone(),
                title: register.name.clone(),
                kind: "Register".to_owned(),
                summary: self.corpus.localize(&register.conventional_use, language).to_owned(),
                description: self.corpus.localize(&register.write_semantics, language).to_owned(),
                primary_form: format!("{} ({}-bit)", register.name, register.size_bits),
                flags_summary: None,
                availability_note: None,
                is_user_symbol: false,
            });
        }

        self.corpus.find_syntax_item(token).map(|item| HoverResult {
            id: item.id.clone(),
            title: item.token.clone(),
            kind: item.syntax_class.name().to_owned(),
            summary: language.pick(&item.summary_en, &item.summary_es).to_owned(),
            description: language.pick(&item.description_en, &item.description_es).to_owned(),
            primary_form: item.token.clone(),
            flags_summary: None,
            availability_note: None,
            is_user_symbol: false,
        })
    }
}

/// A completion proposal.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Candidate {
    pub text: String,
    /// `"Instruction"`, `"Alias"`, `"Register"` or the name of a [`SyntaxClass`].
    pub kind: String,
    pub description: String,
    pub insert_text: String,
}

impl Candidate {
    fn new(text: &str, kind: &str, description: String) -> Self {
        Self {
            text: text.to_owned(),
            kind: kind.to_owned(),
            description,
            insert_text: text.to_owned(),
        }
    }
}

/// View for code completion that fits the active target and dialect.
#[derive(Debug, Clone, Copy)]
pub struct CompletionView<'a> {
    corpus: &'a Corpus,
}

impl<'a> CompletionView<'a> {
    pub(super) fn new(corpus: &'a Corpus) -> Self {
        Self { corpus }
    }

    /// Instructions, aliases, registers and syntax items that start with the prefix. With a context, whatever it
    /// certainly cannot use is left out.
    pub fn candidates(
        &self,
        prefix: &str,
        context: Option<&CompatibilityContext>,
        language: Language,
    ) -> Vec<Candidate> {
        let clean = prefix.trim().to_uppercase();
        let dialect = context.map(|c| c.dialect).filter(|d| *d != Dialect::Common);
        let mut result = Vec::new();

        for entry in self.corpus.instructions() {
            if let Some(context) = context {
                let unavailable = |form: &InstructionForm| {
                    resolve_requirement(&form.requirement, context).availability == Availability::Unavailable
                };
                if !entry.forms.is_empty() && entry.forms.iter().all(unavailable) {
                    continue;
                }
            }
            let summary = entry.summary(language);
            if entry.mnemonic.starts_with(&clean) {
                result.push(Candidate::new(&entry.mnemonic, "Instruction", summary.to_owned()));
            }
            for alias in &entry.aliases {
                let other_dialect = dialect.is_some_and(|d| alias.dialect != Dialect::Common && alias.dialect != d);
                if alias.name.starts_with(&clean) && !other_dialect {
                    result.push(Candidate::new(
                        &alias.name,
                        "Alias",
                        format!("{summary} ({})", entry.mnemonic),
                    ));
                }
            }
        }

        // AL is its own entry and also a view of AX, EAX and RAX: each name is offered once, and a register's own
        // entry wins over the same name seen as a view of a wider register.
        let mut available = Vec::new();
        let mut offered: HashSet<&str> = HashSet::new();
        for register in self.corpus.registers() {
            let unavailable = context.is_some_and(|c| {
                resolve_requirement(&register.requirement, c).availability == Availability::Unavailable
            });
            if unavailable {
                continue;
            }
            available.push(register);
            if register.name.starts_with(&clean) && offered.insert(&register.name) {
                let description = match language {
                    Language::Spanish if !register.conventional_use.trim().is_empty() => {
                        register.conventional_use.clone()
                    }
                    Language::Spanish => "Registro".to_owned(),
                    Language::English => "Register".to_owned(),
                };
                result.push(Candidate::new(&register.name, "Register", description));
            }
        }
        for register in available {
            for view in &register.views {
                if !view.name.starts_with(&clean) || offered.contains(view.name.as_str()) {
                    continue;
                }
                let too_wide = context.is_some_and(|c| {
                    (c.generation == CpuGeneration::I8086 && view.size_bits > 16)
                        || (!c.generation.is_64_bit() && view.size_bits > 32)
                });
                if too_wide {
                    continue;
                }
                let description = match language {
                    Language::Spanish => format!("Subregistro de {}", register.name),
                    Language::English => format!("Subregister of {}", register.name),
                };
                offered.insert(&view.name);
                result.push(Candidate::new(&view.name, "Register", description));
            }
        }

        for item in self.corpus.syntax_items() {
            if !item.token.to_uppercase().starts_with(&clean) {
                continue;
            }
            let supported = dialect.is_none_or(|d| {
                item.dialects.is_empty()
                    || item
                        .dialects
                        .iter()
                        .any(|s| s.dialect == Dialect::Common || s.dialect == d)
            });
            if supported {
                let description = language.pick(&item.summary_en, &item.summary_es).to_owned();
                result.push(Candidate::new(&item.token, item.syntax_class.name(), description));
            }
        }
        result
    }
}

/// View that maps architectural registers to what a debugger backend can show.
#[derive(Debug, Clone, Copy)]
pub struct DebugView<'a> {
    corpus: &'a Corpus,
}

impl<'a> DebugView<'a> {
    pub(super) fn new(corpus: &'a Corpus) -> Self {
        Self { corpus }
    }

    /// The registers a backend exposes, including those every backend does.
    pub fn exposed_registers(&self, backend: &str) -> Vec<&'a RegisterEntry> {
        self.corpus
            .registers()
            .iter()
            .filter(|register| register.exposed_by.iter().any(|b| b == backend || b == "all"))
            .collect()
    }

    pub fn find_register(&self, name: &str) -> Option<&'a RegisterEntry> {
        self.corpus.find_register(name)
    }
}

/// View for the Academic Center and the reference browser.
#[derive(Debug, Clone, Copy)]
pub struct ReferenceView<'a> {
    corpus: &'a Corpus,
}

impl<'a> ReferenceView<'a> {
    pub(super) fn new(corpus: &'a Corpus) -> Self {
        Self { corpus }
    }

    pub fn all_instructions(&self) -> &'a [InstructionEntry] {
        self.corpus.instructions()
    }

    pub fn find_instruction(&self, mnemonic: &str) -> Option<&'a InstructionEntry> {
        self.corpus.find_instruction(mnemonic)
    }

    pub fn filter(
        &self,
        category: Option<InstructionCategory>,
        target_cpu: Option<&str>,
        search: Option<&str>,
    ) -> Vec<&'a InstructionEntry> {
        self.corpus.filter(category, target_cpu, search)
    }

    pub fn all_registers(&self) -> &'a [RegisterEntry] {
        self.corpus.registers()
    }

    pub fn all_syntax_items(&self) -> &'a [SyntaxItem] {
        self.corpus.syntax_items()
    }

    pub fn all_services(&self) -> &'a [ServiceEntry] {
        self.corpus.services()
    }

    pub fn all_concepts(&self) -> &'a [ConceptEntry] {
        self.corpus.concepts()
    }

    pub fn all_learning_paths(&self) -> &'a [LearningPathEntry] {
        self.corpus.learning_paths()
    }

    pub fn all_examples(&self) -> &'a [ExampleEntry] {
        self.corpus.examples()
    }
}
