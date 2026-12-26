//! The entities of the knowledge model (ADR-013): instructions and their forms, registers, syntax items,
//! interrupt services, concepts and learning paths.

use crate::Language;
use crate::catalog::{CpuLevel, FlagEffect, FlagSummary, InstructionCategory, InstructionInfo};
use crate::text::fold;

/// Declares an enum whose variants have the upper-case names the corpus files use.
macro_rules! named_enum {
    ($(#[$meta:meta])* $name:ident { $($(#[$vmeta:meta])* $variant:ident = $text:literal),+ $(,)? }) => {
        $(#[$meta])*
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
        pub enum $name { $($(#[$vmeta])* $variant),+ }

        impl $name {
            pub const ALL: &'static [$name] = &[$($name::$variant),+];

            /// The upper-case name the corpus files use.
            pub fn name(self) -> &'static str {
                match self { $($name::$variant => $text),+ }
            }

            /// The variant with exactly this name.
            pub fn from_name(name: &str) -> Option<Self> {
                Self::ALL.iter().copied().find(|v| v.name() == name)
            }
        }
    };
}

named_enum! {
    /// An assembler dialect. Differences between assemblers are data keyed by this enum, never code branches.
    Dialect { Masm = "MASM", Tasm = "TASM", Nasm = "NASM", Gas = "GAS", Common = "COMMON", Unknown = "UNKNOWN" }
}

impl Dialect {
    pub fn display_name(self) -> &'static str {
        match self {
            Dialect::Masm => "Microsoft Macro Assembler",
            Dialect::Tasm => "Borland Turbo Assembler",
            Dialect::Nasm => "Netwide Assembler",
            Dialect::Gas => "GNU Assembler",
            Dialect::Common => "Common / Dialect-neutral",
            Dialect::Unknown => "Unknown dialect",
        }
    }

    /// Reads a dialect from an assembler or toolchain name such as `"nasm"`, `"TASM 4.1"` or `"ml64"`.
    pub fn parse(name: &str) -> Self {
        let s = name.trim().to_uppercase();
        if s.is_empty() {
            Dialect::Unknown
        } else if s.contains("NASM") {
            Dialect::Nasm
        } else if s.contains("TASM") {
            Dialect::Tasm
        } else if s.contains("MASM") || s.contains("ML") {
            Dialect::Masm
        } else if s.contains("AS") {
            Dialect::Gas
        } else if s.contains("COMMON") {
            Dialect::Common
        } else {
            Dialect::Unknown
        }
    }

    /// Whether this is no concrete assembler, so nothing should be filtered by it.
    pub(crate) fn is_unspecific(self) -> bool {
        matches!(self, Dialect::Unknown | Dialect::Common)
    }
}

/// CPU generation hierarchy from the original 8086 to 64-bit AMD64/Intel 64, including the P6 family.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum CpuGeneration {
    I8086,
    I8087,
    I80186,
    I80286,
    I80287,
    I80386,
    I80387,
    I80486,
    Pentium,
    P6,
    X86_64,
    Unknown,
}

impl CpuGeneration {
    pub fn display_name(self) -> &'static str {
        match self {
            Self::I8086 => "8086",
            Self::I8087 => "8087",
            Self::I80186 => "80186",
            Self::I80286 => "80286",
            Self::I80287 => "80287",
            Self::I80386 => "80386",
            Self::I80387 => "80387",
            Self::I80486 => "80486",
            Self::Pentium => "Pentium",
            Self::P6 => "P6",
            Self::X86_64 => "x86-64",
            Self::Unknown => "Unknown",
        }
    }

    /// 0 for the 8086 up to 7 for x86-64; a coprocessor shares the level of its CPU. `Unknown` is 99.
    pub fn level(self) -> u8 {
        match self {
            Self::I8086 | Self::I8087 => 0,
            Self::I80186 => 1,
            Self::I80286 | Self::I80287 => 2,
            Self::I80386 | Self::I80387 => 3,
            Self::I80486 => 4,
            Self::Pentium => 5,
            Self::P6 => 6,
            Self::X86_64 => 7,
            Self::Unknown => 99,
        }
    }

    /// Whether something that needs this generation runs on `target`. Unknown on either side is never supported.
    pub fn is_supported_on(self, target: CpuGeneration) -> bool {
        self != Self::Unknown && target != Self::Unknown && self.level() <= target.level()
    }

    pub fn is_64_bit(self) -> bool {
        self == Self::X86_64
    }

    pub fn to_cpu_level(self) -> CpuLevel {
        match self {
            Self::I8086 | Self::I8087 | Self::Unknown => CpuLevel::Cpu8086,
            Self::I80186 => CpuLevel::Cpu80186,
            Self::I80286 | Self::I80287 => CpuLevel::Cpu80286,
            Self::I80386 | Self::I80387 => CpuLevel::Cpu80386,
            Self::I80486 => CpuLevel::Cpu80486,
            Self::Pentium => CpuLevel::Pentium,
            Self::P6 => CpuLevel::P6,
            Self::X86_64 => CpuLevel::X86_64,
        }
    }

    pub fn parse(cpu: &str) -> Self {
        if cpu.trim().is_empty() {
            return Self::Unknown;
        }
        let clean = CpuLevel::normalized_name(cpu);
        let has = |needle: &str| clean.contains(needle);
        if has("64") {
            Self::X86_64
        } else if has("686") || has("P6") || has("PENTIUM PRO") || has("PENTIUM II") {
            Self::P6
        } else if has("586") || has("PENT") {
            Self::Pentium
        } else if has("486") {
            Self::I80486
        } else if has("386") {
            Self::I80386
        } else if has("286") {
            Self::I80286
        } else if has("186") {
            Self::I80186
        } else if has("8087") {
            Self::I8087
        } else if has("80287") {
            Self::I80287
        } else if has("80387") {
            Self::I80387
        } else if has("8086") || has("8088") {
            Self::I8086
        } else {
            Self::Unknown
        }
    }
}

named_enum! {
    /// A CPU extension an instruction form may require.
    Feature {
        X87 = "X87", Mmx = "MMX", Sse = "SSE", Sse2 = "SSE2", Sse3 = "SSE3", Ssse3 = "SSSE3",
        Sse4_1 = "SSE4_1", Sse4_2 = "SSE4_2", Avx = "AVX", Avx2 = "AVX2", Avx512 = "AVX512",
        Bmi1 = "BMI1", Bmi2 = "BMI2", Adx = "ADX", Aesni = "AESNI", Sha = "SHA",
        Rdrand = "RDRAND", Rdseed = "RDSEED",
    }
}

impl Feature {
    pub fn description(self) -> &'static str {
        match self {
            Self::X87 => "x87 Floating Point Unit",
            Self::Mmx => "MultiMedia eXtensions",
            Self::Sse => "Streaming SIMD Extensions",
            Self::Sse2 => "Streaming SIMD Extensions 2",
            Self::Sse3 => "Streaming SIMD Extensions 3",
            Self::Ssse3 => "Supplemental Streaming SIMD Extensions 3",
            Self::Sse4_1 => "Streaming SIMD Extensions 4.1",
            Self::Sse4_2 => "Streaming SIMD Extensions 4.2",
            Self::Avx => "Advanced Vector Extensions",
            Self::Avx2 => "Advanced Vector Extensions 2",
            Self::Avx512 => "Advanced Vector Extensions 512",
            Self::Bmi1 => "Bit Manipulation Instruction Set 1",
            Self::Bmi2 => "Bit Manipulation Instruction Set 2",
            Self::Adx => "Multi-Precision Add-Carry Instruction Extensions",
            Self::Aesni => "AES New Instructions",
            Self::Sha => "Secure Hash Algorithm Extensions",
            Self::Rdrand => "Read Random Number",
            Self::Rdseed => "Read Random Seed",
        }
    }
}

