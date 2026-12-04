import { renderToStaticMarkup } from "react-dom/server";
import { describe, expect, it } from "vitest";

import type { Locale } from "../i18n";
import en from "../i18n/en.json";
import es from "../i18n/es.json";
import { AcademicView } from "./AcademicView";
import { LAYERS, SEARCH_LIMIT, createCenter, initialCenter, neutralFilter, type Center, type CenterState } from "./center";
import { mockKnowledgeApi } from "./mockKnowledge";

/** The Academic Center over the sample knowledge base, and what it shows after a few steps. */
async function shown(locale: Locale, steps: (center: Center) => Promise<unknown>) {
  let state: CenterState = initialCenter();
  const center = createCenter(mockKnowledgeApi, () => locale, () => state, (change) => (state = { ...state, ...change }));
  await center.refresh();
  await steps(center);
  // Tags are dropped and entities decoded, so the assertions read the text a person sees.
  const html = renderToStaticMarkup(
    <AcademicView state={state} locale={locale} center={center} onCopy={() => undefined} onOpenExample={() => undefined} />,
  );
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
    expect(mnemonics.lines).toEqual(
      expect.arrayContaining(["Architecture:", "CPU:", "All CPUs", "80386", "Dialect:", "Runs on:", "Any backend", "Built-in 8086 emulator", "Category:", "All Categories (5)", "Arithmetic", "5 instructions"]),
    );
    expect(mnemonics.text).not.toContain("Reset Filters");

    const registers = await shown("es", async (center) => {
      await center.selectLayer("register");
      await center.setBitness(16);
    });
    expect(registers.lines).toEqual(expect.arrayContaining(["Arquitectura:", "Grupo de registros:", "Todos los grupos (3)", "Registros de segmento", "2 registros", "Restablecer filtros", "Se ejecuta en:", "Emulador 8086 integrado", "Todas las CPU"]));
    expect(registers.html).toContain('<option value="16" selected="">16 bits (modo real / DOS)</option>');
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
      await center.selectLayer("service");
      await center.setBitness(64);
    });
    expect(lines).toEqual(expect.arrayContaining(["0 services", "Nothing matches these filters."]));
  });

  it("shows the CPU and the backend that are chosen", async () => {
    const { html, lines } = await shown("es", async (center) => {
      await center.setCpu("8086");
      await center.setBackend("emu8086");
    });
    expect(html).toContain('<option value="8086" selected="">8086</option>');
    expect(html).toContain('<option value="emu8086" selected="">Emulador 8086 integrado</option>');
    expect(lines).toContain("3 instrucciones");
    expect(lines).not.toContain("BSF");
    expect(lines).not.toContain("FSQRT");
  });

  // Review point 5: what places an entry in its layer is never a raw code or an English caption.
  it("titles the place of a service, a concept and a path in the language of the UI", async () => {
    const place = async (locale: Locale, layer: "service" | "exception" | "concept" | "path") => (await shown(locale, (center) => center.selectLayer(layer))).lines;

    expect(await place("es", "service")).toContain("DOS · Servicio del núcleo de MS-DOS");
    expect(await place("en", "service")).toContain("DOS · MS-DOS kernel service");
    expect(await place("es", "exception")).toContain("CPU · Excepción de la CPU o fallo de hardware");
    expect(await place("es", "concept")).toContain("Memoria");
    expect(await place("es", "path")).toContain("Nivel básico");
    for (const layer of ["service", "exception", "concept", "path"] as const) {
      expect((await place("es", layer)).join("\n"), layer).not.toMatch(/[A-Z]{3,}_[A-Z]|BASIC|MEMORY/);
    }
  });

  // Review point 8: a search that fills its limit has more results than it shows.
  it("does not present a capped search as a total", async () => {
    const center = createCenter(mockKnowledgeApi, () => "en", initialCenter, () => undefined);
    const result = (index: number) => ({ id: `id.${index}`, title: `T${index}`, subtitle: "", subtitleCode: null, kind: "instruction", summary: "", score: 0 });
    const render = (count: number, locale: Locale) => {
      const state: CenterState = { ...initialCenter(), filter: { ...neutralFilter(), query: "t" }, results: Array.from({ length: count }, (_, index) => result(index)) };
      return renderToStaticMarkup(<AcademicView state={state} locale={locale} center={center} />);
    };

    expect(render(SEARCH_LIMIT, "en")).toContain(`First ${SEARCH_LIMIT} results`);
    expect(render(SEARCH_LIMIT, "es")).toContain(`Primeros ${SEARCH_LIMIT} resultados`);
    expect(render(SEARCH_LIMIT - 1, "en")).toContain(`${SEARCH_LIMIT - 1} results`);
    expect(render(SEARCH_LIMIT - 1, "en")).not.toContain("First");
  });
});

