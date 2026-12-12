//! The instruction catalog: flat, educational metadata for every x86 instruction the corpus knows.
//!
//! The catalog is a view of the knowledge corpus (ADR-013): the functions here delegate to
//! [`Corpus::get`](crate::knowledge::Corpus::get) and flatten each entry into an [`InstructionInfo`].

use std::collections::BTreeSet;

use crate::Language;
use crate::knowledge::Corpus;
use crate::text::fold;

/// Baseline CPU generation for x86 architectures.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum CpuLevel {
    Cpu8086,
    Cpu80186,
    Cpu80286,
    Cpu80386,
    Cpu80486,
    Pentium,
    P6,
    X86_64,
}

impl CpuLevel {
    pub fn display_name(self) -> &'static str {
        match self {
            CpuLevel::Cpu8086 => "8086",
            CpuLevel::Cpu80186 => "80186",
            CpuLevel::Cpu80286 => "80286",
            CpuLevel::Cpu80386 => "80386",
            CpuLevel::Cpu80486 => "80486",
            CpuLevel::Pentium => "Pentium",
            CpuLevel::P6 => "P6",
            CpuLevel::X86_64 => "x86-64",
        }
    }

    /// 0 for the 8086 up to 7 for x86-64.
    pub fn level(self) -> u8 {
        self as u8
    }

    /// Whether a project that targets `target_cpu` can run an instruction of this level. No target allows all.
    pub fn is_supported_on(self, target_cpu: Option<&str>) -> bool {
        target_cpu.is_none_or(|cpu| self.level() <= Self::parse_level(cpu))
    }

    /// The level a CPU name stands for (`"8086"`, `"i386"`, `"Pentium Pro"`, `"x86-64"`); 0 when unrecognised.
    pub fn parse_level(cpu: &str) -> u8 {
        let clean = Self::normalized_name(cpu);
        let has = |needle: &str| clean.contains(needle);
        if has("64") {
            7
        } else if has("686") || has("P6") || has("PENTIUM PRO") || has("PENTIUM II") {
            6
        } else if has("8087") {
            0
        } else if has("80287") {
            2
        } else if has("80387") {
            3
        } else if has("8086") || has("8088") {
            0
        } else if has("186") {
            1
        } else if has("286") {
            2
        } else if has("386") {
            3
        } else if has("486") {
            4
        } else if has("586") || has("PENT") {
            5
        } else {
            0
        }
    }

    /// A CPU name in upper case without "CPU" and without the Intel "i" of `i386`. Only that leading "i" is
    /// removed: removing every "I" would turn "PENTIUM PRO" into "PENTUM PRO", which then never matches.
    pub fn normalized_name(cpu: &str) -> String {
        let clean = cpu.to_uppercase().replace("CPU", "");
        let clean = clean.trim();
        let mut chars = clean.chars();
        if chars.next() == Some('I') && chars.next().is_some_and(|c| c.is_ascii_digit()) {
            return clean[1..].to_owned();
        }
        clean.to_owned()
    }
}

/// Status of an individual processor flag after an instruction runs.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum FlagEffect {
    Modified,
    Cleared,
    Set,
    Undefined,
    Unaffected,
}

impl FlagEffect {
    pub fn symbol(self) -> &'static str {
        match self {
            FlagEffect::Modified => "M",
            FlagEffect::Cleared => "0",
            FlagEffect::Set => "1",
            FlagEffect::Undefined => "U",
            FlagEffect::Unaffected => "-",
        }
    }
}

/// The nine primary status and control flags: Overflow, Direction, Interrupt, Trap, Sign, Zero, Auxiliary, Parity
/// and Carry.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct FlagSummary {
    pub o: FlagEffect,
    pub d: FlagEffect,
    pub i: FlagEffect,
    pub t: FlagEffect,
    pub s: FlagEffect,
    pub z: FlagEffect,
    pub a: FlagEffect,
    pub p: FlagEffect,
    pub c: FlagEffect,
}

impl FlagSummary {
    pub const fn none() -> Self {
        use FlagEffect::Unaffected as U;
        Self {
            o: U,
            d: U,
            i: U,
            t: U,
            s: U,
            z: U,
            a: U,
            p: U,
            c: U,
        }
    }

    pub const fn standard_arithmetic() -> Self {
        use FlagEffect::{Modified as M, Unaffected as U};
        Self {
            o: M,
            d: U,
            i: U,
            t: U,
            s: M,
            z: M,
            a: M,
            p: M,
            c: M,
        }
    }

