//! The lint rules that fit in a screen each.

use std::collections::HashSet;

use idearm_domain::diagnostic::{Diagnostic, Severity};

use super::{LintContext, LintRule, diagnostic};
use crate::catalog::{self, CpuLevel};
use crate::knowledge::{Corpus, Dialect, validate_addressing};
use crate::model::{ParsedOperand, ProcedureNode, SourceFileNode, Statement};
use crate::text::is_any_ignore_case;

/// Reports memory addressing modes that are not valid (AA-P4-03): `[bx+bp]` (two bases), `[ax]` in a 16-bit
/// address, or ESP as the index of a 32-bit one.
#[derive(Debug, Clone, Copy, Default)]
pub struct AddressingModeRule;

impl LintRule for AddressingModeRule {
    fn check(&self, ast: &SourceFileNode, context: &LintContext<'_>) -> Vec<Diagnostic> {
        let cpu = context.target_cpu.unwrap_or("8086");
        // A generic x86 target has no specific CPU; assume at least an 80386 rather than report false positives.
        let level = if cpu.eq_ignore_ascii_case("x86") {
            3
        } else {
            CpuLevel::parse_level(cpu)
        };

        let mut diagnostics = Vec::new();
        for instruction in &ast.instructions {
            for operand in &instruction.parsed_operands {
                let ParsedOperand::Memory(memory) = operand else {
                    continue;
                };
                let validation = validate_addressing(&memory.expression, level);
                if validation.is_valid {
                    continue;
                }
                let reason_en = validation.reason_en.unwrap_or_default();
                let reason_es = validation.reason_es.unwrap_or_else(|| reason_en.clone());
                // The message is English; the arguments carry both reasons so each UI language picks its own.
                diagnostics.push(diagnostic(
                    Severity::Error,
                    "lint.addressing.invalid",
                    format!("Invalid addressing mode: {reason_en}"),
                    context.location(instruction.line, memory.start_column),
                    memory.raw_text.clone(),
                    vec![reason_en, reason_es],
                ));
            }
        }
        diagnostics
    }
}

/// Warns when an entry procedure (`main`, `start` or `inicio`) has no DOS program exit, INT 21h with AH=4Ch or
/// `.EXIT`, before it ends.
#[derive(Debug, Clone, Copy, Default)]
pub struct MissingTerminationRule;

impl LintRule for MissingTerminationRule {
    fn check(&self, ast: &SourceFileNode, context: &LintContext<'_>) -> Vec<Diagnostic> {
        ast.procedures
            .iter()
            .filter(|procedure| is_any_ignore_case(&procedure.name, &["main", "start", "inicio"]))
            .filter(|procedure| !has_dos_exit(ast, procedure))
            .map(|procedure| {
                let name = &procedure.name;
                diagnostic(
                    Severity::Warning,
                    "lint.missing-exit",
                    format!(
                        "Procedure '{name}' does not contain a program exit (e.g. MOV AH, 4Ch / INT 21h or .EXIT). \
                         The program will not terminate cleanly."
                    ),
                    context.location(procedure.line, procedure.column),
                    format!("{name} PROC"),
                    vec![name.clone()],
                )
            })
            .collect()
    }
}

fn has_dos_exit(ast: &SourceFileNode, procedure: &ProcedureNode) -> bool {
    let mut prepared_ah = false;
    let body = ast
        .instructions
        .iter()
        .filter(|i| (procedure.line..=procedure.end_line).contains(&i.line));
    for instruction in body {
        let operands = &instruction.operands;
        match instruction.mnemonic.as_str() {
            ".EXIT" => return true,
            "MOV" if operands.len() >= 2 => {
                let destination = operands[0].to_uppercase();
                let source = operands[1].to_uppercase().replace('H', "").replace("0X", "");
                if matches!(destination.as_str(), "AH" | "AX") && source.contains("4C") {
                    prepared_ah = true;
                }
            }
            "INT"
                if prepared_ah
                    && operands
                        .first()
                        .is_some_and(|v| v.to_uppercase().replace('H', "") == "21") =>
            {
                return true;
            }
            _ => {}
        }
    }
    false
}

