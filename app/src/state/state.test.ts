import { describe, expect, it } from "vitest";

import type { RegisterState } from "../contract/generated/RegisterState";
import { buildSummary, programEnding } from "../panels/buildSummary";
import { buildProblemsShown, recentItemsShown, sessionOf, closeDocument, cycleDocument, documentAt, documentDeleted, documentEdited, documentReopened, sameEncoding, documentRef, documentSaved, openDocument, openUntitled, type DocumentsState } from "./documents";
import {
  applyBuildEvent,
  applyDebugEvent,
  applyRunEvent,
  breakpointLines,
  initialSession,
  toggleBreakpoint,
  withBreakpointEnabled,
} from "./session";

const empty: DocumentsState = { documents: [], activeKey: null };
const file = (path: string) => ({ projectRoot: "/hello", path, text: `; ${path}`, encoding: "utf-8" });
const three = ["a.asm", "b.asm", "c.asm"].reduce((state, path) => openDocument(state, file(path)), empty);
const keyOf = (path: string) => `/hello|${path}`;

describe("documents", () => {
  it("opens a document once and activates it", () => {
    const reopened = openDocument(three, file("a.asm"));
    expect(reopened.documents).toHaveLength(3);
    expect(reopened.activeKey).toBe(keyOf("a.asm"));
  });

  // Hand check W26: the tab of a file deleted on disk stayed open with no mark.
  it("marks a document whose file is gone until it is saved or read again", () => {
    const gone = documentDeleted(three, keyOf("a.asm"), true);
    expect(gone.documents.find((document) => document.key === keyOf("a.asm"))?.deleted).toBe(true);
    expect(documentDeleted(gone, keyOf("a.asm"), true)).toBe(gone);
    expect(documentDeleted(three, keyOf("a.asm"), false)).toBe(three);
    const saved = documentSaved(gone, keyOf("a.asm"), "nop");
    expect(saved.documents.find((document) => document.key === keyOf("a.asm"))?.deleted).toBe(false);
  });

  it("finds the document a place from the backend names: the open one, or else a file of the project", () => {
    const loose = openDocument(empty, { ...file("C:\\work\\Loose.asm"), projectRoot: null });
    expect(documentAt(loose.documents, "/hello", "c:/work/loose.asm")).toMatchObject({ projectRoot: null, path: "C:\\work\\Loose.asm" });
    expect(documentAt(three.documents, "/hello", "src/util.asm")).toEqual({ projectRoot: "/hello", path: "src/util.asm" });
    // Hand check E25: TASM names the file in full, and a second tab of the open file was opened.
    const root = "C:\\work\\hello";
    const project = openDocument(empty, { ...file("src/main.asm"), projectRoot: root });
    expect(documentAt(project.documents, root, "c:/WORK/hello/SRC/main.asm")).toBe(project.documents[0]);
    expect(documentAt(project.documents, root, "C:\\work\\hello\\src\\main.asm")).toBe(project.documents[0]);
    expect(documentAt(empty.documents, root, "C:\\work\\hello\\src\\util.asm")).toEqual({ projectRoot: root, path: "src/util.asm" });
    expect(documentAt(empty.documents, root, "C:\\work\\hello2\\a.asm").path).toBe("C:\\work\\hello2\\a.asm");
  });

  it("takes the text, the encoding and the line ending of a file reopened in another encoding", () => {
    const edited = documentEdited(three, keyOf("a.asm"), "changed");
    const reopened = documentReopened(edited, keyOf("a.asm"), { text: "; año", encoding: "CP437", lineEnding: "CRLF" });
    expect(reopened.documents[0]).toMatchObject({ savedText: "; año", encoding: "CP437", lineEnding: "CRLF", dirty: false });
    expect(reopened.documents[1]).toBe(three.documents[1]);
    expect(three.documents[0].lineEnding).toBe("LF");
    expect(sameEncoding("utf-8", " UTF-8")).toBe(true);
  });

  it("tells the same path inside and outside a project apart", () => {
    const state = openDocument(three, { ...file("a.asm"), projectRoot: null });
    expect(state.documents).toHaveLength(4);
  });

  it("activates the right neighbour when the active document closes, or the left one at the end", () => {
    const middle = closeDocument({ ...three, activeKey: keyOf("b.asm") }, keyOf("b.asm"));
    expect(middle.activeKey).toBe(keyOf("c.asm"));
    expect(closeDocument(three, keyOf("c.asm")).activeKey).toBe(keyOf("b.asm"));
  });

  it("keeps the active document when another one closes, and has none after the last", () => {
    expect(closeDocument(three, keyOf("a.asm")).activeKey).toBe(keyOf("c.asm"));
    const one = openDocument(empty, file("a.asm"));
    expect(closeDocument(one, keyOf("a.asm"))).toEqual(empty);
  });

  it("is dirty only while the text differs from what was saved", () => {
    const edited = documentEdited(three, keyOf("a.asm"), "mov ax, 1");
    expect(edited.documents[0].dirty).toBe(true);
    expect(documentEdited(edited, keyOf("a.asm"), "; a.asm").documents[0].dirty).toBe(false);
    const saved = documentSaved(edited, keyOf("a.asm"), "mov ax, 1");
    expect(saved.documents[0]).toMatchObject({ dirty: false, savedText: "mov ax, 1" });
  });

  it("numbers untitled documents with the first free number", () => {
    const two = openUntitled(openUntitled(empty));
    expect(two.documents.map((document) => document.path)).toEqual(["untitled-1.asm", "untitled-2.asm"]);
    expect(two.documents.every((document) => document.untitled && document.projectRoot === null)).toBe(true);
    const reused = openUntitled(closeDocument(two, two.documents[0].key));
    expect(reused.documents.map((document) => document.path)).toEqual(["untitled-2.asm", "untitled-1.asm"]);
  });

  it("gives the backend no path for an untitled document, only its name", () => {
    const untitled = openUntitled(empty).documents[0];
    expect(documentRef(untitled, "nop")).toEqual({ projectRoot: null, path: null, name: "untitled-1.asm", text: "nop" });
    expect(documentRef(three.documents[0], "nop")).toEqual({ projectRoot: "/hello", path: "a.asm", name: "a.asm", text: "nop" });
  });

  it("cycles through the tabs in both directions", () => {
    expect(cycleDocument(three, 1).activeKey).toBe(keyOf("a.asm"));
    expect(cycleDocument(three, -1).activeKey).toBe(keyOf("b.asm"));
  });
});

