//! Ports `BlockGFundamentalsAndEnvironmentTest`, `ComparativePairsTest`, `ProcedureAndMemoryConceptsTest`,
//! `InterruptServicesTest`, `RegisterCatalogTest` and `RegisterFamilyTest`.

use idearm_language::knowledge::{
    Availability, BackendAvailability, CpuGeneration, Privilege, RegisterGroup, ServiceEntry, VectorStatus,
    render_register_hierarchy, render_segmentation_20_bit, render_stack_frame,
};
use idearm_language::lexer;

use super::{concept, contains_all, contains_any, corpus};

fn relates(id: &str, instructions: &[&str]) -> bool {
    let related = &concept(id).related_instructions;
    instructions
        .iter()
        .all(|instruction| related.iter().any(|r| r == instruction))
}

// --- BlockGFundamentalsAndEnvironmentTest (AA-P6-02, AA-P6-03, AA-P6-04) ---

#[test]
fn block_g_fundamentals_link_to_instructions() {
    let fundamentals = [
        "concept.fund.binary_numbers",
        "concept.fund.twos_complement",
        "concept.fund.carry_vs_overflow",
        "concept.fund.ascii_encoding",
        "concept.fund.boolean_logic_masks",
    ];
    for id in fundamentals {
        let c = concept(id);
        assert_eq!(c.category, "FUNDAMENTALS", "{id}");
        for text in [&c.title_es, &c.title_en, &c.content_es, &c.content_en] {
            assert!(!text.trim().is_empty(), "{id} has a blank title or content");
        }
        assert!(
            !c.related_instructions.is_empty(),
            "{id} must link to related instructions"
        );
        assert!(!c.sources.is_empty(), "{id} must cite sources");
    }
    assert!(contains_all(
        &concept("concept.fund.carry_vs_overflow").content_es,
        &["CF", "OF"]
    ));
    assert!(relates("concept.fund.carry_vs_overflow", &["ADD", "SUB"]));
}

#[test]
fn environment_apis_are_explained() {
    let win = concept("concept.env.win32_api");
    assert_eq!(win.category, "ENVIRONMENT");
    assert!(contains_any(&win.content_es, &["kernel32", "ExitProcess"]));
    assert!(
        win.content_es.contains("stdcall"),
        "the Win32 API concept must explain stdcall"
    );

    let linux = concept("concept.env.linux_syscalls");
    assert_eq!(linux.category, "ENVIRONMENT");
    assert!(contains_any(&linux.content_es, &["SYSCALL", "RAX"]));
    assert!(
        linux.content_es.contains("R10"),
        "the R10 argument convention must be mentioned"
    );
    assert!(relates("concept.env.linux_syscalls", &["SYSCALL"]));
}

/// Acceptance case 12: Irvine32 is a third-party dependency that IDEARM does not distribute.
#[test]
fn acceptance_case_12_irvine32_is_third_party() {
    let irvine = concept("concept.env.third_party_libraries");
    let spanish = irvine.content_es.to_lowercase();
    let english = irvine.content_en.to_lowercase();
    assert!(contains_all(&spanish, &["irvine32", "kip irvine"]));
    assert!(contains_any(&spanish, &["no distribuye", "no incluye"]));
    assert!(contains_any(&english, &["does not distribute", "not distributed"]));
    assert!(
        contains_any(&spanish, &["rutas de inclusión", "include"]),
        "it must say how to set the include paths"
    );
}

#[test]
fn pedagogical_diagrams() {
    let rax = render_register_hierarchy("RAX");
    assert!(
        contains_all(&rax, &["RAX (64 bits", "EAX (32 bits", "AX (16 bits)", "AH", "AL"]),
        "{rax}"
    );
    assert!(
        contains_any(&rax, &["CERO", "cero"]),
        "the rules must explain the zero extension of EAX writes"
    );
    // Not asserted in Java: another family is selected by any of its members.
    assert!(render_register_hierarchy("ecx").contains("RCX (64 bits"));

    let stack_32 = render_stack_frame(true);
    assert!(contains_all(&stack_32, &["[EBP + 8]", "[EBP + 12]"]));
    assert!(contains_any(&stack_32, &["EIP", "Retorno"]));
    assert!(contains_any(&stack_32, &["[EBP - 4]", "Local"]));

    let stack_16 = render_stack_frame(false);
    assert!(contains_all(&stack_16, &["[BP + 4]", "[BP + 6]"]));

    let segmentation = render_segmentation_20_bit(0x1234, 0x0100);
    assert!(
        contains_all(&segmentation, &["1234h:0100h", "12340h", "12440h"]),
        "{segmentation}"
    );
    assert!(contains_any(&segmentation, &["1 MB", "00000h a FFFFFh"]));
}

