// Workflows that span the store, the editor and the backend. Every backend call in the shell starts here
// or in a panel, always through `api` and `events`.
import { center, useAcademic } from "../academic/store";
import { api, events } from "../contract/api";
import type { CommandError } from "../contract/generated/CommandError";
import type { Location } from "../contract/generated/Location";
import type { MemoryAddress } from "../contract/generated/MemoryAddress";
import type { RecentItem } from "../contract/generated/RecentItem";
import type { CodeEditorHandle } from "../editor/CodeEditor";
import { disposeModel, documentText } from "../editor/models";
import { THEMES } from "../editor/themes";
import { translate, translateCode, type MessageKey } from "../i18n";
import {
  closeDocument,
  cycleDocument,
  documentEdited,
  documentKey,
  documentRef,
  documentSaved,
  openDocument,
  openUntitled,
  samePath,
  type DocumentId,
  type OpenDocument,
} from "./documents";
import {
  applyBuildEvent,
  applyDebugEvent,
  applyRunEvent,
  applyTerminalEvent,
  startingSession,
  toggleBreakpoint,
  type TaskKind,
} from "./session";
import { activeDocument, emptyDebugViews, useWorkbench, type BottomTab, type Dialog, type SideView } from "./store";

const get = useWorkbench.getState;
const set = useWorkbench.setState;

/** The mounted editor, for commands that act on it. */
export const editorHandle: { current: CodeEditorHandle | null } = { current: null };

export function setStatus(key: MessageKey, ...args: Array<string | number>) {
  set({ status: { key, args } });
}

/**
 * Commands reject with a `CommandError`, shown in the UI's language when the bundles have its code; a command
 * the backend does not have yet rejects with a string.
 */
export function errorMessage(error: unknown): string {
  if (typeof error !== "object" || error === null || !("message" in error)) return String(error);
  const { code, message, arguments: args } = error as Partial<CommandError>;
  return code ? translateCode(get().locale, code, args ?? [], String(message)) : String(message);
}

// ---- Layout ----

export function showSideView(view: SideView) {
  get().setLayout({ sideBarVisible: true, sideView: view });
}

/** Clicking the active view's icon hides the side bar, as in VS Code. */
export function toggleSideView(view: SideView) {
  const { layout, setLayout } = get();
  setLayout({ sideBarVisible: !(layout.sideBarVisible && layout.sideView === view), sideView: view });
}

export function showBottomTab(tab: BottomTab) {
  get().setLayout({ bottomVisible: true, bottomTab: tab });
}

export function toggleTheme() {
  const theme = THEMES[(THEMES.indexOf(get().theme) + 1) % THEMES.length];
  set({ theme });
  // Three themes follow one another, so the bar says which one is on.
  setStatus("status.theme", translate(get().locale, `theme.${theme}`));
}

export function switchLanguage() {
  set((state) => ({ locale: state.locale === "en" ? "es" : "en" }));
}

export function toggleFullScreen() {
  void api.toggleFullScreen().catch((error) => setStatus("status.task.failed", errorMessage(error)));
}

// ---- Project and documents ----

export async function loadAppInfo() {
  set({ appInfo: await api.appInfo().catch(() => null) });
}

export async function loadRecentItems() {
  set({ recentItems: await api.listRecentItems().catch(() => []) });
}

function rememberRecent(kind: RecentItem["kind"], path: string) {
  return api.addRecentItem(kind, path).then((recentItems) => set({ recentItems }), () => undefined);
}

export async function clearRecentItems() {
  try {
    await api.clearRecentItems();
    set({ recentItems: [] });
  } catch (error) {
    setStatus("status.task.failed", errorMessage(error));
  }
}

export function openRecentItem(item: RecentItem) {
  // A file of the open project opens as one of its documents.
  void (item.kind === "project" ? openProject(item.path) : openPath(item.path));
}

/**
 * Asks for a path with a native picker. Where there is none (the browser mock) the dialog that asks for it
 * as text opens instead, and the answer arrives through that dialog.
 */
