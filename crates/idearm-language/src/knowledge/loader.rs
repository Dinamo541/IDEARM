//! Builds the corpus from the JSON files embedded in this crate.
//!
//! The files are read leniently, field by field, because the corpus is written by hand: a missing field takes a
//! documented default and an instruction form inherits what it does not state from its instruction.

use std::collections::HashMap;
use std::fmt;

use serde_json::{Map, Value};

use super::corpus::Corpus;
use super::types::*;
use crate::catalog::{FlagEffect, FlagSummary, InstructionCategory};

type Object = Map<String, Value>;

/// An embedded corpus file that cannot be used.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CorpusError {
    /// The path of the file inside the corpus, such as `semantic/registers/registers.json`.
    pub resource: String,
    pub message: String,
}

impl fmt::Display for CorpusError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "corpus file {}: {}", self.resource, self.message)
    }
}

impl std::error::Error for CorpusError {}

macro_rules! resource {
    ($path:literal) => {
        ($path, include_str!(concat!("../../resources/knowledge/", $path)))
    };
}

/// A corpus file: its path inside the corpus and its content.
type Resource = (&'static str, &'static str);

const MANIFEST: Resource = resource!("corpus.json");
const TEXT_EN: Resource = resource!("text/en/instructions.json");
const TEXT_ES: Resource = resource!("text/es/instructions.json");
const TRANSLATIONS: Resource = resource!("text/translations.json");
const CONCEPTS: Resource = resource!("semantic/concepts/concepts.json");
const LEARNING_PATHS: Resource = resource!("semantic/learning-paths/paths.json");
const VECTOR_INDEX: Resource = resource!("semantic/services/vectors-index.json");
const REGISTERS: &[Resource] = &[resource!("semantic/registers/registers.json")];

/// The instruction files the manifest may name.
const INSTRUCTIONS: &[Resource] = &[
    resource!("semantic/instructions/fF01.json"),
    resource!("semantic/instructions/fF02.json"),
    resource!("semantic/instructions/fF03.json"),
    resource!("semantic/instructions/fF04.json"),
    resource!("semantic/instructions/fF05.json"),
    resource!("semantic/instructions/fF06.json"),
    resource!("semantic/instructions/fF07.json"),
    resource!("semantic/instructions/fF08.json"),
    resource!("semantic/instructions/fF09.json"),
    resource!("semantic/instructions/fF10.json"),
    resource!("semantic/instructions/fF11.json"),
    resource!("semantic/instructions/fF12.json"),
    resource!("semantic/instructions/fF13.json"),
    resource!("semantic/instructions/fF14.json"),
    resource!("semantic/instructions/fF15.json"),
    resource!("semantic/instructions/fF16.json"),
    resource!("semantic/instructions/fF17.json"),
    resource!("semantic/instructions/fF18.json"),
];

const SYNTAX: &[Resource] = &[
    resource!("semantic/syntax/common.json"),
    resource!("semantic/syntax/masm.json"),
    resource!("semantic/syntax/tasm.json"),
    resource!("semantic/syntax/nasm.json"),
];

const SERVICES: &[Resource] = &[
    resource!("semantic/services/dos-int21.json"),
    resource!("semantic/services/bios-int10.json"),
    resource!("semantic/services/bios-int16.json"),
    resource!("semantic/services/cpu-exceptions.json"),
];

/// Every embedded corpus file as (path, content), for checks that walk the raw data.
pub fn embedded_resources() -> Vec<Resource> {
    let mut all = vec![
        MANIFEST,
        TEXT_EN,
        TEXT_ES,
        TRANSLATIONS,
        CONCEPTS,
        LEARNING_PATHS,
        VECTOR_INDEX,
    ];
    for group in [REGISTERS, INSTRUCTIONS, SYNTAX, SERVICES] {
        all.extend_from_slice(group);
    }
    all
}