// --- ComparativePairsTest (AA-P5-02, acceptance case 5) ---

#[test]
fn mov_vs_lea() {
    let c = concept("concept.pair.mov_vs_lea");
    assert!(relates("concept.pair.mov_vs_lea", &["MOV", "LEA"]));
    assert!(contains_all(
        &c.content_es,
        &["Desreferencia memoria", "Load Effective Address"]
    ));
    assert!(contains_all(
        &c.content_en,
        &["Dereferences memory", "Load Effective Address"]
    ));
    assert!(contains_any(&c.content_es, &["sin acceder a la memoria", "sin tocar"]));
    assert!(c.content_en.contains("without performing any memory read"));
}

#[test]
fn cmp_vs_test() {
    let c = concept("concept.pair.cmp_vs_test");
    assert!(relates("concept.pair.cmp_vs_test", &["CMP", "TEST"]));
    assert!(contains_all(
        &c.content_es,
        &["resta implícita", "conjunción lógica", "CF = 0", "OF = 0"]
    ));
    assert!(contains_all(
        &c.content_en,
        &["implicit subtraction", "implicit bitwise logical", "CF = 0", "OF = 0"]
    ));
}

#[test]
fn mul_vs_imul() {
    let c = concept("concept.pair.mul_vs_imul");
    assert!(relates("concept.pair.mul_vs_imul", &["MUL", "IMUL"]));
    assert!(contains_all(
        &c.content_es,
        &["sin signo", "con signo", "1, 2 y 3 operandos"]
    ));
    assert!(contains_all(
        &c.content_en,
        &["Unsigned", "Signed", "1, 2, and 3-operand forms"]
    ));
}

#[test]
fn div_vs_idiv() {
    let c = concept("concept.pair.div_vs_idiv");
    assert!(relates("concept.pair.div_vs_idiv", &["DIV", "IDIV", "CBW", "CWD"]));
    assert!(contains_all(&c.content_es, &["CBW", "CWD", "CDQ", "#DE"]));
    assert!(contains_all(&c.content_en, &["CBW", "CWD", "CDQ", "#DE"]));
    assert!(contains_any(&c.content_es, &["divisor es cero", "interrupción 0"]));
    assert!(contains_any(&c.content_en, &["divisor is zero", "Interrupt 0"]));
}

// --- ProcedureAndMemoryConceptsTest (AA-P4-04 and AA-P4-05) ---

/// Acceptance case 7: the mechanics of a stack frame, and that cleaning it up is a convention.
#[test]
fn stack_frame_concept() {
    let c = concept("concept.proc.stack_frame");
    assert_eq!(c.category, "PROCEDURES");
    assert!(!c.sources.is_empty());
    let expected = [
        "MOV BP, SP",
        "[bp+0]",
        "[bp+2]",
        "[bp+4]",
        "[bp+6]",
        "RET",
        "ENTER",
        "emu8086",
    ];
    assert!(contains_all(&c.content_es, &expected));
    assert!(contains_all(&c.content_es.to_lowercase(), &["convención", "recursión"]));
}

#[test]
fn calling_conventions_concept() {
    let content = &concept("concept.proc.calling_conventions").content_es;
    let expected = [
        "cdecl",
        "Pascal",
        "DS:DX",
        "stdcall",
        "RCX",
        "RDX",
        "R8",
        "R9",
        "32 bytes",
        "16 bytes",
        "RDI",
        "RSI",
        "128 bytes",
        "SYSCALL",
    ];
    assert!(contains_all(content, &expected));
    assert!(content.to_lowercase().contains("sombra") || content.contains("Shadow Space"));
    assert!(content.to_lowercase().contains("roja") || content.contains("Red Zone"));
}

#[test]
fn segmentation_concept_refutes_the_four_segment_myth() {
    let c = concept("concept.mem.segmentation");
    assert_eq!(c.category, "MEMORY");
    let spanish = c.content_es.to_lowercase();
    assert!(contains_any(
        &spanish,
        &[
            "no está limitado a cuatro segmentos",
            "no esta limitado a cuatro segmentos"
        ]
    ));
    assert!(c.content_en.to_lowercase().contains("not limited to four segments"));
    assert!(c.content_es.contains("16"));
    assert!(spanish.contains("desplazamiento") || c.content_es.contains("Offset"));
}

