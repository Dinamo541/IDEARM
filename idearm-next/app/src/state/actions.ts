// Workflows that span the store, the editor and the backend. Every backend call in the shell starts here
// or in a panel, always through `api` and `events`.
import { api, events } from "../contract/api";
import type { Location } from "../contract/generated/Location";
import type { MemoryAddress } from "../contract/generated/MemoryAddress";
import type { CodeEditorHandle } from "../editor/CodeEditor";
import { disposeModel, documentText } from "../editor/models";
import type { MessageKey } from "../i18n";
import {
  closeDocument,
  cycleDocument,
  documentEdited,
  documentKey,
  documentSaved,
  openDocument,
  openUntitled,
  samePath,
  type DocumentId,
  type OpenDocument,
} from "./documents";
import { applyBuildEvent, applyDebugEvent, applyRunEvent, toggleBreakpoint } from "./session";
import { activeDocument, emptyDebugViews, useWorkbench, type BottomTab, type SideView } from "./store";

const get = useWorkbench.getState;
const set = useWorkbench.setState;

/** The mounted editor, for commands that act on it. */
export const editorHandle: { current: CodeEditorHandle | null } = { current: null };

function setStatus(key: MessageKey, ...args: Array<string | number>) {
  set({ status: { key, args } });
}

/** Commands reject with a `CommandError`; a command the backend does not have yet rejects with a string. */
function errorMessage(error: unknown): string {
  if (typeof error === "object" && error !== null && "message" in error) return String(error.message);
  return String(error);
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
  set((state) => ({ theme: state.theme === "dark" ? "light" : "dark" }));
}

export function switchLanguage() {
  set((state) => ({ locale: state.locale === "en" ? "es" : "en" }));
}

// ---- Project and documents ----

export async function loadAppInfo() {
  set({ appInfo: await api.appInfo().catch(() => null) });
}

export async function openProject(root: string) {
  try {
    const project = await api.openProject(root);
    set({ project, configuration: project.configurations[0] ?? "debug", breakpoints: [] });
    setStatus("status.project.opened", project.name);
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
    const reference = { projectRoot: document.projectRoot, path: document.path, text };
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

/** Asks where to save the active document. */
export function requestSaveAs(document: OpenDocument | null = activeDocument(get())) {
  if (document) set({ dialog: { kind: "saveAs", documentKey: document.key } });
}

/** Writes a document to a new path and reopens it there. A relative path belongs to the open project. */
export async function saveDocumentAs(key: string, path: string) {
  const document = get().documents.find((candidate) => candidate.key === key);
  const text = document && documentText(document);
  if (!document || text === null || text === undefined) return;
  const projectRoot = isAbsolutePath(path) ? null : (get().project?.root ?? null);
  try {
    await api.writeFile(projectRoot, path, text, document.encoding);
  } catch (error) {
    return setStatus("status.saveFailed", path, errorMessage(error));
  }
  discardDocument(key);
  set((state) => openDocument(state, { projectRoot, path, text, encoding: document.encoding }));
  setStatus("status.saved", path);
}

export function isAbsolutePath(path: string): boolean {
  return /^([a-z]:|[\\/])/i.test(path);
}

export async function saveDocument(document: OpenDocument | null = activeDocument(get())) {
  if (document?.untitled) return requestSaveAs(document);
  const text = document && documentText(document);
  if (!document || text === null || text === undefined) return;
  try {
    await api.writeFile(document.projectRoot, document.path, text, document.encoding);
    set((state) => documentSaved(state, document.key, text));
    setStatus("status.saved", document.name);
  } catch (error) {
    setStatus("status.saveFailed", document.name, errorMessage(error));
  }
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
async function startTask(start: (projectRoot: string, configuration: string) => Promise<unknown>, tab: BottomTab) {
  const { project, configuration } = get();
  if (!project) return setStatus("status.needsProject");
  await saveAll();
  showBottomTab(tab);
  try {
    await start(project.root, configuration);
  } catch (error) {
    setStatus("status.task.failed", errorMessage(error));
  }
}

export const buildProject = () => startTask(api.buildProject, "output");
export const runProject = () => startTask(api.runProject, "console");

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
export function debugStartOrContinue() {
  const { task } = get();
  if (task?.kind === "debug") debugCommand(api.debugContinue);
  else void startTask(api.debugStart, "debug");
}

function debugCommand(command: (task: number) => Promise<void>) {
  const { task } = get();
  if (task?.kind !== "debug") return;
  void command(task.id).catch((error) => setStatus("status.task.failed", errorMessage(error)));
}

export const debugStepOver = () => debugCommand(api.debugStepOver);
export const debugStepInto = () => debugCommand(api.debugStepInto);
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

/** Subscribes the store to the backend's events. Returns the function that unsubscribes. */
export function connectBackendEvents(): () => void {
  const subscriptions = [
    events.onBuild((event) => set((state) => applyBuildEvent(state, event))),
    events.onRun((event) => set((state) => applyRunEvent(state, event))),
    events.onDebug((message) => {
      set((state) => applyDebugEvent(state, message));
      const { event, task } = message;
      if (event.type === "started") {
        set({ debugViews: emptyDebugViews });
        get().setLayout({ debugBarVisible: true });
        void api.debugCapabilities(task).then(
          (capabilities) => set((state) => ({ debugViews: { ...state.debugViews, capabilities } })),
          () => undefined,
        );
      } else if (event.type === "paused") {
        openLocation({ path: event.file, line: event.line, column: 1, length: null });
        void refreshDebugViews(task);
      } else if (event.type === "waitingForInput") {
        showBottomTab("console");
      }
    }),
  ];
  return () => subscriptions.forEach((subscription) => void subscription.then((unlisten) => unlisten(), () => undefined));
}
