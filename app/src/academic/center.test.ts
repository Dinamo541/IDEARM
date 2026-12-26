import { describe, expect, it } from "vitest";

import type { KnowledgeFilter } from "../contract/generated/KnowledgeFilter";
import {
  LAYERS,
  canGoBack,
  centerKeyAction,
  canGoForward,
  createCenter,
  facetOf,
  initialCenter,
  isFilterActive,
  neutralFilter,
  type CenterState,
  type KnowledgeApi,
} from "./center";
import { strokeOf } from "../commands/registry";
import { mockKnowledgeApi } from "./mockKnowledge";

/** A center over the sample knowledge base, with the calls it makes to the backend. */
function setup(language = "en") {
  let state: CenterState = initialCenter();
  let locale = language;
  const calls: string[] = [];
  const api: KnowledgeApi = {
    searchKnowledge: (query, limit, where, filter) => {
      calls.push(`search:${query}:${where}:${filter.bitness}`);
      return mockKnowledgeApi.searchKnowledge(query, limit, where, filter);
    },
    browseKnowledge: (kind, filter, where) => {
      calls.push(`browse:${kind}:${where}`);
      return mockKnowledgeApi.browseKnowledge(kind, filter, where);
    },
    knowledgeEntry: (reference, where, filter) => {
      calls.push(`entry:${reference}:${where}`);
      return mockKnowledgeApi.knowledgeEntry(reference, where, filter);
    },
    knowledgeSources: () => {
      calls.push("sources");
      return mockKnowledgeApi.knowledgeSources();
    },
  };
  const center = createCenter(api, () => locale, () => state, (change) => (state = { ...state, ...change }));
  const titles = () => (state.catalog?.items ?? state.results ?? []).map((item) => item.title);
  return { center, calls, titles, state: () => state, setLocale: (next: string) => (locale = next) };
}

describe("layers and filters", () => {
  it("lists the first layer, and each layer lists its own entries", async () => {
    const { center, titles, state } = setup();
    await center.refresh();
    expect(state().layer).toBe("instruction");
    expect(titles()).toEqual(["MOV", "DIV", "AAA", "BSF", "FSQRT"]);

    await center.selectLayer("register");
    expect(titles()).toEqual(["AX", "RAX", "DS"]);
    await center.selectLayer("exception");
    expect(titles()).toEqual(["INT 00h"]);
    await center.selectLayer("path");
    expect(titles()).toEqual(["1. Reading an Instruction"]);
  });

  it("narrows every layer by architecture: 64-bit hides AAA, 16-bit hides RAX", async () => {
    const { center, titles } = setup();
    await center.setBitness(64);
    expect(titles()).toEqual(["MOV", "DIV", "BSF", "FSQRT"]);

    await center.setBitness(16);
    await center.selectLayer("register");
    expect(titles()).toEqual(["AX", "DS"]);
  });

  it("narrows the syntax layer by dialect", async () => {
    const { center, titles } = setup();
    await center.selectLayer("syntax");
    await center.setDialect("MASM");
    expect(titles()).toEqual([".MODEL"]);
  });

  it("keeps a filter of its own for each layer, and one layer's filter does not narrow another", async () => {
    const { center, titles, state } = setup();
    await center.refresh();
    await center.setFacet("ARITHMETIC");
    expect(titles()).toEqual(["DIV", "AAA"]);

    await center.selectLayer("register");
    expect(titles()).toEqual(["AX", "RAX", "DS"]);
    expect(facetOf(state().filter, "register")).toBeNull();
    await center.setFacet("G3_SEGMENT");
    expect(titles()).toEqual(["DS"]);

    await center.selectLayer("instruction");
    expect(facetOf(state().filter, "instruction")).toBe("ARITHMETIC");
    expect(titles()).toEqual(["DIV", "AAA"]);
    // A layer without a filter of its own ignores the request.
    await center.selectLayer("concept");
    await center.setFacet("ARITHMETIC");
    expect(titles()).toEqual(["Segmentation"]);
  });

  it("offers the values of the layer's filter in the language of the UI", async () => {
    const spanish = setup("es");
    await spanish.center.selectLayer("register");
    expect(spanish.state().catalog?.facets).toContainEqual({ value: "G3_SEGMENT", label: "Registros de segmento" });
    expect(spanish.state().catalog?.total).toBe(3);
  });

  it("resets every filter at once", async () => {
    const { center, state, titles } = setup();
    await center.setBitness(64);
    await center.setDialect("NASM");
    await center.setCpu("80386");
    await center.setBackend("emu8086");
    await center.setFacet("ARITHMETIC");
    await center.setQuery("div");
    expect(isFilterActive(state().filter)).toBe(true);

    await center.resetFilters();
    expect(state().filter).toEqual(neutralFilter());
    expect(isFilterActive(state().filter)).toBe(false);
    expect(titles()).toEqual(["MOV", "DIV", "AAA", "BSF", "FSQRT"]);
  });

  it("counts a blank search box as no filter", () => {
    expect(isFilterActive({ ...neutralFilter(), query: "   " })).toBe(false);
    const changes: Array<Partial<KnowledgeFilter>> = [{ query: "x" }, { bitness: 16 }, { cpu: "8086" }, { dialect: "TASM" }, { backend: "emu8086" }, { category: "A" }, { registerGroup: "G" }, { syntaxClass: "D" }];
    for (const change of changes) expect(isFilterActive({ ...neutralFilter(), ...change }), JSON.stringify(change)).toBe(true);
  });
});