named_enum! {
    ProcessorMode {
        Real = "REAL", Protected16 = "PROTECTED_16", Protected32 = "PROTECTED_32",
        Compatibility = "COMPATIBILITY", Long = "LONG", Unknown = "UNKNOWN",
    }
}

impl ProcessorMode {
    pub fn description(self) -> &'static str {
        match self {
            Self::Real => "Real Mode (16-bit)",
            Self::Protected16 => "Protected Mode 16-bit",
            Self::Protected32 => "Protected Mode 32-bit",
            Self::Compatibility => "Compatibility Mode",
            Self::Long => "Long Mode (64-bit)",
            Self::Unknown => "Unknown Mode",
        }
    }
}

named_enum! {
    Privilege { User = "USER", Cpl0 = "CPL0", Any = "ANY", Unknown = "UNKNOWN" }
}

impl Privilege {
    pub fn description(self) -> &'static str {
        match self {
            Self::User => "Ring 3 / User space",
            Self::Cpl0 => "Ring 0 / Supervisor / Kernel space",
            Self::Any => "Any privilege level",
            Self::Unknown => "Unknown privilege",
        }
    }
}

named_enum! {
    InstructionKind {
        Instruction = "INSTRUCTION", Prefix = "PREFIX", AssemblerAlias = "ASSEMBLER_ALIAS",
        PseudoInstruction = "PSEUDO_INSTRUCTION", Directive = "DIRECTIVE",
    }
}