#[test]
fn segments_directives_and_sections_are_told_apart() {
    let c = concept("concept.mem.segments_vs_sections");
    let spanish = c.content_es.to_lowercase();
    let expected = [
        "segmentos hardware",
        "directivas de ensamblador",
        "secciones de objeto",
        "com no es un ejecutable",
    ];
    assert!(contains_all(&spanish, &expected));
    assert!(contains_all(&c.content_es, &[".asm", ".obj", "PE", "ELF"]));
}

// --- InterruptServicesTest (AA-P3-03) ---

fn service(vector: &str, selector: &str) -> &'static ServiceEntry {
    corpus()
        .find_service_by_selector(vector, selector)
        .unwrap_or_else(|| panic!("INT {vector} with {selector} must be present"))
}

fn emu8086(service: &ServiceEntry) -> &BackendAvailability {
    service
        .availability
        .iter()
        .find(|a| a.backend.eq_ignore_ascii_case("emu8086"))
        .unwrap_or_else(|| panic!("{} must document its availability in emu8086", service.id))
}

/// Acceptance case 4: INT 21h with AH=09h and with AH=0Ah are distinct services with accurate contracts.
#[test]
fn acceptance_case_4_int_21h_services() {
    let print = service("21h", "09h");
    assert_eq!(print.id, "dos.int21.09h");
    assert_eq!(print.vector, "21h");
    assert_eq!(print.selector.value, "09h");
    assert!(
        print.summary_es.contains('$') || print.description_es.contains('$'),
        "the '$' terminator"
    );
    assert!(
        print
            .inputs
            .iter()
            .any(|input| input.register.eq_ignore_ascii_case("DS:DX"))
    );

    let input = service("21h", "0Ah");
    assert_eq!(input.id, "dos.int21.0ah");
    assert_eq!(input.vector, "21h");
    assert_eq!(input.selector.value, "0Ah");
    let offsets: Vec<i32> = input.buffer_format.iter().take(3).map(|field| field.offset).collect();
    assert_eq!(
        offsets,
        vec![0, 1, 2],
        "the buffer layout must define offsets 0, 1 and 2"
    );
    assert!(
        emu8086(input).caveat.is_some(),
        "emu8086 handles the buffer length in its own way"
    );
}

#[test]
fn bios_int_10h_services() {
    for selector in ["00h", "02h", "0Eh", "13h"] {
        service("10h", selector);
    }
    let write_string = emu8086(service("10h", "13h"));
    assert_eq!(write_string.status, Availability::Available);
    assert_eq!(write_string.caveat, None);
}

#[test]
fn bios_int_16h_services() {
    for selector in ["00h", "01h", "02h"] {
        service("16h", selector);
    }
}

#[test]
fn cpu_exceptions() {
    for id in ["cpu.exc.00h", "cpu.exc.03h", "cpu.exc.0dh", "cpu.exc.0eh"] {
        let exception = corpus().find_service(id).unwrap_or_else(|| panic!("{id} must exist"));
        assert_eq!(exception.vector_status, VectorStatus::ArchitecturalCpu, "{id}");
    }
}

#[test]
fn the_vector_index_has_256_classified_slots() {
    assert_eq!(corpus().vector_index().len(), 256, "all vector slots 00h-FFh");
    for number in 0..256 {
        let entry = corpus()
            .find_vector(number)
            .unwrap_or_else(|| panic!("vector {number} must be present"));
        assert_eq!(entry.vector_number, number);
        assert!(
            !entry.title_en.trim().is_empty() && !entry.title_es.trim().is_empty(),
            "vector {number}"
        );
        let expected = match number {
            0x00..=0x04 => Some(VectorStatus::ArchitecturalCpu),
            0x08..=0x1F => Some(VectorStatus::BiosStandard),
            0x20..=0x28 => Some(VectorStatus::DosKernel),
            _ => None,
        };
        if let Some(expected) = expected {
            assert_eq!(entry.status, expected, "vector {number}");
        }
    }
    // Not asserted in Java: the lookup by hexadecimal name.
    assert_eq!(
        corpus().find_vector_by_hex("21H").map(|entry| entry.vector_number),
        Some(0x21)
    );
}

