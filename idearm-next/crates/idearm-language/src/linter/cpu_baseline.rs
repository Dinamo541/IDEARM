//! The CPU baseline rule.

use idearm_domain::diagnostic::{Diagnostic, Severity};

use super::{LintContext, LintRule, diagnostic};
use crate::catalog::{self, CpuLevel};
use crate::index::SymbolKind;
use crate::knowledge::CpuGeneration;
use crate::model::{InstructionNode, SourceFileNode};
use crate::text::is_any_ignore_case;

/// Reports instructions and operand combinations the target CPU does not have. On an 8086 target, `SHL AX, 2`,
/// `PUSH 10h` and `PUSHA` all need an 80186.
#[derive(Debug, Clone, Copy, Default)]
pub struct CpuBaselineRule;

const LONG_MODE_INVALID: &[&str] = &[
    "AAA", "AAS", "AAM", "AAD", "DAA", "DAS", "INTO", "PUSHA", "POPA", "BOUND", "ARPL", "LDS", "LES",
];

const REGS_32_BIT: &[&str] = &["EAX", "EBX", "ECX", "EDX", "ESI", "EDI", "EBP", "ESP"];

const SEGMENT_REGS_386: &[&str] = &["FS", "GS"];

const REGS_64_BIT: &[&str] = &[
    "RAX", "RBX", "RCX", "RDX", "RSI", "RDI", "RBP", "RSP", "R8", "R9", "R10", "R11", "R12", "R13", "R14", "R15",
    "R8D", "R9D", "R10D", "R11D", "R12D", "R13D", "R14D", "R15D", "R8W", "R9W", "R10W", "R11W", "R12W", "R13W", "R14W",
    "R15W", "R8B", "R9B", "R10B", "R11B", "R12B", "R13B", "R14B", "R15B", "RIP",
];

impl LintRule for CpuBaselineRule {
    fn check(&self, ast: &SourceFileNode, context: &LintContext<'_>) -> Vec<Diagnostic> {
        let cpu = context.target_cpu.unwrap_or("8086");
        // For a generic or unknown x86 target the resolution is "unknown", and unknown never warns.
        if cpu.eq_ignore_ascii_case("x86") || CpuGeneration::parse(cpu) == CpuGeneration::Unknown {
            return Vec::new();
        }
        let level = CpuLevel::parse_level(cpu);
        let mut diagnostics = Vec::new();
        for instruction in &ast.instructions {
            check_instruction(instruction, ast, context, cpu, level, &mut diagnostics);
        }
        diagnostics
    }
}