pub(super) fn load() -> Result<Corpus, CorpusError> {
    let mut corpus = Corpus::default();

    let text_en = text_map(TEXT_EN)?;
    let text_es = text_map(TEXT_ES)?;
    for (source, pair) in parse_object(TRANSLATIONS)? {
        if let Value::Object(pair) = pair {
            corpus.add_translation(&source, string(&pair, "en", ""), string(&pair, "es", ""));
        }
    }

    let manifest = parse_object(MANIFEST)?;
    if let Some(recognized) = object(&manifest, "recognizedByAssembler") {
        for (dialect, mnemonics) in recognized {
            let dialect = Dialect::parse(dialect);
            for mnemonic in mnemonics.as_array().into_iter().flatten().filter_map(text) {
                corpus.add_recognized_assembler_mnemonic(dialect, &mnemonic);
            }
        }
    }
    for file in strings(&manifest, "files") {
        let resource = INSTRUCTIONS
            .iter()
            .find(|(path, _)| *path == file)
            .ok_or_else(|| CorpusError {
                resource: file.clone(),
                message: "named by the manifest but not embedded in the crate".to_owned(),
            })?;
        for entry in parse_entries(*resource)? {
            let entry = instruction_entry(&entry, &text_en, &text_es).map_err(|message| error(*resource, message))?;
            corpus.add_instruction(entry);
        }
    }

    for resource in REGISTERS {
        for entry in parse_entries(*resource)? {
            corpus.add_register(register_entry(&entry));
        }
    }
    for resource in SYNTAX {
        for entry in parse_entries(*resource)? {
            corpus.add_syntax_item(syntax_item(&entry));
        }
    }
    for resource in SERVICES {
        for entry in parse_entries(*resource)? {
            corpus.add_service(service_entry(&entry));
        }
    }
    for entry in parse_entries(VECTOR_INDEX)? {
        corpus.add_vector_index_entry(vector_index_entry(&entry));
    }
    for entry in parse_entries(CONCEPTS)? {
        corpus.add_concept(concept_entry(&entry));
    }
    for entry in parse_entries(LEARNING_PATHS)? {
        corpus.add_learning_path(learning_path_entry(&entry));
    }
    Ok(corpus)
}

// --- Entities ---

fn instruction_entry(
    map: &Object,
    text_en: &HashMap<String, String>,
    text_es: &HashMap<String, String>,
) -> Result<InstructionEntry, String> {
    let id = string(map, "id", "");
    let mnemonic = string(map, "mnemonic", "");
    let sources = strings(map, "sources");
    let min_cpu_gen = CpuGeneration::parse(&string(map, "minCpu", "8086"));

    let aliases = objects(map, "aliases")
        .into_iter()
        .map(|alias| AliasDeclaration {
            name: string(alias, "name", ""),
            dialect: Dialect::parse(&string(alias, "dialect", "COMMON")),
            version: opt_string(alias, "version"),
            target_mnemonic: string(alias, "targetMnemonic", &mnemonic),
            note: opt_string(alias, "note"),
        })
        .filter(|alias| !alias.name.trim().is_empty())
        .collect();

    let mut recognized_by = Vec::new();
    for dialect in strings(map, "recognizedBy") {
        push_unique(&mut recognized_by, Dialect::parse(&dialect));
    }

    let mut forms = Vec::new();
    for (position, form) in objects(map, "forms").into_iter().enumerate() {
        forms.push(instruction_form(
            form,
            map,
            position,
            &id,
            &mnemonic,
            min_cpu_gen,
            &sources,
        )?);
    }

    // A text is looked up by the entry's id first and by its mnemonic second, and only then in the entry itself.
    let base_key = format!("x86.instr.{}", mnemonic.to_lowercase());
    let localized = |texts: &HashMap<String, String>, suffix: &str, inline_key: &str| {
        texts
            .get(&format!("{id}.{suffix}"))
            .or_else(|| texts.get(&format!("{base_key}.{suffix}")))
            .cloned()
            .unwrap_or_else(|| string(map, inline_key, ""))
    };

    Ok(InstructionEntry {
        kind: enum_or(
            &string(map, "kind", "INSTRUCTION"),
            InstructionKind::from_name,
            InstructionKind::Instruction,
        ),
        family: string(map, "family", "F-01"),
        category: enum_or(
            &string(map, "category", "DATA_TRANSFER"),
            |name| InstructionCategory::ALL.iter().copied().find(|c| c.name() == name),
            InstructionCategory::DataTransfer,
        ),
        pedagogical_level: enum_or(
            &string(map, "pedagogicalLevel", "BASIC"),
            PedagogicalLevel::from_name,
            PedagogicalLevel::Basic,
        ),
        prerequisites: strings(map, "prerequisites"),
        aliases,
        homonyms: strings(map, "homonyms"),
        related: Vec::new(),
        forms,
        pitfalls: strings(map, "pitfalls"),
        counter_examples: strings(map, "counterExamples"),
        recognized_by,
        summary_en: localized(text_en, "summary", "summaryEn"),
        summary_es: localized(text_es, "summary", "summaryEs"),
        description_en: localized(text_en, "description", "descriptionEn"),
        description_es: localized(text_es, "description", "descriptionEs"),
        example: string(map, "example", ""),
        syntax_variants: strings(map, "syntaxVariants"),
        min_cpu_gen,
        flag_summary: object(map, "flags").map(flag_summary).unwrap_or_default(),
        sources,
        id,
        mnemonic,
    })
}

