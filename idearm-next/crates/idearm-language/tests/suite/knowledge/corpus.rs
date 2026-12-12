//! Ports `CorpusLoaderTest`, `CorpusIntegrityTest`, `CorpusSearchTest`, `CorpusTranslationTest`,
//! `CoverageReportTest`, `LearningPathsIntegrityTest` and `PerformanceAndAccessibilityBenchmarkTest`.

use std::collections::HashSet;
use std::time::Instant;

use idearm_language::Language;
use idearm_language::catalog::{self, FlagEffect};
use idearm_language::knowledge::{
    Corpus, CpuGeneration, calculate_summary, embedded_resources, generate_markdown, render_register_hierarchy,
    render_segmentation_20_bit, render_stack_frame,
};
use serde_json::Value;

use super::{corpus, instruction};

// --- CorpusLoaderTest ---

#[test]
fn loads_all_primary_instructions() {
    assert_eq!(corpus().instructions().len(), 298, "expected 298 primary instructions");
    for mnemonic in ["MOV", "IMUL", "ADD"] {
        assert!(corpus().is_known_instruction(mnemonic), "{mnemonic}");
    }
}

#[test]
fn a_fresh_load_succeeds_and_equals_the_shared_corpus() {
    // `ProcedureAndMemoryConceptsTest` loads its own corpus through `CorpusLoader.load()`.
    let fresh = Corpus::load().expect("the embedded corpus is valid");
    assert_eq!(fresh.instructions(), corpus().instructions());
    assert_eq!(fresh.concepts(), corpus().concepts());
}

#[test]
fn explicit_aliases_resolve_correctly_without_the_instruction_artifact() {
    assert!(corpus().find_instruction("INSTRUCTION").is_none());
    for (alias, mnemonic) in [("SAL", "SHL"), ("JNBE", "JA"), ("FWAIT", "WAIT"), ("XLATB", "XLAT")] {
        assert_eq!(instruction(alias).mnemonic, mnemonic, "{alias}");
    }
}

#[test]
fn flag_corrections_are_accurate_to_sdm_093() {
    let bt = instruction("BT").flag_summary;
    assert_eq!(bt.c, FlagEffect::Modified, "BT must modify CF");
    assert_eq!(bt.o, FlagEffect::Undefined, "BT leaves OF undefined");
    assert_eq!(bt.s, FlagEffect::Undefined, "BT leaves SF undefined");
    assert_eq!(bt.a, FlagEffect::Undefined, "BT leaves AF undefined");
    assert_eq!(bt.p, FlagEffect::Undefined, "BT leaves PF undefined");
    assert_eq!(bt.z, FlagEffect::Unaffected, "BT leaves ZF unaffected");

    let iret = instruction("IRET").flag_summary;
    for (flag, effect) in [("DF", iret.d), ("IF", iret.i), ("TF", iret.t), ("CF", iret.c)] {
        assert_eq!(effect, FlagEffect::Modified, "IRET restores {flag}");
    }

    let shl = instruction("SHL").flag_summary;
    assert_eq!(shl.a, FlagEffect::Undefined, "SHL leaves AF undefined");
    assert_eq!(shl.c, FlagEffect::Modified, "SHL modifies CF");
}

#[test]
fn cpu_level_corrections_are_accurate() {
    assert_eq!(instruction("CMOVA").min_cpu_gen, CpuGeneration::P6);
    assert_eq!(instruction("CMOVZ").min_cpu_gen, CpuGeneration::P6);
}

// --- CorpusIntegrityTest ---

#[test]
fn identifiers_are_unique_across_all_entities() {
    let corpus = corpus();
    let instruction_ids = corpus
        .instructions()
        .iter()
        .flat_map(|e| std::iter::once(&e.id).chain(e.forms.iter().map(|f| &f.id)));
    let ids = instruction_ids
        .chain(corpus.registers().iter().map(|r| &r.id))
        .chain(corpus.syntax_items().iter().map(|s| &s.id))
        .chain(corpus.services().iter().map(|s| &s.id))
        .chain(corpus.concepts().iter().map(|c| &c.id));
    let mut seen = HashSet::new();
    let duplicates: Vec<&String> = ids.filter(|id| !seen.insert(id.as_str())).collect();
    assert!(duplicates.is_empty(), "duplicate entity identifiers: {duplicates:?}");
}