/// Warns about calls and jumps to a label or procedure that is defined nowhere in the file or the project.
#[derive(Debug, Clone, Copy, Default)]
pub struct UndefinedSymbolRule;

const BRANCH_INSTRUCTIONS: &[&str] = &[
    "JMP", "CALL", "JE", "JZ", "JNE", "JNZ", "JA", "JNBE", "JAE", "JNB", "JNC", "JB", "JNAE", "JC", "JBE", "JNA", "JG",
    "JNLE", "JGE", "JNL", "JL", "JNGE", "JLE", "JNG", "JS", "JNS", "JO", "JNO", "JP", "JPE", "JNP", "JPO", "JCXZ",
    "JECXZ", "LOOP", "LOOPE", "LOOPZ", "LOOPNE", "LOOPNZ",
];

/// Distance and size keywords written before a jump target: `JMP SHORT fin`, `CALL FAR PTR sub`.
const TARGET_KEYWORDS: &[&str] = &["SHORT", "NEAR", "FAR", "PTR", "WORD", "DWORD"];

const BRANCHABLE_REGISTERS: &[&str] = &[
    "AX", "BX", "CX", "DX", "SI", "DI", "BP", "SP", "AL", "AH", "BL", "BH", "CL", "CH", "DL", "DH", "CS", "DS", "ES",
    "SS", "EAX", "EBX", "ECX", "EDX", "ESI", "EDI", "EBP", "ESP",
];

impl LintRule for UndefinedSymbolRule {
    fn check(&self, ast: &SourceFileNode, context: &LintContext<'_>) -> Vec<Diagnostic> {
        let local: HashSet<String> = ast
            .procedures
            .iter()
            .map(|procedure| &procedure.name)
            .chain(ast.labels.iter().map(|label| &label.name))
            // Declared here and defined in another file, which the linker checks; the index may not hold it.
            .chain(&ast.externals)
            .map(|name| name.to_uppercase())
            .collect();

        let mut diagnostics = Vec::new();
        for instruction in &ast.instructions {
            let mnemonic = instruction.mnemonic.to_uppercase();
            if !BRANCH_INSTRUCTIONS.contains(&mnemonic.as_str()) {
                continue;
            }
            // Only a plain label can be checked: registers, memory ([BX], WORD PTR x), segment prefixes
            // (ES:[DI]), the current location ($+2) and expressions (tabla+2) are left alone.
            let Some(target) = instruction.operands.first().and_then(|operand| jump_label(operand)) else {
                continue;
            };
            let defined = is_any_ignore_case(target, BRANCHABLE_REGISTERS)
                || local.contains(&target.to_uppercase())
                || context
                    .index
                    .is_some_and(|index| index.find_definition(target).is_some());
            if !defined {
                diagnostics.push(diagnostic(
                    Severity::Warning,
                    "lint.undefined-target",
                    format!("Target label or procedure '{target}' does not appear to be defined."),
                    context.location(instruction.line, instruction.column),
                    format!("{mnemonic} {target}"),
                    vec![target.to_owned()],
                ));
            }
        }
        diagnostics
    }
}

/// The label a jump names, or `None` when the operand is something else.
fn jump_label(operand: &str) -> Option<&str> {
    let mut words = operand.split_whitespace().peekable();
    let mut memory = false;
    while let Some(keyword) = words.next_if(|word| is_any_ignore_case(word, TARGET_KEYWORDS)) {
        memory |= is_any_ignore_case(keyword, &["WORD", "DWORD"]);
    }
    let target = words.next()?;
    let mut chars = target.chars();
    let starts_a_name = chars
        .next()
        .is_some_and(|c| c.is_ascii_alphabetic() || matches!(c, '_' | '@' | '?' | '.'));
    let is_name = starts_a_name && chars.all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '@' | '?' | '$' | '.'));
    (!memory && words.next().is_none() && is_name).then_some(target)
}

