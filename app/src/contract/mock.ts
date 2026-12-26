// Development-only stand-in for the backend, with the same shape as `api` and `events`. It serves one
// in-memory sample project so the shell can be exercised in a browser with `pnpm dev`. api.ts loads it only
// outside Tauri in development; it is never part of a production build.
import type { UnlistenFn } from "@tauri-apps/api/event";

import { MOCK_KNOWLEDGE, mockKnowledgeApi } from "../academic/mockKnowledge";
import { fileName, relativeTo } from "../state/documents";
import type { Api, Events } from "./api";
import type { Breakpoint } from "./generated/Breakpoint";
import type { BuildEvent } from "./generated/BuildEvent";
import type { CommandError } from "./generated/CommandError";
import type { CompletionItem } from "./generated/CompletionItem";
import type { DebugEvent } from "./generated/DebugEvent";
import type { DebuggerOption } from "./generated/DebuggerOption";
import type { Diagnostic } from "./generated/Diagnostic";
import type { DocumentRef } from "./generated/DocumentRef";
import type { HoverInfo } from "./generated/HoverInfo";
import type { NameCheck } from "./generated/NameCheck";
import type { OutlineItem } from "./generated/OutlineItem";
import type { ProjectChoices } from "./generated/ProjectChoices";
import type { ProjectOptions } from "./generated/ProjectOptions";
import type { ProjectProperties } from "./generated/ProjectProperties";
import type { ProjectSummary } from "./generated/ProjectSummary";
import type { RecentItem } from "./generated/RecentItem";
import type { RegisterState } from "./generated/RegisterState";
import type { RunCandidate } from "./generated/RunCandidate";
import type { RunChoice } from "./generated/RunChoice";
import type { RunEvent } from "./generated/RunEvent";
import type { RunTarget } from "./generated/RunTarget";
import type { SessionState } from "./generated/SessionState";
import type { TaskEvent } from "./generated/TaskEvent";
import type { TargetOption } from "./generated/TargetOption";
import type { TaskId } from "./generated/TaskId";
import type { TerminalId } from "./generated/TerminalId";
import type { TerminalMessage } from "./generated/TerminalMessage";
import type { Location } from "./generated/Location";
import type { TextPosition } from "./generated/TextPosition";
import type { ToolchainOption } from "./generated/ToolchainOption";
import type { ToolStatus } from "./generated/ToolStatus";

const ENTRY = "src/main.asm";

const MAIN_ASM = `; main.asm - a minimal 8086 DOS project for the IDEARM headless core.
.8086
.MODEL small
.STACK 100h

.DATA
message DB 'Hello from IDEARM!', 13, 10, '$'

.CODE
main PROC
    mov ax, @DATA
    mov ds, ax
    mov dx, OFFSET message
    mov ah, 09h
    int 21h
    mov ax, 4C00h
    int 21h
main ENDP
END main
`;

const files = new Map<string, string>([
  [ENTRY, MAIN_ASM],
  ["loose/unsure.asm", "; unsure.asm - nothing here tells 32 bits from 64\nglobal main\nsection .text\nmain:\n    xor eax, eax\n    ret\n"],
  ["loose/hello.asm", MAIN_ASM],
  ["src/macros.inc", "; macros.inc - shared macros\nprint MACRO text\n    mov dx, OFFSET text\n    mov ah, 09h\n    int 21h\nENDM\n"],
  ["idearm.toml", '[project]\nname = "HELLO"\nversion = "0.1.0"\n\n[target]\nprofile = "dos-exe-16"\ncpu = "8086"\n\n[toolchain]\nid = "borland-tasm"\n'],
]);

const fail = (code: string, ...args: string[]): Promise<never> =>
  Promise.reject({ code, message: `${code}: ${args.join(", ")}`, arguments: args } satisfies CommandError);

// ---- Projects: every folder serves the sample files; how each one is described is kept by folder ----

const DESCRIPTION = "idearm.toml";

interface Description {
  name: string;
  properties: ProjectProperties;
}

/** The descriptions read or written so far, which is also what the backend remembers of each folder. */
const descriptions = new Map<string, Description>();
/** The folders the workbench asked about: a file opened on its own inside one is one of the sample files. */
const knownFolders = new Set<string>();
/** The folders that got a starter source without a description. */
const startedFolders = new Set<string>();

/** A folder named after "plain" or "empty" has no `idearm.toml` until it is set up. */
const isPlain = (root: string) => /plain|empty/i.test(root) && !descriptions.has(root);
/** An "empty" one has no files either, until it gets a starter or a description. */
/** The project a plain folder lies in: the nearest one above it among the folders the mock was asked about. */
const enclosingProject = (folder: string) =>
  [...knownFolders, ...descriptions.keys()]
    .filter((known) => !isPlain(known) && folder.startsWith(`${known}/`))
    .sort((one, other) => other.length - one.length)[0] ?? null;

const isBare = (root: string) => /empty/i.test(root) && isPlain(root) && !startedFolders.has(root);

function sampleFile(path: string): string {
  for (const folder of knownFolders) {
    const relative = relativeTo(folder, path);
    if (relative !== null) return relative;
  }
  return path;
}

const dosDebuggers = (name: string): DebuggerOption[] => [
  { id: "emu8086", name: null, installed: true },
  { id: "external", name, installed: false },
];

