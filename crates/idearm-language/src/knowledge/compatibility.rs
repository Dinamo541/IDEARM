//! Compatibility resolution (ADR-014): whether an instruction, a form or a register can be used on the CPU, in
//! the mode and with the assembler and debugger a project targets. The answer is ternary on purpose: when the
//! context does not say enough, the result is `Unknown` rather than a guess.

use super::corpus::Corpus;
use super::types::*;
use crate::Language;
use crate::catalog::{CpuLevel, InstructionInfo};

/// What a project targets, as far as the corpus cares.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CompatibilityContext {
    pub architecture: String,
    pub generation: CpuGeneration,
    pub mode: ProcessorMode,
    /// The CPU extensions known to be present. `None` means nobody said, which is not the same as none.
    pub features: Option<Vec<Feature>>,
    pub privilege: Privilege,
    pub dialect: Dialect,
    pub dialect_version: Option<String>,
    pub platform: Option<String>,
    pub abi: Option<String>,
    pub toolchain_id: Option<String>,
    pub host: Option<String>,
    pub backend: Option<String>,
}

impl CompatibilityContext {
    /// A user-mode x86 context with no platform or toolchain.
    pub fn of(
        generation: CpuGeneration,
        mode: ProcessorMode,
        features: Option<Vec<Feature>>,
        dialect: Dialect,
        backend: Option<&str>,
    ) -> Self {
        Self {
            architecture: "x86".to_owned(),
            generation,
            mode,
            features,
            privilege: Privilege::User,
            dialect,
            dialect_version: None,
            platform: None,
            abi: None,
            toolchain_id: None,
            host: None,
            backend: backend.map(str::to_owned),
        }
    }

    pub fn dos_real_mode(generation: CpuGeneration, dialect: Dialect, backend: Option<&str>) -> Self {
        Self {
            platform: Some("DOS".to_owned()),
            abi: Some("DOS16".to_owned()),
            ..Self::of(generation, ProcessorMode::Real, None, dialect, backend)
        }
    }

    pub fn win64(dialect: Dialect, backend: Option<&str>) -> Self {
        Self::long_mode("WINDOWS", "WIN64", dialect, backend)
    }

    pub fn linux64(dialect: Dialect, backend: Option<&str>) -> Self {
        Self::long_mode("LINUX", "SYSV_AMD64", dialect, backend)
    }

    fn long_mode(platform: &str, abi: &str, dialect: Dialect, backend: Option<&str>) -> Self {
        Self {
            architecture: "x86_64".to_owned(),
            platform: Some(platform.to_owned()),
            abi: Some(abi.to_owned()),
            // SSE and SSE2 are part of the x86-64 baseline.
            ..Self::of(
                CpuGeneration::X86_64,
                ProcessorMode::Long,
                Some(vec![Feature::Sse, Feature::Sse2]),
                dialect,
                backend,
            )
        }
    }

    /// DOS real mode on the given CPU, with no particular dialect or backend.
    pub fn for_cpu(generation: CpuGeneration) -> Self {
        Self::dos_real_mode(generation, Dialect::Common, None)
    }
}

/// The outcome of a compatibility resolution.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CompatibilityResult {
    pub availability: Availability,
    pub reasons: Vec<String>,
    pub confidence: Confidence,
}

impl CompatibilityResult {
    pub fn available() -> Self {
        Self {
            availability: Availability::Available,
            reasons: Vec::new(),
            confidence: Confidence::Certain,
        }
    }

    pub fn unavailable(reason: impl Into<String>, confidence: Confidence) -> Self {
        Self {
            availability: Availability::Unavailable,
            reasons: vec![reason.into()],
            confidence,
        }
    }

    pub fn unknown(reason: impl Into<String>) -> Self {
        Self {
            availability: Availability::Unknown,
            reasons: vec![reason.into()],
            confidence: Confidence::Certain,
        }
    }

    pub fn partial(reason: impl Into<String>) -> Self {
        Self {
            availability: Availability::Partial,
            reasons: vec![reason.into()],
            confidence: Confidence::Certain,
        }
    }

    /// The first reason, if any.
    pub fn reason(&self) -> Option<&str> {
        self.reasons.first().map(String::as_str)
    }
}

