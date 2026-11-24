//! What the Academic Center does with the knowledge corpus: searching across it and turning one of its examples
//! into a project.

mod instantiate_example;
mod search;

pub use instantiate_example::{ExampleProject, ExampleRequest, InstantiateExampleProject, format_runnable_source};
pub use search::{KnowledgeEntity, KnowledgeEntityKind, KnowledgeSearchResult, SearchResultGroup, normalize, search, search_flat};