describe("an entry", () => {
  it("shows the entry a deep link opened, with its sections titled in the language of the UI", async () => {
    const english = await shown("en", (center) => center.open("mov"));
    expect(english.lines).toEqual(
      expect.arrayContaining(["MOV", "Instruction", "Data Transfer", "16-bit ✓", "Operational Explanation", "The source is not changed and no flag is affected.", "Processor Flags Effect", "Flags are unaffected by this instruction.", "Assembly Code Example", "mov ax, bx", "Copy Example", "Open as Project", "RELATED", "DIV"]),
    );
    const spanish = await shown("es", (center) => center.open("mov"));
    expect(spanish.lines).toEqual(
      expect.arrayContaining(["Instrucción", "Transferencia de Datos", "16 bits ✓", "Explicación del funcionamiento", "Esta instrucción no modifica ninguna bandera.", "Ejemplo de código ensamblador", "Copiar ejemplo", "Abrir como proyecto", "RELACIONADO", "Volver a la lista"]),
    );
  });

  it("marks the architectures an instruction is not valid in", async () => {
    const { lines, html } = await shown("en", (center) => center.open("AAA"));
    expect(lines).toEqual(expect.arrayContaining(["16-bit ✓", "32-bit ✓", "64-bit ✗"]));
    expect(html).toContain('title="Not valid in the 64-bit architecture"');
  });

  it("shows the sources of the entry: the work and the printed page when the citation gives them", async () => {
    const { lines } = await shown("es", (center) => center.open("DIV"));
    expect(lines).toEqual(
      expect.arrayContaining([
        "Fuentes académicas y referencias",
        "Kip R. Irvine, Lenguaje ensamblador para computadoras basadas en Intel, 5th ed. · 7.4.2 · pág. 205",
        "Consultada y verificada",
        "src.irvine.5e-es#7.4.2:205",
        "src.intel-sdm.093#vol2:DIV",
        "Todas las fuentes",
      ]),
    );
  });

  // Review point 4: a citation of a work annex G did not consult says so, and so does an inferred link.
  it("shows how far the cited work was consulted, and marks a link the reference list does not state", async () => {
    const spanish = await shown("es", (center) => center.open("DIV"));
    const at = spanish.lines.indexOf("Intel SDM, volume 2 (PDF) · vol2 · DIV");
    expect(at).toBeGreaterThan(0);
    expect(spanish.lines.slice(at + 1, at + 4)).toEqual(["Por localizar", "Vínculo inferido del identificador de la fuente: la lista de referencias no lo declara.", "src.intel-sdm.093#vol2:DIV"]);
    expect(spanish.text).not.toMatch(/volume 2[^\n]*\n+Consultada/);
    // The identifier annex G gives is not marked: only one link of this entry is inferred.
    expect(spanish.lines.filter((line) => line.startsWith("Vínculo inferido"))).toHaveLength(1);

    const english = await shown("en", (center) => center.open("DIV"));
    expect(english.lines).toEqual(expect.arrayContaining(["To be located", "Link inferred from the identifier of the source: the reference list does not state it."]));
    // A citation of a volume the annex has no record of carries neither a work nor a status.
    const other = await shown("en", (center) => center.open("x86.reg.ax"));
    expect(other.lines).toContain("vol1 · 3.4.1");
    expect(other.text).not.toContain("Consulted");
    expect(other.text).not.toContain("inferred");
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
      expect.arrayContaining(["Sources", "Reference works", "Lenguaje ensamblador para computadoras basadas en Intel", "Consulted and verified", "Author:", "Kip R. Irvine", "Edition:", "5th ed.", "Copy consulted:", "756 PDF pages; PDF page = printed page + 32", "Annex G section:", "G.2.1", "Citations in the knowledge base: 4"]),
    );
    const spanish = await shown("es", (center) => center.showSources());
    expect(spanish.lines).toEqual(expect.arrayContaining(["Fuentes", "Obras de referencia", "Consultada y verificada", "Autor:", "Edición:", "5th ed.", "Citas en la base de conocimiento: 4"]));
  });

  it("lists a work only the entries cite by its citations, without edition or page data", async () => {
    const { lines, html } = await shown("en", (center) => center.showSources());
    const start = lines.indexOf("Other works the entries cite");
    const cited = lines.slice(start);

    expect(start).toBeGreaterThan(0);
    expect(cited).toEqual(expect.arrayContaining(["src.intel-sdm.093", "src.intel-sdm.093#vol1:3.4.1", "Irvine Assembly Language", "Irvine Assembly Language §7.4"]));
    expect(cited.join("\n")).not.toContain("#vol2");
    expect(cited).not.toContain("To be located");
    for (const label of ["Author:", "Edition:", "Copy consulted:", "Revision:"]) expect(cited, label).not.toContain(label);
    expect(html).not.toContain("undefined");
  });
});

describe("the sources page and what annex G did not consult", () => {
  it("lists the volume 2 of the Intel manual as not consulted, with its link marked as inferred", async () => {
    const { lines } = await shown("en", (center) => center.showSources());
    const start = lines.indexOf("Intel SDM, volume 2 (PDF)");
    const end = lines.indexOf("Other works the entries cite");
    const record = lines.slice(start, end);

    expect(start).toBeGreaterThan(0);
    expect(record).toEqual(expect.arrayContaining(["To be located", "Link inferred from the identifier of the source: the reference list does not state it.", "src.intel-sdm.093#vol2:MOV"]));
    expect(record).not.toContain("Consulted and verified");
    // Irvine's identifier is the one the annex gives: its record has no such mark.
    expect(lines.slice(0, start).join("\n")).not.toContain("inferred");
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
