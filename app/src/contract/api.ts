// Typed frontend side of the wire contract. The UI calls the backend only through
// this file; the types come from `cargo test -p idearm-contract`.
import { invoke } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { open, save } from "@tauri-apps/plugin-dialog";

import type { AppInfo } from "./generated/AppInfo";
import type { Breakpoint } from "./generated/Breakpoint";
import type { BuildEvent } from "./generated/BuildEvent";
import type { CallFrame } from "./generated/CallFrame";
import type { CompletionItem } from "./generated/CompletionItem";
import type { CreatedProject } from "./generated/CreatedProject";
import type { DebugCapability } from "./generated/DebugCapability";
import type { DebugEvent } from "./generated/DebugEvent";
import type { Deletion } from "./generated/Deletion";
import type { Diagnostic } from "./generated/Diagnostic";
import type { DisasmLine } from "./generated/DisasmLine";
import type { DocumentRef } from "./generated/DocumentRef";
import type { EntryKind } from "./generated/EntryKind";
import type { FileContent } from "./generated/FileContent";
import type { FileEntry } from "./generated/FileEntry";
import type { FolderSetup } from "./generated/FolderSetup";
import type { FolderSurvey } from "./generated/FolderSurvey";
import type { HoverInfo } from "./generated/HoverInfo";
import type { KnowledgeCatalog } from "./generated/KnowledgeCatalog";
import type { KnowledgeEntry } from "./generated/KnowledgeEntry";
import type { KnowledgeFilter } from "./generated/KnowledgeFilter";
import type { KnowledgeSearchResult } from "./generated/KnowledgeSearchResult";
import type { LoadedProjectProperties } from "./generated/LoadedProjectProperties";
import type { Location } from "./generated/Location";
import type { MemoryAddress } from "./generated/MemoryAddress";
import type { MemoryAddressing } from "./generated/MemoryAddressing";
import type { MemoryView } from "./generated/MemoryView";
import type { NameCheck } from "./generated/NameCheck";
import type { OutlineItem } from "./generated/OutlineItem";
import type { PackagedProject } from "./generated/PackagedProject";
import type { ProjectChoices } from "./generated/ProjectChoices";
import type { ProjectOptions } from "./generated/ProjectOptions";
import type { ProjectProperties } from "./generated/ProjectProperties";
import type { ProjectSummary } from "./generated/ProjectSummary";
import type { RecentItem } from "./generated/RecentItem";
import type { RecentKind } from "./generated/RecentKind";
import type { ReferenceWork } from "./generated/ReferenceWork";
import type { RegisterState } from "./generated/RegisterState";
import type { RenamedEntry } from "./generated/RenamedEntry";
import type { RunChoice } from "./generated/RunChoice";
import type { RunEvent } from "./generated/RunEvent";
import type { RunTarget } from "./generated/RunTarget";
import type { SessionState } from "./generated/SessionState";
import type { StackFrame } from "./generated/StackFrame";
import type { TaskEvent } from "./generated/TaskEvent";
import type { TaskId } from "./generated/TaskId";
import type { TerminalId } from "./generated/TerminalId";
import type { TerminalMessage } from "./generated/TerminalMessage";
import type { TextPosition } from "./generated/TextPosition";
import type { ToolStatus } from "./generated/ToolStatus";

/** `projectRoot` is null for a file opened outside a project; `path` is then absolute. */
type Root = string | null;

