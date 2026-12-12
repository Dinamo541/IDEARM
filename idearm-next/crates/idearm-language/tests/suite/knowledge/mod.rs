//! The tests of the Java package `knowledge`, grouped by what they check.

mod compatibility;
mod concepts;
mod corpus;
mod instructions;
mod views;

use idearm_language::knowledge::{ConceptEntry, Corpus, InstructionEntry};

fn corpus() -> &'static Corpus {
    Corpus::get()
}

fn instruction(mnemonic: &str) -> &'static InstructionEntry {
    corpus()
        .find_instruction(mnemonic)
        .unwrap_or_else(|| panic!("{mnemonic} must be present in the corpus"))
}

fn concept(id: &str) -> &'static ConceptEntry {
    corpus()
        .find_concept(id)
        .unwrap_or_else(|| panic!("{id} must be present in the corpus"))
}

fn contains_all(text: &str, needles: &[&str]) -> bool {
    needles.iter().all(|needle| text.contains(needle))
}

fn contains_any(text: &str, needles: &[&str]) -> bool {
    needles.iter().any(|needle| text.contains(needle))
}