describe("search", () => {
  it("searches across every layer while the box has text, and lists the layer again when it is cleared", async () => {
    const { center, titles, state, calls } = setup();
    await center.setQuery("div");
    expect(state().catalog).toBeNull();
    expect(titles()).toEqual(["DIV", "INT 00h"]);
    expect(state().results?.map((result) => result.kind)).toEqual(["instruction", "exception"]);

    await center.setQuery("");
    expect(state().results).toBeNull();
    expect(titles()).toEqual(["MOV", "DIV", "AAA", "BSF", "FSQRT"]);
    expect(calls.at(-1)).toBe("browse:instruction:en");
  });

  it("keeps the architecture of the filter in the search", async () => {
    const { center, titles, calls } = setup();
    await center.setBitness(64);
    await center.setQuery("accumulator");
    expect(calls.at(-1)).toBe("search:accumulator:en:64");
    expect(titles()).toEqual(["DIV", "RAX"]);
  });

  it("shows only the answer to the last list asked for", async () => {
    const { center, titles } = setup();
    const first = center.setQuery("div");
    const second = center.setQuery("mov");
    await Promise.all([first, second]);
    expect(titles()).toEqual(["MOV"]);
  });
});

describe("opening an entry", () => {
  it("opens the entry of a word from the editor and brings its layer to the front", async () => {
    const { center, state } = setup();
    await center.refresh();

    expect(await center.open("ax")).toBe(true);
    expect(state().page).toBe("entry");
    expect(state().entry?.id).toBe("x86.reg.ax");
    expect(state().layer).toBe("register");
    expect(state().catalog?.items.map((item) => item.title)).toEqual(["AX", "RAX", "DS"]);
  });

  it("keeps the filters when they list the entry that is opened (ADR-016)", async () => {
    const { center, state } = setup();
    await center.setBitness(16);
    await center.setFacet("ARITHMETIC");
    const filter = state().filter;

    await center.open("AX");
    expect(state().filter).toBe(filter);
    await center.open("DIV");
    expect(state().filter).toBe(filter);
  });

  it("resets the filters when they hide the entry that is opened (ADR-016)", async () => {
    const { center, state, titles } = setup();
    await center.setBitness(16);
    await center.setDialect("MASM");

    await center.open("RAX");
    expect(state().entry?.id).toBe("x86.reg.rax");
    expect(state().filter).toEqual(neutralFilter());
    // The list behind the entry is the whole layer again, so the entry is in it.
    expect(titles()).toEqual(["AX", "RAX", "DS"]);
  });

  // Review point 1: a search crosses every layer, so what it finds is opened without losing any filter.
  it("keeps every filter when a search result is opened, whatever the filter of its layer", async () => {
    const { center, state, titles } = setup();
    await center.setBitness(16);
    await center.setDialect("MASM");
    await center.setFacet("ARITHMETIC");
    await center.setQuery("mov");
    expect(titles()).toEqual(["MOV"]);
    const filter = state().filter;

    await center.open("x86.instr.mov");
    expect(state().entry?.title).toBe("MOV");
    expect(state().filter).toBe(filter);
    // Back at the lists the search is as it was; clearing it brings the layer back with its own filter.
    center.showLists();
    expect(titles()).toEqual(["MOV"]);
    await center.setQuery("");
    expect(state().filter.category).toBe("ARITHMETIC");
    expect(titles()).toEqual(["DIV", "AAA"]);
  });

  it("keeps the filters for every result of a search, in every layer", async () => {
    const { center, state } = setup();
    await center.setBitness(16);
    await center.setFacet("ARITHMETIC");
    await center.selectLayer("register");
    await center.setFacet("G3_SEGMENT");
    await center.setQuery("a");
    const filter = state().filter;
    const found = state().results ?? [];
    expect(found.length).toBeGreaterThan(3);

    for (const result of found) {
      await center.open(result.id);
      expect(state().filter, result.title).toBe(filter);
    }
  });

  it("resets a search text that hides the entry, and keeps one that finds it", async () => {
    const { center, state } = setup();
    await center.setQuery("div");
    await center.open("x86.instr.div");
    expect(state().filter.query).toBe("div");

    await center.open("MOV");
    expect(state().filter.query).toBe("");
  });

  it("narrows to the architecture of the project the word comes from, unless that hides the entry", async () => {
    const { center, state, titles } = setup();
    await center.refresh();

    await center.open("AX", 16);
    expect(state().filter.bitness).toBe(16);
    expect(titles()).toEqual(["AX", "DS"]);

    await center.open("RAX", 16);
    expect(state().entry?.title).toBe("RAX");
    expect(state().filter.bitness).toBe(0);
  });

  // Java's setTargetBitnessUpdatesSelectedBitnessProperty, for each architecture and both ways of setting it.
  it("takes each architecture, from the filter and from the project of the word that is opened", async () => {
    for (const bitness of [16, 32, 64]) {
      const chosen = setup();
      await chosen.center.setBitness(bitness);
      expect(chosen.state().filter.bitness, `filter ${bitness}`).toBe(bitness);

      const opened = setup();
      await opened.center.refresh();
      expect(await opened.center.open("MOV", bitness)).toBe(true);
      expect(opened.state().filter.bitness, `project ${bitness}`).toBe(bitness);
      expect(opened.state().entry?.id).toBe("x86.instr.mov");
    }
  });

  // Java's selectEntityNavigatesTo...: the tab changes to the one of the entity, whatever its kind.
  it("brings the layer of the entry to the front for an entity of every kind", async () => {
    const { center, state, titles } = setup();
    await center.refresh();
    const entities = [
      ["path.r1.read_instruction", "path", "1. Reading an Instruction"],
      ["concept.mem.segmentation", "concept", "Segmentation"],
      ["cpu.exc.00h", "exception", "INT 00h"],
      ["dos.int21.09h", "service", "INT 21h AH=09h"],
      ["syntax.masm.dir.model", "syntax", ".MODEL"],
      ["x86.reg.ds", "register", "DS"],
      ["x86.instr.div", "instruction", "DIV"],
    ] as const;
    expect(entities.map(([, layer]) => layer).sort()).toEqual([...LAYERS].sort());

    for (const [id, layer, title] of entities) {
      expect(state().layer, id).not.toBe(layer);
      expect(await center.open(id), id).toBe(true);
      expect(state().layer, id).toBe(layer);
      expect(state().entry?.kind, id).toBe(layer);
      expect(titles(), id).toContain(title);
    }
  });

  // Java's selectMnemonic: a word nothing documents becomes the text of the search.
  it("searches for a word nothing documents, with the filters cleared", async () => {
    const { center, state, titles } = setup();
    await center.setBitness(64);
    await center.open("MOV");
    expect(await center.open("accum")).toBe(false);

    await center.searchFor("accum");
    expect(state().page).toBe("browse");
    expect(state().filter).toEqual({ ...neutralFilter(), query: "accum" });
    expect(state().notFound).toBe("accum");
    expect(titles()).toEqual(["DIV", "AX", "RAX"]);
  });

  it("says so when nothing documents the reference, and leaves what was open", async () => {
    const { center, state } = setup();
    await center.open("MOV");

    expect(await center.open("my_label")).toBe(false);
    expect(state().notFound).toBe("my_label");
    expect(state().entry?.title).toBe("MOV");
    await center.setQuery("m");
    expect(state().notFound).toBeNull();
  });

  it("narrows the lists by a fact of the entry and shows them", async () => {
    const { center, state, titles } = setup();
    await center.open("DIV");
    await center.narrow({ category: "ARITHMETIC" });

    expect(state().page).toBe("browse");
    expect(titles()).toEqual(["DIV", "AAA"]);
  });
});

