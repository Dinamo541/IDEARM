import { describe, expect, it } from "vitest";

import type { Diagnostic } from "../contract/generated/Diagnostic";
import { DIRECTIVES, INSTRUCTIONS, NUMBER_PATTERNS, REGISTERS, asmLanguage } from "./asmLanguage";
import { diagnosticToMarker } from "./markers";
import { TEXT_OPTIONS, indentationFor } from "./textOptions";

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

/** The JSON files of one folder of the backend's knowledge corpus, flattened. */
const corpus = <T>(files: Record<string, T[]>) => Object.values(files).flat();
const CATALOG_INSTRUCTIONS = corpus(
  import.meta.glob<Array<{ mnemonic: string; aliases: Array<{ name: string }> }>>(
    "../../../crates/idearm-language/resources/knowledge/semantic/instructions/*.json",
    { eager: true, import: "default" },
  ),
);
const CATALOG_REGISTERS = corpus(
  import.meta.glob<Array<{ name: string; views?: Array<{ name: string }> }>>(
    "../../../crates/idearm-language/resources/knowledge/semantic/registers/*.json",
    { eager: true, import: "default" },
  ),
);
const CATALOG_SYNTAX = corpus(
  import.meta.glob<Array<{ token: string; syntaxClass: string }>>(
    "../../../crates/idearm-language/resources/knowledge/semantic/syntax/*.json",
    { eager: true, import: "default" },
  ),
);

/** The colour the grammar gives a word of the catalog, or null when it has none for it. */
function colourOf(word: string): string | null {
  const lower = word.toLowerCase();
  if (INSTRUCTIONS.includes(lower)) return "instruction";
  if (REGISTERS.includes(lower)) return "register";
  if (DIRECTIVES.includes(lower) || (asmLanguage.dotDirectives as string[]).includes(lower)) return "directive";
  // The rules of the tokenizer for .386, %macro and @data, and the location counters.
  if (/^\.[0-9]+p?$/.test(lower) || /^%[a-z]+$/.test(lower) || /^@[a-z]+$/.test(lower)) return "directive";
  if (lower === "$" || lower === "$$") return "identifier";
  return null;
}

describe("one grammar for the three dialects", () => {
  it("colours every instruction of the catalog, and its aliases, as an instruction", () => {
    const words = CATALOG_INSTRUCTIONS.flatMap((entry) => [entry.mnemonic, ...entry.aliases.map((alias) => alias.name)]);
    expect(words.length).toBeGreaterThan(290);
    expect(words.filter((word) => colourOf(word) !== "instruction")).toEqual([]);
  });

  it("colours every register of the catalog, and its narrower views, as a register", () => {
    const names = CATALOG_REGISTERS.flatMap((register) => [register.name, ...(register.views ?? []).map((view) => view.name)]);
    expect(names.length).toBeGreaterThan(50);
    expect(names.filter((name) => colourOf(name) !== "register")).toEqual([]);
  });

  it("colours every directive, operator, type and keyword of TASM, MASM and NASM", () => {
    // Brackets and colons are not words: the tokenizer has its own rules for them.
    const words = CATALOG_SYNTAX.filter((entry) => /[a-z$]/i.test(entry.token));
    expect(words.length).toBeGreaterThan(100);
    expect(words.filter((entry) => colourOf(entry.token) === null).map((entry) => entry.token)).toEqual([]);
    expect(words.filter((entry) => ["instruction", "register"].includes(colourOf(entry.token) ?? "")).map((entry) => entry.token)).toEqual([]);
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

describe("white space in the editor", () => {
  it("writes a tab character for the Tab key in Assembly sources and keeps spaces elsewhere", () => {
    for (const path of ["src/main.asm", "LIB\MACROS.INC", "boot.s", "io.mac"]) {
      expect(indentationFor(path)).toEqual({ insertSpaces: false, tabSize: 4 });
    }
    expect(indentationFor("idearm.toml")).toBeNull();
    expect(indentationFor("notes.txt")).toBeNull();
    expect(TEXT_OPTIONS.insertSpaces).toBe(true);
  });

  it("draws tabs and spaces only inside the selection", () => {
    expect(TEXT_OPTIONS.renderWhitespace).toBe("selection");
    expect(TEXT_OPTIONS.tabSize).toBe(4);
  });
});