named_enum! {
    PedagogicalLevel { Basic = "BASIC", Intermediate = "INTERMEDIATE", Advanced = "ADVANCED" }
}

named_enum! {
    OperandKind {
        Reg = "REG", RegMem = "REG_MEM", Mem = "MEM", Imm = "IMM", Moffs = "MOFFS", Rel = "REL",
        SegReg = "SEGREG", StI = "ST_I", Xmm = "XMM", ImplicitReg = "IMPLICIT_REG",
        ImplicitMem = "IMPLICIT_MEM", Unknown = "UNKNOWN",
    }
}

named_enum! {
    OperandAccess { Read = "READ", Write = "WRITE", ReadWrite = "READ_WRITE" }
}

named_enum! {
    OperandRole { Explicit = "EXPLICIT", Implicit = "IMPLICIT" }
}

named_enum! {
    OperandExtension { None = "NONE", Sign = "SIGN", Zero = "ZERO", Truncate = "TRUNCATE" }
}

named_enum! {
    /// Whether something can be used in a compatibility context (ADR-014).
    Availability { Available = "AVAILABLE", Unavailable = "UNAVAILABLE", Partial = "PARTIAL", Unknown = "UNKNOWN" }
}

named_enum! {
    Confidence { Certain = "CERTAIN", Likely = "LIKELY", Unverified = "UNVERIFIED" }
}

named_enum! {
    RegisterGroup {
        General = "G1_GENERAL", PointersIndexes = "G2_POINTERS_INDEXES", Segment = "G3_SEGMENT",
        ExecutionControl = "G4_EXECUTION_CONTROL", X87Simd = "G5_X87_SIMD", System = "G6_SYSTEM",
    }
}

impl RegisterGroup {
    pub fn description(self) -> &'static str {
        match self {
            Self::General => "General Purpose Registers",
            Self::PointersIndexes => "Pointer & Index Registers",
            Self::Segment => "Segment Registers",
            Self::ExecutionControl => "Execution Control & Flags",
            Self::X87Simd => "x87 FPU & SIMD Vector Registers",
            Self::System => "System & Control Registers",
        }
    }

    /// The name of the group as the Academic Center lists it.
    pub fn display_name(self, language: Language) -> &'static str {
        match self {
            Self::General => language.pick("General-purpose registers", "Registros de propósito general"),
            Self::PointersIndexes => language.pick("Pointer and index registers", "Registros de puntero e índice"),
            Self::Segment => language.pick("Segment registers", "Registros de segmento"),
            Self::ExecutionControl => language.pick("Execution control and flags", "Control de ejecución y banderas"),
            Self::X87Simd => language.pick("x87 and SIMD registers", "Registros x87 y SIMD"),
            Self::System => language.pick("System and control registers", "Registros de sistema y control"),
        }
    }
}

named_enum! {
    SyntaxClass {
        Punctuation = "PUNCTUATION", Operator = "OPERATOR", Directive = "DIRECTIVE",
        PredefinedSymbol = "PREDEFINED_SYMBOL", SegmentOverride = "SEGMENT_OVERRIDE",
        Preprocessor = "PREPROCESSOR",
    }
}

impl SyntaxClass {
    /// The name of the class as the Academic Center lists it.
    pub fn display_name(self, language: Language) -> &'static str {
        match self {
            Self::Punctuation => language.pick("Punctuation", "Puntuación"),
            Self::Operator => language.pick("Operator", "Operador"),
            Self::Directive => language.pick("Directive", "Directiva"),
            Self::PredefinedSymbol => language.pick("Predefined symbol", "Símbolo predefinido"),
            Self::SegmentOverride => language.pick("Segment override", "Anulación de segmento"),
            Self::Preprocessor => language.pick("Preprocessor", "Preprocesador"),
        }
    }
}

named_enum! {
    VectorStatus {
        ArchitecturalCpu = "ARCHITECTURAL_CPU", BiosStandard = "BIOS_STANDARD", DosKernel = "DOS_KERNEL",
        Reserved = "RESERVED", EnvironmentDependent = "ENVIRONMENT_DEPENDENT",
        Undocumented = "UNDOCUMENTED", Pending = "PENDING",
    }
}