    pub const fn standard_logic() -> Self {
        use FlagEffect::{Cleared, Modified as M, Unaffected as U, Undefined};
        Self {
            o: Cleared,
            d: U,
            i: U,
            t: U,
            s: M,
            z: M,
            a: Undefined,
            p: M,
            c: Cleared,
        }
    }

    /// The flags in display order: O D I T S Z A P C.
    pub fn effects(&self) -> [FlagEffect; 9] {
        [self.o, self.d, self.i, self.t, self.s, self.z, self.a, self.p, self.c]
    }

    /// Whether at least one flag is marked as modified.
    pub fn is_any_modified(&self) -> bool {
        self.effects().contains(&FlagEffect::Modified)
    }

    /// Whether at least one flag is modified, cleared, set or left undefined.
    pub fn is_any_affected(&self) -> bool {
        self.effects().iter().any(|e| *e != FlagEffect::Unaffected)
    }

    pub fn format_table(&self) -> String {
        let symbols: Vec<&str> = self.effects().iter().map(|e| e.symbol()).collect();
        format!("O D I T S Z A P C\n{}", symbols.join(" "))
    }
}

impl Default for FlagSummary {
    fn default() -> Self {
        Self::none()
    }
}

/// Educational category of an instruction, used to filter and group them in the Academic Center and in tooltips.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum InstructionCategory {
    DataTransfer,
    Arithmetic,
    Logic,
    ControlFlow,
    Strings,
    FlagsControl,
    StackProcedures,
    SystemInterrupts,
    IoPorts,
    BitManipulation,
    FloatingPoint,
}

impl InstructionCategory {
    pub const ALL: &'static [InstructionCategory] = &[
        Self::DataTransfer,
        Self::Arithmetic,
        Self::Logic,
        Self::ControlFlow,
        Self::Strings,
        Self::FlagsControl,
        Self::StackProcedures,
        Self::SystemInterrupts,
        Self::IoPorts,
        Self::BitManipulation,
        Self::FloatingPoint,
    ];

    /// The upper-case name the corpus files use.
    pub fn name(self) -> &'static str {
        match self {
            Self::DataTransfer => "DATA_TRANSFER",
            Self::Arithmetic => "ARITHMETIC",
            Self::Logic => "LOGIC",
            Self::ControlFlow => "CONTROL_FLOW",
            Self::Strings => "STRINGS",
            Self::FlagsControl => "FLAGS_CONTROL",
            Self::StackProcedures => "STACK_PROCEDURES",
            Self::SystemInterrupts => "SYSTEM_INTERRUPTS",
            Self::IoPorts => "IO_PORTS",
            Self::BitManipulation => "BIT_MANIPULATION",
            Self::FloatingPoint => "FLOATING_POINT",
        }
    }

    pub fn display_name_en(self) -> &'static str {
        match self {
            Self::DataTransfer => "Data Transfer",
            Self::Arithmetic => "Arithmetic",
            Self::Logic => "Logic & Bitwise",
            Self::ControlFlow => "Control Flow & Jumps",
            Self::Strings => "String Operations",
            Self::FlagsControl => "Flags & Processor Control",
            Self::StackProcedures => "Stack & Procedures",
            Self::SystemInterrupts => "System & Interrupts",
            Self::IoPorts => "I/O & Ports",
            Self::BitManipulation => "Bit Scanning & Manipulation",
            Self::FloatingPoint => "Floating Point (x87)",
        }
    }

    pub fn display_name_es(self) -> &'static str {
        match self {
            Self::DataTransfer => "Transferencia de Datos",
            Self::Arithmetic => "Aritmética",
            Self::Logic => "Lógica y Bits",
            Self::ControlFlow => "Control de Flujo y Saltos",
            Self::Strings => "Operaciones de Cadenas",
            Self::FlagsControl => "Banderas y Control de CPU",
            Self::StackProcedures => "Pila y Procedimientos",
            Self::SystemInterrupts => "Sistema e Interrupciones",
            Self::IoPorts => "Entrada/Salida y Puertos",
            Self::BitManipulation => "Exploración y Manipulación de Bits",
            Self::FloatingPoint => "Coma Flotante (x87)",
        }
    }

    pub fn display_name(self, language: Language) -> &'static str {
        language.pick(self.display_name_en(), self.display_name_es())
    }

    /// Every instruction of this category.
    pub fn instructions(self) -> Vec<InstructionInfo> {
        by_category(Some(self))
    }

    /// Reads a category from its name or from its display name in either language, ignoring case.
    pub fn parse(text: &str) -> Option<Self> {
        let clean = text.trim();
        if clean.is_empty() {
            return None;
        }
        let same = |candidate: &str| candidate.to_lowercase() == clean.to_lowercase();
        Self::ALL
            .iter()
            .copied()
            .find(|cat| same(cat.name()) || same(cat.display_name_en()) || same(cat.display_name_es()))
    }
}

