// Workflows that span the store, the editor and the backend. Every backend call in the shell starts here
// or in a panel, always through `api` and `events`.
import { center, useAcademic } from "../academic/store";
import { api, events } from "../contract/api";
import type { Breakpoint } from "../contract/generated/Breakpoint";
import type { CommandError } from "../contract/generated/CommandError";
import type { EntryKind } from "../contract/generated/EntryKind";
import type { FileEntry } from "../contract/generated/FileEntry";
import type { FolderSurvey } from "../contract/generated/FolderSurvey";
import type { Location } from "../contract/generated/Location";
import type { MemoryAddress } from "../contract/generated/MemoryAddress";
import type { NameCheck } from "../contract/generated/NameCheck";
import type { ProjectProperties } from "../contract/generated/ProjectProperties";
import type { ProjectSummary } from "../contract/generated/ProjectSummary";
import type { RecentItem } from "../contract/generated/RecentItem";
import type { TextPosition } from "../contract/generated/TextPosition";
import type { ToolStatus } from "../contract/generated/ToolStatus";
import type { CodeEditorHandle } from "../editor/CodeEditor";
import { isAssemblyPath } from "../editor/asmLanguage";
import { caretOf, disposeModel, documentText, renameModel, replaceDocumentText, setCaret } from "../editor/models";
import { THEMES } from "../editor/themes";
import { MEMORY_LENGTH, addressOfView, firstMemoryAddress } from "../panels/debugFormat";
import { isMessageKey, translate, translateCode, type Locale, type MessageKey } from "../i18n";
import {
  closeDocument,
  cycleDocument,
  documentAt,
  documentDeleted,
  documentEdited,
  documentEncoded,
  documentReopened,
  documentKey,
  documentRef,
  documentSaved,
  fileName,
  isWithin,
  openDocument,
  openUntitled,
  relativeTo,
  renameDocuments,
  samePath,
  sessionOf,
  type DocumentId,
  type DocumentsState,
  type OpenDocument,
} from "./documents";
import { folderSetupRequest, projectChoices, resumedChoice, STARTER, type FolderSetupForm, type TargetChoice } from "./projectSetup";
import {
  applyBuildEvent,
  applyDebugEvent,
  applyRunEvent,
  initialSession,
  startingSession,
  toggleBreakpoint,
  withBreakpointEnabled,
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
  // A name the explorer refuses is reported with the key of its text.
  if (code && isMessageKey(code)) return translate(get().locale, code, ...(args ?? []));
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

/** Shows the languages of the UI, to choose one. */
export function chooseLanguage() {
  set({ dialog: { kind: "language" } });
}

/** The UI speaks this language from now on; the choice is kept for the next start. */
export function setLocale(locale: Locale) {
  set({ locale, dialog: null });
}

export function toggleFullScreen() {
  void api.toggleFullScreen().catch((error) => setStatus("status.task.failed", errorMessage(error)));
}

/** Leaves full screen; a window that is not in it stays as it is. */
export function leaveFullScreen() {
  void api.windowIsFullScreen().then((fullScreen) => fullScreen && toggleFullScreen(), () => undefined);
}

// ---- Project and documents ----

export async function loadAppInfo() {
  set({ appInfo: await api.appInfo().catch(() => null) });
}

/** Open Recent: the list is read again first, so what is no longer on disk is not offered. */
export async function showOpenRecent() {
  await loadRecentItems();
  set({ dialog: { kind: "openRecent" } });
}

export async function loadRecentItems() {
  set({ recentItems: await api.listRecentItems().catch(() => []) });
}

function rememberRecent(kind: RecentItem["kind"], path: string) {
  return api.addRecentItem(kind, path).then((recentItems) => set({ recentItems }), () => undefined);
}

/** Forgets one recent item; nothing on disk is touched. */
export async function removeRecentItem(item: RecentItem) {
  try {
    set({ recentItems: await api.removeRecentItem(item.kind, item.path) });
  } catch (error) {
    setStatus("status.task.failed", errorMessage(error));
  }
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

const dialogTitle = (key: MessageKey, ...args: Array<string | number>) => translate(get().locale, key, ...args);

export async function chooseProject() {
  const root = await pickPath(() => api.pickFolder(dialogTitle("dialog.openProject.title")), { kind: "openProject" });
  if (root) await openProject(root, true);
}

export async function chooseFile() {
  const path = await pickPath(() => api.pickFile(dialogTitle("dialog.openFile.title")), { kind: "openFile" });
  if (path) await openPath(path);
}

// ---- Tool Doctor ----

/** Changes what the dialog of that kind shows, unless it was closed meanwhile. */
function updateDialog<K extends Dialog["kind"]>(kind: K, change: Partial<Extract<Dialog, { kind: K }>>) {
  const { dialog } = get();
  if (dialog?.kind === kind) set({ dialog: { ...dialog, ...change } as Dialog });
}

const updateToolDoctor = (change: Partial<Extract<Dialog, { kind: "toolDoctor" }>>) => updateDialog("toolDoctor", change);

/** Lists the tools again; the Tool Doctor says it is scanning until they arrive. Returns whether they did. */
async function loadTools(list: () => Promise<ToolStatus[]>): Promise<boolean> {
  updateToolDoctor({ tools: null, feedback: undefined });
  try {
    updateToolDoctor({ tools: await list() });
    return true;
  } catch (error) {
    updateToolDoctor({ tools: [], feedback: errorMessage(error) });
    return false;
  }
}

/** `resume` is the dialog that sent the user here; closing the Tool Doctor returns to it. */
export function showToolDoctor(resume?: Dialog) {
  set({ dialog: { kind: "toolDoctor", tools: null, resume } });
  return loadTools(() => api.listTools());
}

/**
 * Closes the Tool Doctor. Opened from New Project or Set up this folder, it gives way to that dialog again,
 * with what was typed and with the toolchains read anew, since a tool may have been registered meanwhile.
 */
export async function closeToolDoctor() {
  const { dialog } = get();
  const resume = dialog?.kind === "toolDoctor" ? dialog.resume : undefined;
  if (resume?.kind !== "newProject" && resume?.kind !== "folderSetup") return set({ dialog: null });
  const options = await api.projectOptions().catch(() => resume.options);
  const draft = resume.draft && { ...resume.draft, choice: resumedChoice(options, resume.draft.choice) };
  set({ dialog: { ...resume, options, draft, error: undefined } as Dialog });
}

export async function rescanTools() {
  if (await loadTools(() => api.rescanTools())) updateToolDoctor({ feedback: dialogTitle("dialog.doctor.scanned") });
}

export async function chooseToolsFolder() {
  const title = dialogTitle("dialog.doctor.chooseFolder");
  const folder = await pickPath(() => api.pickFolder(title), { kind: "addToolsFolder" });
  if (folder) await addToolsFolder(folder);
}

/** Registers the tools of a folder and says in the Tool Doctor which ones, or why none. */
export async function addToolsFolder(folder: string) {
  const { dialog } = get();
  set({ dialog: { kind: "toolDoctor", tools: null, resume: dialog?.kind === "toolDoctor" ? dialog.resume : undefined } });
  let feedback: string;
  try {
    const added = await api.addToolsFolder(folder);
    const names = added.map((tool) => (tool.version === "unknown" ? tool.toolId : `${tool.toolId} ${tool.version}`));
    feedback =
      added.length === 0
        ? dialogTitle("dialog.doctor.nothingFound", folder)
        : dialogTitle("dialog.doctor.added", added.length, folder, names.join(", "));
  } catch (error) {
    feedback = errorMessage(error);
  }
  if (await loadTools(() => api.listTools())) updateToolDoctor({ feedback });
}

/** Where a typed or picked path lives: in the open project when it is relative or under the project's root. */
function locate(path: string): DocumentId {
  const root = get().project?.root ?? null;
  if (!isAbsolutePath(path)) return { projectRoot: root, path };
  const inside = root === null ? null : relativeTo(root, path);
  return inside === null ? { projectRoot: null, path } : { projectRoot: root, path: inside };
}

export function openPath(path: string, position?: { line: number; column?: number }) {
  const { projectRoot, path: located } = locate(path);
  return openFile(projectRoot, located, position);
}

/** The folder the explorer shows: the one of the open project, or the plain folder. */
function workspaceRoot(): string | null {
  const { project, folder } = get();
  return project?.root ?? folder?.root ?? null;
}

/**
 * Opens a folder. One that has an `idearm.toml` opens as a project; any other one is asked about first,
 * and opens all the same (ADR-023). `chosen` says the folder comes from a picker or was typed: one that lies
 * inside a project is then asked about, since the picker may have completed the path to a subfolder.
 */
export function openProject(root: string, chosen = false): Promise<void> {
  return root === workspaceRoot() ? openFolder(root, chosen) : afterUnsavedChanges(() => openFolder(root, chosen));
}

/**
 * Runs `proceed` when leaving the open documents loses nothing: at once when none has unsaved changes, else
 * after the user answered the question the window asks before it closes.
 */
function afterUnsavedChanges(proceed: () => Promise<void>): Promise<void> {
  if (!get().documents.some((document) => document.dirty)) return proceed();
  set({ dialog: { kind: "confirmQuit", then: () => void proceed() } });
  return Promise.resolve();
}

/**
 * Closes the documents that do not belong to the folder that becomes the workspace, as VS Code does when
 * its folder changes. The user was asked about unsaved changes before.
 */
function closeDocumentsOutside(belongs: (document: OpenDocument) => boolean) {
  get()
    .documents.filter((document) => !belongs(document))
    .forEach((document) => discardDocument(document.key));
}

/**
 * Forgets what the last build, run or debug session left: the logs, the console, the problems of the build
 * and the badge of the session. They belong to the folder that is left. A program that still runs keeps them.
 */
function forgetLastSession() {
  if (get().task !== null) return;
  const { programSession, buildLog, buildOutcome, programOutput, buildDiagnostics, waitingForInput } = initialSession;
  set({ programSession, buildLog, buildOutcome, programOutput, buildDiagnostics, waitingForInput });
}

async function openFolder(root: string, chosen: boolean) {
  let survey: FolderSurvey;
  try {
    survey = await api.surveyFolder(root);
  } catch (error) {
    return setStatus("status.openFailed", errorMessage(error));
  }
  if (survey.hasDescription) await loadProject(root);
  else if (chosen && survey.enclosingProject !== null) set({ dialog: { kind: "insideProject", folder: root, project: survey.enclosingProject, survey } });
  else await showFolderSetup(root, survey);
}

/** Opens the project the chosen folder lies in, instead of the folder. */
export async function openEnclosingProject() {
  const { dialog } = get();
  if (dialog?.kind !== "insideProject") return;
  set({ dialog: null });
  await loadProject(dialog.project);
}

/** Opens the chosen folder itself, as any folder without an `idearm.toml` opens. */
export async function openChosenFolder() {
  const { dialog } = get();
  if (dialog?.kind === "insideProject") await showFolderSetup(dialog.folder, dialog.survey);
}

/** Reads the description of a project and shows it, or offers what can be done about one that cannot be read. */
async function loadProject(root: string, opened?: string | null) {
  try {
    await showProject(await api.openProject(root), opened);
  } catch (error) {
    if (!(await offerBrokenDescription(root, error))) setStatus("status.openFailed", errorMessage(error));
  }
}

/** Makes a project the open one and opens `opened`: its main file unless another one, or none, is given. */
async function showProject(project: ProjectSummary, opened: string | null = project.entry) {
  if (workspaceRoot() !== project.root) {
    closeDocumentsOutside((document) => document.projectRoot === project.root);
    forgetLastSession();
  }
  set({ project, folder: null, configuration: project.configurations[0] ?? "debug", breakpoints: [] });
  setStatus("status.project.opened", project.name);
  await rememberRecent("project", project.root);
  showSideView("explorer");
  // The same folder may have been showing as a plain one, before its files were created.
  refreshExplorer();
  void api.listBreakpoints(project.root).then((breakpoints) => set({ breakpoints }), () => undefined);
  // Without a watch the explorer still follows what the IDE itself does, and its Refresh button.
  void api.watchProject(project.root).catch(() => undefined);
  if (opened !== null) await openFile(project.root, opened);
}

/** Shows a folder that is not a project: the explorer works in it and its files open on their own. */
async function showFolder(root: string) {
  if (get().folder?.root !== root) {
    closeDocumentsOutside((document) => !document.untitled && document.projectRoot === null && relativeTo(root, document.path) !== null);
    forgetLastSession();
    set({ folder: { root, name: fileName(root.replace(/[/\\]+$/, "")) }, project: null, breakpoints: [] });
    setStatus("status.folder.opened", get().folder?.name ?? root);
    await rememberRecent("project", root);
    void api.watchProject(root).catch(() => undefined);
  }
  showSideView("explorer");
  refreshExplorer();
}

// ---- The last session ----

/** How long the workbench is left alone before what it shows is written down. */
const SESSION_SAVE_DELAY = 500;
let restoring: Promise<void> | null = null;
/** False until the last session is back, so the empty workbench of a start is never saved over it. */
let sessionRestored = false;
let savedSession = "";
let sessionTimer: ReturnType<typeof setTimeout> | undefined;

/** The editor's caret moved in the document `key`. */
export function caretMoved(key: string, cursor: TextPosition) {
  setCaret(key, cursor);
  set({ cursor });
}

/** Writes down the folder, the tabs and the carets when they changed since they were last written. */
export async function saveSession() {
  clearTimeout(sessionTimer);
  sessionTimer = undefined;
  if (!sessionRestored) return;
  const session = sessionOf(get(), workspaceRoot(), caretOf);
  const written = JSON.stringify(session);
  if (written === savedSession) return;
  savedSession = written;
  await api.saveSession(session).catch(() => undefined);
}

/**
 * Shows what the workbench showed when it was last closed: its folder, its tabs with their carets and the
 * tab that was showing. What is gone since then is left out without a word. From then on the session is
 * kept up to date. Asked twice, it restores once.
 */
export function restoreSession(): Promise<void> {
  return (restoring ??= (async () => {
    const session = await api.loadSession().catch(() => null);
    await restoreShown(session).finally(() => {
      set({ starting: false });
      // Two frames later the workbench has drawn what came back: the start is over.
      onceDrawn(() => void api.startupReady(performance.now()).catch(() => undefined));
    });
    savedSession = JSON.stringify(session);
    sessionRestored = true;
    useWorkbench.subscribe(() => {
      sessionTimer ??= setTimeout(() => void saveSession(), SESSION_SAVE_DELAY);
    });
    // What came back may be less than what was saved.
    await saveSession();
  })());
}

const onceDrawn = (then: () => void) =>
  typeof requestAnimationFrame === "function" ? requestAnimationFrame(() => requestAnimationFrame(then)) : then();

/** Opens again the folder and the documents of a saved session, as far as they still exist. */
async function restoreShown(session: Awaited<ReturnType<typeof api.loadSession>> | null): Promise<void> {
  if (session?.folder) await reopenFolder(session.folder);
  for (const saved of session?.documents ?? []) {
    // A document of a project that did not open again has no project to belong to.
    if (saved.projectRoot !== null && saved.projectRoot !== get().project?.root) continue;
    try {
      const file = await api.readFile(saved.projectRoot, saved.path);
      setCaret(documentKey(saved), saved.caret);
      set((state) => openDocument(state, { ...saved, text: file.text, encoding: file.encoding, lineEnding: file.lineEnding }));
    } catch {
      // The file is gone.
    }
  }
  const shown = session?.active == null ? undefined : session.documents[session.active];
  const activeKey = shown && documentKey(shown);
  if (activeKey && get().documents.some((document) => document.key === activeKey)) set({ activeKey });
}

async function reopenFolder(root: string) {
  try {
    const survey = await api.surveyFolder(root);
    if (survey.hasDescription) await loadProject(root, null);
    else await showFolder(root);
  } catch {
    // The folder is gone: the workbench starts empty.
  }
}

// ---- Creating, setting up and changing a project (ADR-023) ----

/** Asks for a folder with the native picker; null when the user cancels or there is no picker. */
export function browseFolder(title: MessageKey): Promise<string | null> {
  return api.pickFolder(dialogTitle(title)).catch(() => null);
}

export function showNewProject(): Promise<void> {
  return afterUnsavedChanges(openNewProject);
}

async function openNewProject() {
  try {
    set({ dialog: { kind: "newProject", options: await api.projectOptions() } });
  } catch (error) {
    setStatus("status.task.failed", errorMessage(error));
  }
}

/** Creates the project and opens it with its starter source. A failure stays in the dialog. */
export async function createProject(parent: string, name: string, choice: TargetChoice) {
  try {
    const created = await api.createProject(parent.trim(), name.trim(), projectChoices(choice));
    set({ dialog: null });
    await showProject(created.project, created.starter);
  } catch (error) {
    updateDialog("newProject", { error: errorMessage(error) });
  }
}

/**
 * Makes a project of its own out of an example of the Academic Center and opens it, after asking about
 * unsaved changes. It goes next to the open project, so nothing of the user is written over.
 */
export function openExample(name: string, code: string): Promise<void> {
  return afterUnsavedChanges(async () => {
    try {
      const created = await api.openExample(get().project?.root ?? null, name, code);
      await showProject(created.project, created.starter);
    } catch (error) {
      setStatus("status.openFailed", errorMessage(error));
    }
  });
}

/** Asks which files to create in a folder that has no `idearm.toml`. `survey` is what the folder holds, when known. */
export async function showFolderSetup(folder: string, survey?: FolderSurvey) {
  try {
    const [found, options] = await Promise.all([survey ?? api.surveyFolder(folder), api.projectOptions()]);
    set({ dialog: { kind: "folderSetup", folder, survey: found, options } });
  } catch (error) {
    setStatus("status.openFailed", errorMessage(error));
  }
}

/**
 * Creates the files the user ticked. With `idearm.toml` among them the folder opens as a project;
 * without it, as a plain folder. A failure stays in the dialog.
 */
export async function setUpFolder(form: FolderSetupForm) {
  const { dialog } = get();
  if (dialog?.kind !== "folderSetup") return;
  const { setup, choices } = folderSetupRequest(form, dialog.survey);
  try {
    const project = await api.setUpFolder(dialog.folder, null, setup, choices);
    set({ dialog: null });
    if (project) {
      adoptDocuments(project.root);
      await showProject(project);
    } else {
      await showFolder(dialog.folder);
      if (setup.starter) await openEntry(STARTER);
    }
  } catch (error) {
    updateDialog("folderSetup", { error: errorMessage(error) });
  }
}

/** "Not now": the folder opens without anything being written. */
export async function openFolderAsIs() {
  const { dialog } = get();
  if (dialog?.kind !== "folderSetup") return;
  set({ dialog: null });
  await showFolder(dialog.folder);
}

/** The files of a folder that were open on their own become documents of the project it now is. */
function adoptDocuments(root: string) {
  const state = get();
  const documents = state.documents.map((document) => {
    const path = document.untitled || document.projectRoot !== null ? null : relativeTo(root, document.path);
    return path === null ? document : { ...document, projectRoot: root, path, key: documentKey({ projectRoot: root, path }) };
  });
  const active = state.documents.findIndex((document) => document.key === state.activeKey);
  moveDocuments({ documents, activeKey: documents[active]?.key ?? null });
}

export async function showProjectProperties(root: string | undefined = get().project?.root) {
  if (!root) return setStatus("status.needsProject");
  try {
    const [loaded, options, survey] = await Promise.all([
      api.getProjectProperties(root),
      api.projectOptions(),
      api.surveyFolder(root).catch(() => null),
    ]);
    set({ dialog: { kind: "projectProperties", root, options, sources: survey?.sources ?? [], loaded } });
  } catch (error) {
    if (!(await offerBrokenDescription(root, error))) setStatus("status.openFailed", errorMessage(error));
  }
}

/** Saves the properties. A check that fails stays in the dialog, and nothing was written. */
export async function saveProjectProperties(properties: ProjectProperties) {
  const { dialog } = get();
  if (dialog?.kind !== "projectProperties") return;
  try {
    const project = await api.saveProjectProperties(dialog.root, properties);
    set({ dialog: null });
    // Saved from the offer of a description that could not be read, the project was not open yet.
    if (get().project?.root === project.root) projectChanged(project);
    else await showProject(project);
    await reloadChangedDocuments(project.root);
    setStatus("status.project.saved", project.name);
  } catch (error) {
    updateDialog("projectProperties", { error: errorMessage(error) });
  }
}

/** The open project was described anew: the explorer, the analysis of the editor and the Run label follow. */
function projectChanged(project: ProjectSummary) {
  set((state) => ({
    project,
    configuration: project.configurations.includes(state.configuration) ? state.configuration : (project.configurations[0] ?? "debug"),
  }));
  refreshExplorer();
  analyzeSoon(activeDocument(get()));
}

const DESCRIPTION = "idearm.toml";

let reloads: Promise<void> = Promise.resolve();

/**
 * Reads again the open documents of a folder whose files were written behind the editor: by Properties, by
 * a rename that rewrites `idearm.toml`, or by another program. A tab without unsaved changes takes the new
 * text. A tab with them is left alone and the status bar says so; saving it writes over the file.
 */
export function reloadChangedDocuments(root: string): Promise<void> {
  // One at a time: the watcher reports a burst of changes as several events.
  reloads = reloads.then(() => readChangedDocuments(root));
  return reloads;
}

async function readChangedDocuments(root: string) {
  const inside = (document: OpenDocument) =>
    !document.untitled && (document.projectRoot === root || (document.projectRoot === null && relativeTo(root, document.path) !== null));
  for (const opened of get().documents.filter(inside)) {
    let gone = false;
    // In the encoding the tab has: a file reopened as CP437 is not guessed again as another one.
    const file = await api.readFile(opened.projectRoot, opened.path, opened.encoding).catch((error: unknown) => {
      gone = (error as Partial<CommandError> | null)?.code === "file.read.missing";
      return null;
    });
    // A file that is gone keeps its tab and its text, marked as deleted; one that cannot be read stays as it is.
    set((state) => documentDeleted(state, opened.key, gone));
    const document = get().documents.find((candidate) => candidate.key === opened.key);
    if (file && document) takeFileText(document, file.text);
  }
}

/** An open document whose file now holds `text`: a tab without unsaved changes takes it, one with them is left alone. */
function takeFileText(document: OpenDocument, text: string) {
  if (text === document.savedText) return;
  const live = documentText(document);
  if (document.dirty && live !== text) {
    // The file is what the tab is compared with from now on, so this is said once for each change.
    set((state) => ({ documents: state.documents.map((each) => (each.key === document.key ? { ...each, savedText: text } : each)) }));
    setStatus("status.changedOnDisk", document.name);
    return;
  }
  set((state) => documentSaved(state, document.key, text));
  if (live !== text) replaceDocumentText(document, text);
  if (get().activeKey === document.key) analyzeSoon(get().documents.find((candidate) => candidate.key === document.key) ?? null);
}

/** Takes away the reason the open dialog shows for its last failure, once the user changes something in it. */
export function clearDialogError() {
  const { dialog } = get();
  if (dialog && "error" in dialog && dialog.error !== undefined) set({ dialog: { ...dialog, error: undefined } as Dialog });
}

/** Reads the open project again after its `idearm.toml` was saved in the editor. */
async function rereadProject(root: string) {
  try {
    projectChanged(await api.openProject(root));
  } catch (error) {
    if (!(await offerBrokenDescription(root, error))) setStatus("status.openFailed", errorMessage(error));
  }
}

/**
 * For an `idearm.toml` that cannot be read, shows what is wrong and where, with the way to the file and,
 * when the backend still has the values it last read, to Properties. Returns whether the error was that one.
 */
async function offerBrokenDescription(root: string, error: unknown): Promise<boolean> {
  const { code, message, arguments: args = [] } = (typeof error === "object" && error !== null ? error : {}) as Partial<CommandError>;
  if (code !== "project.toml.invalid") return false;
  const recoverable = await api.getProjectProperties(root).then((loaded) => loaded.recovered, () => false);
  const dialog: Dialog = {
    kind: "brokenDescription",
    root,
    reason: args[0] ?? String(message),
    file: args[1] ?? absolutePath(root, DESCRIPTION),
    line: Number(args[2]) || null,
    recoverable,
  };
  set({ dialog });
  return true;
}

/** Opens the description that cannot be read, at the line that is wrong. */
export function openBrokenDescription() {
  const { dialog } = get();
  if (dialog?.kind !== "brokenDescription") return;
  set({ dialog: null });
  void openPath(dialog.file, dialog.line === null ? undefined : { line: dialog.line });
}

export async function openFile(projectRoot: string | null, path: string, position?: { line: number; column?: number }) {
  const key = documentKey({ projectRoot, path });
  if (get().documents.some((document) => document.key === key)) {
    set({ activeKey: key });
  } else {
    try {
      const file = await api.readFile(projectRoot, path);
      set((state) => openDocument(state, { projectRoot, path, text: file.text, encoding: file.encoding, lineEnding: file.lineEnding }));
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
  const target = documentAt(documents, project?.root ?? null, location.path);
  void openFile(target.projectRoot, target.path, {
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
 * arrives after a newer request is dropped, and a command that rejects leaves the view empty. Only Assembly
 * files are analyzed: a `.gitignore` or a text file is not Assembly and gets no diagnostics.
 */
export function analyzeSoon(document: OpenDocument | null) {
  window.clearTimeout(analysisTimer);
  const run = ++analysisRun;
  if (!document) return set({ outline: [] });
  if (!isAssemblyPath(document.path)) {
    return set((state) => ({ outline: [], lintDiagnostics: { ...state.lintDiagnostics, [document.key]: [] } }));
  }
  analysisTimer = window.setTimeout(async () => {
    const text = documentText(document);
    if (text === null) return;
    const reference = documentRef(document, text);
    const [diagnostics, outline] = await Promise.all([
      api.lintDocument(reference, document.encoding).catch(() => []),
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
  const targetKey = documentKey({ projectRoot, path });
  const open = targetKey === key ? undefined : get().documents.find((candidate) => candidate.key === targetKey);
  discardDocument(key);
  refreshExplorer();
  setStatus("status.saved", path);
  if (!open) return set((state) => openDocument(state, { projectRoot, path, text, encoding: document.encoding }));
  // The file of another tab was written over: that tab follows it as it follows a change on disk, and one
  // with unsaved changes keeps them and says so.
  set((state) => ({ ...documentEncoded(state, targetKey, document.encoding), activeKey: targetKey }));
  takeFileText({ ...open, encoding: document.encoding }, text);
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
    set((state) => documentSaved(state, document.key, text, documentText(document) ?? text));
    setStatus("status.saved", document.name);
    const { project } = get();
    if (project && document.projectRoot === project.root && samePath(document.path, DESCRIPTION)) await rereadProject(project.root);
    return true;
  } catch (error) {
    setStatus("status.saveFailed", document.name, errorMessage(error));
    return false;
  }
}

/** Opens the dialog that reopens or saves the active document in another encoding. */
export function showEncodings(mode: "reopen" | "save") {
  if (activeDocument(get())) set({ dialog: { kind: "encoding", mode } });
}

/**
 * Reads the active document's file again in the encoding the user names, for a file whose encoding was
 * guessed wrong. Unsaved changes would be lost, so a changed document and one without a file are left alone.
 */
export async function reopenWithEncoding(encoding: string) {
  const document = activeDocument(get());
  if (!document || document.untitled || document.dirty) return;
  try {
    const file = await api.readFile(document.projectRoot, document.path, encoding);
    replaceDocumentText(document, file.text);
    set((state) => documentReopened(state, document.key, file));
    setStatus("status.reopened", document.name, file.encoding);
    analyzeSoon(activeDocument(get()));
  } catch (error) {
    setStatus("status.openFailed", errorMessage(error));
  }
}

/** Saves the active document in another encoding, which it keeps only when the save worked. */
export async function saveWithEncoding(encoding: string) {
  const document = activeDocument(get());
  if (!document) return;
  set((state) => documentEncoded(state, document.key, encoding));
  if (await saveDocument({ ...document, encoding })) return analyzeSoon(activeDocument(get()));
  set((state) => documentEncoded(state, document.key, document.encoding));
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

/** Answers whether the window may close now. With unsaved changes it may not, and the user is asked. */
export function requestQuit(): boolean {
  if (!get().documents.some((candidate) => candidate.dirty)) return true;
  set({ dialog: { kind: "confirmQuit" } });
  return false;
}

/**
 * Saves every changed document and closes the window, or does what `then` says instead. Neither happens
 * when a document could not be saved.
 */
export async function saveAllAndQuit(then: () => void | Promise<void> = api.windowDestroy) {
  await saveAll();
  if (!get().documents.some((candidate) => candidate.dirty)) await then();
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

// ---- Explorer: the file operations of the open project or plain folder. Paths are relative to it. ----

/**
 * The document a file of the explorer is: one of the project, or in a plain folder a file on its own,
 * with its absolute path. Null with nothing open.
 */
function entryDocument(path: string): DocumentId | null {
  const { project, folder } = get();
  if (project) return { projectRoot: project.root, path };
  return folder ? { projectRoot: null, path: absolutePath(folder.root, path) } : null;
}

/** Opens a file of the explorer. */
export function openEntry(path: string): Promise<void> {
  const document = entryDocument(path);
  return document ? openFile(document.projectRoot, document.path) : Promise.resolve();
}

/** The path the explorer shows a document under, or null for one that is not in the folder it shows. */
export function entryPath(document: DocumentId | null): string | null {
  const { project, folder } = get();
  if (!document || document.untitled) return null;
  if (project) return document.projectRoot === project.root ? document.path : null;
  return folder && document.projectRoot === null ? relativeTo(folder.root, document.path) : null;
}

/** Makes the explorer read again the folders it shows. */
const refreshExplorer = () => set((state) => ({ explorerRevision: state.explorerRevision + 1 }));

const reloadBreakpoints = (root: string) =>
  void api.listBreakpoints(root).then((breakpoints) => set({ breakpoints }), () => undefined);

/** Checks a name while it is typed in the explorer. A check that could not be made is itself an error. */
export function checkEntryName(parent: string, name: string, kind: EntryKind, renamed: string | null): Promise<NameCheck | null> {
  const root = workspaceRoot();
  if (!root) return Promise.resolve(null);
  return api
    .checkEntryName(root, parent, name, kind, renamed)
    .catch((error): NameCheck => ({ severity: "error", code: "explorer.error", arguments: [errorMessage(error)] }));
}

/** Creates a file or a folder and resolves to it, or to null when it could not be created. A new file opens. */
export async function createEntry(parent: string, name: string, kind: EntryKind): Promise<FileEntry | null> {
  const root = workspaceRoot();
  if (!root) return null;
  try {
    const entry = await api.createEntry(root, parent, name, kind);
    refreshExplorer();
    setStatus("status.explorer.created", entry.path);
    if (!entry.directory) await openEntry(entry.path);
    return entry;
  } catch (error) {
    setStatus("explorer.error", errorMessage(error));
    return null;
  }
}

/**
 * Renames a file or a folder and resolves to it, or to null when it could not be renamed. The open
 * documents under it follow, with their unsaved changes, and so do the breakpoints and `idearm.toml`.
 */
export async function renameEntry(path: string, name: string): Promise<FileEntry | null> {
  const root = workspaceRoot();
  const from = entryDocument(path);
  if (!root || !from) return null;
  try {
    const { entry, project } = await api.renameEntry(root, path, name);
    const to = entryDocument(entry.path);
    if (to && entry.path !== path) moveDocuments(renameDocuments(get(), from.projectRoot, from.path, to.path));
    if (project) set({ project });
    // The rename rewrote idearm.toml; a tab that shows it follows.
    if (project) void reloadChangedDocuments(root);
    if (get().project) reloadBreakpoints(root);
    refreshExplorer();
    if (project) setStatus("status.project.updated", entry.path);
    else setStatus("status.explorer.renamed", entry.name);
    return entry;
  } catch (error) {
    setStatus("explorer.error", errorMessage(error));
    return null;
  }
}

/** Gives the open documents the places `renamed` says, with their models and their diagnostics. */
function moveDocuments(renamed: DocumentsState) {
  const state = get();
  const lintDiagnostics = { ...state.lintDiagnostics };
  // The models first: the editor asks for the one of the new name as soon as the tab has it.
  state.documents.forEach((before, index) => {
    const after = renamed.documents[index];
    if (after.key === before.key) return;
    renameModel(before, after);
    if (before.key in lintDiagnostics) {
      lintDiagnostics[after.key] = lintDiagnostics[before.key];
      delete lintDiagnostics[before.key];
    }
  });
  set({ ...renamed, lintDiagnostics });
}

/** Asks before deleting an entry. The question says whether it goes to the recycle bin or is gone for good. */
export async function requestDelete(entry: FileEntry) {
  const trash = await api.trashAvailable().catch(() => false);
  set({ dialog: { kind: "confirmDelete", entry, trash } });
}

/**
 * Deletes an entry the user confirmed. The tabs of what was deleted close, except the ones with unsaved
 * changes: saving one writes its file again, so nothing typed is lost.
 */
export async function deleteEntry(entry: FileEntry, permanently: boolean) {
  const { project } = get();
  const root = workspaceRoot();
  const deleted = entryDocument(entry.path);
  if (!root || !deleted) return;
  try {
    const deletion = await api.deleteEntry(root, entry.path, permanently);
    get()
      .documents.filter((document) => document.projectRoot === deleted.projectRoot && !document.untitled && !document.dirty)
      .filter((document) => isWithin(document.path, deleted.path))
      .forEach((document) => discardDocument(document.key));
    if (project) reloadBreakpoints(root);
    refreshExplorer();
    if (project && isWithin(project.entry, entry.path)) setStatus("status.project.entryDeleted", project.entry);
    else setStatus(deletion === "movedToTrash" ? "status.explorer.trashed" : "status.explorer.deleted", entry.name);
  } catch (error) {
    // Some entries cannot be recycled, such as the ones on a network drive: ask before destroying them.
    if (!permanently) set({ dialog: { kind: "confirmDelete", entry, trash: false, trashFailed: true } });
    else setStatus("explorer.error", errorMessage(error));
  }
}

/** The absolute path of an entry of a project or a folder, with the separator its root is written with. */
export function absolutePath(root: string, path: string): string {
  const separator = root.includes("\\") ? "\\" : "/";
  return [root.replace(/[\\/]+$/, ""), ...path.split("/").filter(Boolean)].join(separator);
}

export function copyText(text: string) {
  void navigator.clipboard?.writeText(text);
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

/** Project, Package: saves, makes the distribution in `dist/` and shows what it holds. */
export async function packageProject() {
  const { project, task } = get();
  if (!project) return setStatus("status.needsProject");
  if (task) return;
  await saveAll();
  // A document that could not be saved has said so; the distribution would not hold what the user sees.
  if (get().documents.some((document) => document.dirty)) return;
  setStatus("status.package.running", project.name);
  try {
    const result = await api.packageProject(project.root);
    setStatus("status.package.done", result.directory);
    set({ dialog: { kind: "packaged", result } });
  } catch (error) {
    setStatus("status.task.failed", errorMessage(error));
  }
  // The dist folder is new, and so is build/release when the release build was made.
  refreshExplorer();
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

/** The answer of the backend replaces what the UI showed at once; a file on its own has only the UI's list. */
function saveBreakpoints(change: (projectRoot: string) => Promise<Breakpoint[]>) {
  const root = get().project?.root;
  if (root) void change(root).then((breakpoints) => set({ breakpoints }), () => undefined);
}

/** A disabled breakpoint keeps its line and does not stop the program. */
export function setBreakpointEnabled({ path, line }: Breakpoint, enabled: boolean) {
  set((state) => ({ breakpoints: withBreakpointEnabled(state.breakpoints, path, line, enabled) }));
  saveBreakpoints((root) => api.setBreakpointEnabled(root, path, line, enabled));
}

export function clearBreakpoints() {
  set({ breakpoints: [] });
  saveBreakpoints(api.clearBreakpoints);
}

/** Watches an expression such as `AX` or `[SI]`: read now when the program is paused, and at every stop. */
export function addWatch(expression: string) {
  const watch = expression.trim();
  const { watches, task, debugPhase } = get();
  if (!watch || watches.includes(watch)) return;
  set({ watches: [...watches, watch] });
  if (task?.kind === "debug" && debugPhase === "paused") void evaluateWatches(task.id, [watch]);
}

export function removeWatch(expression: string) {
  set((state) => ({ watches: state.watches.filter((watch) => watch !== expression) }));
}

async function evaluateWatches(task: number, watches: string[]) {
  const values = await Promise.all(watches.map((watch) => api.debugEvaluate(task, watch).catch(() => null)));
  const read = Object.fromEntries(watches.map((watch, index) => [watch, values[index]]));
  set((state) => ({ debugViews: { ...state.debugViews, watchValues: { ...state.debugViews.watchValues, ...read } } }));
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
  // The memory view shows the same bytes after a step, and opens by itself at the first stop.
  const { debugViews, registers } = get();
  const address = debugViews.memory ? addressOfView(debugViews.memory) : registers && firstMemoryAddress(registers);
  if (address) await readMemory(address, debugViews.memory?.bytes.length || MEMORY_LENGTH);
  await evaluateWatches(task, get().watches);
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
          (capabilities) => set((state) => ({ debugViews: { ...state.debugViews, capabilities, attached: true } })),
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
    // The window waits for the session to be written before it goes.
    events.onWindowCloseRequested(async () => {
      if (!requestQuit()) return false;
      await saveSession();
      return true;
    }),
    events.onProjectFilesChanged((root) => {
      if (root !== workspaceRoot()) return;
      refreshExplorer();
      void reloadChangedDocuments(root);
    }),
  ];
  return () => subscriptions.forEach((subscription) => void subscription.then((unlisten) => unlisten(), () => undefined));
}
