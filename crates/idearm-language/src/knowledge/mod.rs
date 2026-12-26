//! The knowledge base behind the Academic Center (ADR-013): the corpus of instructions, registers, syntax,
//! interrupt services, concepts and learning paths, the views each consumer reads it through, and the
//! compatibility resolution of ADR-014.

mod addressing_mode;
mod compatibility;
mod corpus;
mod coverage;
mod diagrams;
mod loader;
mod sources;
mod types;
mod views;

pub use addressing_mode::{AddressingMode, Validation, validate_addressing};
pub use compatibility::{
    ArchitectureBitness, CompatibilityContext, CompatibilityResult, resolve_form, resolve_instruction,
    resolve_requirement,
};
pub use corpus::Corpus;
pub use coverage::{CoverageSummary, FamilyStats, calculate_summary, determine_treatment_level, generate_markdown};
pub use diagrams::{render_register_hierarchy, render_segmentation_20_bit, render_stack_frame};
pub use loader::{CorpusError, embedded_resources};
pub use sources::{ANNEX_WORKS, AnnexWork, Citation, ReferenceWork, SourceStatus, corpus_citations, reference_works};
pub use types::*;
pub use views::{AnalysisView, Candidate, CompletionView, DebugView, HoverResult, HoverView, ReferenceView};