/// Educational metadata for an x86 Assembly instruction.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InstructionInfo {
    pub mnemonic: String,
    pub category: InstructionCategory,
    pub summary_en: String,
    pub summary_es: String,
    pub syntax_variants: Vec<String>,
    pub min_cpu: CpuLevel,
    pub flags: FlagSummary,
    pub description_en: String,
    pub description_es: String,
    pub example: String,
}

impl InstructionInfo {
    pub fn summary(&self, language: Language) -> &str {
        language.pick(&self.summary_en, &self.summary_es)
    }

    pub fn description(&self, language: Language) -> &str {
        language.pick(&self.description_en, &self.description_es)
    }

    /// Whether the query appears in the mnemonic, the summaries, the descriptions, the example or a syntax form,
    /// ignoring accents and case. A blank query matches everything.
    pub fn matches(&self, query: &str) -> bool {
        if query.trim().is_empty() {
            return true;
        }
        let clean = fold(query.trim());
        let fields = [
            &self.mnemonic,
            &self.summary_en,
            &self.summary_es,
            &self.description_en,
            &self.description_es,
            &self.example,
        ];
        fields
            .into_iter()
            .chain(&self.syntax_variants)
            .any(|field| fold(field).contains(&clean))
    }
}

/// Looks up an instruction by its mnemonic or by a variant alias (JE or JZ, WAIT or FWAIT), ignoring case and
/// surrounding whitespace.
pub fn find(mnemonic: &str) -> Option<InstructionInfo> {
    Corpus::get()
        .find_instruction(mnemonic)
        .map(|entry| entry.to_instruction_info())
}

pub fn is_known_instruction(mnemonic: &str) -> bool {
    Corpus::get().is_known_instruction(mnemonic)
}

pub fn all() -> Vec<InstructionInfo> {
    Corpus::get()
        .instructions()
        .iter()
        .map(|entry| entry.to_instruction_info())
        .collect()
}

/// The instructions a CPU can run. A blank or unrecognised CPU name returns all of them.
pub fn for_cpu(target_cpu: &str) -> Vec<InstructionInfo> {
    Corpus::get()
        .for_cpu(target_cpu)
        .into_iter()
        .map(|entry| entry.to_instruction_info())
        .collect()
}

/// The instructions of a category, or all of them for `None`.
pub fn by_category(category: Option<InstructionCategory>) -> Vec<InstructionInfo> {
    Corpus::get()
        .by_category(category)
        .into_iter()
        .map(|entry| entry.to_instruction_info())
        .collect()
}

pub fn search_starting_with(prefix: &str) -> Vec<InstructionInfo> {
    Corpus::get()
        .search_starting_with(prefix)
        .into_iter()
        .map(|entry| entry.to_instruction_info())
        .collect()
}

/// Filters by category, CPU compatibility and an accent-insensitive text search. `None` skips a criterion.
pub fn filter(
    category: Option<InstructionCategory>,
    target_cpu: Option<&str>,
    search: Option<&str>,
) -> Vec<InstructionInfo> {
    Corpus::get()
        .filter(category, target_cpu, search)
        .into_iter()
        .map(|entry| entry.to_instruction_info())
        .collect()
}

/// Every mnemonic an assembler accepts: the primary names plus the variant aliases (JNBE for JA, SAL for SHL).
///
/// This is the single source of truth for "is this word an instruction" (ADR-011). The lexer, the editor
/// highlighter and the unknown-instruction lint rule all key on it, so a typo is never coloured as valid and a
/// valid mnemonic is never underlined as a typo. Iteration order is alphabetical and stable.
pub fn known_mnemonics() -> &'static BTreeSet<String> {
    Corpus::get().known_mnemonics()
}

/// The mnemonics closest to a misspelling, for a "did you mean" hint. Empty when the word is already known or
/// nothing is close enough: a wrong suggestion teaches worse than none.
pub fn suggest(mnemonic: &str) -> Vec<String> {
    Corpus::get().suggest(mnemonic)
}
