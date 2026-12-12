//! Ports `FamilyF05SemanticsTest`, `FamilyF15X87Test`, `IndependentOracleSemanticsTest`,
//! `InstructionFormSemanticsTest` and `SimdAndSystemInstructionsTest`.

use idearm_language::catalog::FlagEffect;
use idearm_language::knowledge::{
    Availability, CpuGeneration, Dialect, Feature, FlagEffectSpec, InstructionEntry, InstructionForm, PedagogicalLevel,
};

use super::{contains_all, contains_any, corpus, instruction};

fn form_named<'a>(entry: &'a InstructionEntry, operation: &str) -> &'a InstructionForm {
    entry
        .forms
        .iter()
        .find(|form| form.operation_plain == operation)
        .unwrap_or_else(|| panic!("{} has no form '{operation}'", entry.mnemonic))
}

fn flag<'a>(form: &'a InstructionForm, flag_id: &str) -> &'a FlagEffectSpec {
    form.flags
        .iter()
        .find(|spec| spec.flag_id == flag_id)
        .unwrap_or_else(|| panic!("form {} says nothing about {flag_id}", form.id))
}

fn implicit_registers(form: &InstructionForm) -> Vec<&str> {
    form.implicit_operands
        .iter()
        .filter_map(|operand| operand.register.as_deref())
        .collect()
}

// --- FamilyF05SemanticsTest: shifts and rotations ---

#[test]
fn f05_all_ten_instructions_exist() {
    for mnemonic in ["SHL", "SAL", "SHR", "SAR", "ROL", "ROR", "RCL", "RCR", "SHLD", "SHRD"] {
        assert_eq!(instruction(mnemonic).family, "F-05", "{mnemonic}");
    }
}

#[test]
fn f05_sal_is_an_alias_of_shl() {
    let shl = instruction("SHL");
    assert!(
        shl.aliases
            .iter()
            .any(|alias| alias.name == "SAL" && alias.dialect == Dialect::Common)
    );
    assert_eq!(instruction("SAL").mnemonic, "SHL");
}

#[test]
fn f05_shift_flag_conditions_depend_on_the_count() {
    let shl = instruction("SHL");
    let by_one = form_named(shl, "SHL reg, 1");
    let overflow = flag(by_one, "OF");
    assert_eq!(overflow.effect, FlagEffect::Modified);
    assert_eq!(overflow.condition.as_deref(), Some("count == 1"));

    let overflow = flag(form_named(shl, "SHL reg, CL"), "OF");
    assert_eq!(overflow.effect, FlagEffect::Undefined);
    assert_eq!(overflow.condition.as_deref(), Some("count > 1"));

    assert_eq!(flag(by_one, "AF").effect, FlagEffect::Undefined);
}

#[test]
fn f05_arithmetic_and_logical_shifts_differ() {
    let shr = form_named(instruction("SHR"), "SHR reg, 1");
    assert_eq!(flag(shr, "SF").effect, FlagEffect::Cleared, "SHR always clears SF");

    let sar = form_named(instruction("SAR"), "SAR reg, 1");
    assert_eq!(
        flag(sar, "SF").effect,
        FlagEffect::Modified,
        "SAR preserves the sign in SF"
    );
    assert_eq!(
        flag(sar, "OF").effect,
        FlagEffect::Cleared,
        "SAR clears OF for a count of 1"
    );
}

#[test]
fn f05_rotations_preserve_the_status_flags() {
    for mnemonic in ["ROL", "ROR", "RCL", "RCR"] {
        let flags = instruction(mnemonic).flag_summary;
        for (name, effect) in [("SF", flags.s), ("ZF", flags.z), ("AF", flags.a), ("PF", flags.p)] {
            assert_eq!(effect, FlagEffect::Unaffected, "{mnemonic} must not affect {name}");
        }
        assert_eq!(flags.c, FlagEffect::Modified, "{mnemonic} affects CF");
        assert_eq!(flags.o, FlagEffect::Modified, "{mnemonic} affects OF");
    }
}