impl VectorStatus {
    pub fn description(self) -> &'static str {
        match self {
            Self::ArchitecturalCpu => "CPU Exception or Hardware Fault",
            Self::BiosStandard => "BIOS Hardware Service / Device Driver",
            Self::DosKernel => "MS-DOS Core Kernel Service",
            Self::Reserved => "Reserved by Architecture / OS",
            Self::EnvironmentDependent => "Environment or Host Dependent Hook",
            Self::Undocumented => "Undocumented / Internal Interface",
            Self::Pending => "Unspecified / Pending Research",
        }
    }
}

named_enum! {
    ExampleKind { Fragment = "FRAGMENT", Runnable = "RUNNABLE" }
}

named_enum! {
    VerificationStatus {
        NotRun = "NOT_RUN", Static = "STATIC", Assembled = "ASSEMBLED", Linked = "LINKED",
        Executed = "EXECUTED", Debugged = "DEBUGGED",
    }
}

named_enum! {
    RelationType {
        Alternative = "ALTERNATIVE", Pair = "PAIR", Prerequisite = "PREREQUISITE", Contrast = "CONTRAST",
        SeeAlso = "SEE_ALSO",
    }
}

named_enum! {
    /// Editorial treatment level of an instruction in the corpus (Annex B §B.3.5 and Annex F §F.6).
    TreatmentLevel {
        /// All mandatory fields populated: typed forms, flags per form, verified examples, sources.
        Complete = "COMPLETE",
        /// Identifier, mnemonic, family, summary, description, requirement, flags if applicable, source.
        Minimal = "MINIMAL",
        /// Outline entry with CPUID bit, requirement, recognizedBy, availability and an explicit disclaimer.
        Outline = "OUTLINE",
        /// Explicitly excluded, or specific to a non-Intel dialect (GNU as `movabs`).
        Excluded = "EXCLUDED",
    }
}

impl TreatmentLevel {
    pub fn display_name(self) -> &'static str {
        match self {
            Self::Complete => "Complete",
            Self::Minimal => "Minimal",
            Self::Outline => "Outline",
            Self::Excluded => "Excluded",
        }
    }
}

/// Another name an assembler accepts for an instruction, such as JZ for JE.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AliasDeclaration {
    pub name: String,
    pub dialect: Dialect,
    pub version: Option<String>,
    pub target_mnemonic: String,
    pub note: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ArchitecturalUse {
    pub instruction_mnemonic: String,
    pub role: String,
}

/// Whether a debugger or emulator backend supports an instruction form or a service.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BackendAvailability {
    pub backend: String,
    pub status: Availability,
    pub caveat: Option<String>,
    pub reason: Option<String>,
}

