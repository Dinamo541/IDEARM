// Typed frontend side of the wire contract. The UI calls the backend only through
// this file; the types come from `cargo test -p idearm-contract`.
import { invoke } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";

import type { AppInfo } from "./generated/AppInfo";
import type { Breakpoint } from "./generated/Breakpoint";
import type { BuildEvent } from "./generated/BuildEvent";
import type { CallFrame } from "./generated/CallFrame";
import type { CompletionItem } from "./generated/CompletionItem";
import type { DebugCapability } from "./generated/DebugCapability";
import type { DebugEvent } from "./generated/DebugEvent";
import type { Diagnostic } from "./generated/Diagnostic";
import type { DisasmLine } from "./generated/DisasmLine";
import type { DocumentRef } from "./generated/DocumentRef";
import type { FileContent } from "./generated/FileContent";
import type { FileEntry } from "./generated/FileEntry";
import type { HoverInfo } from "./generated/HoverInfo";
import type { KnowledgeSearchResult } from "./generated/KnowledgeSearchResult";
import type { Location } from "./generated/Location";
import type { MemoryAddress } from "./generated/MemoryAddress";
import type { MemoryView } from "./generated/MemoryView";
import type { OutlineItem } from "./generated/OutlineItem";
import type { ProjectSummary } from "./generated/ProjectSummary";
import type { RegisterState } from "./generated/RegisterState";
import type { RunEvent } from "./generated/RunEvent";
import type { StackFrame } from "./generated/StackFrame";
import type { TaskEvent } from "./generated/TaskEvent";
import type { TaskId } from "./generated/TaskId";
import type { TextPosition } from "./generated/TextPosition";

/** `projectRoot` is null for a file opened outside a project; `path` is then absolute. */
type Root = string | null;

const tauriApi = {
  appInfo: () => invoke<AppInfo>("app_info"),

  // Project and files
  openProject: (root: string) => invoke<ProjectSummary>("open_project", { root }),
  listDirectory: (projectRoot: string, path: string) =>
    invoke<FileEntry[]>("list_directory", { projectRoot, path }),
  readFile: (projectRoot: Root, path: string) => invoke<FileContent>("read_file", { projectRoot, path }),
  writeFile: (projectRoot: Root, path: string, text: string, encoding: string) =>
    invoke<void>("write_file", { projectRoot, path, text, encoding }),

  // Editor queries
  lintDocument: (document: DocumentRef) => invoke<Diagnostic[]>("lint_document", { document }),
  complete: (document: DocumentRef, position: TextPosition) =>
    invoke<CompletionItem[]>("complete", { document, position }),
  hover: (document: DocumentRef, position: TextPosition) =>
    invoke<HoverInfo | null>("hover", { document, position }),
  outline: (document: DocumentRef) => invoke<OutlineItem[]>("outline", { document }),
  definition: (document: DocumentRef, position: TextPosition) =>
    invoke<Location | null>("definition", { document, position }),
  references: (document: DocumentRef, position: TextPosition) =>
    invoke<Location[]>("references", { document, position }),

  // Build and run: each returns at once and reports progress through events.
  buildProject: (projectRoot: string, configuration: string) =>
    invoke<TaskId>("build_project", { projectRoot, configuration }),
  runProject: (projectRoot: string, configuration: string) =>
    invoke<TaskId>("run_project", { projectRoot, configuration }),
  cleanProject: (projectRoot: string) => invoke<void>("clean_project", { projectRoot }),
  stopTask: (task: TaskId) => invoke<void>("stop_task", { task }),
  sendProgramInput: (task: TaskId, text: string) => invoke<void>("send_program_input", { task, text }),

  // Debugging
  debugStart: (projectRoot: string, configuration: string) =>
    invoke<TaskId>("debug_start", { projectRoot, configuration }),
  debugContinue: (task: TaskId) => invoke<void>("debug_continue", { task }),
  debugStepInto: (task: TaskId) => invoke<void>("debug_step_into", { task }),
  debugStepOver: (task: TaskId) => invoke<void>("debug_step_over", { task }),
  debugPause: (task: TaskId) => invoke<void>("debug_pause", { task }),
  debugCapabilities: (task: TaskId) => invoke<DebugCapability[]>("debug_capabilities", { task }),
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

  // Knowledge base
  searchKnowledge: (query: string, limit: number) =>
    invoke<KnowledgeSearchResult[]>("search_knowledge", { query, limit }),
};

const on = <E>(channel: string) => (handler: (event: TaskEvent<E>) => void): Promise<UnlistenFn> =>
  listen<TaskEvent<E>>(channel, (message) => handler(message.payload));

const tauriEvents = {
  onBuild: on<BuildEvent>("build-event"),
  onRun: on<RunEvent>("run-event"),
  onDebug: on<DebugEvent>("debug-event"),
};

export type Api = typeof tauriApi;
export type Events = typeof tauriEvents;

// Mock seam: the development server opened in a plain browser has no backend, so it gets an in-memory one.
// Inside Tauri, and in every production build, the real commands are used and the mock is not bundled.
const mock =
  import.meta.env.DEV && !("__TAURI_INTERNALS__" in globalThis) ? await import("./mock") : null;

export const api: Api = mock ? mock.mockApi : tauriApi;
export const events: Events = mock ? mock.mockEvents : tauriEvents;