async function pickPath(picker: () => Promise<string | null>, fallback: Dialog): Promise<string | null> {
  try {
    return await picker();
  } catch {
    set({ dialog: fallback });
    return null;
  }
}

const dialogTitle = (key: MessageKey) => translate(get().locale, key);

export async function chooseProject() {
  const root = await pickPath(() => api.pickFolder(dialogTitle("dialog.openProject.title")), { kind: "openProject" });
  if (root) await openProject(root);
}

export async function chooseFile() {
  const path = await pickPath(() => api.pickFile(dialogTitle("dialog.openFile.title")), { kind: "openFile" });
  if (path) await openPath(path);
}

/** Where a typed or picked path lives: in the open project when it is relative or under the project's root. */
function locate(path: string): DocumentId {
  const root = get().project?.root ?? null;
  if (!isAbsolutePath(path)) return { projectRoot: root, path };
  const inside = root !== null && samePath(path.slice(0, root.length), root) && /^[\\/]/.test(path.slice(root.length));
  return inside
    ? { projectRoot: root, path: path.slice(root.length + 1).replace(/\\/g, "/") }
    : { projectRoot: null, path };
}

export function openPath(path: string) {
  const { projectRoot, path: located } = locate(path);
  return openFile(projectRoot, located);
}

export async function openProject(root: string) {
  try {
    const project = await api.openProject(root);
    set({ project, configuration: project.configurations[0] ?? "debug", breakpoints: [] });
    setStatus("status.project.opened", project.name);
    await rememberRecent("project", project.root);
    showSideView("explorer");
    void api.listBreakpoints(project.root).then((breakpoints) => set({ breakpoints }), () => undefined);
    await openFile(project.root, project.entry);
  } catch (error) {
    setStatus("status.openFailed", errorMessage(error));
  }
}

export async function openFile(projectRoot: string | null, path: string, position?: { line: number; column?: number }) {
  const key = documentKey({ projectRoot, path });
  if (get().documents.some((document) => document.key === key)) {
    set({ activeKey: key });
  } else {
    try {
      const file = await api.readFile(projectRoot, path);
      set((state) => openDocument(state, { projectRoot, path, text: file.text, encoding: file.encoding }));
    } catch (error) {
      setStatus("status.openFailed", errorMessage(error));
      return;
    }
  }
  // Every file shown in the editor is a recent item, as in the Java product; a new document has no file yet.
  if (!get().documents.find((document) => document.key === key)?.untitled) {
    void api.rememberOpenedFile(projectRoot, path).then((recentItems) => set({ recentItems }), () => undefined);
  }
  if (position) {
    // The editor shows the document on the next render.
    requestAnimationFrame(() => editorHandle.current?.revealLine(position.line, position.column));
  }
}

/** Opens the place a diagnostic, an outline entry or a stack frame points at. */
export function openLocation(location: Location) {
  const { project, documents } = get();
  const open = documents.find((document) => samePath(document.path, location.path));
  void openFile(open ? open.projectRoot : (project?.root ?? null), open ? open.path : location.path, {
    line: location.line ?? 1,
    column: location.column ?? 1,
  });
}

export function documentChanged(document: OpenDocument, text: string) {
  set((state) => documentEdited(state, document.key, text));
  analyzeSoon(document);
}

const ANALYSIS_DELAY_MS = 300;
let analysisTimer: number | undefined;
let analysisRun = 0;

/**
 * Asks the backend for the diagnostics and the outline of a document once typing pauses. A reply that
 * arrives after a newer request is dropped, and a command that rejects leaves the view empty.
 */
export function analyzeSoon(document: OpenDocument | null) {
  window.clearTimeout(analysisTimer);
  const run = ++analysisRun;
  if (!document) return set({ outline: [] });
  analysisTimer = window.setTimeout(async () => {
    const text = documentText(document);
    if (text === null) return;
    const reference = documentRef(document, text);
    const [diagnostics, outline] = await Promise.all([
      api.lintDocument(reference).catch(() => []),
      api.outline(reference).catch(() => []),
    ]);
    if (run !== analysisRun) return;
    set((state) => ({ outline, lintDiagnostics: { ...state.lintDiagnostics, [document.key]: diagnostics } }));
  }, ANALYSIS_DELAY_MS);
}