impl BackendAvailability {
    pub fn new(backend: impl Into<String>, status: Availability) -> Self {
        Self {
            backend: backend.into(),
            status,
            caveat: None,
            reason: None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BufferField {
    pub offset: i32,
    pub size: String,
    pub direction: String,
    pub meaning: String,
}

/// An architectural, mathematical or conceptual topic, such as real-mode segmentation or two's complement.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConceptEntry {
    pub id: String,
    pub title_en: String,
    pub title_es: String,
    pub category: String,
    pub level: PedagogicalLevel,
    pub prerequisites: Vec<String>,
    pub related_instructions: Vec<String>,
    pub related_concepts: Vec<String>,
    pub summary_en: String,
    pub summary_es: String,
    pub content_en: String,
    pub content_es: String,
    pub sources: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DialectSupport {
    pub dialect: Dialect,
    pub version: Option<String>,
    pub assemblable: bool,
    pub note: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExampleEntry {
    pub id: String,
    pub title_en: String,
    pub title_es: String,
    pub kind: ExampleKind,
    pub level: PedagogicalLevel,
    pub context: String,
    pub initial_state: String,
    pub code: String,
    pub final_state: String,
    pub verification: VerificationStatus,
    pub verified_tool: Option<String>,
    pub verified_date: Option<String>,
    pub explanation_en: String,
    pub explanation_es: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExceptionSpec {
    pub vector: String,
    pub condition: String,
    pub modes: Vec<ProcessorMode>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExerciseEntry {
    pub id: String,
    pub prompt_en: String,
    pub prompt_es: String,
    pub starter_code: String,
    pub solution_code: String,
    pub solution_explanation_en: String,
    pub solution_explanation_es: String,
}

/// The effect of an instruction form on one flag, with the condition that triggers it when there is one.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FlagEffectSpec {
    pub flag_id: String,
    pub effect: FlagEffect,
    pub condition: Option<String>,
    pub note: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FlagField {
    pub id: String,
    pub name: String,
    pub bit_position: i32,
    pub meaning: String,
    pub set_condition: String,
    pub clear_condition: String,
}

/// An operand of an instruction form, explicit or implicit.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Operand {
    pub position: i32,
    pub kind: OperandKind,
    pub sizes: Vec<i32>,
    pub access: OperandAccess,
    pub role: OperandRole,
    pub default_segment: Option<String>,
    pub extension: OperandExtension,
    pub constraints: Vec<String>,
    pub note: Option<String>,
    pub register: Option<String>,
}

/// What an instruction form or a register needs from the CPU and its execution environment.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Requirement {
    pub min_generation: CpuGeneration,
    pub features: Vec<Feature>,
    pub valid_modes: Vec<ProcessorMode>,
    pub invalid_modes: Vec<ProcessorMode>,
    pub privilege: Privilege,
    pub operand_sizes: Vec<i32>,
    pub address_sizes: Vec<i32>,
}

impl Requirement {
    /// A requirement that only asks for a CPU generation.
    pub fn for_generation(generation: CpuGeneration) -> Self {
        Self {
            min_generation: generation,
            features: Vec::new(),
            valid_modes: Vec::new(),
            invalid_modes: Vec::new(),
            privilege: Privilege::Any,
            operand_sizes: Vec::new(),
            address_sizes: Vec::new(),
        }
    }
}

/// How one dialect writes an instruction form.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SyntaxForm {
    pub dialect: Dialect,
    pub version: Option<String>,
    pub text: String,
}

/// A concrete syntax and encoding form of an instruction.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InstructionForm {
    pub id: String,
    pub syntax: Vec<SyntaxForm>,
    pub operands: Vec<Operand>,
    pub implicit_operands: Vec<Operand>,
    pub requirement: Requirement,
    pub flags: Vec<FlagEffectSpec>,
    pub other_state: Vec<String>,
    pub operation: String,
    pub operation_plain: String,
    pub exceptions: Vec<ExceptionSpec>,
    pub availability: Vec<BackendAvailability>,
    pub sources: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RelatedInstruction {
    pub id: String,
    pub relation: RelationType,
    pub note: Option<String>,
}

/// A canonical instruction of the knowledge base.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InstructionEntry {
    pub id: String,
    pub mnemonic: String,
    pub kind: InstructionKind,
    pub family: String,
    pub category: InstructionCategory,
    pub pedagogical_level: PedagogicalLevel,
    pub prerequisites: Vec<String>,
    pub aliases: Vec<AliasDeclaration>,
    pub homonyms: Vec<String>,
    pub related: Vec<RelatedInstruction>,
    pub forms: Vec<InstructionForm>,
    pub pitfalls: Vec<String>,
    pub counter_examples: Vec<String>,
    pub sources: Vec<String>,
    /// The dialects that accept the mnemonic. Empty means all of them.
    pub recognized_by: Vec<Dialect>,
    pub summary_en: String,
    pub summary_es: String,
    pub description_en: String,
    pub description_es: String,
    pub example: String,
    pub syntax_variants: Vec<String>,
    pub min_cpu_gen: CpuGeneration,
    pub flag_summary: FlagSummary,
}

impl InstructionEntry {
    pub fn summary(&self, language: Language) -> &str {
        language.pick(&self.summary_en, &self.summary_es)
    }

    pub fn description(&self, language: Language) -> &str {
        language.pick(&self.description_en, &self.description_es)
    }

    /// The flat catalog record of this entry.
    pub fn to_instruction_info(&self) -> InstructionInfo {
        InstructionInfo {
            mnemonic: self.mnemonic.clone(),
            category: self.category,
            summary_en: self.summary_en.clone(),
            summary_es: self.summary_es.clone(),
            syntax_variants: self.syntax_variants.clone(),
            min_cpu: self.min_cpu_gen.to_cpu_level(),
            flags: self.flag_summary,
            description_en: self.description_en.clone(),
            description_es: self.description_es.clone(),
            example: self.example.clone(),
        }
    }

    /// Whether the query appears in the mnemonic, an alias, the summaries, the descriptions, the example or a
    /// syntax form, ignoring accents and case. A blank query matches everything.
    pub fn matches(&self, query: &str) -> bool {
        if query.trim().is_empty() {
            return true;
        }
        let clean = fold(query.trim());
        let hit = |text: &str| fold(text).contains(&clean);
        hit(&self.mnemonic)
            || self.aliases.iter().any(|alias| hit(&alias.name))
            || hit(&self.summary_en)
            || hit(&self.summary_es)
            || hit(&self.description_en)
            || hit(&self.description_es)
            || hit(&self.example)
            || self.syntax_variants.iter().any(|v| hit(v))
            || self
                .forms
                .iter()
                .flat_map(|form| &form.syntax)
                .any(|syntax| hit(&syntax.text))
    }
}

/// A guided learning path (R-1 to R-9).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LearningPathEntry {
    pub id: String,
    pub sequence_number: i32,
    pub title_en: String,
    pub title_es: String,
    pub level: PedagogicalLevel,
    pub prerequisites: Vec<String>,
    pub objective_en: String,
    pub objective_es: String,
    pub step_concept_ids: Vec<String>,
    pub step_instruction_ids: Vec<String>,
    pub exercises: Vec<ExerciseEntry>,
    pub sources: Vec<String>,
}

/// A narrower or wider name of the same storage: AL, AH and AX are views of EAX.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RegisterView {
    pub id: String,
    pub name: String,
    pub size_bits: i32,
    pub offset_bits: i32,
}