#[test]
fn f05_cpu_requirements() {
    let immediate = form_named(instruction("SHL"), "SHL reg, imm8");
    assert_eq!(
        immediate.requirement.min_generation,
        CpuGeneration::I80186,
        "an immediate count needs an 80186"
    );
    assert_eq!(instruction("SHLD").min_cpu_gen, CpuGeneration::I80386);
    assert_eq!(instruction("SHRD").min_cpu_gen, CpuGeneration::I80386);
}

#[test]
fn f05_every_instruction_has_pitfalls_and_a_verified_example() {
    for mnemonic in ["SHL", "SHR", "SAR", "ROL", "ROR", "RCL", "RCR", "SHLD", "SHRD"] {
        let entry = instruction(mnemonic);
        assert!(!entry.pitfalls.is_empty(), "{mnemonic} must have pedagogical pitfalls");
        assert!(
            entry.example.contains("ASSEMBLED"),
            "the example of {mnemonic} must carry the ASSEMBLED marker"
        );
        assert!(!entry.sources.is_empty(), "{mnemonic} must cite authoritative sources");
    }
}

// --- FamilyF15X87Test (AA-P5-03) ---

#[test]
fn no_x87_instruction_declares_the_8086_as_its_minimum_cpu() {
    let family: Vec<_> = corpus()
        .instructions()
        .iter()
        .filter(|e| e.family.eq_ignore_ascii_case("F-15"))
        .collect();
    assert!(!family.is_empty(), "family F-15 must contain the x87 instructions");
    for entry in family {
        assert_ne!(
            entry.min_cpu_gen.display_name(),
            "8086",
            "{}: the coprocessor was the 8087",
            entry.mnemonic
        );
        for form in &entry.forms {
            assert_ne!(
                form.requirement.min_generation,
                CpuGeneration::I8086,
                "form {}",
                form.id
            );
        }
    }
}

/// Acceptance case 11: FSQRT is unavailable in emu8086, with the exact reason and the alternatives.
#[test]
fn acceptance_case_11_fsqrt_is_unavailable_in_emu8086() {
    let fsqrt = instruction("FSQRT");
    assert_eq!(fsqrt.family, "F-15");
    assert_eq!(fsqrt.min_cpu_gen.display_name(), "8087");

    let spanish = fsqrt.description_es.to_lowercase();
    let english = fsqrt.description_en.to_lowercase();
    assert!(contains_all(&spanish, &["emu8086", "8087", "opcode"]));
    assert!(
        contains_any(&spanish, &["dosbox", "nativos"]),
        "the Spanish text must give alternatives"
    );
    assert!(contains_all(&english, &["emu8086", "8087", "opcode"]));
    assert!(
        contains_any(&english, &["dosbox", "native"]),
        "the English text must give alternatives"
    );

    let form = fsqrt.forms.first().expect("FSQRT has a form");
    assert!(form.requirement.features.contains(&Feature::X87));
    let emu8086 = form
        .availability
        .iter()
        .find(|a| a.backend.eq_ignore_ascii_case("emu8086"))
        .expect("FSQRT must declare its availability in emu8086");
    assert_eq!(emu8086.status, Availability::Unavailable);
    let reason = emu8086.reason.as_deref().expect("a reason");
    assert!(contains_any(reason, &["8087", "coprocessor"]), "{reason}");
}

#[test]
fn fstsw_ax_bridges_to_the_cpu_flags() {
    let fstsw = instruction("FSTSW");
    assert_eq!(fstsw.family, "F-15");
    assert!(contains_all(&fstsw.example.to_lowercase(), &["fstsw ax", "sahf"]));
    assert!(contains_all(&fstsw.description_es, &["SAHF", "salto condicional"]));
    assert!(contains_all(&fstsw.description_en, &["SAHF", "conditional jump"]));
}

#[test]
fn the_core_x87_instructions_are_sourced() {
    for mnemonic in [
        "FLD", "FST", "FSTP", "FADD", "FSUB", "FMUL", "FDIV", "FCOM", "FTST", "FXCH",
    ] {
        let entry = instruction(mnemonic);
        assert_eq!(entry.family, "F-15", "{mnemonic}");
        assert!(!entry.sources.is_empty(), "{mnemonic}");
    }
}

