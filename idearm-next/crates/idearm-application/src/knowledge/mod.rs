//! What the Academic Center does with the knowledge corpus: browsing its layers under a filter, searching across
//! it, reading one of its entries with the sources it cites and turning one of its examples into a project.

mod browse;
mod entry;
mod instantiate_example;
mod search;

pub use browse::{
    BACKENDS, CPU_LEVELS, Facet, KnowledgeCatalog, KnowledgeFilter, browse, cpu_level, facets, layer, search_in_context,
};
pub use entry::{
    BadgeFact, FLAG_EFFECT_CODES, ItemTag, KnowledgeEntry, KnowledgeItem, KnowledgeLink, KnowledgeSection,
    KnowledgeSource, SectionKind, entry, entry_id, entry_of, find, source, summary_of, title_of,
};
pub use instantiate_example::{ExampleProject, ExampleRequest, InstantiateExampleProject, format_runnable_source};
pub use search::{
    KnowledgeEntity, KnowledgeEntityKind, KnowledgeSearchResult, SearchResultGroup, normalize, search, search_flat,
};
