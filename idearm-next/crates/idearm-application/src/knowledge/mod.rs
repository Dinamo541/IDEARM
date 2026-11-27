//! What the Academic Center does with the knowledge corpus: searching across it, reading one of its entries and
//! turning one of its examples into a project.

mod entry;
mod instantiate_example;
mod search;

pub use entry::{KnowledgeEntry, KnowledgeLink, KnowledgeSection, entry, entry_id, find};
pub use instantiate_example::{ExampleProject, ExampleRequest, InstantiateExampleProject, format_runnable_source};
pub use search::{
    KnowledgeEntity, KnowledgeEntityKind, KnowledgeSearchResult, SearchResultGroup, normalize, search, search_flat,
};