// --- IndependentOracleSemanticsTest (AA-P5-04, acceptance case 6) ---
//
// The oracle is arithmetic written here from the SDM definitions; it owes nothing to any emulator.

#[derive(Debug, Clone, Copy)]
struct Flags {
    cf: bool,
    of: bool,
    zf: bool,
    sf: bool,
}

fn flags_of(result: u32, cf: bool, of: bool) -> (u32, Flags) {
    (
        result,
        Flags {
            cf,
            of,
            zf: result == 0,
            sf: result & 0x80 != 0,
        },
    )
}

fn oracle_add8(a: u32, b: u32) -> (u32, Flags) {
    let result = (a + b) & 0xFF;
    flags_of(result, a + b > 0xFF, (a ^ result) & (b ^ result) & 0x80 != 0)
}

fn oracle_sub8(a: u32, b: u32) -> (u32, Flags) {
    let result = a.wrapping_sub(b) & 0xFF;
    flags_of(result, a < b, (a ^ b) & (a ^ result) & 0x80 != 0)
}

fn oracle_inc8(a: u32, initial_cf: bool) -> (u32, Flags) {
    flags_of((a + 1) & 0xFF, initial_cf, a == 0x7F)
}

fn oracle_dec8(a: u32, initial_cf: bool) -> (u32, Flags) {
    flags_of(a.wrapping_sub(1) & 0xFF, initial_cf, a == 0x80)
}

fn oracle_and8(a: u32, b: u32) -> (u32, Flags) {
    flags_of(a & b & 0xFF, false, false)
}

#[test]
fn case_6_1_cf_and_of_differ_with_the_same_operation() {
    let (value, flags) = oracle_add8(0xFF, 0x01);
    assert_eq!(value, 0x00);
    assert!(flags.cf, "CF must be 1 on unsigned overflow (255 + 1)");
    assert!(!flags.of, "OF must be 0 on signed addition (-1 + 1 = 0)");
    assert!(flags.zf);

    let (value, flags) = oracle_add8(0x7F, 0x01);
    assert_eq!(value, 0x80);
    assert!(!flags.cf, "CF must be 0 (127 + 1 < 256)");
    assert!(flags.of, "OF must be 1 on signed overflow (+127 + 1 = -128)");
    assert!(flags.sf);
}

#[test]
fn case_6_2_inc_and_dec_preserve_the_carry_flag() {
    let (value, flags) = oracle_inc8(0xFF, true);
    assert_eq!(value, 0x00);
    assert!(flags.cf && flags.zf && !flags.of, "{flags:?}");

    let (value, flags) = oracle_dec8(0x00, true);
    assert_eq!(value, 0xFF);
    assert!(flags.cf && !flags.zf && flags.sf && !flags.of, "{flags:?}");
}

#[test]
fn case_6_3_shift_effects_depend_on_the_count() {
    let shl = instruction("SHL");
    assert_eq!(
        shl.flag_summary.o,
        FlagEffect::Modified,
        "SHL modifies OF conditionally"
    );
    assert!(
        shl.pitfalls
            .iter()
            .any(|pitfall| contains_all(pitfall, &["OF", "indefinida"])),
        "the pitfalls of SHL must explain that OF is undefined for a count above 1"
    );
    let declares_undefined_of = shl
        .forms
        .iter()
        .flat_map(|form| &form.flags)
        .any(|spec| spec.flag_id == "OF" && spec.effect == FlagEffect::Undefined);
    assert!(
        declares_undefined_of,
        "a form of SHL must declare OF as undefined for a count above 1"
    );
}

#[test]
fn case_6_4_logic_instructions_clear_carry_and_overflow() {
    let (value, flags) = oracle_and8(0xFF, 0x0F);
    assert_eq!(value, 0x0F);
    assert!(!flags.cf && !flags.of && !flags.zf && !flags.sf, "{flags:?}");
}

