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
/** The dialects the filter offers; `COMMON` is every dialect. */
export const DIALECTS = ["COMMON", "MASM", "TASM", "NASM"] as const;

const SEARCH_LIMIT = 60;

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
  dialect: "COMMON",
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
  const { query, bitness, dialect, category, registerGroup, syntaxClass } = filter;
  return query.trim() !== "" || bitness !== 0 || dialect !== "COMMON" || !!category || !!registerGroup || !!syntaxClass;
}

export const isSearching = (state: CenterState) => state.filter.query.trim() !== "";

/** The field of the filter that belongs to a layer: the three layers of the Java product have one each. */
export function facetField(layer: Layer): "category" | "registerGroup" | "syntaxClass" | null {
  return layer === "instruction" ? "category" : layer === "register" ? "registerGroup" : layer === "syntax" ? "syntaxClass" : null;
}

export function facetOf(filter: KnowledgeFilter, layer: Layer): string | null {
  const field = facetField(layer);
  return field ? filter[field] : null;
}

/** 16, 32 or 64 from a target profile id such as `dos-exe-16` or `win-pe64-console`; 0 when it names none. */
export function bitnessOfProfile(targetProfile: string | undefined | null): number {
  return Number(targetProfile?.match(/16|32|64/)?.[0] ?? 0);
}

const isLayer = (kind: string): kind is Layer => (LAYERS as readonly string[]).includes(kind);

/**
 * An entry was opened. Its layer comes to the front, and the filters stay only if they still list it
 * (ADR-016, smart filter retention): a filter that hides the entry is reset. `record` is false for a step
 * through the history, which moves inside it instead of adding to it.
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

export const canGoBack = (state: CenterState) => state.historyIndex > 0;
export const canGoForward = (state: CenterState) => state.historyIndex < state.history.length - 1;

export interface Center {
  /** Loads the list the filters describe: the layer, or the search across every layer. */
  refresh(): Promise<void>;
  setQuery(query: string): Promise<void>;
  setBitness(bitness: number): Promise<void>;
  setDialect(dialect: string): Promise<void>;
  /** Sets the filter of the layer in front; null shows the whole layer. */
  setFacet(value: string | null): Promise<void>;
  resetFilters(): Promise<void>;
  selectLayer(layer: Layer): Promise<void>;
  /**
   * Opens the entry of an id, or of a word from the editor or a diagnostic. `bitness` is the architecture of
   * the project the word comes from, applied before the entry is looked for. False when nothing documents it.
   */
  open(reference: string, bitness?: number): Promise<boolean>;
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
  // Answers arrive in any order; only the last list asked for is shown.
  let listRequest = 0;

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

  /** `stale`: the filters changed since the list on screen was loaded. */
  async function show(reference: string, record: boolean, stale = false): Promise<boolean> {
    const before = get();
    const entry = await api.knowledgeEntry(reference, locale(), before.filter);
    if (entry) set(entryOpened(get(), entry, record));
    else set({ notFound: reference });
    const after = get();
    if (stale || after.layer !== before.layer || after.filter !== before.filter || (!after.catalog && !after.results)) await refresh();
    return entry !== null;
  }

  async function step(by: number) {
    const { history, historyIndex } = get();
    const target = history[historyIndex + by];
    if (target === undefined) return;
    set({ historyIndex: historyIndex + by });
    await show(target, false);
  }

  return {
    refresh,
    setQuery: (query) => changeFilter({ query }),
    setBitness: (bitness) => changeFilter({ bitness }),
    setDialect: (dialect) => changeFilter({ dialect }),
    setFacet: (value) => {
      const field = facetField(get().layer);
      return field ? changeFilter({ [field]: value }) : Promise.resolve();
    },
    resetFilters: () => changeFilter(neutralFilter()),
    selectLayer: (layer) => {
      set({ layer, page: "browse" });
      return refresh();
    },
    open: (reference, bitness) => {
      const changed = !!bitness && bitness !== get().filter.bitness;
      if (changed) set({ filter: { ...get().filter, bitness } });
      return show(reference, true, changed);
    },
    narrow: (change) => {
      set({ page: "browse" });
      return changeFilter(change);
    },
    back: () => step(-1),
    forward: () => step(1),
    showLists: () => set({ page: "browse" }),
    home: () => {
      set({ filter: neutralFilter(), layer: "instruction", page: "browse" });
      return refresh();
    },
    showSources: async () => {
      set({ page: "sources" });
      if (!get().sources) set({ sources: await api.knowledgeSources() });
    },
    relocalize: async () => {
      const { entry, page } = get();
      await refresh();
      if (entry) {
        const again = await api.knowledgeEntry(entry.id, locale(), get().filter);
        if (again && get().entry?.id === entry.id) set({ entry: again, page });
      }
    },
  };
}