/// One form of an instruction. What the form does not state (requirement, invalid modes, other state, sources) is
/// taken from the instruction `entry` it belongs to.
fn instruction_form(
    form: &Object,
    entry: &Object,
    position: usize,
    entry_id: &str,
    mnemonic: &str,
    entry_cpu: CpuGeneration,
    entry_sources: &[String],
) -> Result<InstructionForm, String> {
    let text = string(form, "text", mnemonic);
    let form_cpu = CpuGeneration::parse(&string(form, "minCpu", entry_cpu.display_name()));

    let mut syntax: Vec<SyntaxForm> = objects(form, "syntax")
        .into_iter()
        .map(|s| SyntaxForm {
            dialect: Dialect::parse(&string(s, "dialect", "COMMON")),
            version: opt_string(s, "version"),
            text: string(s, "text", &text),
        })
        .collect();
    if syntax.is_empty() {
        syntax.push(SyntaxForm {
            dialect: Dialect::Common,
            version: None,
            text: text.clone(),
        });
    }

    let or_entry = |key: &str| {
        let own = strings(form, key);
        if own.is_empty() { strings(entry, key) } else { own }
    };

    let requirement_object = [object(form, "requirement"), object(entry, "requirement")]
        .into_iter()
        .flatten()
        .find(|o| !o.is_empty());
    let requirement = match requirement_object {
        Some(req) => {
            let own_invalid = strings(req, "invalidModes");
            let invalid = if own_invalid.is_empty() {
                strings(entry, "invalidModes")
            } else {
                own_invalid
            };
            Requirement {
                min_generation: CpuGeneration::parse(&string(req, "minGeneration", form_cpu.display_name())),
                features: named_set(&strings(req, "features"), Feature::from_name),
                valid_modes: named_set(&strings(req, "validModes"), ProcessorMode::from_name),
                invalid_modes: named_set(&invalid, ProcessorMode::from_name),
                privilege: enum_or(&string(req, "privilege", "ANY"), Privilege::from_name, Privilege::Any),
                operand_sizes: ints(req, "operandSizes"),
                address_sizes: ints(req, "addressSizes"),
            }
        }
        None => Requirement {
            invalid_modes: named_set(&or_entry("invalidModes"), ProcessorMode::from_name),
            ..Requirement::for_generation(form_cpu)
        },
    };

    let flags = objects(form, "flags")
        .into_iter()
        .map(|flag| FlagEffectSpec {
            flag_id: opt_string(flag, "flagId").unwrap_or_else(|| string(flag, "flag", "CF")),
            effect: flag_effect(flag.get("effect")),
            condition: opt_string(flag, "condition"),
            note: opt_string(flag, "note"),
        })
        .collect();

    let mut availability = backend_availability(form);
    if availability.is_empty() {
        availability.push(BackendAvailability::new("all", Availability::Available));
    }

    let operation = string(form, "operation", &text);
    let own_sources = strings(form, "sources");
    Ok(InstructionForm {
        id: opt_string(form, "id").unwrap_or_else(|| format!("{entry_id}#form.{}", position + 1)),
        syntax,
        operands: operands(form, "operands")?,
        implicit_operands: operands(form, "implicitOperands")?,
        requirement,
        flags,
        other_state: or_entry("otherState"),
        operation_plain: string(form, "operationPlain", &operation),
        operation,
        exceptions: Vec::new(),
        availability,
        sources: if own_sources.is_empty() {
            entry_sources.to_vec()
        } else {
            own_sources
        },
    })
}

