//! Contextual code completion: the corpus candidates that fit the target, in the language of the interface, and
//! the symbols of the project.

use idearm_language::Language;
use idearm_language::catalog::CpuLevel;
use idearm_language::index::{ProjectSymbolIndex, SymbolKind};
use idearm_language::knowledge::{CompatibilityContext, Corpus, CpuGeneration};

/// Visual category of a completion item. The order is the order kinds are listed in.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum CompletionKind {
    Instruction,
    Register,
    Directive,
    Procedure,
    Label,
    Variable,
    Constant,
}

/// A completion suggestion.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CompletionItem {
    pub label: String,
    pub insert_text: String,
    pub detail: Option<String>,
    pub documentation: Option<String>,
    pub kind: CompletionKind,
    pub min_cpu: CpuLevel,
}

/// Completes for DOS real mode on the given CPU, in English. A blank CPU filters nothing.
pub fn complete_for_cpu(
    prefix: &str,
    target_cpu: Option<&str>,
    index: Option<&ProjectSymbolIndex>,
) -> Vec<CompletionItem> {
    let context = target_cpu
        .filter(|cpu| !cpu.trim().is_empty())
        .map(|cpu| CompatibilityContext::for_cpu(CpuGeneration::parse(cpu)));
    complete(prefix, context.as_ref(), Language::English, index)
}

/// Instructions, aliases, registers and directives that start with the prefix and fit the context, then the
/// project symbols that do. An exact match comes first, then items by kind, then by name.
pub fn complete(
    prefix: &str,
    context: Option<&CompatibilityContext>,
    language: Language,
    index: Option<&ProjectSymbolIndex>,
) -> Vec<CompletionItem> {
    let corpus = Corpus::get();
    let typed = prefix.trim().to_uppercase();
    let mut results = Vec::new();

    for candidate in corpus.completion_view().candidates(prefix, context, language) {
        let kind = match candidate.kind.to_uppercase().as_str() {
            "INSTRUCTION" | "ALIAS" => CompletionKind::Instruction,
            "REGISTER" => CompletionKind::Register,
            _ => CompletionKind::Directive,
        };
        let min_cpu = match kind {
            CompletionKind::Instruction => corpus
                .find_instruction(&candidate.text)
                .map_or(CpuLevel::Cpu8086, |instruction| instruction.min_cpu_gen.to_cpu_level()),
            _ => CpuLevel::Cpu8086,
        };
        results.push(CompletionItem {
            label: candidate.text,
            insert_text: candidate.insert_text,
            detail: Some(candidate.description.clone()),
            documentation: Some(candidate.description),
            kind,
            min_cpu,
        });
    }

    if let Some(index) = index {
        for definition in index.find_definitions_starting_with(&typed) {
            let kind = match definition.kind {
                SymbolKind::Procedure => CompletionKind::Procedure,
                SymbolKind::Variable => CompletionKind::Variable,
                SymbolKind::Constant => CompletionKind::Constant,
                SymbolKind::Label | SymbolKind::Segment | SymbolKind::Macro => CompletionKind::Label,
            };
            results.push(CompletionItem {
                label: definition.name.clone(),
                insert_text: definition.name.clone(),
                detail: Some(definition.signature.clone()),
                documentation: None,
                kind,
                min_cpu: CpuLevel::Cpu8086,
            });
        }
    }

    results.sort_by(|a, b| {
        let exact = |item: &CompletionItem| item.label.to_uppercase() == typed;
        exact(b)
            .cmp(&exact(a))
            .then(a.kind.cmp(&b.kind))
            .then_with(|| a.label.cmp(&b.label))
    });
    results
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::editor::tests::sample_index;
    use idearm_language::knowledge::Dialect;

    fn offers(items: &[CompletionItem], label: &str) -> bool {
        items.iter().any(|item| item.label.eq_ignore_ascii_case(label))
    }

    fn win64() -> CompatibilityContext {
        CompatibilityContext::win64(Dialect::Nasm, None)
    }

    fn real_mode_8086() -> CompatibilityContext {
        CompatibilityContext::for_cpu(CpuGeneration::I8086)
    }

    #[test]
    fn includes_instructions_and_symbols() {
        let index = sample_index();
        let items = complete_for_cpu("co", Some("8086"), Some(&index));
        assert!(!items.is_empty());
        assert!(offers(&items, "counter"));
    }

    #[test]
    fn details_are_in_the_language_of_the_interface() {
        let context = real_mode_8086();
        let detail = |language| {
            let items = complete("MOV", Some(&context), language, None);
            let mov = items
                .into_iter()
                .find(|item| item.label.eq_ignore_ascii_case("MOV"))
                .expect("MOV is offered");
            mov.detail.expect("MOV has a detail")
        };
        let spanish = detail(Language::Spanish);
        assert!(!spanish.trim().is_empty());
        assert_ne!(spanish, detail(Language::English));
    }

    #[test]
    fn what_the_context_cannot_use_is_left_out() {
        // AAA, AAS, DAA and DAS do not exist in 64-bit long mode.
        assert!(!offers(&complete("AA", Some(&win64()), Language::English, None), "AAA"));
        assert!(offers(
            &complete("AA", Some(&real_mode_8086()), Language::English, None),
            "AAA"
        ));
    }

    #[test]
    fn aliases_and_64_bit_registers_are_offered_when_they_fit() {
        assert!(offers(&complete("RA", Some(&win64()), Language::English, None), "RAX"));
        assert!(!offers(
            &complete("RA", Some(&real_mode_8086()), Language::English, None),
            "RAX"
        ));
        assert!(offers(
            &complete("SA", Some(&real_mode_8086()), Language::English, None),
            "SAL"
        ));
    }

    /// AL is its own register and a view of AX, EAX and RAX; it was offered four times.
    #[test]
    fn each_register_is_offered_once() {
        let items = complete("AL", Some(&win64()), Language::English, None);
        let mut labels: Vec<&str> = items.iter().map(|item| item.label.as_str()).collect();
        assert!(
            labels.iter().any(|label| label.eq_ignore_ascii_case("AL")),
            "{labels:?}"
        );
        let offered = labels.len();
        labels.sort_unstable();
        labels.dedup();
        assert_eq!(labels.len(), offered, "duplicates in {labels:?}");
    }

    /// The CPU badge was capped at 80486, so CPUID showed "80486" instead of "Pentium".
    #[test]
    fn instructions_newer_than_the_486_keep_their_cpu() {
        let items = complete("CPUI", Some(&win64()), Language::English, None);
        let cpuid = items
            .iter()
            .find(|item| item.label.eq_ignore_ascii_case("CPUID"))
            .expect("CPUID is offered");
        assert_eq!(cpuid.min_cpu, CpuLevel::Pentium);
    }
}
