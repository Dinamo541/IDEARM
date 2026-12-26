//! Ports `InstructionCatalogTest` and `CatalogEquivalenceTest`.

use idearm_language::Language;
use idearm_language::catalog::{self, CpuLevel, FlagEffect, FlagSummary, InstructionCategory, InstructionInfo};
use idearm_language::knowledge::{Corpus, CpuGeneration};

fn find(mnemonic: &str) -> InstructionInfo {
    catalog::find(mnemonic).unwrap_or_else(|| panic!("expected {mnemonic} to be present"))
}

fn has(list: &[InstructionInfo], mnemonic: &str) -> bool {
    list.iter().any(|info| info.mnemonic == mnemonic)
}

// --- InstructionCatalogTest ---

#[test]
fn finds_essential_8086_instructions() {
    let mov = find("MOV");
    assert_eq!(mov.mnemonic, "MOV");
    assert_eq!(mov.category, InstructionCategory::DataTransfer);
    assert_eq!(mov.min_cpu, CpuLevel::Cpu8086);
    assert!(!mov.syntax_variants.is_empty());

    let add = find("ADD");
    assert_eq!(add.category, InstructionCategory::Arithmetic);
    assert_eq!(add.flags.z, FlagEffect::Modified);
    assert_eq!(add.flags.c, FlagEffect::Modified);

    let pusha = find("PUSHA");
    assert_eq!(pusha.category, InstructionCategory::StackProcedures);
    assert_eq!(pusha.min_cpu, CpuLevel::Cpu80186);
}

#[test]
fn filters_instructions_by_cpu_baseline() {
    let for_8086 = catalog::for_cpu("8086");
    assert!(has(&for_8086, "MOV"));
    assert!(has(&for_8086, "INT"));
    assert!(!has(&for_8086, "PUSHA"));
    assert!(has(&catalog::for_cpu("80186"), "PUSHA"));
}

#[test]
fn searches_by_prefix_case_insensitive() {
    let jumps = catalog::search_starting_with("j");
    for mnemonic in ["JMP", "JE", "JNE"] {
        assert!(has(&jumps, mnemonic), "{mnemonic}");
    }
}

#[test]
fn filters_by_category() {
    let arithmetic = catalog::by_category(Some(InstructionCategory::Arithmetic));
    assert!(!arithmetic.is_empty());
    assert!(
        arithmetic
            .iter()
            .all(|info| info.category == InstructionCategory::Arithmetic)
    );
    assert!(has(&arithmetic, "ADD"));
    assert!(has(&arithmetic, "SUB"));
    assert!(!has(&arithmetic, "MOV"));

    let jumps = catalog::by_category(Some(InstructionCategory::ControlFlow));
    assert!(has(&jumps, "JMP"));
    assert!(has(&jumps, "CALL"));
}

#[test]
fn filters_by_multiple_criteria() {
    let result = catalog::filter(Some(InstructionCategory::Arithmetic), Some("8086"), Some("add"));
    assert!(has(&result, "ADD"));
    assert!(has(&result, "ADC"));
    assert!(!has(&result, "CWDE"), "CWDE is 386");

    // No category returns every category matching the CPU and the search.
    let all_data = catalog::filter(None, Some("8086"), Some("mov"));
    assert!(has(&all_data, "MOV"));
    assert!(has(&all_data, "MOVSB"));
}

#[test]
fn finds_bcd_and_ascii_adjust_instructions() {
    for mnemonic in ["AAA", "AAS", "AAM", "AAD", "DAA", "DAS"] {
        let info = find(mnemonic);
        assert_eq!(info.category, InstructionCategory::Arithmetic, "{mnemonic}");
        assert_eq!(info.min_cpu, CpuLevel::Cpu8086, "{mnemonic}");
    }
}

#[test]
fn finds_extended_conditional_jumps() {
    let jumps = [
        "JZ", "JNZ", "JC", "JNC", "JAE", "JBE", "JGE", "JLE", "JS", "JNS", "JO", "JNO", "JP", "JNP", "JECXZ", "LOOPE",
        "LOOPNE",
    ];
    for mnemonic in jumps {
        assert_eq!(find(mnemonic).category, InstructionCategory::ControlFlow, "{mnemonic}");
    }
}

