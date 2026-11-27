import { describe, expect, it } from "vitest";

import en from "./en.json";
import es from "./es.json";
import { translate, translateCode } from "./index";

const placeholders = (text: string) => [...text.matchAll(/\{\d+\}/g)].map((match) => match[0]).sort();

describe("message bundles", () => {
  it("define the same keys in English and Spanish", () => {
    expect(Object.keys(es).sort()).toEqual(Object.keys(en).sort());
  });

  it("use the same placeholders in both languages", () => {
    for (const [key, text] of Object.entries(en)) {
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
      "recent.load.failed",
      "recent.save.failed",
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
});