// --- RegisterCatalogTest ---

#[test]
fn every_lexer_register_exists_in_the_corpus() {
    assert!(!corpus().register_names().is_empty());
    for register in lexer::REGISTERS {
        assert!(
            corpus().find_register(register).is_some(),
            "register {register} of the lexer must be in the corpus"
        );
    }
}

#[test]
fn registers_define_views_and_parents() {
    let rax = corpus().find_register("RAX").expect("RAX");
    assert_eq!(rax.size_bits, 64);
    assert_eq!(rax.group, RegisterGroup::General);
    for view in ["EAX", "AX", "AL", "AH"] {
        assert!(rax.views.iter().any(|v| v.name == view), "{view} is a view of RAX");
    }
    assert_eq!(
        corpus().find_register("EAX").expect("EAX").parent_id.as_deref(),
        Some("x86.reg.rax")
    );

    for name in ["FS", "GS"] {
        let segment = corpus().find_register(name).expect(name);
        assert_eq!(segment.group, RegisterGroup::Segment);
        assert_eq!(segment.requirement.min_generation, CpuGeneration::I80386);
    }
}

#[test]
fn x87_simd_and_system_registers_are_present() {
    assert_eq!(
        corpus().find_register("ST0").expect("ST0").group,
        RegisterGroup::X87Simd
    );
    let xmm0 = corpus().find_register("XMM0").expect("XMM0");
    assert_eq!(xmm0.group, RegisterGroup::X87Simd);
    assert_eq!(xmm0.size_bits, 128);

    let cr0 = corpus().find_register("CR0").expect("CR0");
    assert_eq!(cr0.group, RegisterGroup::System);
    assert_eq!(cr0.requirement.privilege, Privilege::Cpl0);
}

// --- RegisterFamilyTest ---

fn family_names(register: &str) -> Vec<String> {
    corpus()
        .register_family(register)
        .into_iter()
        .map(|view| view.name)
        .collect()
}

#[test]
fn the_family_is_the_same_whichever_width_is_asked_for() {
    for member in ["AX", "EAX", "RAX", "AL"] {
        assert_eq!(
            family_names(member),
            ["RAX", "EAX", "AX", "AH", "AL"],
            "asked from {member}"
        );
    }
}

#[test]
fn the_family_is_ordered_widest_first_and_carries_every_width() {
    let family = corpus().register_family("AX");
    assert_eq!(family[0].size_bits, 64);
    assert!(
        family.windows(2).all(|pair| pair[1].size_bits <= pair[0].size_bits),
        "{family:?}"
    );
    for width in [32, 16, 8] {
        assert!(
            family.iter().any(|view| view.size_bits == width),
            "a {width}-bit view is missing"
        );
    }
    let first_byte = family.iter().find(|view| view.size_bits == 8).expect("a byte view");
    assert_eq!(first_byte.offset_bits, 8, "the high byte comes before the low one");
}

#[test]
fn the_high_byte_keeps_its_bit_offset() {
    let family = corpus().register_family("AX");
    let offset = |name: &str| family.iter().find(|view| view.name == name).expect(name).offset_bits;
    assert_eq!(offset("AH"), 8);
    assert_eq!(offset("AL"), 0);
}

#[test]
fn the_new_registers_of_64_bit_mode_also_have_their_four_widths() {
    assert_eq!(family_names("R8D"), ["R8", "R8D", "R8W", "R8B"]);
    assert_eq!(family_names("SI"), ["RSI", "ESI", "SI", "SIL"]);
}

#[test]
fn the_flags_register_reports_its_three_widths() {
    assert_eq!(family_names("FLAGS"), ["RFLAGS", "EFLAGS", "FLAGS"]);
}

#[test]
fn a_register_with_no_wider_container_is_a_family_of_one() {
    assert_eq!(family_names("DS"), ["DS"]);
    assert_eq!(family_names("CS"), ["CS"]);
}

#[test]
fn an_unknown_register_has_no_family() {
    assert!(corpus().register_family("NOPE").is_empty());
    assert!(corpus().register_family("").is_empty());
}

#[test]
fn the_widest_of_any_member_is_the_same_register() {
    let from_al = corpus().widest_of(corpus().find_register("AL").expect("AL"));
    let from_rax = corpus().widest_of(corpus().find_register("RAX").expect("RAX"));
    assert!(std::ptr::eq(from_al, from_rax));
    assert_eq!(from_al.name, "RAX");
}