#[test]
fn finds_rotates_and_flag_instructions() {
    for mnemonic in ["RCL", "RCR", "SHLD", "SHRD"] {
        assert_eq!(find(mnemonic).category, InstructionCategory::Logic, "{mnemonic}");
    }
    for mnemonic in ["LAHF", "SAHF", "CMC", "WAIT", "LOCK"] {
        assert_eq!(find(mnemonic).category, InstructionCategory::FlagsControl, "{mnemonic}");
    }
}

#[test]
fn finds_advanced_data_transfer_and_system_instructions() {
    for mnemonic in [
        "LDS", "LES", "LFS", "LGS", "LSS", "BSWAP", "CMPXCHG", "XADD", "CMOVZ", "CMOVNZ",
    ] {
        assert_eq!(find(mnemonic).category, InstructionCategory::DataTransfer, "{mnemonic}");
    }
    for mnemonic in ["CPUID", "RDTSC", "UD2", "INTO"] {
        assert_eq!(
            find(mnemonic).category,
            InstructionCategory::SystemInterrupts,
            "{mnemonic}"
        );
    }
}

#[test]
fn finds_the_setcc_family_with_each_condition_kept_apart() {
    let family = [
        "SETZ", "SETNZ", "SETE", "SETNE", "SETA", "SETAE", "SETB", "SETBE", "SETG", "SETGE", "SETL", "SETLE", "SETC",
        "SETNC", "SETS", "SETNS", "SETO", "SETNO", "SETP", "SETNP",
    ];
    for mnemonic in family {
        let info = find(mnemonic);
        assert_eq!(info.category, InstructionCategory::ControlFlow, "{mnemonic}");
        assert_eq!(info.min_cpu, CpuLevel::Cpu80386, "{mnemonic}");
    }
    // A condition must never resolve to a different one, or the hover would teach the wrong test.
    for mnemonic in ["SETA", "SETZ", "SETG"] {
        assert_eq!(find(mnemonic).mnemonic, mnemonic);
    }
    // Genuine synonyms of one condition may share an entry: SETNBE is SETA written the other way round.
    assert_eq!(find("SETNBE").mnemonic, "SETA");
    assert_eq!(find("SETNLE").mnemonic, "SETG");
}

#[test]
fn finds_the_cmovcc_family_with_each_condition_kept_apart() {
    let family = [
        "CMOVA", "CMOVAE", "CMOVB", "CMOVBE", "CMOVC", "CMOVNC", "CMOVG", "CMOVGE", "CMOVL", "CMOVLE", "CMOVS",
        "CMOVNS", "CMOVO", "CMOVNO", "CMOVP", "CMOVNP",
    ];
    for mnemonic in family {
        let info = find(mnemonic);
        assert_eq!(info.category, InstructionCategory::DataTransfer, "{mnemonic}");
        assert_eq!(info.min_cpu, CpuLevel::P6, "{mnemonic}");
    }
    assert_eq!(find("CMOVA").mnemonic, "CMOVA");
    assert_eq!(find("CMOVG").mnemonic, "CMOVG");
    assert_eq!(find("CMOVNBE").mnemonic, "CMOVA");
}

#[test]
fn finds_the_x87_floating_point_family() {
    let family = [
        "FLD", "FST", "FSTP", "FADD", "FSUB", "FMUL", "FDIV", "FCOM", "FCOMP", "FINIT", "FNINIT", "FILD", "FIST",
        "FISTP", "FCHS", "FABS", "FSQRT", "FLDZ", "FLD1", "FLDPI", "FSTSW", "FXCH", "FTST",
    ];
    for mnemonic in family {
        let info = find(mnemonic);
        assert_eq!(info.category, InstructionCategory::FloatingPoint, "{mnemonic}");
        assert!(
            !info.flags.is_any_affected(),
            "{mnemonic} reports through the x87 status word, not through the CPU flags"
        );
    }
    // FWAIT stays the alias of WAIT it already was; describing x87 must not have stolen it.
    assert_eq!(find("FWAIT").mnemonic, "WAIT");
}