describe("the CPU and the backend", () => {
  it("lists the instructions a CPU has, and resets that filter for one it lacks", async () => {
    const { center, state, titles } = setup();
    await center.setCpu("8086");
    expect(titles()).toEqual(["MOV", "DIV", "AAA", "FSQRT"]);

    await center.open("DIV");
    expect(state().filter.cpu).toBe("8086");
    await center.open("BSF");
    expect(state().entry?.title).toBe("BSF");
    expect(state().filter).toEqual(neutralFilter());
  });

  it("hides what the backend cannot run, in the lists and in the search", async () => {
    const { center, state, titles } = setup();
    await center.setBackend("emu8086");
    expect(titles()).toEqual(["MOV", "DIV", "AAA", "BSF"]);
    await center.setQuery("root");
    expect(titles()).toEqual([]);

    await center.open("FSQRT");
    expect(state().filter.backend).toBeNull();
  });

  it("narrows to the CPU of the entry being read", async () => {
    const { center, state } = setup();
    await center.open("BSF");
    await center.narrow({ cpu: "80386" });
    expect(state().page).toBe("browse");
    expect(state().filter.cpu).toBe("80386");
  });
});

describe("answers out of order", () => {
  /** A backend whose entries arrive when the test says so. */
  function slow() {
    let state: CenterState = initialCenter();
    const waiting = new Map<string, () => void>();
    const api: KnowledgeApi = {
      ...mockKnowledgeApi,
      knowledgeEntry: async (reference, locale, filter) => {
        await new Promise<void>((resolve) => waiting.set(reference, resolve));
        return mockKnowledgeApi.knowledgeEntry(reference, locale, filter);
      },
    };
    const center = createCenter(api, () => "en", () => state, (change) => (state = { ...state, ...change }));
    const arrive = async (reference: string) => {
      waiting.get(reference)!();
      await new Promise((resolve) => setTimeout(resolve, 0));
    };
    return { center, arrive, state: () => state };
  }

  it("shows the last entry asked for when an earlier one arrives after it", async () => {
    const { center, arrive, state } = slow();
    const first = center.open("MOV");
    const second = center.open("DIV");
    await arrive("DIV");
    await arrive("MOV");

    expect(await first).toBe(false);
    expect(await second).toBe(true);
    expect(state().entry?.title).toBe("DIV");
    expect(state().history).toEqual(["x86.instr.div"]);
  });

  it("does not bring back an entry that arrives after the reader went to the lists", async () => {
    const { center, arrive, state } = slow();
    const opening = center.open("MOV");
    center.showLists();
    await arrive("MOV");
    await opening;

    expect(state().page).toBe("browse");
    expect(state().entry).toBeNull();
  });

  it("moves through the history only when the entry it lands on arrives", async () => {
    const { center, arrive, state } = slow();
    for (const reference of ["MOV", "DIV", "AX"]) {
      const opening = center.open(reference);
      await arrive(reference);
      await opening;
    }

    const back = center.back();
    expect(state().historyIndex).toBe(2);
    const opening = center.open("DS");
    await arrive("DS");
    await arrive("x86.instr.div");
    await Promise.all([back, opening]);
    expect(state().entry?.title).toBe("DS");
    expect(state().history).toEqual(["x86.instr.mov", "x86.instr.div", "x86.reg.ax", "x86.reg.ds"]);
    expect(state().historyIndex).toBe(3);
  });

  it("does not put the entry back in front when the language changes during a navigation", async () => {
    const { center, arrive, state } = slow();
    const opening = center.open("MOV");
    await arrive("MOV");
    await opening;

    const relocalizing = center.relocalize();
    await new Promise((resolve) => setTimeout(resolve, 0));
    await center.showSources();
    await arrive("x86.instr.mov");
    await relocalizing;
    expect(state().page).toBe("sources");
  });
});