const registers = { ax: 1 } as RegisterState;
const exit = (exitCode: number, wasStopped: boolean) => ({ exitCode, durationMs: 1, wasStopped, interrupted: false, message: "" });

describe("what the lists show", () => {
  it("Open Recent narrows by kind and by what is typed, in the name or the path", () => {
    const items = [
      { kind: "project", name: "hello", path: "C:/cursos/hello" },
      { kind: "file", name: "main.asm", path: "C:/cursos/hello/src/main.asm" },
      { kind: "file", name: "notes.asm", path: "C:/tareas/notes.asm" },
    ];
    const names = (kind: "all" | "project" | "file", query: string) => recentItemsShown(items, kind, query).map((item) => item.name);
    expect(names("all", "")).toEqual(["hello", "main.asm", "notes.asm"]);
    expect(names("project", "")).toEqual(["hello"]);
    expect(names("file", " HELLO ")).toEqual(["main.asm"]);
    expect(names("project", "tareas")).toEqual([]);
  });

  it("Problems leaves out the build's lint warnings about open documents, which the editor reports itself", () => {
    const problem = (tool: string, path: string | null) => ({ tool, location: path === null ? null : { path } });
    const build = [problem("tasm", "src/main.asm"), problem("idearm-linter", "src/main.asm"), problem("idearm-linter", "src/io.asm"), problem("idearm-linter", null)];
    const open = [{ projectRoot: "/hello", path: "src/main.asm" }];
    expect(buildProblemsShown(build, open)).toEqual([build[0], build[2], build[3]]);
    // A loose file of the same name is not the project's source.
    expect(buildProblemsShown(build, [{ projectRoot: null, path: "src/main.asm" }])).toEqual(build);
  });

  it("the session keeps the documents that have a file, with their carets and which one shows", () => {
    let state: DocumentsState = { documents: [], activeKey: null };
    state = openDocument(state, { projectRoot: "/hello", path: "src/main.asm", text: "", encoding: "UTF-8" });
    state = openUntitled(state);
    state = openDocument(state, { projectRoot: null, path: "/notes/a.asm", text: "", encoding: "UTF-8" });
    const carets: Record<string, { line: number; column: number }> = { "/hello|src/main.asm": { line: 7, column: 2 } };

    expect(sessionOf(state, "/hello", (key) => carets[key])).toEqual({
      folder: "/hello",
      documents: [
        { projectRoot: "/hello", path: "src/main.asm", caret: { line: 7, column: 2 } },
        { projectRoot: null, path: "/notes/a.asm", caret: { line: 1, column: 1 } },
      ],
      active: 1,
    });
    expect(sessionOf({ ...state, activeKey: state.documents[1].key }, null, () => undefined).active).toBeNull();
  });
});

