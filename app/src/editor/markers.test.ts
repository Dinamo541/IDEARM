import { describe, expect, it } from "vitest";

import type { Diagnostic } from "../contract/generated/Diagnostic";
import { diagnosticToMarker, localizeDiagnostic } from "./markers";

const unknown: Diagnostic = {
  severity: "error",
  code: "lint.unknown-instruction",
  message: "No instruction is called 'MOVE'.",
  location: { path: "src/main.asm", line: 3, column: 5, length: 4 },
  tool: "idearm-lint",
  rawLine: "move",
  arguments: ["MOVE"],
};

describe("editor markers", () => {
  it("speak the language of the UI", () => {
    const spanish = localizeDiagnostic("es", unknown);
    expect(spanish.message).toBe("Ninguna instrucción se llama MOVE.");
    expect(diagnosticToMarker(spanish, 10, () => 20)).toMatchObject({ message: spanish.message, startLineNumber: 3, startColumn: 5, endColumn: 9 });
    expect(localizeDiagnostic("en", unknown).message).toBe("No instruction is called MOVE.");
  });

  it("keep the tool's own message for a code the bundles do not have", () => {
    const assembler = { ...unknown, code: "A2008", message: "syntax error" };
    expect(localizeDiagnostic("es", assembler)).toBe(assembler);
  });
});