/// Reports a word written where an instruction belongs that no instruction is called, such as `MUV AX, 1` for
/// `MOV AX, 1`, and suggests the closest real mnemonic.
///
/// The severity is an error: once the guards below have cleared, the word is not a macro, a label or a symbol of
/// this project, so no assembler will accept it and the file will not build. That is also what marks it in red
/// in the editor, the way every IDE marks a misspelling.
///
/// The word is only reported once every guard has been cleared. Each guard exists because of a case real course
/// code contains, and they all err on the side of silence: a missed typo costs a student one build, while a
/// report on correct code teaches them to distrust the editor.
#[derive(Debug, Clone, Copy)]
pub struct UnknownInstructionRule {
    dialect: Dialect,
}

impl Default for UnknownInstructionRule {
    fn default() -> Self {
        Self::new(Dialect::Unknown)
    }
}

impl UnknownInstructionRule {
    pub fn new(dialect: Dialect) -> Self {
        Self { dialect }
    }
}

impl LintRule for UnknownInstructionRule {
    fn check(&self, ast: &SourceFileNode, context: &LintContext<'_>) -> Vec<Diagnostic> {
        let candidates = ast.statements.iter().filter_map(|statement| match statement {
            Statement::Unknown(unknown) => Some(unknown),
            _ => None,
        });
        let corpus = Corpus::get();
        // Built on the first candidate: most files have none.
        let mut declared_here: Option<HashSet<String>> = None;

        let mut diagnostics = Vec::new();
        for candidate in candidates {
            let word = candidate.word.as_str();
            let upper = word.to_uppercase();
            let is_known = corpus.analysis_view().is_recognized(&upper, self.dialect)
                || corpus.is_known_instruction(&upper)
                || corpus.recognized_assembler_mnemonics(Dialect::Unknown).contains(&upper)
                || !has_mnemonic_shape(word)
                || declared_here
                    .get_or_insert_with(|| names_declared_in(ast))
                    .contains(&upper)
                || context.index.is_some_and(|index| index.find_definition(word).is_some());
            if is_known {
                continue;
            }

            let location = context
                .location(candidate.line, candidate.column)
                .with_length(candidate.length);
            diagnostics.push(match catalog::suggest(&upper).into_iter().next() {
                Some(suggestion) => diagnostic(
                    Severity::Error,
                    "lint.unknown-instruction-suggestion",
                    format!("No instruction is called '{upper}'. Did you mean '{suggestion}'?"),
                    location,
                    word,
                    vec![upper, suggestion],
                ),
                None => diagnostic(
                    Severity::Error,
                    "lint.unknown-instruction",
                    format!("No instruction is called '{upper}'."),
                    location,
                    word,
                    vec![upper],
                ),
            });
        }
        diagnostics
    }
}

/// Plain letters and digits only, 2 to 10 characters. Macros and labels overwhelmingly use _, @, $, ? or a dot.
fn has_mnemonic_shape(word: &str) -> bool {
    (2..=10).contains(&word.len())
        && word.starts_with(|c: char| c.is_ascii_alphabetic())
        && word.chars().all(|c| c.is_ascii_alphanumeric())
}

/// Every name this file declares, upper case: a macro, label, procedure, constant or data name is not a typo.
fn names_declared_in(ast: &SourceFileNode) -> HashSet<String> {
    let macros = ast.statements.iter().filter_map(|statement| match statement {
        Statement::Macro(definition) => Some(&definition.name),
        _ => None,
    });
    macros
        .chain(ast.labels.iter().map(|label| &label.name))
        .chain(ast.procedures.iter().map(|procedure| &procedure.name))
        .chain(ast.constants.iter().map(|constant| &constant.name))
        .chain(ast.data_definitions.iter().map(|data| &data.name))
        .map(|name| name.to_uppercase())
        .collect()
}