#[test]
fn every_instruction_cites_its_sources() {
    for entry in corpus().instructions() {
        assert!(
            !entry.sources.is_empty(),
            "{} ({}) lacks a source citation",
            entry.mnemonic,
            entry.id
        );
        assert!(
            entry.sources.iter().all(|s| !s.trim().is_empty()),
            "{} has a blank source",
            entry.mnemonic
        );
    }
}

#[test]
fn every_instruction_has_both_languages() {
    let lacking: Vec<&str> = corpus()
        .instructions()
        .iter()
        .filter(|e| {
            [&e.summary_en, &e.summary_es, &e.description_en, &e.description_es]
                .iter()
                .any(|t| t.trim().is_empty())
        })
        .map(|e| e.mnemonic.as_str())
        .collect();
    assert!(
        lacking.is_empty(),
        "instructions with a missing summary or description: {lacking:?}"
    );
}

#[test]
fn every_alias_resolves_to_its_instruction() {
    for entry in corpus().instructions() {
        for alias in &entry.aliases {
            let resolved = corpus().find_instruction(&alias.name.to_uppercase());
            assert_eq!(
                resolved.map(|e| e.mnemonic.as_str()),
                Some(entry.mnemonic.as_str()),
                "alias {}",
                alias.name
            );
        }
    }
}

#[test]
fn every_instruction_has_syntax_variants() {
    for entry in corpus().instructions() {
        assert!(
            !entry.syntax_variants.is_empty(),
            "{} has no syntax variants",
            entry.mnemonic
        );
    }
}

// --- CorpusSearchTest ---

#[test]
fn search_finds_an_instruction_by_its_example() {
    let data = catalog::filter(None, None, Some("@data"));
    assert!(
        data.iter().any(|i| i.mnemonic == "MOV"),
        "MOV should match '@data' through its example"
    );
    let offset = catalog::filter(None, None, Some("offset"));
    assert!(
        offset.iter().any(|i| i.mnemonic == "XLAT" || i.mnemonic == "LEA"),
        "XLAT or LEA should match 'offset'"
    );
}

#[test]
fn search_finds_an_instruction_by_its_alias() {
    assert!(
        catalog::filter(None, None, Some("jnbe"))
            .iter()
            .any(|i| i.mnemonic == "JA")
    );
    assert!(
        catalog::filter(None, None, Some("sal"))
            .iter()
            .any(|i| i.mnemonic == "SHL")
    );
}

#[test]
fn search_through_the_corpus_matches_directly() {
    assert!(
        corpus()
            .filter(None, None, Some("@data"))
            .iter()
            .any(|e| e.mnemonic == "MOV")
    );
    assert!(
        corpus()
            .filter(None, None, Some("sal"))
            .iter()
            .any(|e| e.mnemonic == "SHL")
    );
}

// --- CorpusTranslationTest: single-language corpus texts are translated ---

/// The fields that hold one text in whichever language its author wrote.
const SINGLE_LANGUAGE_FIELDS: &[&str] = &[
    "conventionalUse",
    "writeSemantics",
    "meaning",
    "setCondition",
    "clearCondition",
    "role",
    "note",
    "condition",
    "pitfalls",
    "counterExamples",
    "flagsAndRegisters",
    "caveat",
    "reason",
    "value",
];

/// Whether a text reads as prose rather than as a code or a number: a word of three letters, a space and
/// something after it.
fn is_prose(text: &str) -> bool {
    let is_letter = |c: char| c.is_ascii_alphabetic() || "ÁÉÍÓÚáéíóúÑñ".contains(c);
    let mut letters = 0;
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        if is_letter(c) {
            letters += 1;
        } else if c.is_whitespace() && letters >= 3 {
            while chars.next_if(|next| next.is_whitespace()).is_some() {}
            if chars.peek().is_some() {
                return true;
            }
        } else {
            letters = 0;
        }
    }
    false
}

fn collect_prose<'a>(node: &'a Value, key: &str, texts: &mut Vec<&'a str>) {
    match node {
        Value::Object(map) => map.iter().for_each(|(k, v)| collect_prose(v, k, texts)),
        Value::Array(list) => list.iter().for_each(|v| collect_prose(v, key, texts)),
        Value::String(s) if SINGLE_LANGUAGE_FIELDS.contains(&key) && is_prose(s) => texts.push(s),
        _ => {}
    }
}