#[test]
fn signed_and_unsigned_comparison_read_different_flags() {
    let (value, flags) = oracle_sub8(0xFF, 0x01);
    assert_eq!(value, 0xFE);
    assert!(!flags.cf, "unsigned: 255 > 1");
    assert!(!flags.zf);
    assert!(flags.sf, "signed: -1 - 1 = -2");
    assert!(!flags.of);
    assert_ne!(flags.sf, flags.of, "SF != OF is signed less-than: JL is taken");
}

// --- InstructionFormSemanticsTest ---

#[test]
fn imul_has_thirteen_forms_in_three_groups() {
    let forms = &instruction("IMUL").forms;
    assert_eq!(
        forms.len(),
        13,
        "IMUL must declare exactly 13 forms according to the Intel SDM"
    );

    assert_eq!(forms[0].operands.len(), 1);
    assert_eq!(forms[0].requirement.min_generation, CpuGeneration::I8086);
    assert!(
        !forms[0].implicit_operands.is_empty(),
        "one-operand IMUL has implicit operands (AL -> AX)"
    );
    assert_eq!(forms[2].requirement.min_generation, CpuGeneration::I80386);
    assert_eq!(forms[3].requirement.min_generation, CpuGeneration::X86_64);

    assert_eq!(forms[4].operands.len(), 2);
    assert_eq!(forms[4].requirement.min_generation, CpuGeneration::I80386);
    assert_eq!(forms[7].operands.len(), 3);
    assert_eq!(forms[7].requirement.min_generation, CpuGeneration::I80186);
}

#[test]
fn implicit_operands_are_declared() {
    let mul_byte = implicit_registers(&instruction("MUL").forms[0]);
    assert!(
        mul_byte.contains(&"x86.reg.al") && mul_byte.contains(&"x86.reg.ax"),
        "{mul_byte:?}"
    );

    let div_word = implicit_registers(&instruction("DIV").forms[1]);
    assert!(
        div_word.contains(&"x86.reg.dx") && div_word.contains(&"x86.reg.ax"),
        "{div_word:?}"
    );

    let xlat = &instruction("XLAT").forms[0];
    assert_eq!(xlat.implicit_operands.len(), 3);
    assert!(implicit_registers(xlat).contains(&"x86.reg.bx"));

    let movsb = &instruction("MOVSB").forms[0];
    assert_eq!(movsb.implicit_operands.len(), 2);
    let registers = implicit_registers(movsb);
    assert!(
        registers.contains(&"x86.reg.si") && registers.contains(&"x86.reg.di"),
        "{registers:?}"
    );
}

#[test]
fn homonyms_are_declared() {
    for (mnemonic, homonym) in [("MOVSD", "x86.instr.movsd.sse2"), ("CMPSD", "x86.instr.cmpsd.sse2")] {
        let homonyms = &instruction(mnemonic).homonyms;
        assert!(homonyms.iter().any(|h| h == homonym), "{mnemonic}: {homonyms:?}");
    }
}

#[test]
fn conditional_flag_specifications_are_read() {
    let forms = &instruction("SHL").forms;
    let first = flag(&forms[0], "OF");
    assert_eq!(
        (first.effect, first.condition.as_deref()),
        (FlagEffect::Modified, Some("count == 1"))
    );
    let second = flag(&forms[1], "OF");
    assert_eq!(
        (second.effect, second.condition.as_deref()),
        (FlagEffect::Undefined, Some("count > 1"))
    );
}

#[test]
fn x87_instructions_declare_their_other_state() {
    let cases = [
        ("FLD", "x87.status.TOP"),
        ("FSQRT", "x87.status.C1"),
        ("FCOM", "x87.status.C0"),
        ("FSTSW", "x87.status"),
    ];
    for (mnemonic, state) in cases {
        let other_state = &instruction(mnemonic).forms[0].other_state;
        assert!(other_state.iter().any(|s| s == state), "{mnemonic}: {other_state:?}");
    }
}

// --- SimdAndSystemInstructionsTest (AA-P5-05 and AA-P5-06) ---