export function newFile() {
  set((state) => openUntitled(state));
}

/** Asks where to save the active document, and saves it there. */
export async function requestSaveAs(document: OpenDocument | null = activeDocument(get())) {
  if (!document) return;
  const path = await pickPath(() => api.pickSavePath(dialogTitle("menu.file.saveAs"), document.path), {
    kind: "saveAs",
    documentKey: document.key,
  });
  if (path) await saveDocumentAs(document.key, path);
}

/** Writes a document to a new path and reopens it there. */
export async function saveDocumentAs(key: string, target: string) {
  const document = get().documents.find((candidate) => candidate.key === key);
  const text = document && documentText(document);
  if (!document || text === null || text === undefined) return;
  const { projectRoot, path } = locate(target);
  try {
    await api.writeFile(projectRoot, path, text, document.encoding);
  } catch (error) {
    return setStatus("status.saveFailed", path, errorMessage(error));
  }
  discardDocument(key);
  set((state) => openDocument(state, { projectRoot, path, text, encoding: document.encoding }));
  setStatus("status.saved", path);
}

function isAbsolutePath(path: string): boolean {
  return /^([a-z]:|[\\/])/i.test(path);
}

/** Resolves to whether the document is now on disk as the editor has it. */
export async function saveDocument(document: OpenDocument | null = activeDocument(get())): Promise<boolean> {
  if (document?.untitled) {
    await requestSaveAs(document);
    // Saved under a name, it is open under that name instead.
    return !get().documents.some((candidate) => candidate.key === document.key);
  }
  const text = document && documentText(document);
  if (!document || text === null || text === undefined) return false;
  try {
    await api.writeFile(document.projectRoot, document.path, text, document.encoding);
    set((state) => documentSaved(state, document.key, text));
    setStatus("status.saved", document.name);
    return true;
  } catch (error) {
    setStatus("status.saveFailed", document.name, errorMessage(error));
    return false;
  }
}

/**
 * Saves what a build reads: every changed document that has a file, and the active one even when it is
 * new. Resolves to false when one could not be saved, and then nothing may be built or run.
 */
export async function saveBeforeTask(): Promise<boolean> {
  const { documents, activeKey } = get();
  const unsaved = documents.filter((candidate) => candidate.dirty && (!candidate.untitled || candidate.key === activeKey));
  for (const document of unsaved) {
    if (!(await saveDocument(document))) return false;
  }
  return true;
}

export async function saveAll() {
  for (const document of get().documents.filter((candidate) => candidate.dirty)) await saveDocument(document);
}

/** Closes a document, asking first when it has unsaved changes. */
export function requestClose(key: string | null = get().activeKey) {
  const document = get().documents.find((candidate) => candidate.key === key);
  if (!document) return;
  if (document.dirty) set({ dialog: { kind: "confirmClose", documentKey: document.key } });
  else discardDocument(document.key);
}

export function discardDocument(key: string) {
  const document = get().documents.find((candidate) => candidate.key === key);
  if (!document) return;
  set((state) => {
    const { [key]: _closed, ...lintDiagnostics } = state.lintDiagnostics;
    return { ...closeDocument(state, key), lintDiagnostics };
  });
  disposeModel(document);
}

export function switchDocument(step: 1 | -1) {
  set((state) => cycleDocument(state, step));
}

// ---- Build, run and debug ----

/** Starts a task of the open project; a rejection becomes the status message. */
async function startTask(start: (projectRoot: string, configuration: string) => Promise<number>, tab: BottomTab, kind: TaskKind) {
  const { project, configuration } = get();
  if (!project) return setStatus("status.needsProject");
  if (!(await saveBeforeTask())) return;
  showBottomTab(tab);
  try {
    taskStarted(kind, await start(project.root, configuration));
  } catch (error) {
    setStatus("status.task.failed", errorMessage(error));
  }
}