const tauriApi = {
  appInfo: () => invoke<AppInfo>("app_info"),

  // Native dialogs and the window, served by Tauri itself. A picker resolves to null when the user cancels.
  pickFolder: (title: string) => open({ title, directory: true }),
  pickFile: (title: string) => open({ title }),
  pickSavePath: (title: string, defaultPath: string) => save({ title, defaultPath }),
  toggleFullScreen: async () => {
    const window = getCurrentWindow();
    await window.setFullscreen(!(await window.isFullscreen()));
  },
  // The window has no system title bar (ADR-020): the buttons of the app's own bar ask the window.
  windowMinimize: () => getCurrentWindow().minimize(),
  windowToggleMaximize: () => getCurrentWindow().toggleMaximize(),
  windowClose: () => getCurrentWindow().close(),
  /** Closes the window without asking it first, so `onWindowCloseRequested` is not heard again. */
  windowDestroy: () => getCurrentWindow().destroy(),
  windowIsMaximized: () => getCurrentWindow().isMaximized(),
  windowIsFullScreen: () => getCurrentWindow().isFullscreen(),
  /**
   * Tells the shell where the page draws its maximize button, in physical pixels inside the window, so
   * Windows 11 can offer its Snap Layouts there. A rectangle without area takes the button away.
   */
  setMaximizeButtonBounds: (x: number, y: number, width: number, height: number) =>
    invoke<void>("set_maximize_button_bounds", { x, y, width, height }),
  /** The colour behind the page in the theme in use, as `#rrggbb`: the window takes it, now and at the next start. */
  setWindowBackground: (color: string) => invoke<void>("set_window_background", { color }),
  /** The workbench has its session back, `pageMs` after the page began to load: the shell logs how long the start took. */
  startupReady: (pageMs: number) => invoke<void>("startup_ready", { pageMs }),
  /** The first frame and the first text of the page reached the screen, so long after it began to load. */
  startupPresented: (firstFrameMs: number, firstTextMs: number) => invoke<void>("startup_presented", { firstFrameMs, firstTextMs }),

  // Project and files
  /** Rejects with `project.toml.invalid` for a description that cannot be read: what is wrong, the file, the line. */
  openProject: (root: string) => invoke<ProjectSummary>("open_project", { root }),

  // Creating, setting up and changing a project (ADR-023).
  /** What the three dialogs offer on this machine. */
  projectOptions: () => invoke<ProjectOptions>("project_options"),
  /** Creates the project in a new folder named after it, inside `parent`. */
  /**
   * Makes a project out of the code of an example, in a new folder next to the project `beside`, or in
   * `IDEARM_Projects` under the user's home without one.
   */
  openExample: (beside: string | null, name: string, code: string) =>
    invoke<CreatedProject>("open_example", { beside, name, code }),
  createProject: (parent: string, name: string, choices: ProjectChoices) =>
    invoke<CreatedProject>("create_project", { parent, name, choices }),
  /** What a folder holds; it writes nothing, and answers for a project too. */
  surveyFolder: (folder: string) => invoke<FolderSurvey>("survey_folder", { folder }),
  /** Writes what `setup` asks for. The project comes back when `idearm.toml` was written, null otherwise. */
  setUpFolder: (folder: string, name: string | null, setup: FolderSetup, choices: ProjectChoices) =>
    invoke<ProjectSummary | null>("set_up_folder", { folder, name, setup, choices }),
  /** `recovered` says the file cannot be read and these are the values last read in this session. */
  getProjectProperties: (projectRoot: string) =>
    invoke<LoadedProjectProperties>("get_project_properties", { projectRoot }),
  /** Checks, then writes; a failed check names its field in the code and nothing is written. */
  saveProjectProperties: (projectRoot: string, properties: ProjectProperties) =>
    invoke<ProjectSummary>("save_project_properties", { projectRoot, properties }),

  listDirectory: (projectRoot: string, path: string) =>
    invoke<FileEntry[]>("list_directory", { projectRoot, path }),
  /** With an `encoding` the file is read in it; without one the backend tells the encoding from the bytes. */
  readFile: (projectRoot: Root, path: string, encoding?: string) =>
    invoke<FileContent>("read_file", { projectRoot, path, encoding: encoding ?? null }),
  writeFile: (projectRoot: Root, path: string, text: string, encoding: string) =>
    invoke<void>("write_file", { projectRoot, path, text, encoding }),

  // Explorer: the entries of the open project, or of a plain folder. Paths are relative to it, and `""` is
  // its folder.
  /** Checks a name while it is typed: null when it is fine. `renamed` is the entry being renamed, null when creating. */
  checkEntryName: (projectRoot: string, parent: string, name: string, kind: EntryKind, renamed: string | null) =>
    invoke<NameCheck | null>("check_entry_name", { projectRoot, parent, name, kind, renamed }),
  /** Creates a file or a folder in `parent`. A file name that ends with a slash creates a folder. */
  createEntry: (projectRoot: string, parent: string, name: string, kind: EntryKind) =>
    invoke<FileEntry>("create_entry", { projectRoot, parent, name, kind }),
  /** Renames in place. The breakpoints follow, and so does `idearm.toml`, whose project then comes back. */
  renameEntry: (projectRoot: string, path: string, name: string) =>
    invoke<RenamedEntry>("rename_entry", { projectRoot, path, name }),
  trashAvailable: () => invoke<boolean>("trash_available"),
  /** Moves the entry to the recycle bin, or destroys it when `permanently` says so. */
  deleteEntry: (projectRoot: string, path: string, permanently: boolean) =>
    invoke<Deletion>("delete_entry", { projectRoot, path, permanently }),
  /** Follows the changes on disk of one project at a time, heard through `onProjectFilesChanged`; null stops. */
  watchProject: (projectRoot: string | null) => invoke<void>("watch_project", { projectRoot }),

  // Editor queries. `locale` is the language of the texts that come back, such as `en` or `es`.
  /** `encoding` is the one the document's file is saved in. */
  lintDocument: (document: DocumentRef, encoding: string) => invoke<Diagnostic[]>("lint_document", { document, encoding }),
  complete: (document: DocumentRef, position: TextPosition, locale: string) =>
    invoke<CompletionItem[]>("complete", { document, position, locale }),
  hover: (document: DocumentRef, position: TextPosition, locale: string) =>
    invoke<HoverInfo | null>("hover", { document, position, locale }),
  outline: (document: DocumentRef) => invoke<OutlineItem[]>("outline", { document }),
  definition: (document: DocumentRef, position: TextPosition) =>
    invoke<Location | null>("definition", { document, position }),
  references: (document: DocumentRef, position: TextPosition) =>
    invoke<Location[]>("references", { document, position }),

  // Build and run: each returns at once and reports progress through events. A run or a debug session
  // that cannot start ends with a `failed` event instead of `exited`.
  buildProject: (projectRoot: string, configuration: string) =>
    invoke<TaskId>("build_project", { projectRoot, configuration }),
  runProject: (projectRoot: string, configuration: string) =>
    invoke<TaskId>("run_project", { projectRoot, configuration }),
  cleanProject: (projectRoot: string) => invoke<void>("clean_project", { projectRoot }),
  /** Makes the distribution in `dist/`, building the release configuration first when it is not current. */
  packageProject: (projectRoot: string) => invoke<PackagedProject>("package_project", { projectRoot }),
  stopTask: (task: TaskId) => invoke<void>("stop_task", { task }),
  sendProgramInput: (task: TaskId, text: string) => invoke<void>("send_program_input", { task, text }),

  // One-click Run of a file opened on its own; `path` is absolute. A file inside a project runs that
  // project; any other one is built among the user's settings, and nothing is written into its folder.
  // The three tasks report as the project ones do, and reject when the user still has to choose. `choice`
  // is a pick of the user for this run only, for when it could not be remembered. A run or a debug
  // session, of a file or of a project, rejects with `task.program-running` while another one is alive.
  describeRunTarget: (path: string) => invoke<RunTarget>("describe_run_target", { path }),
  /** Remembers how the file is built; returns the target after it. Rejects when the stored choices cannot be read. */
  rememberRunChoice: (path: string, toolchain: string, targetProfile: string) =>
    invoke<RunTarget>("remember_run_choice", { path, toolchain, targetProfile }),
  buildFile: (path: string, configuration: string, choice: RunChoice | null) =>
    invoke<TaskId>("build_file", { path, configuration, choice }),
  runFile: (path: string, configuration: string, choice: RunChoice | null) =>
    invoke<TaskId>("run_file", { path, configuration, choice }),
  debugFile: (path: string, configuration: string, choice: RunChoice | null) =>
    invoke<TaskId>("debug_file", { path, configuration, choice }),

  // Debugging
  debugStart: (projectRoot: string, configuration: string) =>
    invoke<TaskId>("debug_start", { projectRoot, configuration }),
  debugContinue: (task: TaskId) => invoke<void>("debug_continue", { task }),
  debugStepInto: (task: TaskId) => invoke<void>("debug_step_into", { task }),
  debugStepOver: (task: TaskId) => invoke<void>("debug_step_over", { task }),
  debugStepOut: (task: TaskId) => invoke<void>("debug_step_out", { task }),
  debugPause: (task: TaskId) => invoke<void>("debug_pause", { task }),
  debugCapabilities: (task: TaskId) => invoke<DebugCapability[]>("debug_capabilities", { task }),
  debugMemoryAddressing: (task: TaskId) => invoke<MemoryAddressing>("debug_memory_addressing", { task }),
  debugRegisters: (task: TaskId) => invoke<RegisterState>("debug_registers", { task }),
  debugReadMemory: (task: TaskId, address: MemoryAddress, length: number) =>
    invoke<MemoryView>("debug_read_memory", { task, address, length }),
  debugStack: (task: TaskId, depth: number) => invoke<StackFrame[]>("debug_stack", { task, depth }),
  debugCallStack: (task: TaskId) => invoke<CallFrame[]>("debug_call_stack", { task }),
  debugDisassemble: (task: TaskId, count: number) =>
    invoke<DisasmLine[]>("debug_disassemble", { task, count }),
  listBreakpoints: (projectRoot: string) => invoke<Breakpoint[]>("list_breakpoints", { projectRoot }),
  /** Returns the project's breakpoints after the change. */
  toggleBreakpoint: (projectRoot: string, path: string, line: number) =>
    invoke<Breakpoint[]>("toggle_breakpoint", { projectRoot, path, line }),
  /** A disabled breakpoint keeps its line and does not stop the program. */
  setBreakpointEnabled: (projectRoot: string, path: string, line: number, enabled: boolean) =>
    invoke<Breakpoint[]>("set_breakpoint_enabled", { projectRoot, path, line, enabled }),
  clearBreakpoints: (projectRoot: string) => invoke<Breakpoint[]>("clear_breakpoints", { projectRoot }),
  /** The value of a watch at the current stop; null when the debugger cannot read it there. */
  debugEvaluate: (task: TaskId, expression: string) => invoke<string | null>("debug_evaluate", { task, expression }),

  // Knowledge base. A filter is what the lists of the Academic Center are narrowed by.
  /** The best matches of every layer; the search keeps the architecture and the dialect of the filter. */
  searchKnowledge: (query: string, limit: number, locale: string, filter: KnowledgeFilter | null = null) =>
    invoke<KnowledgeSearchResult[]>("search_knowledge", { query, limit, locale, filter }),
  /** One layer under a filter. `kind` is an entity kind, such as `instruction` or `register`. */
  browseKnowledge: (kind: string, filter: KnowledgeFilter, locale: string) =>
    invoke<KnowledgeCatalog>("browse_knowledge", { kind, filter, locale }),
  /** The reference works behind the knowledge base, for the Sources page. */
  knowledgeSources: () => invoke<ReferenceWork[]>("knowledge_sources"),
  /**
   * An Academic Center entry in the given language. `reference` is the id a search result or a hover carries,
   * or a word from the editor or from a diagnostic's arguments. Null when nothing documents it. With a
   * filter, the entry says whether that filter lists it.
   */
  knowledgeEntry: (reference: string, locale: string, filter: KnowledgeFilter | null = null) =>
    invoke<KnowledgeEntry | null>("knowledge_entry", { reference, locale, filter }),

  // Recent items, most recent first. Adding returns the list after the change.
  listRecentItems: () => invoke<RecentItem[]>("list_recent_items"),
  addRecentItem: (kind: RecentKind, path: string) => invoke<RecentItem[]>("add_recent_item", { kind, path }),
  /** Remembers a file the user opened in the editor, named as for `readFile`. Returns the list after it. */
  rememberOpenedFile: (projectRoot: Root, path: string) =>
    invoke<RecentItem[]>("remember_opened_file", { projectRoot, path }),
  /** Forgets one recent item. Returns the list after it. */
  removeRecentItem: (kind: RecentKind, path: string) => invoke<RecentItem[]>("remove_recent_item", { kind, path }),
  clearRecentItems: () => invoke<void>("clear_recent_items"),

  // The last session
  /** What the workbench showed when it was last closed; empty the first time. */
  loadSession: () => invoke<SessionState>("load_session"),
  saveSession: (session: SessionState) => invoke<void>("save_session", { session }),

  // Tool Doctor: the tools of this machine, by the role each one fills.
  listTools: () => invoke<ToolStatus[]>("list_tools"),
  /** Detects again and reloads the registered tools. Returns the list after it. */
  rescanTools: () => invoke<ToolStatus[]>("rescan_tools"),
  /** Registers the tools found in the folder and returns them; none when it holds no known tool. */
  addToolsFolder: (folder: string) => invoke<ToolStatus[]>("add_tools_folder", { folder }),

  // Terminal: a shell in a pseudo-terminal, whose output arrives through `onTerminal`.
  /** Starts a shell in the directory, or in the user's home when it is null, in a terminal of that size. */
  terminalStart: (workingDirectory: string | null, columns: number, rows: number) =>
    invoke<TerminalId>("terminal_start", { workingDirectory, columns, rows }),
  /** Types the text into the terminal exactly as given: keystrokes, control characters and escape sequences. */
  terminalWrite: (terminal: TerminalId, text: string) => invoke<void>("terminal_write", { terminal, text }),
  terminalResize: (terminal: TerminalId, columns: number, rows: number) =>
    invoke<void>("terminal_resize", { terminal, columns, rows }),
  terminalClose: (terminal: TerminalId) => invoke<void>("terminal_close", { terminal }),
};