#[test]
fn finds_instructions_with_whitespace_and_case() {
    assert!(catalog::find("  mov  ").is_some());
    assert!(catalog::find("\tADD\n").is_some());
    assert!(catalog::find("").is_none());
    assert!(catalog::find("   ").is_none());
    assert!(catalog::is_known_instruction("cmp"));
    assert!(!catalog::is_known_instruction("unknown_cmd"));
}

#[test]
fn resolves_aliases_automatically() {
    for (alias, mnemonic) in [("FWAIT", "WAIT"), ("JNBE", "JA"), ("INSB", "INS"), ("CMOVE", "CMOVZ")] {
        assert_eq!(find(alias).mnemonic, mnemonic, "{alias}");
    }
}

#[test]
fn filters_with_accent_insensitivity() {
    for (accented, plain) in [("aritmética", "aritmetica"), ("rotación", "rotacion")] {
        let with_accent = catalog::filter(None, None, Some(accented));
        let without_accent = catalog::filter(None, None, Some(plain));
        assert!(!with_accent.is_empty(), "{accented}");
        assert_eq!(with_accent.len(), without_accent.len(), "{accented}");
    }
}

#[test]
fn instruction_category_robustness() {
    let arithmetic = InstructionCategory::Arithmetic;
    assert_eq!(arithmetic.display_name(Language::from_code("es")), "Aritmética");
    assert_eq!(arithmetic.display_name(Language::from_code("es_MX")), "Aritmética");
    assert_eq!(arithmetic.display_name(Language::from_code("en")), "Arithmetic");
    assert_eq!(arithmetic.display_name(Language::default()), "Arithmetic");

    assert_eq!(
        InstructionCategory::parse("Transferencia de Datos"),
        Some(InstructionCategory::DataTransfer)
    );
    assert_eq!(
        InstructionCategory::parse("Arithmetic"),
        Some(InstructionCategory::Arithmetic)
    );
    assert!(!InstructionCategory::DataTransfer.instructions().is_empty());
}

#[test]
fn flag_summary_robustness() {
    let none = FlagSummary::none();
    assert!(!none.is_any_modified());
    assert!(!none.is_any_affected());
    for summary in [FlagSummary::standard_arithmetic(), FlagSummary::standard_logic()] {
        assert!(summary.is_any_modified());
        assert!(summary.is_any_affected());
    }
}

#[test]
fn instruction_info_helpers() {
    let mov = find("MOV");
    assert_eq!(mov.summary(Language::Spanish), mov.summary_es);
    assert_eq!(mov.summary(Language::English), mov.summary_en);
    assert_eq!(mov.description(Language::Spanish), mov.description_es);
    assert_eq!(mov.description(Language::English), mov.description_en);
    assert!(mov.matches("mov"));
    assert!(mov.matches("copiar"));
    assert!(!mov.matches("nonexistent_pattern_xyz"));
}

#[test]
fn all_instructions_have_syntax_variants() {
    let all = catalog::all();
    assert!(
        all.len() >= 80,
        "the catalog should have at least 80 instructions, had {}",
        all.len()
    );
    for info in &all {
        assert!(
            !info.syntax_variants.is_empty(),
            "syntax variants should not be empty for {}",
            info.mnemonic
        );
    }
}

#[test]
fn known_mnemonics_covers_primary_names_and_variant_aliases() {
    let known = catalog::known_mnemonics();
    assert!(known.contains("MOV"));
    assert!(
        known.contains("JNBE"),
        "an alias of JA is still a mnemonic a student may type"
    );
    assert!(known.contains("SAL"), "SAL is SHL under another name");
    assert!(
        known.contains("REP"),
        "the repeat prefix is written where an instruction goes"
    );
    assert!(!known.contains("MUV"));
}

#[test]
fn suggests_the_closest_mnemonic_for_a_typo() {
    assert!(catalog::suggest("MUV").contains(&"MOV".to_owned()));
    assert!(
        catalog::suggest("MVO").contains(&"MOV".to_owned()),
        "a swap is one mistake, like a wrong letter"
    );
    assert!(catalog::suggest("ADDD").contains(&"ADD".to_owned()));
}

