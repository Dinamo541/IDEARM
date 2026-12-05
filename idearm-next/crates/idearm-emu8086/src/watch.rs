//! Watch expressions, written as in the source: a register (`ax`, `AL`), a number (`100h - 1`),
//! or a memory operand (`[BX+2]`, `byte [bp+2]`, `[DS:12h]`).
//!
//! The emulator has no symbol table, so a label is not an expression it can read.

use crate::memory::RealModeMemory;
use crate::registers::CpuRegisters;

/// Evaluates `expression` and formats the value as `decimal (0xHEX)`, two hexadecimal digits for
/// a byte and four for a word. `None` when the expression is not one the emulator can read.
pub fn evaluate(expression: &str, registers: &CpuRegisters, memory: &RealModeMemory) -> Option<String> {
    let text = expression.trim().to_ascii_lowercase();
    if let Some(value) = byte_register(&text, registers) {
        return Some(format_byte(value));
    }

    // A size (`byte`, `word`, with or without `ptr`) only means something in front of a memory
    // operand, which reads a word when none is given.
    let (wide, operand) = match size_prefix(&text) {
        Some((wide, operand)) => (wide, operand),
        None if text.starts_with('[') => (true, text.as_str()),
        None => return sum(&text, registers).map(|sum| format_word(sum.value)),
    };
    let address = operand.strip_prefix('[')?.strip_suffix(']')?;
    let (segment, address) = match address.split_once(':') {
        Some((name, rest)) => (Some(segment_register(name.trim(), registers)?), rest),
        None => (None, address),
    };
    let sum = sum(address, registers)?;
    // BP addresses the stack segment, as on a real 8086.
    let segment = segment.unwrap_or(if sum.uses_bp { registers.ss } else { registers.ds });
    Some(if wide {
        format_word(memory.read16(segment, sum.value))
    } else {
        format_byte(memory.read8(segment, sum.value))
    })
}

/// Splits `byte [..]`, `word ptr [..]` and the like into the width and the bracketed operand.
fn size_prefix(text: &str) -> Option<(bool, &str)> {
    let (wide, rest) = match (text.strip_prefix("byte"), text.strip_prefix("word")) {
        (Some(rest), _) => (false, rest),
        (_, Some(rest)) => (true, rest),
        _ => return None,
    };
    let rest = rest.trim_start();
    let rest = rest.strip_prefix("ptr").map_or(rest, str::trim_start);
    rest.starts_with('[').then_some((wide, rest))
}

fn format_byte(value: u8) -> String {
    format!("{value} (0x{value:02X})")
}

fn format_word(value: u16) -> String {
    format!("{value} (0x{value:04X})")
}

struct Sum {
    value: u16,
    uses_bp: bool,
}

/// Terms joined by `+` and `-`, in 16-bit arithmetic.
fn sum(text: &str, registers: &CpuRegisters) -> Option<Sum> {
    let mut total = Sum {
        value: 0,
        uses_bp: false,
    };
    let mut negative = false;
    let mut term = String::new();
    let mut expects_term = true;

    let mut add = |term: &mut String, negative: bool| -> Option<()> {
        let name = term.as_str();
        let value = match word_register(name, registers).or_else(|| byte_register(name, registers).map(u16::from)) {
            Some(value) => {
                total.uses_bp |= name == "bp";
                value
            }
            None => number(name)?,
        };
        total.value = if negative {
            total.value.wrapping_sub(value)
        } else {
            total.value.wrapping_add(value)
        };
        term.clear();
        Some(())
    };

    for c in text.chars().filter(|c| !c.is_whitespace()) {
        match c {
            '+' | '-' if expects_term => {
                // A sign in front of a term.
                negative ^= c == '-';
            }
            '+' | '-' => {
                add(&mut term, negative)?;
                negative = c == '-';
                expects_term = true;
            }
            _ => {
                term.push(c);
                expects_term = false;
            }
        }
    }
    add(&mut term, negative)?;
    Some(total)
}

fn word_register(name: &str, registers: &CpuRegisters) -> Option<u16> {
    Some(match name {
        "ax" => registers.ax,
        "bx" => registers.bx,
        "cx" => registers.cx,
        "dx" => registers.dx,
        "si" => registers.si,
        "di" => registers.di,
        "bp" => registers.bp,
        "sp" => registers.sp,
        "ip" => registers.ip,
        "flags" => registers.flags,
        _ => return segment_register(name, registers),
    })
}

fn segment_register(name: &str, registers: &CpuRegisters) -> Option<u16> {
    Some(match name {
        "cs" => registers.cs,
        "ds" => registers.ds,
        "es" => registers.es,
        "ss" => registers.ss,
        _ => return None,
    })
}

fn byte_register(name: &str, registers: &CpuRegisters) -> Option<u8> {
    Some(match name {
        "al" => registers.al(),
        "ah" => registers.ah(),
        "bl" => registers.bl(),
        "bh" => registers.bh(),
        "cl" => registers.cl(),
        "ch" => registers.ch(),
        "dl" => registers.dl(),
        "dh" => registers.dh(),
        _ => return None,
    })
}

/// A number as an assembler reads it: `12h`, `0x12`, `1010b` or decimal. It starts with a digit,
/// which is what tells `0AFh` from a name.
fn number(text: &str) -> Option<u16> {
    if !text.starts_with(|c: char| c.is_ascii_digit()) {
        return None;
    }
    let (digits, radix) = if let Some(hex) = text.strip_prefix("0x") {
        (hex, 16)
    } else if let Some(hex) = text.strip_suffix('h') {
        (hex, 16)
    } else if let Some(binary) = text.strip_suffix('b') {
        (binary, 2)
    } else {
        (text.strip_suffix('d').unwrap_or(text), 10)
    };
    u32::from_str_radix(digits, radix)
        .ok()
        .and_then(|value| u16::try_from(value).ok())
}