#[test]
fn every_single_language_prose_text_has_both_languages() {
    let files: Vec<Value> = embedded_resources()
        .into_iter()
        .filter(|(path, _)| path.starts_with("semantic/"))
        .map(|(path, content)| serde_json::from_str(content).unwrap_or_else(|e| panic!("{path}: {e}")))
        .collect();
    assert_eq!(files.len(), 30, "every file under semantic/ is walked");
    let mut texts = Vec::new();
    files.iter().for_each(|file| collect_prose(file, "", &mut texts));
    assert!(texts.len() > 100, "the walk found only {} prose texts", texts.len());

    let missing: Vec<&str> = texts
        .into_iter()
        .filter(|text| {
            !corpus().has_translation(text)
                || corpus().localize(text, Language::English).trim().is_empty()
                || corpus().localize(text, Language::Spanish).trim().is_empty()
        })
        .collect();
    assert!(
        missing.is_empty(),
        "add these texts to text/translations.json: {missing:?}"
    );
}

#[test]
fn localize_picks_the_language_and_keeps_unknown_texts() {
    let spanish = "Escribir en EBX pone a cero los 32 bits superiores de RBX.";
    assert_eq!(
        corpus().localize(spanish, Language::English),
        "Writing EBX zeroes the upper 32 bits of RBX."
    );
    assert_eq!(corpus().localize(spanish, Language::Spanish), spanish);
    assert_eq!(
        corpus().localize("Set Video Mode function selector", Language::Spanish),
        "Selector de la función Establecer modo de vídeo"
    );
    assert_eq!(
        corpus().localize("a text nobody translated", Language::English),
        "a text nobody translated"
    );
}

// --- CoverageReportTest (AA-P5-01) ---

#[test]
fn the_coverage_report_lists_all_18_families_without_omissions() {
    let summary = calculate_summary(corpus());
    assert!(summary.total_instructions >= 200);
    assert!(summary.complete_count > 0);
    assert!(summary.minimal_count > 0);
    assert!(summary.outline_count > 0);
    assert_eq!(
        summary.family_stats.len(),
        18,
        "all 18 families F-01 to F-18 must be present"
    );
    for number in 1..=18 {
        let family = format!("F-{number:02}");
        let stats = summary
            .family_stats
            .get(&family)
            .unwrap_or_else(|| panic!("family {family} must exist"));
        assert!(stats.total > 0, "family {family} must contain at least one instruction");
    }

    let markdown = generate_markdown(corpus());
    assert!(!markdown.trim().is_empty());
    for abbreviation in ["etc.", "…", "..."] {
        assert!(
            !markdown.contains(abbreviation),
            "the report must not contain '{abbreviation}'"
        );
    }
}

/// The Java test writes `docs/academic-assistant/coverage.md`. This crate does no I/O, so the port checks the
/// opposite direction: the report it generates is the committed one, byte for byte apart from line endings.
#[test]
fn the_coverage_report_equals_the_committed_document() {
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../../docs/academic-assistant/coverage.md"
    );
    let committed = std::fs::read_to_string(path).unwrap_or_else(|e| panic!("{path}: {e}"));
    assert_eq!(generate_markdown(corpus()), committed.replace("\r\n", "\n"));
}

// --- LearningPathsIntegrityTest (AA-P6-01) ---

#[test]
fn the_nine_learning_paths_exist() {
    let paths = corpus().learning_paths();
    assert_eq!(
        paths.len(),
        9,
        "the corpus must contain exactly 9 learning paths (R-1 to R-9)"
    );
    for sequence in 1..=9 {
        let path = paths
            .iter()
            .find(|p| p.sequence_number == sequence)
            .unwrap_or_else(|| panic!("missing path with sequence number {sequence}"));
        assert!(path.id.starts_with(&format!("path.r{sequence}")), "{}", path.id);
        for text in [&path.title_es, &path.title_en, &path.objective_es, &path.objective_en] {
            assert!(
                !text.trim().is_empty(),
                "path R-{sequence} has a blank title or objective"
            );
        }
        assert!(
            !path.step_concept_ids.is_empty(),
            "path R-{sequence} must link to concepts"
        );
        assert!(
            !path.step_instruction_ids.is_empty(),
            "path R-{sequence} must link to instructions"
        );
        assert!(
            !path.sources.is_empty(),
            "path R-{sequence} must have authoritative sources"
        );
    }
}