#[test]
fn suggests_nothing_when_there_is_nothing_to_suggest() {
    assert!(
        catalog::suggest("MOV").is_empty(),
        "a real mnemonic needs no correction"
    );
    assert!(
        catalog::suggest("PRINTSTRING").is_empty(),
        "a wrong guess teaches worse than none"
    );
    assert!(catalog::suggest("  ").is_empty());
}

// --- CatalogEquivalenceTest: the corpus against the historical catalog baseline (AA-P1-02) ---

#[test]
fn retains_all_historical_instructions() {
    let all = catalog::all();
    assert!(
        all.len() >= 214,
        "expected at least 214 instructions, found {}",
        all.len()
    );
    let historical = [
        "MOV", "ADD", "SUB", "JMP", "JE", "CALL", "RET", "INT", "PUSH", "POP", "IN", "OUT", "MOVSB", "LODSB", "STOSB",
        "SCASB", "CMPSB", "CLC", "STC", "CLI", "STI", "NOP", "HLT", "FLD", "FADD", "CPUID", "RDTSC",
    ];
    for mnemonic in historical {
        assert!(
            catalog::find(mnemonic).is_some(),
            "missing historical mnemonic: {mnemonic}"
        );
    }
}

#[test]
fn verifies_deliberate_factual_corrections() {
    // 1. The "INSTRUCTION" pseudo-mnemonic, which leaked from "LOCK [instruction]", is gone.
    assert!(!catalog::known_mnemonics().contains("INSTRUCTION"));
    assert!(catalog::find("INSTRUCTION").is_none());

    // 2. CMOVcc requires the Pentium Pro (P6).
    assert_eq!(find("CMOVZ").min_cpu, CpuLevel::P6);
    assert_eq!(
        Corpus::get().find_instruction("CMOVZ").expect("CMOVZ").min_cpu_gen,
        CpuGeneration::P6
    );

    // 3. BT / BTC / BTR / BTS: CF modified, OF/SF/AF/PF undefined (SDM 093).
    for mnemonic in ["BT", "BTC", "BTR", "BTS"] {
        let flags = find(mnemonic).flags;
        assert_eq!(flags.c, FlagEffect::Modified, "{mnemonic} must modify CF");
        assert_eq!(flags.o, FlagEffect::Undefined, "{mnemonic} leaves OF undefined");
        assert_eq!(flags.s, FlagEffect::Undefined, "{mnemonic} leaves SF undefined");
        assert_eq!(flags.z, FlagEffect::Unaffected, "{mnemonic} leaves ZF unaffected");
        assert_eq!(flags.a, FlagEffect::Undefined, "{mnemonic} leaves AF undefined");
        assert_eq!(flags.p, FlagEffect::Undefined, "{mnemonic} leaves PF undefined");
    }

    // 4. IRET restores all nine flags from the stack (SDM 093).
    assert_eq!(find("IRET").flags.effects(), [FlagEffect::Modified; 9]);

    // 5. SHL / SAL / SHR / SAR leave AF undefined.
    assert_eq!(
        find("SHL").flags.a,
        FlagEffect::Undefined,
        "SHL leaves AF undefined according to the SDM"
    );
}

#[test]
fn verifies_alias_resolution_parity() {
    let aliases = [
        ("JNBE", "JA"),
        ("FWAIT", "WAIT"),
        ("INSB", "INS"),
        ("SAL", "SHL"),
        ("CMOVE", "CMOVZ"),
    ];
    for (alias, mnemonic) in aliases {
        assert_eq!(find(alias).mnemonic, mnemonic, "{alias}");
    }
}

#[test]
fn bilingual_content_completeness() {
    for info in catalog::all() {
        let mnemonic = &info.mnemonic;
        assert!(!info.summary_en.trim().is_empty(), "{mnemonic} missing summary_en");
        assert!(!info.summary_es.trim().is_empty(), "{mnemonic} missing summary_es");
        assert!(
            !info.description_en.trim().is_empty(),
            "{mnemonic} missing description_en"
        );
        assert!(
            !info.description_es.trim().is_empty(),
            "{mnemonic} missing description_es"
        );
        assert!(!info.example.trim().is_empty(), "{mnemonic} missing example");
        assert!(!info.syntax_variants.is_empty(), "{mnemonic} missing syntax variants");
    }
}
