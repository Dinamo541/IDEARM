// The workbench store: open documents, layout, theme, locale, diagnostics and the build/run/debug session.
// Layout, theme and locale persist in localStorage; everything else is rebuilt from the backend.
import { create } from "zustand";
import { persist } from "zustand/middleware";

import type { AppInfo } from "../contract/generated/AppInfo";
import type { Breakpoint } from "../contract/generated/Breakpoint";
import type { CallFrame } from "../contract/generated/CallFrame";
import type { DebugCapability } from "../contract/generated/DebugCapability";
import type { Diagnostic } from "../contract/generated/Diagnostic";
import type { DisasmLine } from "../contract/generated/DisasmLine";
import type { KnowledgeEntry } from "../contract/generated/KnowledgeEntry";
import type { MemoryAddressing } from "../contract/generated/MemoryAddressing";
import type { MemoryView } from "../contract/generated/MemoryView";
import type { OutlineItem } from "../contract/generated/OutlineItem";
import type { ProjectSummary } from "../contract/generated/ProjectSummary";
import type { RecentItem } from "../contract/generated/RecentItem";
import type { StackFrame } from "../contract/generated/StackFrame";
import type { TextPosition } from "../contract/generated/TextPosition";
import type { ThemeName } from "../editor/themes";
import type { Locale } from "../i18n";
import type { DocumentsState } from "./documents";
import { initialSession, initialTerminal, type SessionState, type TerminalState } from "./session";

export type SideView = "explorer" | "outline" | "academic";
export type BottomTab = "problems" | "output" | "console" | "terminal" | "debug";
export type DebugTab = "registers" | "memory" | "stack" | "disassembly";

export interface Layout {
  sideBarVisible: boolean;
  sideView: SideView;
  sideBarWidth: number;
  bottomVisible: boolean;
  bottomTab: BottomTab;
  bottomHeight: number;
  debugBarVisible: boolean;
  debugTab: DebugTab;
  debugBarWidth: number;
  wordWrap: boolean;
  minimap: boolean;
}

export const defaultLayout: Layout = {
  sideBarVisible: true,
  sideView: "explorer",
  sideBarWidth: 300,
  bottomVisible: true,
  bottomTab: "problems",
  bottomHeight: 290,
  debugBarVisible: false,
  debugTab: "registers",
  debugBarWidth: 380,
  wordWrap: false,
  minimap: true,
};

/** What the debug side bar shows beyond the registers that arrive with each pause. */
export interface DebugViews {
  capabilities: DebugCapability[];
  /** How the session addresses memory; segmented until it says otherwise. */
  memoryAddressing: MemoryAddressing;
  stack: StackFrame[];
  callStack: CallFrame[];
  disassembly: DisasmLine[];
  memory: MemoryView | null;
}

export const emptyDebugViews: DebugViews = {
  capabilities: [],
  memoryAddressing: "segmented",
  stack: [],
  callStack: [],
  disassembly: [],
  memory: null,
};

export type Dialog =
  | { kind: "openProject" }
  | { kind: "openFile" }
  | { kind: "openRecent" }
  | { kind: "saveAs"; documentKey: string }
  | { kind: "confirmClose"; documentKey: string }
  | { kind: "about" };

export interface WorkbenchState extends DocumentsState, SessionState {
  theme: ThemeName;
  locale: Locale;
  layout: Layout;
  appInfo: AppInfo | null;
  project: ProjectSummary | null;
  configuration: string;
  /** Live-validation diagnostics by document key. */
  lintDiagnostics: Record<string, Diagnostic[]>;
  /** Outline of the active document. */
  outline: OutlineItem[];
  breakpoints: Breakpoint[];
  cursor: TextPosition;
  debugViews: DebugViews;
  /** The Academic Center entry being read, or null while the panel shows its search. */
  knowledgeEntry: KnowledgeEntry | null;
  recentItems: RecentItem[];
  terminal: TerminalState;
  dialog: Dialog | null;
  paletteOpen: boolean;
  setLayout: (change: Partial<Layout>) => void;
}

/**
 * Brings what an older build saved up to date. Until version 2 the only dark theme was the one now called
 * Midnight and it was saved as `dark`; whoever had it keeps that look.
 */
export function migratePersisted(saved: unknown, version: number): unknown {
  const persisted = (saved ?? {}) as { theme?: string };
  return version < 2 && persisted.theme === "dark" ? { ...persisted, theme: "midnight" } : saved;
}

export const useWorkbench = create<WorkbenchState>()(
  persist(
    (set) => ({
      ...initialSession,
      documents: [],
      activeKey: null,
      theme: "dark",
      locale: "en",
      layout: defaultLayout,
      appInfo: null,
      project: null,
      configuration: "debug",
      lintDiagnostics: {},
      outline: [],
      breakpoints: [],
      cursor: { line: 1, column: 1 },
      debugViews: emptyDebugViews,
      knowledgeEntry: null,
      recentItems: [],
      terminal: initialTerminal,
      dialog: null,
      paletteOpen: false,
      setLayout: (change) => set((state) => ({ layout: { ...state.layout, ...change } })),
    }),
    {
      name: "idearm.workbench",
      version: 2,
      migrate: migratePersisted,
      partialize: ({ theme, locale, layout }) => ({ theme, locale, layout }),
      // A layout saved by an older build may lack fields added since.
      merge: (saved, current) => {
        const persisted = saved as Partial<Pick<WorkbenchState, "theme" | "locale" | "layout">>;
        return { ...current, ...persisted, layout: { ...current.layout, ...persisted.layout } };
      },
    },
  ),
);

export function activeDocument(state: WorkbenchState) {
  return state.documents.find((document) => document.key === state.activeKey) ?? null;
}