fn operands(form: &Object, key: &str) -> Result<Vec<Operand>, String> {
    objects(form, key)
        .into_iter()
        .map(|op| {
            Ok(Operand {
                position: int(op, "position", 0),
                kind: strict(&string(op, "kind", "REG"), OperandKind::from_name, "operand kind")?,
                sizes: ints(op, "sizes"),
                access: strict(
                    &string(op, "access", "READ"),
                    OperandAccess::from_name,
                    "operand access",
                )?,
                role: strict(&string(op, "role", "EXPLICIT"), OperandRole::from_name, "operand role")?,
                default_segment: opt_string(op, "defaultSegment"),
                extension: strict(
                    &string(op, "extension", "NONE"),
                    OperandExtension::from_name,
                    "extension",
                )?,
                constraints: strings(op, "constraints"),
                note: opt_string(op, "note"),
                register: opt_string(op, "register"),
            })
        })
        .collect()
}

fn flag_summary(flags: &Object) -> FlagSummary {
    let flag = |key: &str| flag_effect(flags.get(key));
    FlagSummary {
        o: flag("O"),
        d: flag("D"),
        i: flag("I"),
        t: flag("T"),
        s: flag("S"),
        z: flag("Z"),
        a: flag("A"),
        p: flag("P"),
        c: flag("C"),
    }
}

fn flag_effect(value: Option<&Value>) -> FlagEffect {
    let name = value.and_then(text).unwrap_or_default().trim().to_uppercase();
    match name.as_str() {
        "M" | "MODIFIED" => FlagEffect::Modified,
        "0" | "CLEARED" => FlagEffect::Cleared,
        "1" | "SET" => FlagEffect::Set,
        "U" | "UNDEFINED" => FlagEffect::Undefined,
        _ => FlagEffect::Unaffected,
    }
}

fn backend_availability(owner: &Object) -> Vec<BackendAvailability> {
    objects(owner, "availability")
        .into_iter()
        .map(|a| BackendAvailability {
            backend: string(a, "backend", "all"),
            status: enum_or(
                &string(a, "status", "AVAILABLE"),
                Availability::from_name,
                Availability::Available,
            ),
            caveat: opt_string(a, "caveat"),
            reason: opt_string(a, "reason"),
        })
        .collect()
}

fn register_entry(map: &Object) -> RegisterEntry {
    let requirement = match object(map, "requirement").filter(|req| !req.is_empty()) {
        Some(req) => Requirement {
            min_generation: CpuGeneration::parse(&string(req, "minGeneration", "8086")),
            features: named_set(&strings(req, "features"), Feature::from_name),
            valid_modes: named_set(&strings(req, "validModes"), ProcessorMode::from_name),
            invalid_modes: named_set(&strings(req, "invalidModes"), ProcessorMode::from_name),
            privilege: enum_or(&string(req, "privilege", "ANY"), Privilege::from_name, Privilege::Any),
            operand_sizes: Vec::new(),
            address_sizes: Vec::new(),
        },
        None => Requirement::for_generation(CpuGeneration::I8086),
    };
    RegisterEntry {
        id: string(map, "id", ""),
        name: string(map, "name", ""),
        group: register_group(&string(map, "group", "G1_GENERAL")),
        size_bits: int(map, "sizeBits", 16),
        parent_id: opt_string(map, "parent"),
        parent_offset_bits: int(map, "parentOffsetBits", 0),
        views: objects(map, "views")
            .into_iter()
            .map(|view| RegisterView {
                id: string(view, "id", ""),
                name: string(view, "name", ""),
                size_bits: int(view, "sizeBits", 8),
                offset_bits: int(view, "offsetBits", 0),
            })
            .collect(),
        fields: objects(map, "fields")
            .into_iter()
            .map(|field| FlagField {
                id: string(field, "id", ""),
                name: string(field, "name", ""),
                bit_position: int(field, "bitPosition", 0),
                meaning: string(field, "meaning", ""),
                set_condition: string(field, "setCondition", ""),
                clear_condition: string(field, "clearCondition", ""),
            })
            .collect(),
        conventional_use: string(map, "conventionalUse", ""),
        architectural_use: objects(map, "architecturalUse")
            .into_iter()
            .map(|usage| ArchitecturalUse {
                instruction_mnemonic: string(usage, "instruction", ""),
                role: string(usage, "role", ""),
            })
            .collect(),
        write_semantics: string(map, "writeSemantics", ""),
        access_constraints: strings(map, "accessConstraints"),
        requirement,
        exposed_by: strings(map, "exposedBy"),
        sources: strings(map, "sources"),
    }
}