export const buildProject = () => startTask(api.buildProject, "output", "build");
export const runProject = () => startTask(api.runProject, "console", "run");

/**
 * Takes a task as running from the moment its command answers: a run builds first, and until its program
 * starts no event says that something is under way. A task that already ended is left alone.
 */
export function taskStarted(kind: TaskKind, id: number) {
  set((state) => {
    if (state.task !== null || id <= state.lastEndedTask) return {};
    return { task: { kind, id }, ...(kind === "build" ? {} : { programSession: startingSession(kind) }) };
  });
}

export async function cleanProject() {
  const { project } = get();
  if (!project) return setStatus("status.needsProject");
  try {
    await api.cleanProject(project.root);
    setStatus("status.clean.done");
  } catch (error) {
    setStatus("status.task.failed", errorMessage(error));
  }
}

export async function cleanAndBuild() {
  await cleanProject();
  await buildProject();
}

export function stopTask() {
  const { task } = get();
  if (task) void api.stopTask(task.id).catch((error) => setStatus("status.task.failed", errorMessage(error)));
}

/** F5: starts a debug session, or continues the paused one. */
export function debugStartOrContinue(): Promise<void> {
  const { task } = get();
  if (task?.kind !== "debug") return startTask(api.debugStart, "debug", "debug");
  debugCommand(api.debugContinue);
  return Promise.resolve();
}

function debugCommand(command: (task: number) => Promise<void>) {
  const { task } = get();
  if (task?.kind !== "debug") return;
  void command(task.id).catch((error) => setStatus("status.task.failed", errorMessage(error)));
}

export const debugStepOver = () => debugCommand(api.debugStepOver);
export const debugStepInto = () => debugCommand(api.debugStepInto);
export const debugStepOut = () => debugCommand(api.debugStepOut);
export const debugPause = () => debugCommand(api.debugPause);

/** Toggles at once in the UI; the backend's list replaces it when the project has one. */
export function toggleBreakpointAt(document: DocumentId, line: number) {
  set((state) => ({ breakpoints: toggleBreakpoint(state.breakpoints, document.path, line) }));
  if (document.projectRoot) {
    void api.toggleBreakpoint(document.projectRoot, document.path, line).then((breakpoints) => set({ breakpoints }), () => undefined);
  }
}

export function toggleBreakpointAtCursor() {
  const state = get();
  const document = activeDocument(state);
  if (document) toggleBreakpointAt(document, state.cursor.line);
}

export async function readMemory(address: MemoryAddress, length: number) {
  const { task } = get();
  if (task?.kind !== "debug") return;
  const memory = await api.debugReadMemory(task.id, address, length).catch(() => null);
  set((state) => ({ debugViews: { ...state.debugViews, memory } }));
}

/** Refreshes what the debug side bar shows after the program stops. Views the debugger cannot fill stay empty. */
async function refreshDebugViews(task: number) {
  const [stack, callStack, disassembly] = await Promise.all([
    api.debugStack(task, 16).catch(() => []),
    api.debugCallStack(task).catch(() => []),
    api.debugDisassemble(task, 24).catch(() => []),
  ]);
  set((state) => ({ debugViews: { ...state.debugViews, stack, callStack, disassembly } }));
}

// ---- Academic Center ----

/** The architecture of the open project, which the Academic Center is narrowed to when the editor opens it. */
const projectBitness = () => get().project?.codeMode ?? 0;

/**
 * Shows the entry an id, a word of the source or an argument of a diagnostic refers to. The filters of the
 * Academic Center stay when they list the entry and are reset when they hide it (ADR-016). A word nothing
 * documents is searched for instead, as the Java Academic Center does.
 */