#[test]
fn the_prerequisites_of_the_learning_paths_form_a_progression() {
    let paths = corpus().learning_paths();
    let by_sequence = |n: i32| paths.iter().find(|p| p.sequence_number == n).expect("the path exists");

    let r1 = by_sequence(1);
    assert!(r1.prerequisites.is_empty(), "R-1 is the entry point");
    assert!(by_sequence(2).prerequisites.contains(&r1.id), "R-2 must require R-1");
    let r7 = by_sequence(7);
    for required in ["path.r5.stack_and_procedures", "path.r6.environment_services"] {
        assert!(
            r7.prerequisites.iter().any(|p| p == required),
            "R-7 must require {required}"
        );
    }

    for path in paths {
        for prerequisite in &path.prerequisites {
            let required = paths
                .iter()
                .find(|p| &p.id == prerequisite)
                .unwrap_or_else(|| panic!("prerequisite {prerequisite} must exist"));
            assert!(
                required.sequence_number < path.sequence_number,
                "prerequisite {prerequisite} must come before {}",
                path.id
            );
        }
    }
}

#[test]
fn every_learning_path_has_exercises_with_solutions() {
    for path in corpus().learning_paths() {
        assert!(
            !path.exercises.is_empty(),
            "path {} must have at least one exercise",
            path.id
        );
        for exercise in &path.exercises {
            let texts = [
                &exercise.prompt_es,
                &exercise.prompt_en,
                &exercise.solution_code,
                &exercise.solution_explanation_es,
                &exercise.solution_explanation_en,
            ];
            assert!(
                texts.iter().all(|t| !t.trim().is_empty()),
                "exercise {} is incomplete",
                exercise.id
            );
        }
    }
}

// --- PerformanceAndAccessibilityBenchmarkTest (AA-P7-02) and the timing of CorpusLoaderTest ---

#[test]
fn access_to_the_loaded_corpus_is_immediate() {
    // As in Java, where the corpus is already loaded when the benchmark runs, the first load is not timed.
    corpus();
    let start = Instant::now();
    let instructions = Corpus::get().instructions().len();
    let elapsed = start.elapsed();
    assert!(instructions >= 200);
    assert!(elapsed.as_millis() < 50, "corpus access took {elapsed:?}");
}

#[test]
fn an_instruction_lookup_takes_microseconds() {
    let mnemonics = [
        "MOV", "ADD", "XOR", "SUB", "CMP", "IMUL", "DIV", "CALL", "RET", "FSQRT", "VADDPS", "SALC",
    ];
    let corpus = corpus();
    assert!(corpus.find_syntax_item("@DATA").is_some());
    assert!(corpus.find_service_by_selector("21h", "09h").is_some());

    let iterations = 10_000;
    let start = Instant::now();
    for i in 0..iterations {
        assert!(corpus.find_instruction(mnemonics[i % mnemonics.len()]).is_some());
    }
    let average_micros = start.elapsed().as_secs_f64() * 1e6 / iterations as f64;
    assert!(average_micros < 50.0, "an average lookup took {average_micros:.3} µs");
}

#[test]
fn diagrams_and_texts_have_no_control_sequences() {
    let diagrams = [
        render_register_hierarchy("RAX"),
        render_stack_frame(true),
        render_segmentation_20_bit(0x1234, 0x0100),
    ];
    for diagram in &diagrams {
        assert!(!diagram.contains('\0'), "a diagram must not contain null characters");
        assert!(
            !diagram.contains('\u{1B}'),
            "a diagram must not contain ANSI escape sequences"
        );
    }
    for entry in corpus().instructions() {
        assert!(!entry.description_es.contains('\0') && !entry.description_en.contains('\0'));
    }
    for concept in corpus().concepts() {
        assert!(!concept.content_es.contains('\0') && !concept.content_en.contains('\0'));
    }
}
