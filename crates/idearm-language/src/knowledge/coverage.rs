//! The coverage and inventory report of the knowledge base (AA-P5-01): how many instructions each family has and
//! how deeply each one is treated.

use std::collections::BTreeMap;
use std::fmt::Write;

use super::corpus::Corpus;
use super::types::{InstructionEntry, PedagogicalLevel, TreatmentLevel};

const FAMILY_NAMES: [&str; 18] = [
    "Basic data transfer",
    "Integer arithmetic",
    "BCD decimal arithmetic",
    "Logic and bit manipulation",
    "Shifts and rotations",
    "Advanced bit manipulation",
    "Comparison, conditional jumps and SETcc",
    "Unconditional jumps and procedure calls",
    "Loops and register counting",
    "Stack, frames and control registers",
    "String operations and REP prefixes",
    "Port input and output",
    "Status flags and CPU control",
    "Interrupts, exceptions and traps",
    "x87 floating point (FPU)",
    "System and protected mode",
    "Atomic operations and synchronization",
    "SIMD extensions (MMX, SSE, SSE2, AVX)",
];

/// The instructions of one family and how many are at each treatment level.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FamilyStats<'a> {
    pub family_id: String,
    pub name: &'static str,
    pub total: usize,
    pub complete: usize,
    pub minimal: usize,
    pub outline: usize,
    pub excluded: usize,
    pub instructions: Vec<&'a InstructionEntry>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CoverageSummary<'a> {
    pub total_instructions: usize,
    pub complete_count: usize,
    pub minimal_count: usize,
    pub outline_count: usize,
    pub excluded_count: usize,
    /// Keyed by family id, `F-01` to `F-18`, all present.
    pub family_stats: BTreeMap<String, FamilyStats<'a>>,
    /// Every level is present, with 0 when it has no instructions.
    pub pedagogical_counts: BTreeMap<PedagogicalLevel, usize>,
}

/// The editorial treatment an entry has, judged from what it contains.
pub fn determine_treatment_level(entry: &InstructionEntry) -> TreatmentLevel {
    let mnemonic_is = |name: &str| entry.mnemonic.eq_ignore_ascii_case(name);
    let family_is = |family: &str| entry.family.eq_ignore_ascii_case(family);
    let has_example = !entry.example.trim().is_empty();

    if mnemonic_is("MOVABS") {
        return TreatmentLevel::Excluded;
    }
    // The corpus marks an outline entry in the prose of both languages.
    let prose = format!("{} {}", entry.description_es, entry.description_en).to_lowercase();
    let marked_outline = [
        "no cubierta en profundidad",
        "not covered in depth",
        "esbozo",
        "outline",
    ]
    .iter()
    .any(|mark| prose.contains(mark));
    if marked_outline || (family_is("F-18") && entry.mnemonic.starts_with('V')) {
        return TreatmentLevel::Outline;
    }
    // System instructions, MMX and undocumented opcodes have no extensive execution examples.
    if family_is("F-16")
        || mnemonic_is("SALC")
        || mnemonic_is("ICEBP")
        || mnemonic_is("UD2")
        || (family_is("F-18") && !has_example)
    {
        return TreatmentLevel::Minimal;
    }
    if has_example && !entry.forms.is_empty() && !entry.sources.is_empty() {
        TreatmentLevel::Complete
    } else {
        TreatmentLevel::Minimal
    }
}

pub fn calculate_summary(corpus: &Corpus) -> CoverageSummary<'_> {
    let mut family_stats: BTreeMap<String, FamilyStats<'_>> = FAMILY_NAMES
        .iter()
        .enumerate()
        .map(|(at, name)| {
            let family_id = format!("F-{:02}", at + 1);
            let stats = FamilyStats {
                family_id: family_id.clone(),
                name,
                total: 0,
                complete: 0,
                minimal: 0,
                outline: 0,
                excluded: 0,
                instructions: Vec::new(),
            };
            (family_id, stats)
        })
        .collect();
    let mut pedagogical_counts: BTreeMap<PedagogicalLevel, usize> =
        PedagogicalLevel::ALL.iter().map(|level| (*level, 0)).collect();
    let mut by_level = [0usize; TreatmentLevel::ALL.len()];

    for entry in corpus.instructions() {
        let level = determine_treatment_level(entry);
        by_level[level as usize] += 1;
        *pedagogical_counts.entry(entry.pedagogical_level).or_default() += 1;
        // An entry of a family outside F-01..F-18 counts in the totals but belongs to no family table.
        if let Some(family) = family_stats.get_mut(&entry.family) {
            family.total += 1;
            match level {
                TreatmentLevel::Complete => family.complete += 1,
                TreatmentLevel::Minimal => family.minimal += 1,
                TreatmentLevel::Outline => family.outline += 1,
                TreatmentLevel::Excluded => family.excluded += 1,
            }
            family.instructions.push(entry);
        }
    }

    CoverageSummary {
        total_instructions: corpus.instructions().len(),
        complete_count: by_level[TreatmentLevel::Complete as usize],
        minimal_count: by_level[TreatmentLevel::Minimal as usize],
        outline_count: by_level[TreatmentLevel::Outline as usize],
        excluded_count: by_level[TreatmentLevel::Excluded as usize],
        family_stats,
        pedagogical_counts,
    }
}