export async function openKnowledgeEntry(reference: string) {
  try {
    showSideView("academic");
    if (await center.open(reference, projectBitness())) return;
    // Another entry asked for meanwhile also ends this one; only a word nothing documents is searched for.
    if (useAcademic.getState().notFound !== reference) return;
    setStatus("academic.notFound", reference);
    await center.searchFor(reference);
  } catch (error) {
    setStatus("status.openFailed", errorMessage(error));
  }
}

/** Shift+F1: the entry of the word at the cursor, or the Academic Center itself when there is no word. */
export function showInAcademicCenter() {
  const word = editorHandle.current?.wordAtCursor();
  if (word) return void openKnowledgeEntry(word);
  showSideView("academic");
  if (projectBitness()) void center.setBitness(projectBitness());
}

/** About → Sources: the reference works behind the Academic Center. */
export function showSources() {
  set({ dialog: null });
  showSideView("academic");
  void center.showSources();
}

// ---- Terminal ----

let terminalSize = { columns: 80, rows: 24 };
let terminalStarting = false;

/** Starts a shell in the project folder, closing the one that was running. */
export async function startTerminal() {
  if (terminalStarting) return;
  terminalStarting = true;
  const { terminal, project } = get();
  try {
    if (terminal.id !== null && terminal.running) await api.terminalClose(terminal.id).catch(() => undefined);
    await api.terminalStart(project?.root ?? null, terminalSize.columns, terminalSize.rows);
  } catch (error) {
    setStatus("status.task.failed", errorMessage(error));
  } finally {
    terminalStarting = false;
  }
}

export function writeTerminal(text: string) {
  const { terminal } = get();
  if (terminal.id === null || !terminal.running) return;
  void api.terminalWrite(terminal.id, text).catch((error) => setStatus("status.task.failed", errorMessage(error)));
}

/** Tells the shell how many characters fit in the panel. */
export function resizeTerminal(columns: number, rows: number) {
  if (columns === terminalSize.columns && rows === terminalSize.rows) return;
  terminalSize = { columns, rows };
  const { terminal } = get();
  if (terminal.id !== null && terminal.running) void api.terminalResize(terminal.id, columns, rows).catch(() => undefined);
}

export function clearTerminal() {
  set((state) => ({ terminal: { ...state.terminal, output: "" } }));
}

/** Subscribes the store to the backend's events. Returns the function that unsubscribes. */
export function connectBackendEvents(): () => void {
  const subscriptions = [
    events.onBuild((event) => set((state) => applyBuildEvent(state, event))),
    events.onRun((message) => {
      set((state) => applyRunEvent(state, message));
      // Why the program never started is in Problems.
      if (message.event.type === "failed") showBottomTab("problems");
    }),
    events.onDebug((message) => {
      set((state) => applyDebugEvent(state, message));
      const { event, task } = message;
      if (event.type === "started") {
        set({ debugViews: emptyDebugViews });
        get().setLayout({ debugBarVisible: true });
      } else if (event.type === "attached") {
        // Only now does the backend answer for the session. Its first stop may have come before.
        if (get().debugPhase === "paused") void refreshDebugViews(task);
        void api.debugCapabilities(task).then(
          (capabilities) => set((state) => ({ debugViews: { ...state.debugViews, capabilities } })),
          () => undefined,
        );
        void api.debugMemoryAddressing(task).then(
          (memoryAddressing) => set((state) => ({ debugViews: { ...state.debugViews, memoryAddressing } })),
          () => undefined,
        );
      } else if (event.type === "paused") {
        openLocation({ path: event.file, line: event.line, column: 1, length: null });
        void refreshDebugViews(task);
      } else if (event.type === "waitingForInput") {
        showBottomTab("console");
      } else if (event.type === "failed") {
        showBottomTab("problems");
      }
    }),
    events.onTerminal((message) => set((state) => ({ terminal: applyTerminalEvent(state.terminal, message) }))),
  ];
  return () => subscriptions.forEach((subscription) => void subscription.then((unlisten) => unlisten(), () => undefined));
}
