// The state of the Academic Center and what changes it. Nothing here touches React, the store or Tauri: the
// backend is the `KnowledgeApi` the caller hands in, so the tests drive it with a stand-in.
import type { KnowledgeCatalog } from "../contract/generated/KnowledgeCatalog";
import type { KnowledgeEntry } from "../contract/generated/KnowledgeEntry";
import type { KnowledgeFilter } from "../contract/generated/KnowledgeFilter";
import type { KnowledgeSearchResult } from "../contract/generated/KnowledgeSearchResult";
import type { ReferenceWork } from "../contract/generated/ReferenceWork";

/** The layers of the knowledge base, in the order of their tabs. A layer is a kind of entry. */
export const LAYERS = ["instruction", "register", "syntax", "service", "exception", "concept", "path"] as const;
export type Layer = (typeof LAYERS)[number];

export const BITNESS = [0, 16, 32, 64] as const;
/** The CPUs the filter offers, oldest first, by the names the backend reads. */
export const CPUS = ["8086", "80186", "80286", "80386", "80486", "Pentium", "P6", "x86-64"] as const;
/** The dialects the filter offers; `COMMON` is every dialect. */
export const DIALECTS = ["COMMON", "MASM", "TASM", "NASM"] as const;
/** The execution backends the filter offers: those the knowledge base says cannot run something. */
export const BACKENDS = ["emu8086"] as const;

/** How many search results are asked for; a search that fills it has more than it shows. */
export const SEARCH_LIMIT = 60;

/** The part of the backend the Academic Center uses. */
export interface KnowledgeApi {
  searchKnowledge(query: string, limit: number, locale: string, filter: KnowledgeFilter): Promise<KnowledgeSearchResult[]>;
  browseKnowledge(kind: string, filter: KnowledgeFilter, locale: string): Promise<KnowledgeCatalog>;
  knowledgeEntry(reference: string, locale: string, filter: KnowledgeFilter): Promise<KnowledgeEntry | null>;
  knowledgeSources(): Promise<ReferenceWork[]>;
}

export interface CenterState {
  filter: KnowledgeFilter;
  layer: Layer;
  /** The list of the layer, while the search box is empty. */
  catalog: KnowledgeCatalog | null;
  /** What the search box found across every layer, while it has text. */
  results: KnowledgeSearchResult[] | null;
  page: "browse" | "entry" | "sources";
  entry: KnowledgeEntry | null;
  /** The ids of the entries read, oldest first, and which of them is open. */
  history: string[];
  historyIndex: number;
  sources: ReferenceWork[] | null;
  /** A reference that was asked for and that nothing documents. */
  notFound: string | null;
}

export const neutralFilter = (): KnowledgeFilter => ({
  query: "",
  bitness: 0,
  cpu: null,
  dialect: "COMMON",
  backend: null,
  category: null,
  registerGroup: null,
  syntaxClass: null,
});

export const initialCenter = (): CenterState => ({
  filter: neutralFilter(),
  layer: "instruction",
  catalog: null,
  results: null,
  page: "browse",
  entry: null,
  history: [],
  historyIndex: -1,
  sources: null,
  notFound: null,
});

export function isFilterActive(filter: KnowledgeFilter): boolean {
  const { query, bitness, cpu, dialect, backend, category, registerGroup, syntaxClass } = filter;
  return query.trim() !== "" || bitness !== 0 || dialect !== "COMMON" || !!cpu || !!backend || !!category || !!registerGroup || !!syntaxClass;
}

export const isSearching = (state: CenterState) => state.filter.query.trim() !== "";

/**
 * The field of the filter that belongs to a layer: the three layers of the Java product have one each. It
 * narrows the list of its layer and plays no part in a search, which crosses every layer; it is kept while
 * the search box has text and applies again when the box is cleared.
 */
export function facetField(layer: Layer): "category" | "registerGroup" | "syntaxClass" | null {
  return layer === "instruction" ? "category" : layer === "register" ? "registerGroup" : layer === "syntax" ? "syntaxClass" : null;
}

export function facetOf(filter: KnowledgeFilter, layer: Layer): string | null {
  const field = facetField(layer);
  return field ? filter[field] : null;
}

const isLayer = (kind: string): kind is Layer => (LAYERS as readonly string[]).includes(kind);

/**
 * An entry was opened. Its layer comes to the front, and the filters stay only if the Academic Center was
 * showing the entry under them (ADR-016, smart filter retention): a filter that hides the entry is reset.
 * `record` is false for a step through the history, which moves inside it instead of adding to it.
 */
export function entryOpened(state: CenterState, entry: KnowledgeEntry, record: boolean): CenterState {
  let { history, historyIndex } = state;
  if (record && history[historyIndex] !== entry.id) {
    history = [...history.slice(0, historyIndex + 1), entry.id];
    historyIndex = history.length - 1;
  }
  return {
    ...state,
    entry,
    page: "entry",
    notFound: null,
    layer: isLayer(entry.kind) ? entry.kind : state.layer,
    filter: entry.shownByFilter ? state.filter : neutralFilter(),
    history,
    historyIndex,
  };
}

/** What a key pressed inside the Center asks for, as in the Java product. `stroke` is what `strokeOf` names it. */
export function centerKeyAction(stroke: string | null): "search" | "back" | "forward" | null {
  switch (stroke) {
    case "Ctrl+K":
    case "Ctrl+F":
      return "search";
    case "Alt+ArrowLeft":
      return "back";
    case "Alt+ArrowRight":
      return "forward";
    default:
      return null;
  }
}

export const canGoBack = (state: CenterState) => state.historyIndex > 0;
export const canGoForward = (state: CenterState) => state.historyIndex < state.history.length - 1;