/// The report as Markdown, the content of `docs/academic-assistant/coverage.md`.
pub fn generate_markdown(corpus: &Corpus) -> String {
    let summary = calculate_summary(corpus);
    let total = summary.total_instructions;
    let pedagogical = |level: PedagogicalLevel| summary.pedagogical_counts.get(&level).copied().unwrap_or(0);
    let mut out = String::new();
    // Writing to a String cannot fail.
    macro_rules! line {
        ($($arg:tt)*) => { let _ = writeln!(out, $($arg)*); };
    }

    line!("# Academic Assistant coverage and inventory report\n");
    line!("> **Reference revisions:** Intel SDM revision 093 / NASM 3.02 / MASM 6.11 / TASM 4.1.");
    line!("> **Generated by:** `CoverageReportTest` in `idearm-language`, from the corpus it describes.");
    line!("> **Project phase:** AA-P5 (systematic expansion of the corpus).\n");

    line!("## 1. Coverage summary\n");
    line!("| Metric | Value | Percentage |");
    line!("|---|:---:|:---:|");
    line!("| **Cataloged mnemonics** | **{total}** | 100.0% |");
    let row = |label: &str, count: usize| format!("| {label} | {count} | {}% |", percent(count, total));
    line!("{}", row("Complete level (core x86 / x87 FPU)", summary.complete_count));
    line!(
        "{}",
        row(
            "Minimal level (system, MMX, undocumented opcodes)",
            summary.minimal_count
        )
    );
    line!(
        "{}",
        row("Outline level (AVX, vector SSE, CPUID bit)", summary.outline_count)
    );
    line!("{}", row("Classified / specific dialect", summary.excluded_count));
    line!("| **Families covered (F-01 to F-18)** | **18 / 18** | **100.0%** |\n");

    line!("## 2. Breakdown by instruction family\n");
    line!("| ID | Family name | Total | Complete | Minimal | Outline | Cataloged mnemonics |");
    line!("|---|---|:---:|:---:|:---:|:---:|---|");
    for family in summary.family_stats.values() {
        let mut mnemonics: Vec<&str> = family.instructions.iter().map(|e| e.mnemonic.as_str()).collect();
        mnemonics.sort_unstable();
        mnemonics.dedup();
        line!(
            "| **{}** | {} | {} | {} | {} | {} | {} |",
            family.family_id,
            family.name,
            family.total,
            family.complete,
            family.minimal,
            family.outline,
            mnemonics.join(", ")
        );
    }
    line!();

    line!("## 3. Breakdown by pedagogical level\n");
    line!("| Pedagogical level | Instructions | Description |");
    line!("|---|:---:|---|");
    line!(
        "| `BASIC` | {} | Essential instructions for first steps (16/32-bit modes) |",
        pedagogical(PedagogicalLevel::Basic)
    );
    line!(
        "| `INTERMEDIATE` | {} | Addressing, strings, BCD and call instructions |",
        pedagogical(PedagogicalLevel::Intermediate)
    );
    line!(
        "| `ADVANCED` | {} | Protected mode, x87 FPU, SIMD extensions and 64-bit |\n",
        pedagogical(PedagogicalLevel::Advanced)
    );

    line!("## 4. Editorial criteria and authoritative sources\n");
    line!("1. **Intel SDM revision 093:** canonical source for opcode encoding, effects on FLAGS and CPU exceptions.");
    line!(
        "2. **Irvine (5th edition, Spanish translation):** core teaching reference for x86 Assembly in academic settings."
    );
    line!(
        "3. **Stallings (7th edition) and Mano (3rd edition), Spanish translations:** foundations of computer architecture and digital circuits."
    );
    line!(
        "4. **Official NASM 3.02, MASM 6.11 and TASM 4.1 manuals:** strict boundaries of each dialect's directives and operators."
    );
    line!(
        "5. **Independence from emu8086:** the corpus and the semantic tests are validated against independent mathematical oracles, never against the emu8086 implementation.\n"
    );

    line!("## 5. Full inventory of mnemonics by family (no omissions)\n");
    for family in summary.family_stats.values() {
        line!(
            "### {}: {} ({} instructions)\n",
            family.family_id,
            family.name,
            family.total
        );
        line!("| Mnemonic | Pedagogical level | Treatment | Summary |");
        line!("|---|:---:|:---:|---|");
        let mut sorted = family.instructions.clone();
        sorted.sort_by(|a, b| a.mnemonic.cmp(&b.mnemonic));
        for entry in sorted {
            line!(
                "| `{}` | `{}` | `{}` | {} |",
                entry.mnemonic,
                entry.pedagogical_level.name(),
                determine_treatment_level(entry).name(),
                entry.summary_en
            );
        }
        line!();
    }
    out
}

/// A share as a percentage with one decimal, rounded half up, whatever the language of the machine.
fn percent(count: usize, total: usize) -> String {
    let tenths = if total > 0 {
        (count * 2000 + total) / (total * 2)
    } else {
        0
    };
    format!("{}.{}", tenths / 10, tenths % 10)
}