/// An architectural register, such as AX, EAX, RAX, FLAGS, CS or ST0.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RegisterEntry {
    pub id: String,
    pub name: String,
    pub group: RegisterGroup,
    pub size_bits: i32,
    pub parent_id: Option<String>,
    pub parent_offset_bits: i32,
    pub views: Vec<RegisterView>,
    pub fields: Vec<FlagField>,
    pub conventional_use: String,
    pub architectural_use: Vec<ArchitecturalUse>,
    pub write_semantics: String,
    pub access_constraints: Vec<String>,
    pub requirement: Requirement,
    pub exposed_by: Vec<String>,
    pub sources: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ServiceError {
    pub code: String,
    pub condition: String,
    pub meaning: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ServiceInput {
    pub register: String,
    pub value: String,
    pub meaning: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ServiceOutput {
    pub target: String,
    pub meaning: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ServiceSelector {
    pub register: String,
    pub value: String,
}

/// An operating system or BIOS interrupt service, such as INT 21h AH=09h.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ServiceEntry {
    pub id: String,
    pub environment: String,
    pub vector: String,
    pub vector_status: VectorStatus,
    pub selector: ServiceSelector,
    pub since_version: String,
    pub inputs: Vec<ServiceInput>,
    pub buffer_format: Vec<BufferField>,
    pub outputs: Vec<ServiceOutput>,
    pub flags_and_registers: String,
    pub errors: Vec<ServiceError>,
    pub availability: Vec<BackendAvailability>,
    pub summary_en: String,
    pub summary_es: String,
    pub description_en: String,
    pub description_es: String,
    pub example: String,
    pub sources: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SourceReference {
    pub id: String,
    pub kind: String,
    pub author: String,
    pub title: String,
    pub edition: String,
    pub url: Option<String>,
    pub notes: Option<String>,
}

/// A directive, operator, punctuation mark, predefined symbol or preprocessor token.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SyntaxItem {
    pub id: String,
    pub token: String,
    pub syntax_class: SyntaxClass,
    pub dialects: Vec<DialectSupport>,
    pub contexts: Vec<String>,
    pub notation: bool,
    pub assemblable: bool,
    pub contrast_with: Vec<String>,
    pub summary_en: String,
    pub summary_es: String,
    pub description_en: String,
    pub description_es: String,
    pub example: String,
    pub sources: Vec<String>,
}

impl SyntaxItem {
    /// Whether the dialect has this item. An unspecific dialect has everything.
    pub fn supports_dialect(&self, dialect: Dialect) -> bool {
        dialect.is_unspecific()
            || self
                .dialects
                .iter()
                .any(|d| d.dialect == dialect || d.dialect == Dialect::Common)
    }
}

/// An entry of the 00h-FFh interrupt vector table.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VectorIndexEntry {
    pub vector: String,
    pub vector_number: i32,
    pub status: VectorStatus,
    pub title_en: String,
    pub title_es: String,
    pub description_en: String,
    pub description_es: String,
    pub default_handler: Option<String>,
    pub primary_service_id: Option<String>,
}