/** TASM builds the sample; MASM and NASM are installed when the Tool Doctor lists them. */
function projectOptions(): ProjectOptions {
  const has = (role: string) => tools.some((tool) => tool.role === role && tool.ready);
  const nasm: ToolchainOption = { id: "nasm", installed: has("nasm"), debuggers: [{ id: "gdb", name: null, installed: false }] };
  const native = (profile: string, platform: string, bits: number, cpu: string): TargetOption => ({
    profile, family: "native", platform, bits, defaultCpu: cpu, cpus: [cpu], toolchains: [nasm],
    defaultToolchain: "nasm", defaultDebugger: "gdb", runEnvironments: ["host"],
  });
  const dos: TargetOption = {
    profile: "dos-exe-16", family: "dos", platform: "DOS", bits: 16, defaultCpu: "8086", cpus: ["8086", "80186", "80286", "80386"],
    toolchains: [
      { id: "borland-tasm", installed: true, debuggers: dosDebuggers("Turbo Debugger") },
      { id: "microsoft-masm", installed: has("masm"), debuggers: dosDebuggers("CodeView") },
    ],
    defaultToolchain: "borland-tasm", defaultDebugger: "emu8086", runEnvironments: ["dosbox", "dosbox-0.74-3"],
  };
  return {
    targets: [dos, native("win-pe32-console", "Windows", 32, "80386"), native("win-pe64-console", "Windows", 64, "x86-64"), native("linux-elf64", "Linux", 64, "x86-64")],
    defaultTarget: dos.profile,
  };
}

const targetOf = (profile: string) => projectOptions().targets.find((target) => target.profile === profile);

/** How a folder is described: as the sample project, until it is created, set up or changed. */
function description(root: string): Description {
  const described = descriptions.get(root) ?? {
    name: "HELLO",
    properties: { targetProfile: "dos-exe-16", cpu: "8086", toolchain: "borland-tasm", runEnvironment: "dosbox", debugger: "emu8086", entry: ENTRY, include: [] },
  };
  descriptions.set(root, described);
  return described;
}

/** Describes a folder as the user chose. Returns the profile when IDEARM does not know it. */
function describe(root: string, name: string, choices: ProjectChoices, entry: string): string | null {
  const profile = choices.targetProfile ?? "dos-exe-16";
  const target = targetOf(profile);
  if (!target) return profile;
  const properties: ProjectProperties = {
    targetProfile: profile,
    cpu: choices.cpu ?? target.defaultCpu,
    toolchain: choices.toolchain ?? target.defaultToolchain,
    runEnvironment: target.runEnvironments[0],
    debugger: choices.debugger ?? target.defaultDebugger,
    entry,
    include: [],
  };
  descriptions.set(root, { name, properties });
  return null;
}

const toml = ({ name, properties }: Description) =>
  [
    `[project]\nname = "${name}"\nversion = "0.1.0"\n`,
    `[target]\nprofile = "${properties.targetProfile}"\ncpu = "${properties.cpu}"\n`,
    `[toolchain]\nid = "${properties.toolchain}"\n`,
    `[sources]\nentry = "${properties.entry}"\ninclude = [${properties.include.map((folder) => `"${folder}"`).join(", ")}]\n`,
    `[run]\nenvironment = "${properties.runEnvironment}"\n`,
    `[debug]\nbackend = "${properties.debugger}"\n`,
  ].join("\n");