/// Reads a register group from its code (`G3`), its name (`G3_SEGMENT`) or a describing word (`segment`).
fn register_group(text: &str) -> RegisterGroup {
    let upper = text.to_uppercase().replace('-', "_");
    let upper = upper.trim();
    let is = |code: &str, words: &[&str]| {
        upper == code || upper.starts_with(&format!("{code}_")) || words.iter().any(|word| upper.contains(word))
    };
    if is("G1", &["GENERAL"]) {
        RegisterGroup::General
    } else if is("G2", &["POINTER", "INDEX"]) {
        RegisterGroup::PointersIndexes
    } else if is("G3", &["SEGMENT"]) {
        RegisterGroup::Segment
    } else if is("G4", &["CONTROL", "FLAG"]) {
        RegisterGroup::ExecutionControl
    } else if is("G5", &["X87", "SIMD"]) {
        RegisterGroup::X87Simd
    } else if is("G6", &["SYSTEM"]) {
        RegisterGroup::System
    } else {
        RegisterGroup::General
    }
}

fn syntax_item(map: &Object) -> SyntaxItem {
    let assemblable = boolean(map, "assemblable", true);
    SyntaxItem {
        id: string(map, "id", ""),
        token: string(map, "token", ""),
        syntax_class: enum_or(
            &string(map, "syntaxClass", "PUNCTUATION"),
            SyntaxClass::from_name,
            SyntaxClass::Punctuation,
        ),
        dialects: objects(map, "dialects")
            .into_iter()
            .map(|d| DialectSupport {
                dialect: Dialect::parse(&string(d, "dialect", "COMMON")),
                version: opt_string(d, "version"),
                assemblable: boolean(d, "assemblable", assemblable),
                note: opt_string(d, "note"),
            })
            .collect(),
        contexts: strings(map, "contexts"),
        notation: boolean(map, "notation", false),
        assemblable,
        contrast_with: strings(map, "contrastWith"),
        summary_en: string(map, "summaryEn", ""),
        summary_es: string(map, "summaryEs", ""),
        description_en: string(map, "descriptionEn", ""),
        description_es: string(map, "descriptionEs", ""),
        example: string(map, "example", ""),
        sources: strings(map, "sources"),
    }
}