/// Appends the findings of one instruction. A finding about the instruction itself ends the check; the findings
/// about its operands can add up.
fn check_instruction(
    instruction: &InstructionNode,
    ast: &SourceFileNode,
    context: &LintContext<'_>,
    cpu: &str,
    level: u8,
    diagnostics: &mut Vec<Diagnostic>,
) {
    let mnemonic = instruction.mnemonic.to_uppercase();
    let operands = &instruction.operands;
    let location = || context.location(instruction.line, instruction.column);
    let statement = || format!("{mnemonic} {}", operands.join(", "));
    let baseline = |message: String, required: &str| {
        let arguments = vec![mnemonic.clone(), required.to_owned(), cpu.to_owned()];
        diagnostic(
            Severity::Warning,
            "lint.cpu-baseline",
            message,
            location(),
            mnemonic.clone(),
            arguments,
        )
    };
    let long_mode_invalid = |what: String| {
        let message = format!("Instruction '{what}' is invalid in 64-bit Long Mode.");
        diagnostic(
            Severity::Error,
            "lint.long-mode-invalid",
            message,
            location(),
            what.clone(),
            vec![what],
        )
    };

    if level == 7 {
        if LONG_MODE_INVALID.contains(&mnemonic.as_str()) {
            diagnostics.push(long_mode_invalid(mnemonic.clone()));
            return;
        }
        let stack_operation = matches!(mnemonic.as_str(), "PUSH" | "POP");
        if stack_operation && operands.first().is_some_and(|op| op.trim().eq_ignore_ascii_case("CS")) {
            diagnostics.push(long_mode_invalid(format!("{mnemonic} CS")));
            return;
        }
    }

    // Requirements of a form rather than of the mnemonic.
    if mnemonic == "IMUL" {
        let required = match operands.len() {
            3.. if level < 1 => Some((3, "80186")),
            2 if level < 3 => Some((2, "80386")),
            _ => None,
        };
        if let Some((count, required)) = required {
            let message =
                format!("Instruction 'IMUL' with {count} operands requires {required}+ CPU; project target is {cpu}.");
            diagnostics.push(baseline(message, required));
            return;
        }
    }
    if mnemonic == "IRETD" && level < 3 {
        let message = format!("Instruction 'IRETD' requires 80386+ CPU, but project target is {cpu}.");
        diagnostics.push(baseline(message, "80386"));
        return;
    }

    if let Some(info) = catalog::find(&mnemonic)
        && info.min_cpu.level() > level
    {
        let required = info.min_cpu.display_name();
        let message = format!("Instruction '{mnemonic}' requires {required}+ CPU, but project target is {cpu}.");
        diagnostics.push(baseline(message, required));
        return;
    }

    // The 8086 shifts and rotates by 1 or by CL only.
    if level == 0 && matches!(mnemonic.as_str(), "SHL" | "SHR" | "ROL" | "ROR" | "SAR") && operands.len() >= 2 {
        let count = operands[1].trim();
        let resolved = resolve_constant(count, ast, context);
        if !is_any_ignore_case(&resolved, &["1", "CL"]) {
            diagnostics.push(diagnostic(
                Severity::Warning,
                "lint.cpu-baseline-shift",
                format!("Shifting by immediate count '{count}' requires 80186+ CPU; 8086 only allows 1 or CL."),
                location(),
                statement(),
                vec![count.to_owned()],
            ));
        }
    }

    if level == 0
        && mnemonic == "PUSH"
        && let Some(first) = operands.first().filter(|op| is_immediate(op))
    {
        diagnostics.push(diagnostic(
            Severity::Warning,
            "lint.cpu-baseline-push",
            format!("Pushing an immediate value ('{first}') requires 80186+ CPU; on 8086 load into a register first."),
            location(),
            format!("PUSH {first}"),
            vec![first.clone()],
        ));
    }

    // One finding per instruction for each family of registers, about the first operand that uses one.
    if level < 3 {
        for operand in operands {
            if let Some(register) = find_register(operand, REGS_32_BIT) {
                diagnostics.push(diagnostic(
                    Severity::Warning,
                    "lint.cpu-baseline-register32",
                    format!(
                        "Register '{register}' is a 32-bit register requiring 80386+ CPU; project target is {cpu}."
                    ),
                    location(),
                    statement(),
                    vec![register, cpu.to_owned()],
                ));
                break;
            }
            if let Some(register) = find_register(operand, SEGMENT_REGS_386) {
                diagnostics.push(diagnostic(
                    Severity::Warning,
                    "lint.cpu-baseline-segment386",
                    format!("Segment register '{register}' requires 80386+ CPU; project target is {cpu}."),
                    location(),
                    statement(),
                    vec![register, cpu.to_owned()],
                ));
                break;
            }
        }
    }
    if level < 7
        && let Some(register) = operands.iter().find_map(|operand| find_register(operand, REGS_64_BIT))
    {
        diagnostics.push(diagnostic(
            Severity::Warning,
            "lint.cpu-baseline-register64",
            format!("Register '{register}' is a 64-bit register requiring x86-64 CPU; project target is {cpu}."),
            location(),
            statement(),
            vec![register, cpu.to_owned()],
        ));
    }
}

/// The value of a shift count that names a constant of this file or, failing that, of the project; the count
/// itself when it names none.
fn resolve_constant(count: &str, ast: &SourceFileNode, context: &LintContext<'_>) -> String {
    if let Some(constant) = ast.constants.iter().find(|c| c.name.eq_ignore_ascii_case(count)) {
        let value = constant.value.trim();
        if !value.eq_ignore_ascii_case(count) {
            return value.to_owned();
        }
    }
    context
        .index
        .and_then(|index| index.find_definition(count))
        .filter(|symbol| symbol.kind == SymbolKind::Constant)
        .and_then(|symbol| constant_value(&symbol.signature))
        .map_or_else(|| count.to_owned(), |value| value.trim().to_owned())
}

/// The value after the `EQU` keyword or the `=` of a constant's signature. The keyword, not the first "EQU" in
/// the text: `FREQUENCY EQU 1` contains two.
fn constant_value(signature: &str) -> Option<&str> {
    let bytes = signature.as_bytes();
    let is_word = |at: usize| bytes.get(at).is_some_and(|b| b.is_ascii_alphanumeric() || *b == b'_');
    (0..bytes.len()).find_map(|at| {
        if bytes[at] == b'=' {
            return Some(&signature[at + 1..]);
        }
        let is_keyword = bytes[at..].len() >= 3
            && bytes[at..at + 3].eq_ignore_ascii_case(b"EQU")
            && (at == 0 || !is_word(at - 1))
            && !is_word(at + 3);
        is_keyword.then(|| &signature[at + 3..])
    })
}

/// The first word of the operand that is one of `registers`, upper case.
fn find_register(operand: &str, registers: &[&str]) -> Option<String> {
    operand
        .split(|c: char| !(c.is_ascii_alphanumeric() || c == '_'))
        .map(str::to_uppercase)
        .find(|word| registers.contains(&word.as_str()))
}

fn is_immediate(operand: &str) -> bool {
    let clean = operand.trim();
    let upper = clean.to_uppercase();
    if upper == "OFFSET" || upper.starts_with("OFFSET ") || upper.starts_with("OFFSET\t") {
        return true;
    }
    // A sign before the value, as in "push -1".
    let unsigned = match clean.strip_prefix(['-', '+']) {
        Some(rest) if !rest.is_empty() => rest.trim(),
        _ => clean,
    };
    unsigned.starts_with(|c: char| c.is_ascii_digit() || c == '\'' || c == '"')
}
