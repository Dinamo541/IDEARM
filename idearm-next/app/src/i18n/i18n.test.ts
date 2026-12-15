import { describe, expect, it } from "vitest";

import en from "./en.json";
import { LANGUAGES, localeOf, translate, translateCode, type Locale } from "./index";

/** Every bundle next to `en.json`, by the language its file name gives it. */
const bundles = Object.fromEntries(
  Object.entries(import.meta.glob<Record<string, string>>("./*.json", { eager: true, import: "default" })).map(([file, bundle]) => [
    file.slice(2, -".json".length),
    bundle,
  ]),
);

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
  it("are one file for each language of the picker, and no other", () => {
    expect(Object.keys(bundles).sort()).toEqual(LANGUAGES.map((language) => language.locale).sort());
  });

  it("define the keys of English in every language: none missing, none extra", () => {
    const keys = Object.keys(en).sort();
    for (const [locale, bundle] of Object.entries(bundles)) {
      const own = new Set(Object.keys(bundle));
      expect(keys.filter((key) => !own.has(key)), `missing in ${locale}`).toEqual([]);
      expect([...own].filter((key) => !(key in en)), `extra in ${locale}`).toEqual([]);
    }
  });

  it("use the placeholders of English in every language", () => {
    for (const [locale, bundle] of Object.entries(bundles)) {
      for (const [key, text] of Object.entries(en)) {
        // Spanish names its own arguments here; the other languages follow English.
        if (locale === "es" && PER_LANGUAGE_ARGUMENTS.includes(key)) continue;
        expect(placeholders(bundle[key] ?? ""), `${locale} ${key}`).toEqual(placeholders(text));
      }
    }
  });

  it("leave no message empty", () => {
    for (const [locale, bundle] of Object.entries(bundles)) {
      for (const [key, text] of Object.entries(bundle)) expect(text.trim(), `${locale} ${key}`).not.toBe("");
    }
  });

  it("name each language in its own words, and a text a language lacks is shown in English", () => {
    expect(LANGUAGES.map((language) => language.name)).toEqual(["English", "Español", "Português (Brasil)", "Italiano", "Deutsch", "日本語", "Русский", "Français"]);
    for (const { locale } of LANGUAGES) expect(translate(locale, "status.caret", 3, 14)).toContain("14");
    // A language without a bundle, as one saved by a newer build, reads as English.
    expect(translate("xx" as Locale, "status.caret", 3, 14)).toBe("Ln 3, Col 14");
    expect([localeOf("pt-BR"), localeOf("xx"), localeOf(undefined)]).toEqual(["pt-BR", "en", "en"]);
    expect(translateCode("de", "A2008", [], "syntax error")).toBe("syntax error");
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