describe("session events", () => {
  it("follows a build from start to a failed finish", () => {
    let state = applyBuildEvent(
      { ...initialSession, buildLog: "old" },
      { task: 7, event: { type: "started", projectRoot: "C:/work/hello", configuration: "debug" } },
    );
    expect(state).toMatchObject({
      task: { kind: "build", id: 7 },
      buildLog: "",
      status: { key: "status.build.running", args: ["hello"] },
    });
    state = applyBuildEvent(state, { task: 7, event: { type: "output", text: "tasm main.asm" } });
    const error = { severity: "error" as const, code: "x", message: "m", location: null, tool: "tasm", rawLine: "", arguments: [] };
    const diagnostics = [error, { ...error, severity: "warning" as const }];
    state = applyBuildEvent(state, {
      task: 7,
      event: { type: "finished", result: { status: "failed", configuration: "debug", diagnostics, artifacts: [], output: "" } },
    });
    expect(state.task).toBeNull();
    expect(state.buildLog).toBe("tasm main.asm");
    expect(state.buildDiagnostics).toHaveLength(2);
    expect(state.status).toEqual({ key: "status.build.failed", args: [1] });
    expect(state.buildOutcome).toEqual({ status: "failed", configuration: "debug", artifacts: [], errors: [error], warnings: 1 });
  });

  it("forgets how the last build ended when another build or a run's build starts", () => {
    const built = { ...initialSession, buildOutcome: { status: "succeeded" as const, configuration: "debug", artifacts: [], errors: [], warnings: 0 } };
    const building = applyBuildEvent(built, { task: 8, event: { type: "started", projectRoot: "/hello", configuration: "debug" } });
    expect(building.buildOutcome).toBeNull();
    expect(applyRunEvent(built, { task: 9, event: { type: "output", text: "tasm" } }).buildOutcome).toBeNull();
  });

  it("closes the log of the build a run starts as it closes any other build", () => {
    const error = { severity: "error" as const, code: "tasm.error", message: "Illegal instruction", location: null, tool: "tasm", rawLine: "", arguments: [] };
    let state = applyRunEvent(initialSession, { task: 9, event: { type: "output", text: "tasm main.asm" } });
    state = applyRunEvent(state, {
      task: 9,
      event: { type: "built", result: { status: "failed", configuration: "debug", diagnostics: [error], artifacts: [], output: "" } },
    });
    expect(state.buildOutcome).toEqual({ status: "failed", configuration: "debug", artifacts: [], errors: [error], warnings: 0 });
    expect(state.buildDiagnostics).toEqual([error]);
  });

  it("closes the build log with the errors and a line that says how the build ended", () => {
    const error = {
      severity: "error" as const,
      code: "A2008",
      message: "Undefined symbol: total",
      location: { path: "src/main.asm", line: 6, column: null, length: null },
      tool: "tasm",
      rawLine: "",
      arguments: [],
    };
    const failed = { status: "failed" as const, configuration: "debug", artifacts: [], errors: [error], warnings: 2 };
    expect(buildSummary("en", failed)).toEqual([
      "src/main.asm:6: Undefined symbol: total",
      "BUILD FAILED [debug]: 1 error(s), 2 warning(s). See the Problems panel.",
    ]);
    const succeeded = { status: "succeeded" as const, configuration: "release", artifacts: ["C:/hello/build/release/bin/main.exe"], errors: [], warnings: 0 };
    expect(buildSummary("es", succeeded)).toEqual(["COMPILACIÓN CORRECTA [release]", "  -> C:/hello/build/release/bin/main.exe"]);
    expect(buildSummary("en", { ...succeeded, status: "timedOut" })).toEqual(["BUILD TIMED OUT [release]. A tool may be waiting for input."]);
  });

  it("closes the console with what ended and how, and a silent build failure says a tool closed", () => {
    let state = applyRunEvent(initialSession, { task: 3, event: { type: "started", projectRoot: "/hello", environment: "dosbox" } });
    state = applyRunEvent(state, { task: 3, event: { type: "programOutput", text: "Hello" } });
    expect(programEnding("en", state.programSession)).toBeNull();

    const exited = applyRunEvent(state, { task: 3, event: { type: "exited", exitInfo: { exitCode: 2, durationMs: 840, wasStopped: false, interrupted: false, message: "" } } });
    expect(exited.programOutput).toBe("Hello");
    expect(programEnding("en", exited.programSession)).toBe("[Ended: the program returned exit code 2 after 840 ms.]");
    const stopped = applyRunEvent(state, { task: 3, event: { type: "exited", exitInfo: { exitCode: 0, durationMs: 10, wasStopped: true, interrupted: false, message: "" } } });
    expect(programEnding("es", stopped.programSession)).toBe("[Terminó: detenido por el usuario.]");
    // DOSBox closed with its X before the program ended: its own exit code 0 is not the program's (hand check C22).
    const closed = applyRunEvent(state, { task: 3, event: { type: "exited", exitInfo: { exitCode: 0, durationMs: 900, wasStopped: false, interrupted: true, message: "" } } });
    expect(programEnding("en", closed.programSession)).toBe(
      "[Ended unexpectedly: the emulator was closed before the program finished (the emulator's own exit code: 0).]",
    );
    expect(closed.status).toEqual({ key: "status.run.interrupted", args: [0] });
    // What the program printed before its session died stays above the line.
    const died = applyRunEvent(state, { task: 3, event: { type: "failed", diagnostics: [], message: "DOSBox closed unexpectedly." } });
    expect(died.programOutput).toBe("Hello");
    expect(programEnding("en", died.programSession)).toBe("[Ended unexpectedly: DOSBox closed unexpectedly.]");
    expect(programEnding("en", { ...died.programSession!, message: " " })).toBe("[Ended unexpectedly: the program or its debugger closed without saying why]");

    // GDB ended from outside at a stop: its exit code is not the program's (hand check D22).
    const debugging = applyDebugEvent(initialSession, { task: 4, event: { type: "started", projectRoot: "/hello64", debugger: "gdb" } });
    const killed = applyDebugEvent(debugging, { task: 4, event: { type: "exited", exitInfo: { exitCode: 1, durationMs: 60039, wasStopped: false, interrupted: true, message: "" } } });
    expect(programEnding("en", killed.programSession)).toBe(
      "[Ended unexpectedly: the debugger closed before the program finished (the debugger's own exit code: 1).]",
    );
    expect(killed.status).toEqual({ key: "status.debug.debuggerClosed", args: [1] });
    expect(killed.debugPhase).toBe("idle");

    const silent = { status: "failed" as const, configuration: "debug", artifacts: [], errors: [], warnings: 0 };
    expect(buildSummary("en", silent)).toEqual(["BUILD FAILED [debug] without a diagnostic: a tool closed unexpectedly or reported nothing. Its output is above."]);
  });

  it("ends a run that never started with its problems instead of an exit code", () => {
    const problem = { severity: "error" as const, code: "environment.tool.missing", message: "No dosbox installation is registered.", location: null, tool: "runner", rawLine: "", arguments: ["dosbox"] };
    const running = { ...initialSession, task: { kind: "run" as const, id: 4 } };
    const state = applyRunEvent(running, { task: 4, event: { type: "failed", diagnostics: [problem], message: problem.message } });
    expect(state).toMatchObject({ task: null, buildDiagnostics: [problem], status: { key: "status.run.failed", args: [problem.message] } });
  });

  it("ends a debug session that never started with its problems and leaves the debugger idle", () => {
    const problem = { severity: "error" as const, code: "debug.gdb.missing", message: "GDB was not found.", location: null, tool: "debugger", rawLine: "", arguments: [] };
    let state = applyDebugEvent(initialSession, { task: 6, event: { type: "started", projectRoot: "/hello", debugger: "gdb" } });
    state = applyDebugEvent(state, { task: 6, event: { type: "failed", diagnostics: [problem], message: problem.message } });
    expect(state).toMatchObject({
      task: null,
      debugPhase: "idle",
      buildDiagnostics: [problem],
      status: { key: "status.debug.failed", args: ["GDB was not found."] },
    });
  });

  it("collects program output and reports how the run ended", () => {
    let state = applyRunEvent(initialSession, { task: 2, event: { type: "started", projectRoot: "/hello", environment: "dosbox" } });
    state = applyRunEvent(state, { task: 2, event: { type: "programOutput", text: "Hi" } });
    state = applyRunEvent(state, { task: 2, event: { type: "exited", exitInfo: exit(3, false) } });
    expect(state).toMatchObject({ task: null, programOutput: "Hi", status: { key: "status.run.finished", args: [3] } });
  });

  it("tracks where the debugger is stopped and clears it when the session ends", () => {
    let state = applyDebugEvent(initialSession, { task: 5, event: { type: "started", projectRoot: "/hello", debugger: "emu8086" } });
    expect(state.debugPhase).toBe("running");
    state = applyDebugEvent(state, { task: 5, event: { type: "paused", file: "src/main.asm", line: 11, registers } });
    expect(state).toMatchObject({ debugPhase: "paused", debugLocation: { file: "src/main.asm", line: 11 }, registers });
    state = applyDebugEvent(state, { task: 5, event: { type: "resumed" } });
    expect(state).toMatchObject({ debugPhase: "running", debugLocation: null });
    state = applyDebugEvent(state, { task: 5, event: { type: "stopped" } });
    expect(state).toMatchObject({ task: null, debugPhase: "idle", status: { key: "status.debug.stopped" } });
  });

  it("does not drop a newer task when an older one finishes", () => {
    const running = { ...initialSession, task: { kind: "debug" as const, id: 9 } };
    const state = applyRunEvent(running, { task: 2, event: { type: "exited", exitInfo: exit(0, true) } });
    expect(state.task).toEqual({ kind: "debug", id: 9 });
  });
});