/// Evaluates a requirement against a context: generation, then mode, then extensions, then privilege.
///
/// The reason codes are the stable ones of Annex D §D.3 and are not user-facing text.
pub fn resolve_requirement(requirement: &Requirement, context: &CompatibilityContext) -> CompatibilityResult {
    use CompatibilityResult as Result;

    if context.generation == CpuGeneration::Unknown || requirement.min_generation == CpuGeneration::Unknown {
        return Result::unknown("gen-desconocida");
    }
    if context.generation.level() < requirement.min_generation.level() {
        return Result::unavailable(
            format!(
                "gen-insuficiente ({} < {})",
                context.generation.display_name(),
                requirement.min_generation.display_name()
            ),
            Confidence::Certain,
        );
    }

    if requirement.invalid_modes.contains(&context.mode) {
        return Result::unavailable(
            format!("modo-invalido ({} no admite esta instrucción)", context.mode.name()),
            Confidence::Certain,
        );
    }
    if !requirement.valid_modes.is_empty() && !requirement.valid_modes.contains(&context.mode) {
        return Result::unavailable("modo-no-valido", Confidence::Certain);
    }

    for feature in &requirement.features {
        match &context.features {
            None => return Result::unknown(format!("extension-desconocida ({})", feature.name())),
            Some(present) if !present.contains(feature) => {
                return Result::unavailable(format!("extension-ausente ({})", feature.name()), Confidence::Certain);
            }
            Some(_) => {}
        }
    }

    if requirement.privilege == Privilege::Cpl0 && context.privilege == Privilege::User {
        return Result::unavailable("privilegio-insuficiente (requiere CPL0 / Ring 0)", Confidence::Certain);
    }
    Result::available()
}

/// Evaluates a form: its requirement, and then whether the context's backend can run it. A form the CPU accepts
/// but the backend does not implement is `Partial`.
pub fn resolve_form(form: &InstructionForm, context: &CompatibilityContext) -> CompatibilityResult {
    let result = resolve_requirement(&form.requirement, context);
    if result.availability == Availability::Unavailable {
        return result;
    }
    if let Some(backend) = &context.backend {
        let unsupported = form.availability.iter().find(|a| {
            (a.backend.eq_ignore_ascii_case(backend) || a.backend.eq_ignore_ascii_case("all"))
                && a.status == Availability::Unavailable
        });
        if let Some(a) = unsupported {
            let reason = a.reason.as_deref().unwrap_or("no implementado");
            return CompatibilityResult::partial(format!("backend-no-soporta ({}: {reason})", a.backend));
        }
    }
    result
}

/// Evaluates an instruction: available when any form is, unknown when none is but one could be, and otherwise
/// unavailable for the reason of the first form.
pub fn resolve_instruction(entry: &InstructionEntry, context: &CompatibilityContext) -> CompatibilityResult {
    if entry.forms.is_empty() {
        return resolve_requirement(&Requirement::for_generation(entry.min_cpu_gen), context);
    }
    let mut any_unknown = false;
    let mut first_unavailable = None;
    for form in &entry.forms {
        let result = resolve_form(form, context);
        match result.availability {
            Availability::Available | Availability::Partial => return CompatibilityResult::available(),
            Availability::Unknown => any_unknown = true,
            Availability::Unavailable => {
                first_unavailable = first_unavailable.or_else(|| result.reason().map(str::to_owned));
            }
        }
    }
    if any_unknown {
        return CompatibilityResult::unknown("desconocido");
    }
    CompatibilityResult::unavailable(
        first_unavailable.unwrap_or_else(|| "no-forms-available".to_owned()),
        Confidence::Certain,
    )
}

/// Architecture bitness, the coarse filter the Academic Center offers over instructions, registers and syntax.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ArchitectureBitness {
    All,
    Bits16,
    Bits32,
    Bits64,
}

impl ArchitectureBitness {
    pub const ALL: &'static [ArchitectureBitness] = &[Self::All, Self::Bits16, Self::Bits32, Self::Bits64];

