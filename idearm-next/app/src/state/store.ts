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
import type { FileEntry } from "../contract/generated/FileEntry";
import type { FolderSurvey } from "../contract/generated/FolderSurvey";
import type { LoadedProjectProperties } from "../contract/generated/LoadedProjectProperties";
import type { MemoryAddressing } from "../contract/generated/MemoryAddressing";
import type { MemoryView } from "../contract/generated/MemoryView";
import type { OutlineItem } from "../contract/generated/OutlineItem";
import type { PackagedProject } from "../contract/generated/PackagedProject";
import type { ProjectOptions } from "../contract/generated/ProjectOptions";
import type { ProjectSummary } from "../contract/generated/ProjectSummary";
import type { RecentItem } from "../contract/generated/RecentItem";
import type { StackFrame } from "../contract/generated/StackFrame";
import type { TextPosition } from "../contract/generated/TextPosition";
import type { ToolStatus } from "../contract/generated/ToolStatus";
import type { ThemeName } from "../editor/themes";
import { localeOf, type Locale } from "../i18n/languages";
import type { FolderSetupForm, TargetChoice } from "./projectSetup";
import type { DocumentsState } from "./documents";
import { initialSession, type SessionState } from "./session";

export type SideView = "explorer" | "outline" | "academic";
export type BottomTab = "problems" | "output" | "console" | "terminal" | "debug";
export type DebugTab = "registers" | "memory" | "stack" | "disassembly";

export interface Layout {
  activityBarVisible: boolean;
  statusBarVisible: boolean;
  /** Whether the editor area shows with no editor open. An open editor always shows. */
  editorAreaVisible: boolean;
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
  activityBarVisible: true,
  statusBarVisible: true,
  editorAreaVisible: true,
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
  /** Whether the session said what it can do; until then `capabilities` is empty and says nothing. */
  attached: boolean;
  capabilities: DebugCapability[];
  /** How the session addresses memory; segmented until it says otherwise. */
  memoryAddressing: MemoryAddressing;
  stack: StackFrame[];
  callStack: CallFrame[];
  disassembly: DisasmLine[];
  memory: MemoryView | null;
  /** What each watch read at the last stop: null when the debugger could not read it there. */
  watchValues: Record<string, string | null>;
}

export const emptyDebugViews: DebugViews = {
  attached: false,
  capabilities: [],
  memoryAddressing: "segmented",
  stack: [],
  callStack: [],
  disassembly: [],
  memory: null,
  watchValues: {},
};

export type Dialog =
  | { kind: "openProject" }
  | { kind: "openFile" }
  | { kind: "openRecent" }
  | { kind: "saveAs"; documentKey: string }
  | { kind: "confirmClose"; documentKey: string }
  /** Reopen or save the active document in another encoding; `mode` is the one the dialog starts in. */
  | { kind: "encoding"; mode: "reopen" | "save" }
  /** `then` is what follows instead of closing the window, such as opening another project. */
  | { kind: "confirmQuit"; then?: () => void }
  /** `trash` says whether the entry goes to the recycle bin; `trashFailed`, that it was tried and could not. */
  | { kind: "confirmDelete"; entry: FileEntry; trash: boolean; trashFailed?: boolean }
  /**
   * `tools` is null while they are being scanned; `feedback` is what the last rescan or registered folder
   * came to, in the UI's language. `resume` is the dialog it was opened from, which closing it returns to.
   */
  | { kind: "toolDoctor"; tools: ToolStatus[] | null; feedback?: string; resume?: Dialog }
  | { kind: "addToolsFolder" }
  /** The three dialogs of ADR-023. `error` is why the last attempt failed, in the UI's language. */
  /** `draft` is what was typed before the dialog gave way to the Tool Doctor. */
  | { kind: "newProject"; options: ProjectOptions; error?: string; draft?: { name: string; parent: string; choice: TargetChoice } }
  | { kind: "folderSetup"; folder: string; survey: FolderSurvey; options: ProjectOptions; error?: string; draft?: FolderSetupForm }
  /** The chosen `folder` has no `idearm.toml` and lies in the project at `project`: which of the two to open. */
  | { kind: "insideProject"; folder: string; project: string; survey: FolderSurvey }
  /** `sources` are the `.asm` files of the project, for its main file. */
  | { kind: "projectProperties"; root: string; options: ProjectOptions; sources: string[]; loaded: LoadedProjectProperties; error?: string }
  /**
   * An `idearm.toml` that cannot be read: `reason` is what is wrong, `line` where, when it is known.
   * `recoverable` says the backend still has the values it last read, so Properties can write them again.
   */
  | { kind: "brokenDescription"; root: string; reason: string; file: string; line: number | null; recoverable: boolean }
  /** What Package made. */
  | { kind: "packaged"; result: PackagedProject }
  /** The languages of the UI, to choose one. */
  | { kind: "language" }
  | { kind: "about" };

/** A folder the explorer shows that is not a project: it has no `idearm.toml`. */
export interface PlainFolder {
  root: string;
  name: string;
}

export interface WorkbenchState extends DocumentsState, SessionState {
  theme: ThemeName;
  locale: Locale;
  layout: Layout;
  /** True from the start of the app until its last session is back: the Explorer and the editor show placeholders. */
  starting: boolean;
  appInfo: AppInfo | null;
  /** The open project, or null; with one open, `folder` is null. */
  project: ProjectSummary | null;
  /** The open folder that is not a project (ADR-023): its files open as files on their own. */
  folder: PlainFolder | null;
  configuration: string;
  /** Live-validation diagnostics by document key. */
  lintDiagnostics: Record<string, Diagnostic[]>;
  /** Outline of the active document. */
  outline: OutlineItem[];
  breakpoints: Breakpoint[];
  /** The expressions the user watches, evaluated at every stop. They last as long as the window. */
  watches: string[];
  /** Grows when the files of the project changed, so the explorer reads its folders again. */
  explorerRevision: number;
  cursor: TextPosition;
  debugViews: DebugViews;
  recentItems: RecentItem[];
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
      starting: false,
      appInfo: null,
      project: null,
      folder: null,
      configuration: "debug",
      lintDiagnostics: {},
      outline: [],
      breakpoints: [],
      watches: [],
      explorerRevision: 0,
      cursor: { line: 1, column: 1 },
      debugViews: emptyDebugViews,
      recentItems: [],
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
        // A language this build does not have, saved by another one, becomes English.
        const locale = persisted.locale === undefined ? current.locale : localeOf(persisted.locale);
        return { ...current, ...persisted, locale, layout: { ...current.layout, ...persisted.layout } };
      },
    },
  ),
);

export function activeDocument(state: WorkbenchState) {
  return state.documents.find((document) => document.key === state.activeKey) ?? null;
}