describe("the keys inside the Center", () => {
  it("are the ones of the Java Academic Center, and no other key is taken", () => {
    // Named from the key presses themselves: an arrow key is not called "Left".
    const press = (key: string, code: string, held: "ctrlKey" | "altKey") =>
      strokeOf({ key, code, ctrlKey: false, shiftKey: false, altKey: false, metaKey: false, [held]: true });
    const strokes = [press("k", "KeyK", "ctrlKey"), press("f", "KeyF", "ctrlKey"), press("ArrowLeft", "ArrowLeft", "altKey"), press("ArrowRight", "ArrowRight", "altKey")];
    expect(strokes.map(centerKeyAction)).toEqual(["search", "search", "back", "forward"]);
    expect(["Ctrl+S", "Escape", "F1", null].map(centerKeyAction)).toEqual([null, null, null, null]);
  });
});

describe("history", () => {
  it("goes back and forward through the entries read, without repeating one opened twice", async () => {
    const { center, state } = setup();
    await center.open("MOV");
    await center.open("MOV");
    await center.open("DIV");
    await center.open("AX");
    expect(state().history).toEqual(["x86.instr.mov", "x86.instr.div", "x86.reg.ax"]);
    expect([canGoBack(state()), canGoForward(state())]).toEqual([true, false]);

    await center.back();
    expect(state().entry?.title).toBe("DIV");
    expect(state().layer).toBe("instruction");
    expect([canGoBack(state()), canGoForward(state())]).toEqual([true, true]);
    await center.forward();
    expect(state().entry?.title).toBe("AX");
    expect(state().history).toHaveLength(3);
  });

  it("drops the entries ahead when another one is opened after going back", async () => {
    const { center, state } = setup();
    await center.open("MOV");
    await center.open("DIV");
    await center.back();
    await center.open("AX");

    expect(state().history).toEqual(["x86.instr.mov", "x86.reg.ax"]);
    expect(canGoForward(state())).toBe(false);
    await center.forward();
    expect(state().entry?.title).toBe("AX");
  });

  it("returns to the lists with their filters, and home clears them", async () => {
    const { center, state } = setup();
    await center.setBitness(16);
    await center.open("AX");

    center.showLists();
    expect(state().page).toBe("browse");
    expect(state().filter.bitness).toBe(16);
    await center.home();
    expect(state().filter).toEqual(neutralFilter());
    expect(state().layer).toBe("instruction");
  });
});

describe("language and sources", () => {
  it("asks for the list and the open entry again when the language changes", async () => {
    const { center, state, setLocale } = setup("en");
    await center.open("MOV");
    expect(state().entry?.summary).toBe("Copies the source operand into the destination.");

    setLocale("es");
    await center.relocalize();
    expect(state().entry?.summary).toBe("Copia el operando fuente en el destino.");
    expect(state().page).toBe("entry");
    expect(state().catalog?.items[0].summary).toBe("Copia el operando fuente en el destino.");
  });

  it("loads the sources once and shows their page", async () => {
    const { center, state, calls } = setup();
    await center.showSources();
    await center.showSources();

    expect(state().page).toBe("sources");
    expect(calls.filter((call) => call === "sources")).toHaveLength(1);
    expect(state().sources?.map((work) => work.key)).toContain("src.irvine.5e-es");
  });
});