const on = <E>(channel: string) => (handler: (event: TaskEvent<E>) => void): Promise<UnlistenFn> =>
  listen<TaskEvent<E>>(channel, (message) => handler(message.payload));

const tauriEvents = {
  onBuild: on<BuildEvent>("build-event"),
  onRun: on<RunEvent>("run-event"),
  onDebug: on<DebugEvent>("debug-event"),
  onTerminal: (handler: (message: TerminalMessage) => void): Promise<UnlistenFn> =>
    listen<TerminalMessage>("terminal-event", (message) => handler(message.payload)),
  /** Something changed on disk below the watched project, whose root the handler gets. */
  onProjectFilesChanged: (handler: (projectRoot: string) => void): Promise<UnlistenFn> =>
    listen<string>("project-files-changed", (message) => handler(message.payload)),
  /** The window was resized, maximized or restored. */
  onWindowResized: (handler: () => void): Promise<UnlistenFn> => getCurrentWindow().onResized(() => handler()),
  /** The window moved, perhaps to a monitor with another scale. */
  onWindowMoved: (handler: () => void): Promise<UnlistenFn> => getCurrentWindow().onMoved(() => handler()),
  onWindowScaleChanged: (handler: () => void): Promise<UnlistenFn> =>
    getCurrentWindow().onScaleChanged(() => handler()),
  onWindowFocusChanged: (handler: (focused: boolean) => void): Promise<UnlistenFn> =>
    getCurrentWindow().onFocusChanged((message) => handler(message.payload)),
  /**
   * The window was asked to close, from its bar, the taskbar or the keyboard. It closes when the handler
   * answers true and stays open when it answers false.
   */
  onWindowCloseRequested: (handler: () => boolean | Promise<boolean>): Promise<UnlistenFn> =>
    getCurrentWindow().onCloseRequested(async (event) => {
      if (!(await handler())) event.preventDefault();
    }),
  /** The pointer entered or left the maximize button, which the shell covers to offer the Snap Layouts. */
  onMaximizeButtonHover: (handler: (hovered: boolean) => void): Promise<UnlistenFn> =>
    listen<boolean>("maximize-button-hover", (message) => handler(message.payload)),
};

export type Api = typeof tauriApi;
export type Events = typeof tauriEvents;

// Mock seam: the development server opened in a plain browser has no backend, so it gets an in-memory one.
// Inside Tauri, and in every production build, the real commands are used and the mock is not bundled.
const mock =
  import.meta.env.DEV && !("__TAURI_INTERNALS__" in globalThis) ? await import("./mock") : null;

export const api: Api = mock ? mock.mockApi : tauriApi;
export const events: Events = mock ? mock.mockEvents : tauriEvents;
