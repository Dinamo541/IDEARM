import { renderToStaticMarkup } from "react-dom/server";
import { describe, expect, it } from "vitest";

import type { Locale } from "../i18n";
import en from "../i18n/en.json";
import es from "../i18n/es.json";
import { AcademicView } from "./AcademicView";
import { LAYERS, createCenter, initialCenter, type Center, type CenterState } from "./center";
import { mockKnowledgeApi } from "./mockKnowledge";

/** The Academic Center over the sample knowledge base, and what it shows after a few steps. */
async function shown(locale: Locale, steps: (center: Center) => Promise<unknown>) {
  let state: CenterState = initialCenter();
  const center = createCenter(mockKnowledgeApi, () => locale, () => state, (change) => (state = { ...state, ...change }));
  await center.refresh();
  await steps(center);
  // Tags are dropped and entities decoded, so the assertions read the text a person sees.
  const html = renderToStaticMarkup(<AcademicView state={state} locale={locale} center={center} onCopy={() => undefined} />);
  const text = html.replace(/<[^>]+>/g, "\n").replace(/&#x27;/g, "'").replace(/&amp;/g, "&").replace(/&gt;/g, ">");
  return { html, text, lines: text.split("\n").map((line) => line.trim()).filter(Boolean) };
}

describe("the lists", () => {
  // AcademicCenterViewTest.theCorpusIsOfferedAsThreeLayers: the three layers of the Java product come first,
  // under the same names, followed by the layers this Academic Center adds.
  it("offers the knowledge base as layers, named in the language of the UI", async () => {
    const tabs = (lines: string[]) => lines.slice(lines.indexOf(lines.find((line) => line === "Nemónicos" || line === "Mnemonics")!)).slice(0, LAYERS.length);

    const spanish = await shown("es", async () => undefined);
    expect(tabs(spanish.lines)).toEqual(["Nemónicos", "Registros", "Operandos especiales", "Servicios de interrupción", "Excepciones", "Conceptos", "Rutas de aprendizaje"]);
    const english = await shown("en", async () => undefined);
    expect(tabs(english.lines).slice(0, 3)).toEqual(["Mnemonics", "Registers", "Special operands"]);
  });

  it("shows the filters with the one of the layer in front, and counts what is listed", async () => {
    const mnemonics = await shown("en", async () => undefined);
    expect(mnemonics.lines).toEqual(expect.arrayContaining(["Architecture:", "Dialect:", "Category:", "All Categories (3)", "Arithmetic", "3 instructions"]));
    expect(mnemonics.text).not.toContain("Reset Filters");

    const registers = await shown("es", async (center) => {
      await center.selectLayer("register");
      await center.setBitness(16);
    });
    expect(registers.lines).toEqual(expect.arrayContaining(["Arquitectura:", "Grupo de registros:", "Todos los grupos (3)", "Registros de segmento", "2 registros", "Restablecer Filtros"]));
    expect(registers.html).toContain('<option value="16" selected="">16 bits (Modo Real / DOS)</option>');
    expect(registers.lines).not.toContain("RAX");

    const concepts = await shown("en", (center) => center.selectLayer("concept"));
    expect(concepts.text).not.toContain("Category:");
    expect(concepts.lines).toContain("1 concepts");
  });

  it("lists each entry with its place in the layer and its summary in the language of the UI", async () => {
    const english = await shown("en", async () => undefined);
    expect(english.lines).toEqual(expect.arrayContaining(["MOV", "Data Transfer", "Copies the source operand into the destination."]));
    const spanish = await shown("es", async () => undefined);
    expect(spanish.lines).toEqual(expect.arrayContaining(["MOV", "Transferencia de Datos", "Copia el operando fuente en el destino."]));
  });

  it("shows the search results of every layer with their kind, in place of the layer tabs", async () => {
    const { lines, text, html } = await shown("es", (center) => center.setQuery("div"));
    expect(lines).toEqual(expect.arrayContaining(["DIV", "Instrucción", "INT 00h", "Excepción", "2 resultados"]));
    expect(text).not.toContain("Operandos especiales");
    expect(html).toContain('value="div"');
  });

  it("says so when the filters leave nothing", async () => {
    const { lines } = await shown("en", async (center) => {
      await center.selectLayer("exception");
      await center.setBitness(64);
    });
    expect(lines).toEqual(expect.arrayContaining(["0 exceptions", "Nothing matches these filters."]));
  });
});

describe("an entry", () => {
  it("shows the entry a deep link opened, with its sections titled in the language of the UI", async () => {
    const english = await shown("en", (center) => center.open("mov"));
    expect(english.lines).toEqual(
      expect.arrayContaining(["MOV", "Instruction", "Data Transfer", "16-bit ✓", "Operational Explanation", "The source is not changed and no flag is affected.", "Processor Flags Effect", "Flags are unaffected by this instruction.", "Assembly Code Example", "mov ax, bx", "Copy Example", "RELATED", "DIV"]),
    );
    const spanish = await shown("es", (center) => center.open("mov"));
    expect(spanish.lines).toEqual(
      expect.arrayContaining(["Instrucción", "Transferencia de Datos", "16 bits ✓", "Explicación Operativa y Funcionamiento", "Esta instrucción no modifica ninguna bandera.", "Ejemplo de Código Assembly", "Copiar Ejemplo", "RELACIONADO", "Volver a la lista"]),
    );
  });

  it("marks the architectures an instruction is not valid in", async () => {
    const { lines, html } = await shown("en", (center) => center.open("AAA"));
    expect(lines).toEqual(expect.arrayContaining(["16-bit ✓", "32-bit ✓", "64-bit ✗"]));
    expect(html).toContain('title="Incompatible / invalid in 64-bit architecture"');
  });

  it("shows the sources of the entry: the work and the printed page when the citation gives them", async () => {
    const { lines } = await shown("es", (center) => center.open("DIV"));
    expect(lines).toEqual(
      expect.arrayContaining([
        "Fuentes académicas y referencias",
        "Kip R. Irvine, Lenguaje ensamblador para computadoras basadas en Intel, 5th ed. · 7.4.2 · pág. 205",
        "src.irvine.5e-es#7.4.2:205",
        "vol2 · DIV",
        "src.intel-sdm.093#vol2:DIV",
        "Todas las fuentes",
      ]),
    );
  });

  it("shows a free-text citation as it is written, without a page it does not give", async () => {
    const { lines, text } = await shown("en", (center) => center.open("cpu.exc.00h"));
    expect(lines).toContain("Intel SDM Vol 3A §6.15 (Interrupt 0)");
    expect(text).not.toContain("p. ");
  });

  it("says so when an entry cites no source", async () => {
    const { lines } = await shown("en", (center) => center.open("concept.mem.segmentation"));
    expect(lines).toEqual(expect.arrayContaining(["Academic Sources and References", "This entry cites no source."]));
  });

  it("enables back and forward only when there is an entry to go to", async () => {
    const first = await shown("en", (center) => center.open("MOV"));
    expect(first.html).toMatch(/aria-label="Back" disabled=""/);
    const second = await shown("en", async (center) => {
      await center.open("MOV");
      await center.open("DIV");
    });
    expect(second.html).not.toMatch(/aria-label="Back" disabled=""/);
    expect(second.html).toMatch(/aria-label="Forward" disabled=""/);
  });
});

describe("the sources page", () => {
  it("lists a reference work with the data the reference list gives, in both languages", async () => {
    const english = await shown("en", (center) => center.showSources());
    expect(english.lines).toEqual(
      expect.arrayContaining(["Sources", "Reference works", "Lenguaje ensamblador para computadoras basadas en Intel", "Consulted and verified", "Author:", "Kip R. Irvine", "Edition:", "5th ed.", "Copy consulted:", "756 PDF pages; PDF page = printed page + 32", "Annex G section:", "G.2.1", "Cited 4 times by the knowledge base"]),
    );
    const spanish = await shown("es", (center) => center.showSources());
    expect(spanish.lines).toEqual(expect.arrayContaining(["Fuentes", "Obras de referencia", "Consultada y verificada", "Autor:", "Edición:", "5th ed.", "Citada 4 veces por la base de conocimiento"]));
  });

  it("lists a work only the entries cite by its citations, without edition or page data", async () => {
    const { lines, html } = await shown("en", (center) => center.showSources());
    const start = lines.indexOf("Other works the entries cite");
    const cited = lines.slice(start);

    expect(start).toBeGreaterThan(0);
    expect(cited).toEqual(expect.arrayContaining(["src.intel-sdm.093", "src.intel-sdm.093#vol2:MOV", "Irvine Assembly Language", "Irvine Assembly Language §7.4"]));
    for (const label of ["Author:", "Edition:", "Copy consulted:", "Revision:"]) expect(cited, label).not.toContain(label);
    expect(html).not.toContain("undefined");
  });
});

describe("texts", () => {
  it("never shows a code where a text is expected", async () => {
    const pages = [
      await shown("en", async () => undefined),
      await shown("es", (center) => center.open("DIV")),
      await shown("en", (center) => center.open("x86.reg.ax")),
      await shown("es", (center) => center.showSources()),
    ];
    for (const { text } of pages) {
      expect(text).not.toMatch(/academic\.[a-z]/);
      expect(text).not.toContain("{0}");
    }
  });

  it("has a text in both languages for every layer, kind and section the view titles by code", () => {
    const keys = [...LAYERS.flatMap((layer) => [`academic.layer.${layer}`, `academic.kind.${layer}`, `academic.count.${layer}`])];
    for (const key of keys) {
      expect(en, key).toHaveProperty([key]);
      expect(es, key).toHaveProperty([key]);
    }
  });
});
