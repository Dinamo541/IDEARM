//! Not in the Java suite of `idearm-language`: the corpus views, which Java only exercises from other modules.

use idearm_language::Language;
use idearm_language::knowledge::{Candidate, CompatibilityContext, CpuGeneration, Dialect};

use super::corpus;

fn has(candidates: &[Candidate], text: &str, kind: &str) -> bool {
    candidates
        .iter()
        .any(|candidate| candidate.text == text && candidate.kind == kind)
}

#[test]
fn the_analysis_view_is_bounded_by_the_dialect() {
    let analysis = corpus().analysis_view();
    assert!(analysis.is_recognized(" mov ", Dialect::Tasm));
    assert!(!analysis.is_recognized("MUV", Dialect::Unknown));
    assert!(analysis.is_directive("section", Dialect::Nasm));
    assert!(!analysis.is_directive("section", Dialect::Tasm));
    assert!(
        analysis.is_directive("section", Dialect::Unknown),
        "an unknown dialect accepts every dialect's words"
    );
    // Every mnemonic a concrete dialect recognises is also recognised when the dialect is unknown.
    let all = analysis.recognized_mnemonics(Dialect::Unknown);
    for dialect in [Dialect::Masm, Dialect::Tasm, Dialect::Nasm] {
        assert!(analysis.recognized_mnemonics(dialect).is_subset(all), "{dialect:?}");
    }
}

#[test]
fn hover_describes_instructions_registers_and_syntax_items() {
    let hover = corpus().hover_view();

    let mov = hover.resolve("mov", Language::Spanish).expect("MOV");
    assert_eq!((mov.title.as_str(), mov.kind.as_str()), ("MOV", "Instruction"));
    assert_eq!(mov.summary, corpus().find_instruction("MOV").expect("MOV").summary_es);
    assert!(
        mov.flags_summary
            .as_deref()
            .is_some_and(|flags| flags.starts_with("O D I T S Z A P C\n"))
    );

    let al = hover.resolve("al", Language::English).expect("AL");
    assert_eq!(
        (al.title.as_str(), al.kind.as_str(), al.primary_form.as_str()),
        ("AL", "Register", "AL (8-bit)")
    );
    assert_eq!(al.flags_summary, None);

    let at_data = hover.resolve("@data", Language::English).expect("@data");
    assert_eq!(at_data.kind, "PREDEFINED_SYMBOL");

    assert_eq!(hover.resolve("mi_variable", Language::English), None);
    assert_eq!(hover.resolve("  ", Language::English), None);
}

#[test]
fn completion_leaves_out_what_the_target_cannot_use() {
    let completion = corpus().completion_view();
    let i8086 = CompatibilityContext::for_cpu(CpuGeneration::I8086);

    let everything = completion.candidates("mov", None, Language::English);
    assert!(has(&everything, "MOV", "Instruction"));
    assert!(has(&everything, "MOVZX", "Instruction"));

    let on_8086 = completion.candidates("mov", Some(&i8086), Language::English);
    assert!(has(&on_8086, "MOV", "Instruction"));
    assert!(!has(&on_8086, "MOVZX", "Instruction"), "MOVZX needs an 80386");

    assert!(has(
        &completion.candidates("jnb", Some(&i8086), Language::English),
        "JNBE",
        "Alias"
    ));
}

#[test]
fn completion_offers_each_register_once_and_only_the_widths_of_the_cpu() {
    let completion = corpus().completion_view();
    let names = |context: &CompatibilityContext| -> Vec<String> {
        completion
            .candidates("", Some(context), Language::Spanish)
            .into_iter()
            .filter(|candidate| candidate.kind == "Register")
            .map(|candidate| candidate.text)
            .collect()
    };

    let on_8086 = names(&CompatibilityContext::for_cpu(CpuGeneration::I8086));
    assert!(on_8086.contains(&"AX".to_owned()) && on_8086.contains(&"AL".to_owned()));
    assert!(
        !on_8086.contains(&"EAX".to_owned()) && !on_8086.contains(&"RAX".to_owned()),
        "{on_8086:?}"
    );

    let on_64_bit = names(&CompatibilityContext::linux64(Dialect::Nasm, None));
    for register in ["RAX", "EAX", "AX", "AL"] {
        assert_eq!(
            on_64_bit.iter().filter(|name| *name == register).count(),
            1,
            "{register} is offered once"
        );
    }
}

#[test]
fn the_debug_and_reference_views_read_the_same_corpus() {
    assert_eq!(
        corpus()
            .debug_view()
            .find_register("ax")
            .map(|register| register.name.as_str()),
        Some("AX")
    );
    // No register of the corpus declares which backends expose it yet.
    assert!(corpus().debug_view().exposed_registers("emu8086").is_empty());

    let reference = corpus().reference_view();
    assert_eq!(reference.all_instructions().len(), corpus().instructions().len());
    assert_eq!(
        reference.filter(None, Some("8086"), Some("mov")).len(),
        corpus().filter(None, Some("8086"), Some("mov")).len()
    );
    assert!(reference.all_examples().is_empty());
}