fn service_entry(map: &Object) -> ServiceEntry {
    let selector = match object(map, "selector") {
        Some(selector) => ServiceSelector {
            register: string(selector, "register", "AH"),
            value: string(selector, "value", ""),
        },
        None => ServiceSelector {
            register: "AH".to_owned(),
            value: String::new(),
        },
    };
    ServiceEntry {
        id: string(map, "id", ""),
        environment: string(map, "environment", "DOS"),
        vector: string(map, "vector", "21h"),
        vector_status: enum_or(
            &string(map, "vectorStatus", "DOS_KERNEL"),
            VectorStatus::from_name,
            VectorStatus::DosKernel,
        ),
        selector,
        since_version: string(map, "sinceVersion", "1.0"),
        inputs: objects(map, "inputs")
            .into_iter()
            .map(|input| ServiceInput {
                register: string(input, "register", ""),
                value: string(input, "value", ""),
                meaning: string(input, "meaning", ""),
            })
            .collect(),
        buffer_format: objects(map, "bufferFormat")
            .into_iter()
            .map(|field| BufferField {
                offset: int(field, "offset", 0),
                size: string(field, "size", "1"),
                direction: string(field, "direction", "IN"),
                meaning: string(field, "meaning", ""),
            })
            .collect(),
        outputs: objects(map, "outputs")
            .into_iter()
            .map(|output| ServiceOutput {
                target: string(output, "target", ""),
                meaning: string(output, "meaning", ""),
            })
            .collect(),
        flags_and_registers: string(map, "flagsAndRegisters", ""),
        errors: Vec::new(),
        availability: backend_availability(map),
        summary_en: string(map, "summaryEn", ""),
        summary_es: string(map, "summaryEs", ""),
        description_en: string(map, "descriptionEn", ""),
        description_es: string(map, "descriptionEs", ""),
        example: string(map, "example", ""),
        sources: strings(map, "sources"),
    }
}

fn vector_index_entry(map: &Object) -> VectorIndexEntry {
    VectorIndexEntry {
        vector: string(map, "vector", ""),
        vector_number: int(map, "vectorNumber", 0),
        status: enum_or(
            &string(map, "status", "RESERVED"),
            VectorStatus::from_name,
            VectorStatus::Reserved,
        ),
        title_en: string(map, "titleEn", ""),
        title_es: string(map, "titleEs", ""),
        description_en: string(map, "descriptionEn", ""),
        description_es: string(map, "descriptionEs", ""),
        default_handler: opt_string(map, "defaultHandler"),
        primary_service_id: opt_string(map, "primaryServiceId"),
    }
}

fn concept_entry(map: &Object) -> ConceptEntry {
    ConceptEntry {
        id: string(map, "id", ""),
        title_en: string(map, "titleEn", ""),
        title_es: string(map, "titleEs", ""),
        category: string(map, "category", ""),
        level: enum_or(
            &string(map, "level", "BASIC"),
            PedagogicalLevel::from_name,
            PedagogicalLevel::Basic,
        ),
        prerequisites: strings(map, "prerequisites"),
        related_instructions: strings(map, "relatedInstructions"),
        related_concepts: strings(map, "relatedConcepts"),
        summary_en: string(map, "summaryEn", ""),
        summary_es: string(map, "summaryEs", ""),
        content_en: string(map, "contentEn", ""),
        content_es: string(map, "contentEs", ""),
        sources: strings(map, "sources"),
    }
}

fn learning_path_entry(map: &Object) -> LearningPathEntry {
    LearningPathEntry {
        id: string(map, "id", ""),
        sequence_number: int(map, "sequenceNumber", 1),
        title_en: string(map, "titleEn", ""),
        title_es: string(map, "titleEs", ""),
        level: enum_or(
            &string(map, "level", "BASIC"),
            PedagogicalLevel::from_name,
            PedagogicalLevel::Basic,
        ),
        prerequisites: strings(map, "prerequisites"),
        objective_en: string(map, "objectiveEn", ""),
        objective_es: string(map, "objectiveEs", ""),
        step_concept_ids: strings(map, "stepConceptIds"),
        step_instruction_ids: strings(map, "stepInstructionIds"),
        exercises: objects(map, "exercises")
            .into_iter()
            .map(|exercise| ExerciseEntry {
                id: string(exercise, "id", ""),
                prompt_en: string(exercise, "promptEn", ""),
                prompt_es: string(exercise, "promptEs", ""),
                starter_code: string(exercise, "starterCode", ""),
                solution_code: string(exercise, "solutionCode", ""),
                solution_explanation_en: string(exercise, "solutionExplanationEn", ""),
                solution_explanation_es: string(exercise, "solutionExplanationEs", ""),
            })
            .collect(),
        sources: strings(map, "sources"),
    }
}

// --- JSON access ---