export interface Center {
  /** Loads the list the filters describe: the layer, or the search across every layer. */
  refresh(): Promise<void>;
  setQuery(query: string): Promise<void>;
  setBitness(bitness: number): Promise<void>;
  setCpu(cpu: string | null): Promise<void>;
  setDialect(dialect: string): Promise<void>;
  setBackend(backend: string | null): Promise<void>;
  /** Sets the filter of the layer in front; null shows the whole layer. */
  setFacet(value: string | null): Promise<void>;
  resetFilters(): Promise<void>;
  selectLayer(layer: Layer): Promise<void>;
  /**
   * Opens the entry of an id, or of a word from the editor or a diagnostic. `bitness` is the architecture of
   * the project the word comes from, applied before the entry is looked for. False when nothing documents it,
   * or when another entry was asked for before this one arrived.
   */
  open(reference: string, bitness?: number): Promise<boolean>;
  /** Shows what the search finds for a word nothing documents, as the Java Academic Center does. */
  searchFor(word: string): Promise<void>;
  back(): Promise<void>;
  forward(): Promise<void>;
  /** Narrows the lists by a fact of the entry being read, such as its category, and shows them. */
  narrow(change: Partial<KnowledgeFilter>): Promise<void>;
  /** Leaves the entry or the sources and shows the lists, with their filters as they were. */
  showLists(): void;
  /** The lists without any filter, on the first layer. */
  home(): Promise<void>;
  showSources(): Promise<void>;
  /** The language changed: every text on screen is asked for again. */
  relocalize(): Promise<void>;
}

/** The Academic Center over a backend, a language and a place to keep its state. */
export function createCenter(
  api: KnowledgeApi,
  locale: () => string,
  get: () => CenterState,
  set: (change: Partial<CenterState>) => void,
): Center {
  // Answers arrive in any order. Only the last list asked for is shown, and only the last entry: anything
  // that changes what the panel shows takes a new number, so an older answer finds it changed and is dropped.
  let listRequest = 0;
  let viewRequest = 0;

  async function refresh() {
    const request = ++listRequest;
    const state = get();
    if (isSearching(state)) {
      const results = await api.searchKnowledge(state.filter.query, SEARCH_LIMIT, locale(), state.filter);
      if (request === listRequest) set({ results, catalog: null });
    } else {
      const catalog = await api.browseKnowledge(state.layer, state.filter, locale());
      if (request === listRequest) set({ catalog, results: null });
    }
  }

  function changeFilter(change: Partial<KnowledgeFilter>) {
    set({ filter: { ...get().filter, ...change }, notFound: null });
    return refresh();
  }

  /** Shows the lists or the sources: an entry still on its way is no longer wanted. */
  function leave(change: Partial<CenterState>) {
    viewRequest++;
    set(change);
  }

  /**
   * Loads an entry and shows it, unless something else was asked for meanwhile. `historyIndex` is where a step
   * through the history lands, set only once its entry has arrived. `stale`: the filters changed since the
   * list on screen was loaded.
   */
  async function show(reference: string, historyIndex: number | null, stale = false): Promise<boolean> {
    const request = ++viewRequest;
    const before = get();
    const entry = await api.knowledgeEntry(reference, locale(), before.filter);
    if (request !== viewRequest) return false;
    if (entry) set({ ...entryOpened(get(), entry, historyIndex === null), ...(historyIndex === null ? {} : { historyIndex }) });
    else set({ notFound: reference });
    const after = get();
    if (stale || after.layer !== before.layer || after.filter !== before.filter || (!after.catalog && !after.results)) await refresh();
    return entry !== null;
  }

  async function step(by: number) {
    const { history, historyIndex } = get();
    const target = history[historyIndex + by];
    if (target !== undefined) await show(target, historyIndex + by);
  }

  return {
    refresh,
    setQuery: (query) => changeFilter({ query }),
    setBitness: (bitness) => changeFilter({ bitness }),
    setCpu: (cpu) => changeFilter({ cpu }),
    setDialect: (dialect) => changeFilter({ dialect }),
    setBackend: (backend) => changeFilter({ backend }),
    setFacet: (value) => {
      const field = facetField(get().layer);
      return field ? changeFilter({ [field]: value }) : Promise.resolve();
    },
    resetFilters: () => changeFilter(neutralFilter()),
    selectLayer: (layer) => {
      leave({ layer, page: "browse" });
      return refresh();
    },
    open: (reference, bitness) => {
      const changed = !!bitness && bitness !== get().filter.bitness;
      if (changed) set({ filter: { ...get().filter, bitness } });
      return show(reference, null, changed);
    },
    searchFor: (word) => {
      leave({ page: "browse", filter: { ...neutralFilter(), query: word }, notFound: word });
      return refresh();
    },
    back: () => step(-1),
    forward: () => step(1),
    narrow: (change) => {
      leave({ page: "browse" });
      return changeFilter(change);
    },
    showLists: () => leave({ page: "browse" }),
    home: () => {
      leave({ filter: neutralFilter(), layer: "instruction", page: "browse", notFound: null });
      return refresh();
    },
    showSources: async () => {
      leave({ page: "sources" });
      if (!get().sources) set({ sources: await api.knowledgeSources() });
    },
    relocalize: async () => {
      const request = viewRequest;
      const open = get().entry;
      await refresh();
      if (!open) return;
      const again = await api.knowledgeEntry(open.id, locale(), get().filter);
      // The entry is replaced where it is: the page and the history are whatever they are by now.
      if (again && request === viewRequest && get().entry?.id === open.id) set({ entry: again });
    },
  };
}
