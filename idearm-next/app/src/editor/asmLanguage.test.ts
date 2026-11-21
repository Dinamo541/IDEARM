import { describe, expect, it } from "vitest";

import type { Diagnostic } from "../contract/generated/Diagnostic";
import { DIRECTIVES, INSTRUCTIONS, NUMBER_PATTERNS, REGISTERS, asmLanguage } from "./asmLanguage";
import { diagnosticToMarker } from "./markers";

/** The pattern the tokenizer would pick: the first one, in order, that matches the whole literal. */
function numberKind(literal: string): string | null {
  const found = Object.entries(NUMBER_PATTERNS).find(([, pattern]) => new RegExp(`^(?:${pattern.source})$`, "i").test(literal));
  return found ? found[0] : null;
}

describe("asm number literals", () => {
  it.each([
    ["4C00h", "hexSuffix"],
    ["0bh", "hexSuffix"],
    ["0FFFFH", "hexSuffix"],
    ["0x1F", "hexPrefix"],
    ["$0FF", "hexDollar"],
    ["0b1010", "binaryPrefix"],
    ["101b", "binarySuffix"],
    ["1111_0000b", "binarySuffix"],
    ["777o", "octal"],
    ["17q", "octal"],
    ["3.14", "float"],
    ["13", "decimal"],
    ["100d", "decimal"],
  ])("reads %s as %s", (literal, kind) => {
    expect(numberKind(literal)).toBe(kind);
  });

  it.each(["h12", "FFh", "mov", "12g"])("does not read %s as a number", (text) => {
    expect(numberKind(text)).toBeNull();
  });
});

describe("asm word lists", () => {
  it("are lower case, as a case-insensitive Monarch grammar requires", () => {
    for (const word of [...INSTRUCTIONS, ...REGISTERS, ...DIRECTIVES]) expect(word).toBe(word.toLowerCase());
  });

  it("give every word one family", () => {
    const instructions = new Set(INSTRUCTIONS);
    const registers = new Set(REGISTERS);
    expect(REGISTERS.filter((word) => instructions.has(word))).toEqual([]);
    expect(DIRECTIVES.filter((word) => instructions.has(word) || registers.has(word))).toEqual([]);
  });

  it("cover the three dialects", () => {
    expect(INSTRUCTIONS).toEqual(expect.arrayContaining(["mov", "int", "loop", "movsb", "syscall"]));
    expect(REGISTERS).toEqual(expect.arrayContaining(["ax", "eax", "rax", "ds"]));
    expect(DIRECTIVES).toEqual(expect.arrayContaining(["proc", "endp", "assume", "invoke", "section", "times"]));
    expect(asmLanguage.dotDirectives).toEqual(expect.arrayContaining([".model", ".data", ".code"]));
  });
});

describe("diagnosticToMarker", () => {
  const diagnostic = (location: Diagnostic["location"]): Diagnostic => ({
    severity: "error",
    code: "tasm.undefined-symbol",
    message: "Undefined symbol: COUNT",
    location,
    tool: "tasm",
    rawLine: "",
    arguments: [],
  });
  const lineEnd = () => 21;

  it("marks the reported span", () => {
    const marker = diagnosticToMarker(diagnostic({ path: "main.asm", line: 4, column: 9, length: 5 }), 10, lineEnd);
    expect(marker).toMatchObject({ severity: 8, startLineNumber: 4, startColumn: 9, endLineNumber: 4, endColumn: 14 });
  });

  it("covers the whole line when the tool gives no column", () => {
    const marker = diagnosticToMarker(diagnostic({ path: "main.asm", line: 4, column: null, length: null }), 10, lineEnd);
    expect(marker).toMatchObject({ startColumn: 1, endColumn: 21 });
  });

  it("puts a diagnostic without a line, or past the end, on a real line", () => {
    expect(diagnosticToMarker(diagnostic(null), 10, lineEnd).startLineNumber).toBe(1);
    const pastEnd = diagnosticToMarker(diagnostic({ path: "main.asm", line: 99, column: null, length: null }), 10, lineEnd);
    expect(pastEnd.startLineNumber).toBe(10);
  });
});