describe("breakpoints", () => {
  it("toggles a line on and off, whatever the spelling of the path", () => {
    const on = toggleBreakpoint([], "src/main.asm", 12);
    expect(on).toEqual([{ path: "src/main.asm", line: 12, enabled: true }]);
    expect(toggleBreakpoint(on, "SRC/Main.asm", 12)).toEqual([]);
  });

  it("lists the enabled lines of one document", () => {
    const all = [
      { path: "src/main.asm", line: 12, enabled: true },
      { path: "src/main.asm", line: 15, enabled: false },
      { path: "src/other.asm", line: 3, enabled: true },
    ];
    expect(breakpointLines(all, "src/main.asm")).toEqual([12]);
    expect(breakpointLines(all, "src/main.asm", false)).toEqual([15]);
  });

  it("disables a breakpoint where it is, and enables it again", () => {
    const all = [
      { path: "src/main.asm", line: 12, enabled: true },
      { path: "src/main.asm", line: 15, enabled: true },
    ];
    const disabled = withBreakpointEnabled(all, "SRC/main.asm", 15, false);
    expect(disabled.map((breakpoint) => breakpoint.enabled)).toEqual([true, false]);
    expect(withBreakpointEnabled(disabled, "src/main.asm", 15, true)).toEqual(all);
  });
});