/** The first line of the sample `idearm.toml` that is not a table, a key, a comment or blank; null when it reads. */
function brokenLine(): number | null {
  const lines = (files.get(DESCRIPTION) ?? "").split("\n");
  const index = lines.findIndex((line) => !/^\s*(\[[\w.-]+\]|[\w.-]+\s*=\s*\S.*|#.*)?\s*$/.test(line));
  return index < 0 ? null : index + 1;
}

const invalidDescription = (root: string) =>
  fail("project.toml.invalid", "expected a table, a key or a comment", `${root}/${DESCRIPTION}`, String(brokenLine() ?? ""));

const project = (root: string): ProjectSummary => {
  const { name, properties } = description(root);
  return {
    root,
    name,
    version: "0.1.0",
    targetProfile: properties.targetProfile,
    cpu: properties.cpu,
    codeMode: targetOf(properties.targetProfile)?.bits ?? 0,
    toolchain: properties.toolchain,
    entry: properties.entry,
    configurations: ["debug", "release"],
  };
};

const reject = (code: string, message: string): Promise<never> =>
  Promise.reject({ code, message, arguments: [] } satisfies CommandError);

// ---- Explorer: the entries of the sample project ----

/** The folders created empty; every other folder exists through the files it holds. */
const folders = new Set<string>();

const isUnder = (path: string, entry: string) => path === entry || path.startsWith(`${entry}/`);
const joined = (parent: string, name: string) => (parent ? `${parent}/${name}` : name);
const entryExists = (path: string) =>
  [...files.keys(), ...folders].some((known) => isUnder(known.toLowerCase(), path.toLowerCase()));

/** A few of the checks of the real backend: enough to see the field of the explorer react. */
function checkName(parent: string, name: string, renamed: string | null): NameCheck | null {
  const error = (code: string, ...args: string[]): NameCheck => ({ severity: "error", code, arguments: args });
  if (!name.trim()) return error("explorer.name.empty");
  if (renamed !== null && /[\\/]/.test(name)) return error("explorer.name.separator");
  const target = joined(parent, name.replace(/\/+$/, ""));
  if (entryExists(target) && target.toLowerCase() !== renamed?.toLowerCase()) return error("explorer.name.exists", name);
  return null;
}

/** Moves or removes what lies under an entry: `to` is where it goes, or null to delete it. */
function relocate(from: string, to: string | null) {
  const moved = (path: string) => to + path.slice(from.length);
  for (const [file, text] of [...files]) {
    if (!isUnder(file, from)) continue;
    files.delete(file);
    if (to !== null) files.set(moved(file), text);
  }
  for (const folder of [...folders]) {
    if (!isUnder(folder, from)) continue;
    folders.delete(folder);
    if (to !== null) folders.add(moved(folder));
  }
  breakpoints = breakpoints
    .filter((point) => to !== null || !isUnder(point.path, from))
    .map((point) => (isUnder(point.path, from) ? { ...point, path: moved(point.path) } : point));
}

// ---- Events ----

type Handler<E> = (event: TaskEvent<E>) => void;

function channel<E>() {
  const handlers = new Set<Handler<E>>();
  return {
    emit: (task: TaskId, event: E) => handlers.forEach((handler) => handler({ task, event })),
    on: (handler: Handler<E>): Promise<UnlistenFn> => {
      handlers.add(handler);
      return Promise.resolve(() => handlers.delete(handler));
    },
  };
}

const build = channel<BuildEvent>();
const run = channel<RunEvent>();
const debug = channel<DebugEvent>();

const terminalHandlers = new Set<(message: TerminalMessage) => void>();
const emitTerminal = (terminal: TerminalId, event: TerminalMessage["event"]) =>
  terminalHandlers.forEach((handler) => handler({ terminal, event }));

let nextTask = 1;
const later = (step: () => void, delay: number) => window.setTimeout(step, delay);

// ---- Editor queries ----

const INSTRUCTION_NOTES: Record<string, [syntax: string, description: string]> = {
  mov: ["MOV destination, source", "Copies the source operand into the destination. Flags are not affected."],
  int: ["INT number", "Calls the interrupt handler with that number. INT 21h reaches the DOS services."],
  add: ["ADD destination, source", "Adds the source to the destination and sets the arithmetic flags."],
  cmp: ["CMP left, right", "Subtracts right from left to set the flags, without storing the result."],
  jmp: ["JMP target", "Continues execution at the target."],
};

const REGISTER_NAMES = ["ax", "bx", "cx", "dx", "si", "di", "bp", "sp", "ds", "es", "ss", "cs", "ah", "al"];

function wordAt(text: string, position: TextPosition): string {
  const line = text.split("\n")[position.line - 1] ?? "";
  const left = line.slice(0, position.column - 1).match(/[\w@.]+$/)?.[0] ?? "";
  const right = line.slice(position.column - 1).match(/^[\w@.]+/)?.[0] ?? "";
  return left + right;
}

/**
 * Every place the word under the cursor is written, in the document as typed and in the other sample
 * sources. A line that starts with the word, as a label, a procedure or a variable does, defines it.
 */
function mentions(document: DocumentRef, position: TextPosition): { location: Location; defines: boolean }[] {
  const word = wordAt(document.text, position);
  if (!word) return [];
  const own = document.path ?? document.name;
  const sources = new Map([...files].filter(([path]) => /\.(asm|inc)$/.test(path) && !path.startsWith("loose/")));
  sources.set(sampleFile(own), document.text);
  const pattern = new RegExp(`(?<![\\w@.])${word.replace(/[.$]/g, "\\$&")}(?![\\w@.])`, "gi");
  return [...sources].flatMap(([path, text]) =>
    text.split("\n").flatMap((line, index) =>
      [...line.split(";")[0].matchAll(pattern)].map((match) => ({
        location: { path: path === sampleFile(own) ? own : path, line: index + 1, column: match.index + 1, length: word.length },
        defines: line.slice(0, match.index).trim() === "" && /^\S+\s*(:|\s(PROC|MACRO|D[BWDQ]|EQU)\b)/i.test(line.slice(match.index)),
      })),
    ),
  );
}

function lint(document: DocumentRef): Diagnostic[] {
  const diagnostics: Diagnostic[] = [];
  document.text.split("\n").forEach((line, index) => {
    const redundant = line.match(/\bmov\s+(\w+)\s*,\s*(\w+)\b/i);
    if (redundant && redundant[1].toLowerCase() === redundant[2].toLowerCase()) {
      diagnostics.push({
        severity: "warning",
        code: "lint.redundant-move",
        message: `Moving ${redundant[1]} to itself has no effect.`,
        location: { path: document.path ?? document.name, line: index + 1, column: line.indexOf(redundant[0]) + 1, length: redundant[0].length },
        tool: "idearm-lint",
        rawLine: line,
        arguments: [redundant[1]],
      });
    }
  });
  return diagnostics;
}

function complete(document: DocumentRef, position: TextPosition): CompletionItem[] {
  const prefix = (document.text.split("\n")[position.line - 1] ?? "")
    .slice(0, position.column - 1)
    .match(/\w+$/)?.[0]
    ?.toLowerCase();
  const instructions = Object.entries(INSTRUCTION_NOTES).map(
    ([name, [syntax, documentation]]): CompletionItem => ({
      label: name,
      insertText: name,
      detail: syntax,
      documentation,
      kind: "instruction",
      minCpu: "8086",
    }),
  );
  const registers = REGISTER_NAMES.map(
    (name): CompletionItem => ({ label: name, insertText: name, detail: "register", documentation: null, kind: "register", minCpu: null }),
  );
  return [...instructions, ...registers].filter((item) => !prefix || item.label.startsWith(prefix));
}

function hover(document: DocumentRef, position: TextPosition): HoverInfo | null {
  const word = wordAt(document.text, position).toLowerCase();
  const base = { syntax: null, description: null, flagsTable: null, example: null, number: null, symbol: null, knowledgeId: null, secondary: null };
  const knowledgeId = MOCK_KNOWLEDGE.find((entry) => entry.title.toLowerCase() === word)?.id ?? null;
  const note = INSTRUCTION_NOTES[word];
  if (note) return { ...base, title: word.toUpperCase(), syntax: note[0], description: note[1], kind: "instruction", knowledgeId };
  if (REGISTER_NAMES.includes(word)) return { ...base, title: word.toUpperCase(), description: "16-bit 8086 register.", kind: "register", knowledgeId };
  const hex = word.match(/^([0-9][0-9a-f]*)h$/);
  if (hex) return { ...base, title: word, number: `${parseInt(hex[1], 16)} decimal`, kind: "numberConversion" };
  return null;
}

function outline(document: DocumentRef): OutlineItem[] {
  const items: OutlineItem[] = [];
  document.text.split("\n").forEach((line, index) => {
    const segment = line.match(/^\s*\.(STACK|DATA|CODE)\b/i);
    const procedure = line.match(/^\s*(\w+)\s+PROC\b/i);
    const variable = line.match(/^\s*(\w+)\s+D[BWDQ]\b/i);
    const label = line.match(/^\s*(\w+):/);
    const found: [string, string] | null = segment
      ? [segment[1].toUpperCase(), "segment"]
      : procedure
        ? [procedure[1], "procedure"]
        : variable
          ? [variable[1], "variable"]
          : label
            ? [label[1], "label"]
            : null;
    if (found) items.push({ name: found[0], kind: found[1], line: index + 1, column: line.search(/\S/) + 1, endLine: index + 1, children: [] });
    // A procedure ends at its ENDP.
    const end = line.match(/^\s*(\w+)\s+ENDP\b/i);
    const opened = end && items.find((item) => item.kind === "procedure" && item.name === end[1]);
    if (opened) opened.endLine = index + 1;
  });
  return items;
}

// ---- Recent items: most recent first, without repeats, at most twenty of each kind ----

const RECENT_LIMIT_PER_KIND = 20;
let recentItems: RecentItem[] = [];

// The session outlives a reload of the page, as it outlives a restart of the app. Tests start clean.
const SESSION_KEY = "idearm.mock.session";
const sessionShelf = import.meta.env.MODE === "test" ? null : window.localStorage;

function remember(items: RecentItem[], opened: RecentItem): RecentItem[] {
  const all = [opened, ...items.filter((item) => item.kind !== opened.kind || item.path !== opened.path)];
  const count = { project: 0, file: 0 };
  return all.filter((item) => ++count[item.kind] <= RECENT_LIMIT_PER_KIND);
}

// ---- Terminal: a stand-in shell that echoes keystrokes as a pseudo-terminal does ----

let nextTerminal = 1;
/** The size and the unfinished line of each open terminal. */
const openTerminals = new Map<TerminalId, { columns: number; rows: number; line: string }>();
const PROMPT = "mock> ";

/** What the stand-in shell answers to a finished line: `size` prints the terminal's size, `exit` ends it. */
function runMockLine(terminal: TerminalId, line: string) {
  const shell = openTerminals.get(terminal);
  if (!shell) return;
  if (line.trim() === "exit") {
    openTerminals.delete(terminal);
    emitTerminal(terminal, { type: "output", text: "\r\n" });
    emitTerminal(terminal, { type: "exited", exitCode: 0 });
    return;
  }
  const answer = line.trim() === "size" ? `${shell.columns}x${shell.rows}\r\n` : "";
  emitTerminal(terminal, { type: "output", text: `\r\n${answer}${PROMPT}` });
}

// ---- Debug session: walks the instructions of the sample entry file ----

const EXECUTABLE_LINES = [11, 12, 13, 14, 15, 16, 17];
const DISASSEMBLY = ["mov ax, 0B52h", "mov ds, ax", "mov dx, 0000h", "mov ah, 09h", "int 21h", "mov ax, 4C00h", "int 21h"];
const STEP_REGISTERS: Array<Partial<RegisterState>> = [
  {},
  { ax: 0x0b52 },
  { ds: 0x0b52 },
  { dx: 0x0000 },
  { ax: 0x0952 },
  { ax: 0x0924 },
  { ax: 0x4c00 },
];

let breakpoints: Breakpoint[] = [];
let session: { task: TaskId; step: number } | null = null;

function registersAt(step: number): RegisterState {
  const start: RegisterState = {
    ax: 0, bx: 0, cx: 0x00ff, dx: 0x0b3f, si: 0, di: 0, bp: 0, sp: 0x0100, ip: 0, cs: 0x0b50, ds: 0x0b3f,
    es: 0x0b3f, ss: 0x0b54, flags: 0x7202, extended: [],
  };
  const state = STEP_REGISTERS.slice(0, step + 1).reduce<RegisterState>((all, change) => ({ ...all, ...change }), start);
  return { ...state, ip: step * 3 };
}

function pauseAt(step: number) {
  if (!session) return;
  const { task } = session;
  if (step >= EXECUTABLE_LINES.length) {
    session = null;
    debug.emit(task, { type: "output", text: "Hello from IDEARM!\r\n" });
    debug.emit(task, { type: "exited", exitInfo: { exitCode: 0, durationMs: 1200, wasStopped: false, interrupted: false, message: "" } });
    return;
  }
  session.step = step;
  debug.emit(task, { type: "paused", file: ENTRY, line: EXECUTABLE_LINES[step], registers: registersAt(step) });
}

function resume(next: (step: number) => number) {
  if (!session) return;
  debug.emit(session.task, { type: "resumed" });
  const target = next(session.step);
  later(() => pauseAt(target), 150);
}

/** One instruction: the program pauses again at once, so no `resumed` is reported, as the real sessions do. */
function step() {
  if (session) pauseAt(session.step + 1);
}

function nextBreakpoint(step: number): number {
  const index = EXECUTABLE_LINES.findIndex(
    (line, at) => at > step && breakpoints.some((point) => point.enabled && point.path === ENTRY && point.line === line),
  );
  return index < 0 ? EXECUTABLE_LINES.length : index;
}

// ---- One-click Run of a file opened on its own: `loose/unsure.asm` does not say what it is for ----

const LOOSE_CANDIDATES: RunCandidate[] = [
  { toolchain: "nasm", targetProfile: "win-pe64-console", cpu: "x86-64", bits: 64, installed: true },
  { toolchain: "nasm", targetProfile: "win-pe32-console", cpu: "80386", bits: 32, installed: true },
];
const DOS_CANDIDATE: RunCandidate = { toolchain: "borland-tasm", targetProfile: "dos-exe-16", cpu: "8086", bits: 16, installed: true };

/** The answers the user gave, by file. */
const rememberedChoices = new Map<string, RunCandidate>();

const folderOf = (path: string) => path.split(/[\\/]/).slice(0, -1).join("/");

function runTarget(path: string): RunTarget {
  const folder = folderOf(path);
  const entry = path.slice(folder.length).replace(/^[\\/]/, "");
  const implicit = { kind: "implicit" as const, folder, entry, starts: true, modules: [], separatePrograms: [] };
  if (/^\s*section\b/im.test(files.get(sampleFile(path)) ?? "")) {
    const chosen = rememberedChoices.get(path) ?? null;
    const reasons = [{ code: "directives", arguments: ["nasm", "SECTION"] }, { code: "target-unknown", arguments: [] }];
    return { ...implicit, chosen, remembered: chosen !== null, candidates: LOOSE_CANDIDATES, reasons };
  }
  const reasons = [{ code: "common-syntax", arguments: ["borland-tasm, microsoft-masm"] }];
  return { ...implicit, chosen: DOS_CANDIDATE, remembered: false, candidates: [DOS_CANDIDATE], reasons };
}

/** Starts a task of a loose file, unless the user still has to say how to build it. */
function looseTask(path: string, choice: RunChoice | null, start: (folder: string) => Promise<TaskId>): Promise<TaskId> {
  const target = runTarget(path);
  const undecided = target.kind === "implicit" && target.chosen === null && choice === null;
  if (undecided) return reject("run.implicit.undecided", `Choose how to build ${path}.`);
  return start(folderOf(path));
}

// ---- Tool Doctor: a folder named after TASM or MASM holds that tool, and one named "missing" does not exist ----

let tools: ToolStatus[] = [
  { role: "dosbox", toolId: "dosbox-0.74-3", version: "0.74-3", hostKind: "WIN32_CONSOLE", path: "C:/Program Files (x86)/DOSBox-0.74-3/DOSBox.exe", ready: true },
  { role: "nasm", toolId: "nasm", version: "2.16.03", hostKind: "WIN64", path: "C:/Tools/nasm/nasm.exe", ready: true },
  { role: "tlink", toolId: "tlink", version: "7.1", hostKind: "DOS_DPMI", path: "C:/TASM/BIN/TLINK.EXE", ready: false },
];

// ---- The API ----

export const mockApi: Api = {
  appInfo: () => Promise.resolve({ name: "IDEARM", version: "dev-mock" }),

  // A browser has no native pickers: the workbench asks for the path as text when these reject.
  pickFolder: () => reject("dialog.unavailable", "Native dialogs need the desktop app"),
  pickFile: () => reject("dialog.unavailable", "Native dialogs need the desktop app"),
  pickSavePath: () => reject("dialog.unavailable", "Native dialogs need the desktop app"),
  toggleFullScreen: () => (document.fullscreenElement ? document.exitFullscreen() : document.documentElement.requestFullscreen()),
  // A browser tab has no window of its own to command.
  windowMinimize: () => Promise.resolve(),
  windowToggleMaximize: () => Promise.resolve(),
  windowClose: () => Promise.resolve(),
  windowDestroy: () => Promise.resolve(),
  windowIsMaximized: () => Promise.resolve(false),
  windowIsFullScreen: () => Promise.resolve(document.fullscreenElement !== null),
  setMaximizeButtonBounds: () => Promise.resolve(),
  setWindowBackground: () => Promise.resolve(),
  startupReady: () => Promise.resolve(),
  startupPresented: () => Promise.resolve(),

  openProject: (root) => {
    if (isPlain(root)) return fail("project.toml.missing", root);
    return brokenLine() === null ? Promise.resolve(project(root)) : invalidDescription(root);
  },

  projectOptions: () => Promise.resolve(projectOptions()),
  createProject: (parent, name, choices) => {
    if (!/^[\w-]+$/.test(name)) return fail("project.name.invalid", name);
    if (!parent.trim() || /missing/i.test(parent)) return fail("project.parent.invalid", parent);
    const root = `${parent.replace(/[\\/]+$/, "")}/${name}`;
    if (descriptions.has(root)) return fail("project.already.exists", root);
    const unknown = describe(root, name, choices, ENTRY);
    return unknown === null ? Promise.resolve({ project: project(root), starter: ENTRY }) : fail("target.profile.unsupported", unknown);
  },
  openExample: (beside, name, code) => {
    const parent = beside ? beside.replace(/[\\/][^\\/]*$/, "") : "/IDEARM_Projects";
    const base = name.replace(/\W+/g, "_");
    let root = `${parent}/${base}`;
    for (let copy = 2; descriptions.has(root); copy++) root = `${parent}/${base}_${copy}`;
    describe(root, fileName(root), { targetProfile: null, cpu: null, toolchain: null, debugger: null }, ENTRY);
    // Every project of the mock shares its files, so the example shows in whichever is open.
    files.set(ENTRY, code);
    return Promise.resolve({ project: project(root), starter: ENTRY });
  },
  surveyFolder: (folder) => {
    if (/missing/i.test(folder)) return fail("project.folder.invalid", folder);
    knownFolders.add(folder);
    const bare = isBare(folder);
    const sources = bare ? [] : [...files.keys()].filter((path) => /\.asm$/i.test(path)).sort();
    const mainFile = sources.includes(ENTRY) ? ENTRY : null;
    return Promise.resolve({
      hasDescription: !isPlain(folder),
      hasGitignore: !bare && files.has(".gitignore"),
      name: fileName(folder).replace(/[^\w-]/g, "_"),
      sources,
      mainFile,
      targetProfile: mainFile && "dos-exe-16",
      toolchain: mainFile && "borland-tasm",
      enclosingProject: enclosingProject(folder),
    });
  },
  setUpFolder: (folder, name, setup, choices) => {
    if (!isPlain(folder)) return fail("project.already.exists", folder);
    if (setup.entry !== null && !files.has(setup.entry)) return fail("project.entry.missing", setup.entry);
    const entry = setup.entry ?? ENTRY;
    const unknown = setup.description ? describe(folder, name ?? fileName(folder), choices, entry) : null;
    if (unknown !== null) return fail("target.profile.unsupported", unknown);
    if (setup.gitignore && !files.has(".gitignore")) files.set(".gitignore", "build/\n");
    if (setup.starter) {
      startedFolders.add(folder);
      if (!files.has(ENTRY)) files.set(ENTRY, MAIN_ASM);
    }
    return Promise.resolve(setup.description ? project(folder) : null);
  },
  getProjectProperties: (projectRoot) => {
    const broken = brokenLine() !== null;
    if (isPlain(projectRoot) || (broken && !descriptions.has(projectRoot))) return invalidDescription(projectRoot);
    const { properties } = description(projectRoot);
    return Promise.resolve({ properties: { ...properties, include: [...properties.include] }, recovered: broken });
  },
  saveProjectProperties: (projectRoot, properties) => {
    const target = targetOf(properties.targetProfile);
    if (!target) return fail("properties.profile.unknown", properties.targetProfile);
    const known = projectOptions().targets.some((other) => other.toolchains.some((toolchain) => toolchain.id === properties.toolchain));
    if (!known) return fail("properties.toolchain.unknown", properties.toolchain);
    if (!target.toolchains.some((toolchain) => toolchain.id === properties.toolchain)) {
      return fail("properties.toolchain.unsupported", properties.toolchain, properties.targetProfile);
    }
    if (!files.has(properties.entry)) return fail("properties.entry.missing", properties.entry);
    const missing = properties.include.find((folder) => !entryExists(folder));
    if (missing !== undefined) return fail("properties.include.missing", missing);
    const described = description(projectRoot);
    described.properties = { ...properties, include: [...properties.include] };
    files.set(DESCRIPTION, toml(described));
    return Promise.resolve(project(projectRoot));
  },

  listDirectory: (projectRoot, path) => {
    const prefix = path ? `${path}/` : "";
    const entries = new Map<string, boolean>();
    if (isBare(projectRoot)) return Promise.resolve([]);
    for (const file of [...files.keys(), ...[...folders].map((folder) => `${folder}/`)]) {
      if (!file.startsWith(prefix) || (file === DESCRIPTION && isPlain(projectRoot))) continue;
      const [name, ...rest] = file.slice(prefix.length).split("/");
      entries.set(name, rest.length > 0);
    }
    return Promise.resolve(
      [...entries]
        .map(([name, directory]) => ({ name, path: prefix + name, directory }))
        .sort((left, right) => Number(right.directory) - Number(left.directory) || left.name.localeCompare(right.name)),
    );
  },
  readFile: (projectRoot, path, encoding) => {
    const text = files.get(projectRoot === null ? sampleFile(path) : path);
    if (text === undefined) return reject("file.notFound", `${path} does not exist in the sample project`);
    // The sample files are text in memory: the encoding asked for is only named back.
    return Promise.resolve({ path, text, encoding: encoding ?? "UTF-8", lineEnding: "LF" });
  },
  writeFile: (projectRoot, path, text) => {
    files.set(projectRoot === null ? sampleFile(path) : path, text);
    return Promise.resolve();
  },

  checkEntryName: (_projectRoot, parent, name, _kind, renamed) => Promise.resolve(checkName(parent, name, renamed)),
  createEntry: (_projectRoot, parent, name, kind) => {
    const refused = checkName(parent, name, null);
    if (refused) return Promise.reject({ ...refused, message: `Invalid name '${name}'` });
    const directory = kind === "folder" || name.endsWith("/");
    const path = joined(parent, name.replace(/\/+$/, ""));
    if (directory) folders.add(path);
    else files.set(path, "");
    return Promise.resolve({ name: path.split("/").pop() ?? path, path, directory });
  },
  renameEntry: (projectRoot, path, name) => {
    const parent = path.split("/").slice(0, -1).join("/");
    const refused = checkName(parent, name, path);
    if (refused) return Promise.reject({ ...refused, message: `Invalid name '${name}'` });
    const target = joined(parent, name);
    const directory = !files.has(path);
    relocate(path, target);
    // The entry source follows a rename, as `idearm.toml` does in the real backend.
    const described = descriptions.get(projectRoot)?.properties;
    const named = described !== undefined && isUnder(described.entry, path);
    if (named) described.entry = target + described.entry.slice(path.length);
    return Promise.resolve({ entry: { name, path: target, directory }, project: named ? project(projectRoot) : null });
  },
  trashAvailable: () => Promise.resolve(true),
  deleteEntry: (_projectRoot, path, permanently) => {
    if (!entryExists(path)) return reject("explorer.entry.missing", `${path} no longer exists`);
    relocate(path, null);
    return Promise.resolve(permanently ? "deletedPermanently" : "movedToTrash");
  },
  // Nothing but the workbench changes the sample project, and it refreshes the explorer itself.
  watchProject: () => Promise.resolve(),

  lintDocument: (document) => Promise.resolve(lint(document)),
  complete: (document, position) => Promise.resolve(complete(document, position)),
  hover: (document, position) => Promise.resolve(hover(document, position)),
  outline: (document) => Promise.resolve(outline(document)),
  definition: (document, position) => Promise.resolve(mentions(document, position).find((found) => found.defines)?.location ?? null),
  references: (document, position) => Promise.resolve(mentions(document, position).map((found) => found.location)),

  buildProject: (projectRoot, configuration) => {
    const task = nextTask++;
    const diagnostics = lint({ projectRoot, path: ENTRY, name: "main.asm", text: files.get(ENTRY) ?? "" });
    const output = `tasm /zi ${ENTRY}\nAssembling file: main.asm\nError messages: None\ntlink /v main.obj\n`;
    later(() => build.emit(task, { type: "started", projectRoot, configuration }), 0);
    later(() => build.emit(task, { type: "output", text: output }), 200);
    later(() => build.emit(task, { type: "diagnosticsPublished", diagnostics }), 300);
    later(
      () =>
        build.emit(task, {
          type: "finished",
          result: { status: "succeeded", configuration, diagnostics, artifacts: [`build/${configuration}/main.exe`], output },
        }),
      500,
    );
    return Promise.resolve(task);
  },
  runProject: (projectRoot) => {
    const task = nextTask++;
    later(() => run.emit(task, { type: "started", projectRoot, environment: "dosbox" }), 0);
    later(() => run.emit(task, { type: "programOutput", text: "Hello from IDEARM!\r\n" }), 300);
    later(
      () => run.emit(task, { type: "exited", exitInfo: { exitCode: 0, durationMs: 300, wasStopped: false, interrupted: false, message: "" } }),
      600,
    );
    return Promise.resolve(task);
  },
  cleanProject: () => Promise.resolve(),
  packageProject: (projectRoot) =>
    Promise.resolve({
      directory: `${projectRoot}/dist`,
      executable: "main.exe",
      launcher: "run.bat",
      files: 4,
      warnings: ["Resource 'long-name.txt' exceeds DOS 8.3 naming and requires an LFN-enabled emulator."],
    }),
  stopTask: (task) => {
    if (session?.task === task) {
      session = null;
      debug.emit(task, { type: "stopped" });
    }
    return Promise.resolve();
  },
  sendProgramInput: (task, text) => {
    run.emit(task, { type: "programOutput", text });
    return Promise.resolve();
  },

  describeRunTarget: (path) => Promise.resolve(runTarget(path)),
  rememberRunChoice: (path, toolchain, targetProfile) => {
    const chosen = LOOSE_CANDIDATES.find((candidate) => candidate.toolchain === toolchain && candidate.targetProfile === targetProfile);
    if (!chosen) return reject("run.choice.invalid", `${toolchain} for ${targetProfile} is not a way to build ${path}.`);
    rememberedChoices.set(path, chosen);
    return Promise.resolve(runTarget(path));
  },
  buildFile: (path, configuration, choice) => looseTask(path, choice, (folder) => mockApi.buildProject(folder, configuration)),
  runFile: (path, configuration, choice) => looseTask(path, choice, (folder) => mockApi.runProject(folder, configuration)),
  debugFile: (path, configuration, choice) => looseTask(path, choice, (folder) => mockApi.debugStart(folder, configuration)),

  debugStart: (projectRoot) => {
    const task = nextTask++;
    session = { task, step: 0 };
    later(() => debug.emit(task, { type: "started", projectRoot, debugger: "emu8086" }), 0);
    // The emulator stops on the first line while it is launched, so its first stop comes before the session.
    later(() => {
      pauseAt(0);
      debug.emit(task, { type: "attached" });
    }, 200);
    return Promise.resolve(task);
  },
  debugContinue: () => Promise.resolve(resume(nextBreakpoint)),
  debugStepInto: () => Promise.resolve(step()),
  debugStepOver: () => Promise.resolve(step()),
  // The sample has one procedure, so stepping out of it runs like Continue.
  debugStepOut: () => Promise.resolve(resume(nextBreakpoint)),
  debugPause: () => Promise.resolve(),
  debugCapabilities: () =>
    Promise.resolve(["step", "pause", "breakpoints", "registers", "memory", "watches", "callStack", "disassembly"]),
  debugMemoryAddressing: () => Promise.resolve("segmented"),
  debugRegisters: () => Promise.resolve(registersAt(session?.step ?? 0)),
  debugReadMemory: (_task, address, length) => {
    const text = "Hello from IDEARM!\r\n$";
    const bytes = Array.from({ length }, (_, index) => text.charCodeAt(index % text.length));
    return Promise.resolve(
      address.kind === "segmented"
        ? { segment: address.segment, offset: address.offset, bytes, address: null }
        : { segment: 0, offset: 0, bytes, address: address.address },
    );
  },
  debugStack: (_task, depth) =>
    Promise.resolve(
      Array.from({ length: Math.min(depth, 4) }, (_, index) => ({
        offsetFromSp: index * 2,
        segment: 0x0b54,
        offset: 0x0100 + index * 2,
        value: index === 0 ? 0x0b3f : 0,
      })),
    ),
  debugCallStack: () =>
    Promise.resolve([
      { level: 0, address: "0B50:0000", function: "main", file: ENTRY, line: EXECUTABLE_LINES[session?.step ?? 0] },
    ]),
  debugDisassemble: (_task, count) =>
    Promise.resolve(
      DISASSEMBLY.slice(0, count).map((text, index) => ({
        location: `0B50:${(index * 3).toString(16).toUpperCase().padStart(4, "0")}`,
        bytes: "B8 52 0B",
        text,
        current: index === (session?.step ?? 0),
      })),
    ),
  listBreakpoints: () => Promise.resolve(breakpoints),
  toggleBreakpoint: (_projectRoot, path, line) => {
    const at = (point: Breakpoint) => point.path === path && point.line === line;
    breakpoints = breakpoints.some(at) ? breakpoints.filter((point) => !at(point)) : [...breakpoints, { path, line, enabled: true }];
    return Promise.resolve(breakpoints);
  },
  setBreakpointEnabled: (_projectRoot, path, line, enabled) => {
    breakpoints = breakpoints.map((point) => (point.path === path && point.line === line ? { ...point, enabled } : point));
    return Promise.resolve(breakpoints);
  },
  clearBreakpoints: () => Promise.resolve((breakpoints = [])),
  // The sample debugger reads the 16-bit registers and nothing else.
  debugEvaluate: (_task, expression) => {
    const value = (registersAt(session?.step ?? 0) as unknown as Record<string, unknown>)[expression.trim().toLowerCase()];
    return Promise.resolve(typeof value === "number" ? `0x${value.toString(16).toUpperCase().padStart(4, "0")}` : null);
  },

  ...mockKnowledgeApi,

  listRecentItems: () => Promise.resolve(recentItems),
  addRecentItem: (kind, path) => {
    recentItems = remember(recentItems, { kind, path, name: path.split(/[\\/]/).pop() ?? path });
    return Promise.resolve(recentItems);
  },
  rememberOpenedFile: (_projectRoot, path) => {
    recentItems = remember(recentItems, { kind: "file", path, name: path.split(/[\\/]/).pop() ?? path });
    return Promise.resolve(recentItems);
  },
  removeRecentItem: (kind, path) => {
    recentItems = recentItems.filter((item) => item.kind !== kind || item.path !== path);
    return Promise.resolve(recentItems);
  },
  clearRecentItems: () => {
    recentItems = [];
    return Promise.resolve();
  },

  loadSession: () => {
    const saved = sessionShelf?.getItem(SESSION_KEY);
    return Promise.resolve(saved ? (JSON.parse(saved) as SessionState) : { folder: null, documents: [], active: null });
  },
  saveSession: (session) => {
    sessionShelf?.setItem(SESSION_KEY, JSON.stringify(session));
    return Promise.resolve();
  },

  listTools: () => Promise.resolve(tools),
  rescanTools: () => Promise.resolve(tools),
  addToolsFolder: (folder) => {
    if (/missing/i.test(folder)) return Promise.reject({ code: "tools.folder.missing", message: `Tool folder not found: ${folder}`, arguments: [folder] });
    const toolId = folder.match(/tasm|masm/i)?.[0].toLowerCase();
    if (!toolId) return Promise.resolve([]);
    const added: ToolStatus = { role: toolId, toolId, version: "unknown", hostKind: "DOS_REAL", path: `${folder}/${toolId.toUpperCase()}.EXE`, ready: true };
    tools = [...tools.filter((tool) => tool.role !== toolId), added].sort((a, b) => a.role.localeCompare(b.role));
    return Promise.resolve([added]);
  },

  terminalStart: (workingDirectory, columns, rows) => {
    const terminal = nextTerminal++;
    openTerminals.set(terminal, { columns, rows, line: "" });
    // As the real backend does, the first events leave before the caller learns the terminal's number.
    emitTerminal(terminal, { type: "started", shell: "mock", workingDirectory: workingDirectory ?? "~" });
    emitTerminal(terminal, { type: "output", text: `Mock shell: it echoes what you type.\r\n${PROMPT}` });
    return Promise.resolve(terminal);
  },
  terminalWrite: (terminal, text) => {
    if (!openTerminals.has(terminal)) return reject("terminal.closed", "The terminal is closed");
    for (const key of text) {
      const shell = openTerminals.get(terminal);
      if (!shell) break;
      if (key === "\r") {
        const line = shell.line;
        shell.line = "";
        runMockLine(terminal, line);
      } else if (key === "\u007f") {
        if (shell.line === "") continue;
        shell.line = shell.line.slice(0, -1);
        emitTerminal(terminal, { type: "output", text: "\b \b" });
      } else if (key >= " ") {
        shell.line += key;
        emitTerminal(terminal, { type: "output", text: key });
      }
    }
    return Promise.resolve();
  },
  terminalResize: (terminal, columns, rows) => {
    const shell = openTerminals.get(terminal);
    if (!shell) return reject("terminal.closed", "The terminal is closed");
    Object.assign(shell, { columns, rows });
    return Promise.resolve();
  },
  terminalClose: (terminal) => {
    if (openTerminals.delete(terminal)) emitTerminal(terminal, { type: "exited", exitCode: null });
    return Promise.resolve();
  },
};

export const mockEvents: Events = {
  onBuild: build.on,
  onRun: run.on,
  onDebug: debug.on,
  onTerminal: (handler) => {
    terminalHandlers.add(handler);
    return Promise.resolve(() => terminalHandlers.delete(handler));
  },
  onWindowResized: (handler) => {
    window.addEventListener("resize", handler);
    return Promise.resolve(() => window.removeEventListener("resize", handler));
  },
  onWindowFocusChanged: (handler) => {
    const focus = () => handler(true);
    const blur = () => handler(false);
    window.addEventListener("focus", focus);
    window.addEventListener("blur", blur);
    return Promise.resolve(() => {
      window.removeEventListener("focus", focus);
      window.removeEventListener("blur", blur);
    });
  },
  onProjectFilesChanged: () => Promise.resolve(() => undefined),
  onWindowCloseRequested: () => Promise.resolve(() => undefined),
  onMaximizeButtonHover: () => Promise.resolve(() => undefined),
  onWindowMoved: () => Promise.resolve(() => undefined),
  onWindowScaleChanged: () => Promise.resolve(() => undefined),
};
