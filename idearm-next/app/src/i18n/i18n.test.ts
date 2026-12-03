import { describe, expect, it } from "vitest";

import en from "./en.json";
import es from "./es.json";
import { translate, translateCode } from "./index";

const placeholders = (text: string) => [...text.matchAll(/\{\d+\}/g)].map((match) => match[0]).sort();

/** Codes whose arguments carry one text per language, so each bundle uses a different one. */
const PER_LANGUAGE_ARGUMENTS = ["diagnostic.lint.addressing.invalid"];

/** Every `lint.*` code the linter of the backend can report, read from its sources. */
function lintCodes(): string[] {
  const sources = Object.values(
    import.meta.glob<string>("../../../crates/idearm-language/src/linter/*.rs", { query: "?raw", import: "default", eager: true }),
  );
  return [...new Set(sources.flatMap((source) => [...source.matchAll(/"(lint\.[a-z0-9.-]+)"/g)].map((match) => match[1])))].sort();
}

describe("message bundles", () => {
  it("define the same keys in English and Spanish", () => {
    expect(Object.keys(es).sort()).toEqual(Object.keys(en).sort());
  });

  it("use the same placeholders in both languages", () => {
    for (const [key, text] of Object.entries(en)) {
      if (PER_LANGUAGE_ARGUMENTS.includes(key)) continue;
      expect(placeholders((es as Record<string, string>)[key]), key).toEqual(placeholders(text));
    }
  });

  it("leave no message empty", () => {
    for (const bundle of [en, es]) {
      for (const [key, text] of Object.entries(bundle)) expect(text.trim(), key).not.toBe("");
    }
  });
});

describe("translate", () => {
  it("fills positional arguments", () => {
    expect(translate("en", "status.caret", 3, 14)).toBe("Ln 3, Col 14");
    expect(translate("es", "status.project.opened", "HELLO")).toBe("Se abrió HELLO");
  });

  it("keeps a placeholder that has no argument", () => {
    expect(translate("en", "status.saved")).toBe("Saved {0}");
  });

  it("translates a backend code, and keeps the backend's message for a code without text", () => {
    expect(translateCode("es", "debug.external.unsupported", ["nasm"], "fallback")).toBe(
      "La cadena de herramientas nasm no tiene un depurador de DOS. Elija el emulador 8086 integrado en las Propiedades del proyecto.",
    );
    expect(translateCode("en", "debug.external.unsupported", ["nasm"], "fallback")).toContain("The nasm toolchain");
    expect(translateCode("en", "A2008", [], "syntax error")).toBe("syntax error");
  });

  it("has a text in both languages for every code the shell reports to the user", () => {
    const codes = [
      "file.outside-project",
      "file.path.relative",
      "file.write.unmappable",
      "file.read.failed",
      "file.write.failed",
      "file.resolve.failed",
      "explorer.create.failed",
      "explorer.delete.failed",
      "explorer.entry.missing",
      "explorer.list.failed",
      "explorer.path.outside",
      "explorer.rename.failed",
      "explorer.trash.failed",
      "explorer.trash.unavailable",
      "explorer.watch.failed",
      "recent.load.failed",
      "recent.save.failed",
      "tools.folder.missing",
      "tools.save.failed",
      "terminal.closed",
      "terminal.launch.failed",
      "task.unknown",
      "task.not-debugging",
      "task.crashed",
    ];
    for (const code of codes) {
      expect(translateCode("en", code, ["a", "b", "c"], "fallback"), code).not.toBe("fallback");
      expect(translateCode("es", code, ["a", "b", "c"], "fallback"), code).not.toBe("fallback");
    }
    expect(translateCode("es", "file.outside-project", ["../x.txt"], "fallback")).toBe("../x.txt no está dentro del proyecto.");
  });

  it("has a text in both languages for every code the linter can report", () => {
    const codes = lintCodes();
    expect(codes.length).toBeGreaterThanOrEqual(13);
    expect(codes).toContain("lint.missing-exit");
    for (const code of codes) {
      expect(translateCode("en", code, ["a", "b", "c"], "fallback"), code).not.toBe("fallback");
      expect(translateCode("es", code, ["a", "b", "c"], "fallback"), code).not.toBe("fallback");
    }
    expect(translateCode("es", "lint.unknown-instruction-suggestion", ["MOVE", "MOV"], "fallback")).toBe(
      "Ninguna instrucción se llama MOVE. ¿Quisiste decir MOV?",
    );
    // The reason of an invalid addressing mode arrives in both languages.
    expect(translateCode("es", "lint.addressing.invalid", ["two bases", "dos bases"], "fallback")).toBe(
      "Modo de direccionamiento no válido: dos bases",
    );
  });

  it("says in both languages that the program to debug could not be read", () => {
    expect(translateCode("en", "debug.executable.unreadable", ["main.exe"], "fallback")).toBe("The program main.exe could not be read.");
    expect(translateCode("es", "debug.executable.unreadable", ["main.exe"], "fallback")).toBe("No se pudo leer el programa main.exe.");
  });
});