    pub fn code(self) -> &'static str {
        match self {
            Self::All => "all",
            Self::Bits16 => "16",
            Self::Bits32 => "32",
            Self::Bits64 => "64",
        }
    }

    pub fn display_name_en(self) -> &'static str {
        match self {
            Self::All => "All architectures",
            Self::Bits16 => "16-bit (Real Mode / 8086)",
            Self::Bits32 => "32-bit (Protected Mode / IA-32)",
            Self::Bits64 => "64-bit (Long Mode / x86-64)",
        }
    }

    pub fn display_name_es(self) -> &'static str {
        match self {
            Self::All => "Todas las arquitecturas",
            Self::Bits16 => "16 bits (Modo Real / 8086)",
            Self::Bits32 => "32 bits (Modo Protegido / IA-32)",
            Self::Bits64 => "64 bits (Modo Largo / x86-64)",
        }
    }

    pub fn display_name(self, language: Language) -> &'static str {
        language.pick(self.display_name_en(), self.display_name_es())
    }

    /// 16, 32 or 64; 0 for `All`.
    pub fn bit_width(self) -> u32 {
        match self {
            Self::All => 0,
            Self::Bits16 => 16,
            Self::Bits32 => 32,
            Self::Bits64 => 64,
        }
    }

    /// The most capable CPU that still runs in this bitness, with no extensions beyond its baseline.
    pub fn to_compatibility_context(self) -> CompatibilityContext {
        use CpuGeneration as Gen;
        use ProcessorMode as Mode;
        let (generation, mode, features) = match self {
            Self::All => (Gen::Unknown, Mode::Unknown, None),
            Self::Bits16 => (Gen::I80286, Mode::Real, Some(Vec::new())),
            Self::Bits32 => (Gen::P6, Mode::Protected32, Some(Vec::new())),
            Self::Bits64 => (Gen::X86_64, Mode::Long, Some(Vec::new())),
        };
        CompatibilityContext::of(generation, mode, features, Dialect::Common, None)
    }

    /// Whether at least one form of the instruction can be used in this bitness.
    pub fn supports_instruction(self, entry: &InstructionEntry) -> bool {
        self == Self::All
            || matches!(
                resolve_instruction(entry, &self.to_compatibility_context()).availability,
                Availability::Available | Availability::Partial
            )
    }

    /// Like [`Self::supports_instruction`] for a catalog record: the corpus entry decides when there is one, and
    /// the record's minimum CPU otherwise.
    pub fn supports_instruction_info(self, info: &InstructionInfo, corpus: &Corpus) -> bool {
        if self == Self::All {
            return true;
        }
        match corpus.find_instruction(&info.mnemonic) {
            Some(entry) => self.supports_instruction(entry),
            None => match self {
                Self::All | Self::Bits64 => true,
                Self::Bits16 => info.min_cpu <= CpuLevel::Cpu80286,
                Self::Bits32 => info.min_cpu <= CpuLevel::P6,
            },
        }
    }

    /// Whether the register belongs to this bitness: the registers of that width, plus the 8-bit halves at 16.
    pub fn supports_register(self, register: &RegisterEntry) -> bool {
        match self {
            Self::All => true,
            Self::Bits16 => {
                register.size_bits == 16
                    || (register.size_bits == 8
                        && register.requirement.min_generation.level() <= CpuGeneration::I80286.level())
            }
            Self::Bits32 => register.size_bits == 32,
            Self::Bits64 => register.size_bits == 64,
        }
    }

    /// Whether the syntax item makes sense in this bitness; the `USE16`/`USE32`/`USE64` family is what differs.
    pub fn supports_syntax_item(self, item: &SyntaxItem) -> bool {
        let id = item.id.to_lowercase();
        let token = item.token.to_lowercase();
        match self {
            Self::All => true,
            Self::Bits16 => {
                !id.contains("use32")
                    && !id.contains("use64")
                    && !id.contains("rel")
                    && !matches!(token.as_str(), "resq" | "use64" | "use32")
            }
            Self::Bits32 => {
                !id.contains("use16") && !id.contains("use64") && !matches!(token.as_str(), "use16" | "use64")
            }
            Self::Bits64 => !id.contains("use16") && token != "use16",
        }
    }

    pub fn from_bits(bits: u32) -> Self {
        match bits {
            16 => Self::Bits16,
            32 => Self::Bits32,
            64 => Self::Bits64,
            _ => Self::All,
        }
    }

    /// Reads a bitness from free text such as `"16"`, `"32-bit"` or `"x86-64"`; `All` when none is named.
    pub fn parse(value: &str) -> Self {
        if value.contains("16") {
            Self::Bits16
        } else if value.contains("32") {
            Self::Bits32
        } else if value.contains("64") {
            Self::Bits64
        } else {
            Self::All
        }
    }
}