fn error(resource: Resource, message: impl Into<String>) -> CorpusError {
    CorpusError {
        resource: resource.0.to_owned(),
        message: message.into(),
    }
}

fn parse_object(resource: Resource) -> Result<Object, CorpusError> {
    match serde_json::from_str(resource.1) {
        Ok(Value::Object(object)) => Ok(object),
        Ok(_) => Err(error(resource, "expected a JSON object")),
        Err(cause) => Err(error(resource, cause.to_string())),
    }
}

/// The objects of a file that holds an array of entries. Anything else in the array is skipped.
fn parse_entries(resource: Resource) -> Result<Vec<Object>, CorpusError> {
    match serde_json::from_str(resource.1) {
        Ok(Value::Array(items)) => Ok(items
            .into_iter()
            .filter_map(|item| match item {
                Value::Object(object) => Some(object),
                _ => None,
            })
            .collect()),
        Ok(_) => Err(error(resource, "expected a JSON array")),
        Err(cause) => Err(error(resource, cause.to_string())),
    }
}

fn text_map(resource: Resource) -> Result<HashMap<String, String>, CorpusError> {
    Ok(parse_object(resource)?
        .iter()
        .filter_map(|(key, value)| Some((key.clone(), text(value)?)))
        .collect())
}

/// A scalar as text; `None` for null and for arrays and objects.
fn text(value: &Value) -> Option<String> {
    match value {
        Value::String(s) => Some(s.clone()),
        Value::Number(n) => Some(n.to_string()),
        Value::Bool(b) => Some(b.to_string()),
        _ => None,
    }
}

fn opt_string(object: &Object, key: &str) -> Option<String> {
    object.get(key).and_then(text)
}

fn string(object: &Object, key: &str, default: &str) -> String {
    opt_string(object, key).unwrap_or_else(|| default.to_owned())
}

fn number(value: &Value) -> Option<i32> {
    match value {
        Value::Number(n) => n.as_i64().map(|n| n as i32).or_else(|| n.as_f64().map(|n| n as i32)),
        Value::String(s) => s.trim().parse().ok(),
        _ => None,
    }
}

fn int(object: &Object, key: &str, default: i32) -> i32 {
    object.get(key).and_then(number).unwrap_or(default)
}

fn ints(object: &Object, key: &str) -> Vec<i32> {
    object
        .get(key)
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(number)
        .collect()
}

fn boolean(object: &Object, key: &str, default: bool) -> bool {
    match object.get(key) {
        Some(Value::Bool(b)) => *b,
        Some(Value::String(s)) => s.trim().eq_ignore_ascii_case("true"),
        _ => default,
    }
}

fn strings(object: &Object, key: &str) -> Vec<String> {
    object
        .get(key)
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(text)
        .collect()
}

fn objects<'a>(object: &'a Object, key: &str) -> Vec<&'a Object> {
    object
        .get(key)
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(Value::as_object)
        .collect()
}

fn object<'a>(object: &'a Object, key: &str) -> Option<&'a Object> {
    object.get(key).and_then(Value::as_object)
}

/// The variant a name stands for, ignoring case and surrounding space, or the default for an unknown name.
fn enum_or<T>(name: &str, parse: impl Fn(&str) -> Option<T>, default: T) -> T {
    parse(&name.trim().to_uppercase()).unwrap_or(default)
}

/// Like [`enum_or`] for the fields where an unknown name is a mistake in the corpus rather than a default.
fn strict<T>(name: &str, parse: impl Fn(&str) -> Option<T>, what: &str) -> Result<T, String> {
    parse(name).ok_or_else(|| format!("unknown {what} '{name}'"))
}

/// The variants a list of names stands for, in order and without repeats. Unknown names are skipped.
fn named_set<T: PartialEq>(names: &[String], parse: impl Fn(&str) -> Option<T>) -> Vec<T> {
    let mut set = Vec::new();
    for name in names {
        if let Some(value) = parse(&name.trim().to_uppercase()) {
            push_unique(&mut set, value);
        }
    }
    set
}

fn push_unique<T: PartialEq>(set: &mut Vec<T>, value: T) {
    if !set.contains(&value) {
        set.push(value);
    }
}