#[test]
fn mmx_instructions_are_present() {
    for mnemonic in ["MOVD", "MOVQ", "PADDB", "PADDW", "PADDD", "EMMS"] {
        let entry = instruction(mnemonic);
        assert_eq!(entry.family, "F-18", "{mnemonic}");
        assert!(
            !entry.description_es.trim().is_empty() && !entry.description_en.trim().is_empty(),
            "{mnemonic}"
        );
    }
    let emms = instruction("EMMS").description_es.to_lowercase();
    assert!(
        contains_any(&emms, &["x87", "fpu"]),
        "EMMS must explain that it restores the x87 tag word"
    );
}

#[test]
fn sse_and_sse2_instructions_are_present() {
    let sse = [
        "MOVAPS", "MOVUPS", "ADDPS", "SUBPS", "MULPS", "DIVPS", "SQRTPS", "MAXPS", "MINPS", "RCPPS", "RSQRTPS",
    ];
    for mnemonic in sse {
        let entry = instruction(mnemonic);
        assert_eq!(entry.family, "F-18", "{mnemonic}");
        assert!(
            contains_any(&entry.description_es, &["128", "XMM", "SSE"]),
            "{mnemonic}"
        );
    }
    for mnemonic in ["MOVAPD", "MOVUPD", "ADDPD", "SUBPD", "MULPD", "DIVPD", "PADDQ", "PSUBQ"] {
        assert_eq!(instruction(mnemonic).family, "F-18", "{mnemonic}");
    }
}

#[test]
fn later_simd_extensions_are_outlined() {
    let later = [
        "ADDSUBPS",
        "HADDPS",
        "PSHUFB",
        "DPPS",
        "ROUNDPS",
        "PCMPESTRI",
        "CRC32",
        "VADDPS",
        "VMULPS",
        "VMOVUPS",
        "VZEROUPPER",
        "VPADDD",
    ];
    for mnemonic in later {
        assert_eq!(instruction(mnemonic).family, "F-18", "{mnemonic}");
    }
    let vaddps = instruction("VADDPS");
    assert!(contains_any(&vaddps.description_es, &["VEX", "YMM", "3 operandos"]));
    assert!(contains_any(&vaddps.description_en, &["VEX", "YMM", "3-operand"]));
    assert!(contains_any(
        &instruction("VZEROUPPER").description_es,
        &["AVX", "SSE", "YMM"]
    ));
}

#[test]
fn undocumented_instructions_are_marked_and_sourced() {
    for (mnemonic, opcode) in [("SALC", "opcode-D6"), ("ICEBP", "opcode-F1")] {
        let entry = instruction(mnemonic);
        assert_eq!(entry.family, "F-16", "{mnemonic}");
        assert_eq!(entry.pedagogical_level, PedagogicalLevel::Advanced, "{mnemonic}");
        assert!(
            entry
                .sources
                .iter()
                .any(|s| s.contains("intel-sdm") || s.contains(opcode)),
            "{mnemonic}"
        );
        assert!(entry.sources.iter().any(|s| s.contains("undocumented")), "{mnemonic}");
        let spanish = entry.description_es.to_lowercase();
        assert!(
            contains_any(&spanish, &["no documentada", "indocumentada"]),
            "{mnemonic}"
        );
    }
    assert!(
        instruction("SALC")
            .description_en
            .to_lowercase()
            .contains("undocumented")
    );
}

#[test]
fn system_opcodes_are_in_family_f16() {
    let system = [
        "LGDT", "LIDT", "LLDT", "LTR", "SGDT", "SIDT", "SLDT", "STR", "INVD", "WBINVD", "INVLPG", "SYSENTER",
        "SYSEXIT", "SYSCALL", "SYSRET", "RDTSCP",
    ];
    for mnemonic in system {
        assert_eq!(instruction(mnemonic).family, "F-16", "{mnemonic}");
    }
    assert_eq!(instruction("CPUID").family, "F-14");
    assert_eq!(instruction("RDTSC").family, "F-14");
}

#[test]
fn movabs_is_cataloged_as_gnu_as_syntax() {
    let movabs = instruction("MOVABS");
    for description in [&movabs.description_es, &movabs.description_en] {
        assert!(contains_any(description, &["GNU as", "GAS", "AT&T"]), "{description}");
    }
}
