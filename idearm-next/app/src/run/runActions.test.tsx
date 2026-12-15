import { renderToStaticMarkup } from "react-dom/server";
import { beforeEach, describe, expect, it, vi } from "vitest";

import type { RunTarget } from "../contract/generated/RunTarget";
import type { OpenDocument } from "../state/documents";
import type { ToolbarInput } from "./runState";
import { initialSession } from "../state/session";
import { useWorkbench } from "../state/store";

// A backend that records what it is asked, in order, and answers when the test lets it.
const backend = vi.hoisted(() => {
  const state = {
    calls: [] as string[],
    target: null as unknown,
    saveFails: false,
    rememberFails: false,
    stopFails: false,
    nextTask: 1,
    /** When set, a task only starts once this is called. */
    hold: null as null | Promise<void>,
  };
  const task = (name: string) => async (...args: unknown[]) => {
    state.calls.push(`${name}(${args.filter((arg) => arg !== null).join(", ")})`);
    await state.hold;
    return state.nextTask++;
  };
  return { state, task };
});

vi.mock("../editor/models", () => ({ disposeModel: vi.fn(), documentText: () => "; edited\n" }));
vi.mock("../contract/api", () => {
  const { state, task } = backend;
  const failure = (code: string) => Promise.reject({ code, message: code, arguments: [] });
  return {
    api: {
      writeFile: (_root: unknown, path: string) => {
        state.calls.push(`writeFile(${path})`);
        return state.saveFails ? failure("file.write.failed") : Promise.resolve();
      },
      describeRunTarget: (path: string) => {
        state.calls.push(`describeRunTarget(${path})`);
        return Promise.resolve(state.target);
      },
      rememberRunChoice: (path: string, toolchain: string, targetProfile: string) => {
        state.calls.push(`rememberRunChoice(${path}, ${toolchain}, ${targetProfile})`);
        return state.rememberFails ? failure("run.choice.unreadable") : Promise.resolve(state.target);
      },
      packageProject: (root: string) => {
        state.calls.push(`packageProject(${root})`);
        return state.saveFails
          ? failure("dist.build.failed")
          : Promise.resolve({ directory: `${root}/dist`, executable: "main.exe", launcher: "run.bat", files: 4, warnings: [] });
      },
      listDirectory: () => Promise.resolve([]),
      buildFile: task("buildFile"),
      runFile: (path: string, configuration: string, choice: { targetProfile: string } | null) =>
        task("runFile")(path, configuration, choice?.targetProfile ?? null),
      debugFile: task("debugFile"),
      buildProject: task("buildProject"),
      runProject: task("runProject"),
      debugStart: task("debugStart"),
      stopTask: (id: number) => {
        state.calls.push(`stopTask(${id})`);
        return state.stopFails ? failure("task.unknown") : Promise.resolve();
      },
      debugContinue: () => {
        state.calls.push("debugContinue");
        return Promise.resolve();
      },
    },
    events: {},
  };
});

const { RunToolbar, RunToolbarView } = await import("./RunToolbar");
const { toolbarView } = await import("./runState");
const { debugActiveOrContinue, restartDebugging, runActive, useRun } = await import("./runActions");
const { packageProject } = await import("../state/actions");

const TASM = { toolchain: "borland-tasm", targetProfile: "dos-exe-16", cpu: "8086", bits: 16, installed: true };
const NASM32 = { toolchain: "nasm", targetProfile: "win-pe32-console", cpu: "80386", bits: 32, installed: true };
const target = (change: object = {}): RunTarget => ({
  kind: "implicit",
  folder: "C:/tareas",
  entry: "HELLO.ASM",
  chosen: TASM,
  remembered: false,
  candidates: [TASM],
  reasons: [],
  starts: true,
  modules: [],
  separatePrograms: [],
  ...change,
});

const document = (path: string, projectRoot: string | null, dirty = false): OpenDocument => ({
  key: `${projectRoot ?? ""}|${path}`,
  projectRoot,
  path,
  name: path.split("/").pop()!,
  encoding: "utf-8",
  lineEnding: "LF",
  untitled: false,
  savedText: "",
  dirty,
});

const PROJECT = { root: "C:/hello", name: "HELLO", version: "0.1.0", targetProfile: "dos-exe-16", cpu: "8086", codeMode: 16, toolchain: "borland-tasm", entry: "src/main.asm", configurations: ["debug"] };

/** Opens the documents, the first one active. */
function open(documents: OpenDocument[], project: typeof PROJECT | null = null) {
  useWorkbench.setState({ ...initialSession, documents, activeKey: documents[0]?.key ?? null, project, configuration: "debug" });
}

const calls = () => backend.state.calls;
const status = () => useWorkbench.getState().status;

beforeEach(() => {
  Object.assign(backend.state, { calls: [], target: target(), saveFails: false, rememberFails: false, stopFails: false, nextTask: 1, hold: null });
  useRun.setState({ target: null, targetPath: null, starting: false, pick: null });
  open([]);
});

/** Lets the test decide when the backend answers that a task started. */
function holdTasks(): () => void {
  let release = () => {};
  backend.state.hold = new Promise((resolve) => (release = resolve));
  return release;
}

describe("pressing Run", () => {
  it("saves, then asks what the file is, then starts the task that builds and runs it", async () => {
    open([document("C:/tareas/HELLO.ASM", null, true), document("C:/tareas/notes.asm", null, true)]);

    await runActive("run");

    expect(calls()).toEqual([
      "writeFile(C:/tareas/HELLO.ASM)",
      "writeFile(C:/tareas/notes.asm)",
      "describeRunTarget(C:/tareas/HELLO.ASM)",
      "runFile(C:/tareas/HELLO.ASM, debug)",
    ]);
    expect(useWorkbench.getState().task).toEqual({ kind: "run", id: 1 });
    expect(useWorkbench.getState().programSession).toMatchObject({ kind: "run", state: "starting" });
    expect(useWorkbench.getState().documents.every((open) => !open.dirty)).toBe(true);
  });

  it("starts nothing when a document cannot be saved", async () => {
    open([document("C:/tareas/HELLO.ASM", null, true)]);
    backend.state.saveFails = true;

    await runActive("run");

    expect(calls()).toEqual(["writeFile(C:/tareas/HELLO.ASM)"]);
    expect(useWorkbench.getState().task).toBeNull();
    expect(status().key).toBe("status.saveFailed");
    expect(useRun.getState().starting).toBe(false);
  });

  it("starts one session when it is pressed twice", async () => {
    open([document("C:/tareas/HELLO.ASM", null)]);
    const release = holdTasks();

    const first = runActive("run");
    const second = runActive("run");
    await second;
    release();
    await first;
    // And once more while the session runs.
    await runActive("run");
    await runActive("debug");

    expect(calls().filter((call) => call.startsWith("runFile"))).toHaveLength(1);
    expect(calls().some((call) => call.startsWith("debugFile"))).toBe(false);
  });

  it("starts one debug session of the project when F5 is pressed twice", async () => {
    open([document("src/main.asm", PROJECT.root)], PROJECT);
    const release = holdTasks();

    const first = debugActiveOrContinue();
    const second = debugActiveOrContinue();
    await second;
    release();
    await first;

    expect(calls()).toEqual(["debugStart(C:/hello, debug)"]);
    expect(useWorkbench.getState().task).toEqual({ kind: "debug", id: 1 });
    // With the session running, F5 continues it instead of starting another.
    await debugActiveOrContinue();
    expect(calls()).toEqual(["debugStart(C:/hello, debug)", "debugContinue"]);
  });

  it("starts one run of the project when the keys are pressed twice from an include file", async () => {
    open([document("src/macros.inc", PROJECT.root)], PROJECT);
    const release = holdTasks();

    const first = runActive("run");
    await runActive("run");
    release();
    await first;

    expect(calls()).toEqual(["runProject(C:/hello, debug)"]);
  });

  it("starts nothing while a build is under way", async () => {
    open([document("C:/tareas/HELLO.ASM", null, true)]);
    useWorkbench.setState({ task: { kind: "build", id: 9 } });

    await runActive("run");
    await debugActiveOrContinue();

    expect(calls()).toEqual([]);
  });

  it("builds the open project on Build Project, and the active file from the button", async () => {
    open([document("C:/tareas/HELLO.ASM", null), document("src/main.asm", PROJECT.root)], PROJECT);

    await runActive("build", true);
    expect(calls()).toEqual(["buildProject(C:/hello, debug)"]);

    useWorkbench.setState({ task: null });
    backend.state.calls = [];
    await runActive("build");
    expect(calls()).toEqual(["describeRunTarget(C:/tareas/HELLO.ASM)", "buildFile(C:/tareas/HELLO.ASM, debug)"]);
  });

  it("asks once for an unsure file, and runs with the answer even when it cannot be remembered", async () => {
    open([document("C:/tareas/UNSURE.ASM", null)]);
    backend.state.target = target({ entry: "UNSURE.ASM", chosen: null, candidates: [TASM, NASM32] });
    backend.state.rememberFails = true;

    const running = runActive("run");
    await vi.waitFor(() => expect(useRun.getState().pick).not.toBeNull());
    expect(calls()).toEqual(["describeRunTarget(C:/tareas/UNSURE.ASM)"]);
    useRun.getState().pick!.answer(NASM32);
    await running;

    expect(calls().slice(1)).toEqual([
      "rememberRunChoice(C:/tareas/UNSURE.ASM, nasm, win-pe32-console)",
      "runFile(C:/tareas/UNSURE.ASM, debug, win-pe32-console)",
    ]);
    // The user is told that the answer was used and not kept.
    expect(status().key).toBe("status.task.failed");
    expect(String(status().args[0])).toContain("not remembered");
  });

  it("starts nothing when the question is closed without an answer, or for a module", async () => {
    open([document("C:/tareas/UNSURE.ASM", null)]);
    backend.state.target = target({ chosen: null, candidates: [TASM, NASM32] });
    const running = runActive("run");
    await vi.waitFor(() => expect(useRun.getState().pick).not.toBeNull());
    useRun.getState().pick!.answer(null);
    await running;
    expect(calls()).toEqual(["describeRunTarget(C:/tareas/UNSURE.ASM)"]);

    backend.state.calls = [];
    backend.state.target = target({ starts: false });
    await runActive("run");
    expect(calls()).toEqual(["describeRunTarget(C:/tareas/UNSURE.ASM)"]);
    expect(status().key).toBe("run.button.noStart");
  });
});

describe("Project, Package", () => {
  beforeEach(() => useWorkbench.setState({ dialog: null, task: null }));

  it("saves, packages the open project and shows what the distribution holds", async () => {
    open([document("src/main.asm", PROJECT.root, true)], PROJECT);

    await packageProject();

    expect(calls()).toEqual(["writeFile(src/main.asm)", "packageProject(C:/hello)"]);
    expect(useWorkbench.getState().dialog).toMatchObject({ kind: "packaged", result: { directory: "C:/hello/dist", launcher: "run.bat" } });
    expect(status()).toMatchObject({ key: "status.package.done", args: ["C:/hello/dist"] });
  });

  it("packages nothing without a project, while a task runs, or when a document cannot be saved", async () => {
    open([document("C:/tareas/HELLO.ASM", null)]);
    await packageProject();
    expect(status().key).toBe("status.needsProject");

    open([document("src/main.asm", PROJECT.root, true)], PROJECT);
    useWorkbench.setState({ task: { kind: "build", id: 7 } });
    await packageProject();
    useWorkbench.setState({ task: null });
    backend.state.saveFails = true;
    await packageProject();

    expect(calls()).toEqual(["writeFile(src/main.asm)"]);
    expect(useWorkbench.getState().dialog).toBeNull();
  });

  it("says why when the distribution cannot be made", async () => {
    open([document("src/main.asm", PROJECT.root)], PROJECT);
    backend.state.saveFails = true;

    await packageProject();

    expect(calls()).toEqual(["packageProject(C:/hello)"]);
    expect(status().key).toBe("status.task.failed");
    expect(useWorkbench.getState().dialog).toBeNull();
  });
});

describe("the toolbar", () => {
  const view = (input: Partial<ToolbarInput>) =>
    toolbarView("en", { document: null, project: null, busy: false, target: null, targetPath: null, session: null, ...input });
  const html = (input: Partial<ToolbarInput>) => renderToStaticMarkup(<RunToolbarView locale="en" view={view(input)} />);
  const disabledButtons = (markup: string) => [...markup.matchAll(/<button[^>]*class="icon-button (run-\w+)"[^>]*disabled=""/g)].map((found) => found[1]);
  const hello = { name: "HELLO.ASM", path: "C:/tareas/HELLO.ASM", projectRoot: null };

  it("shows Run disabled, with the reason, when no document is open", () => {
    const markup = html({});
    expect(disabledButtons(markup)).toEqual(["run-action", "run-more"]);
    expect(markup).toContain('title="Open an Assembly file to run it."');
    expect(markup).not.toContain("run-target");
    // The connected toolbar renders the same with an empty workbench, so it can be mounted on the welcome page.
    expect(disabledButtons(renderToStaticMarkup(<RunToolbar />))).toEqual(["run-action", "run-more"]);
  });

  it("enables Run for a program, names what it chose, and offers to change an answer of the user", () => {
    const sure = html({ document: hello, target: target(), targetPath: hello.path });
    expect(disabledButtons(sure)).toEqual([]);
    expect(sure).toContain("TASM · DOS, 16-bit");
    expect(sure).not.toContain("run-change");

    const answered = html({ document: hello, target: target({ remembered: true, candidates: [TASM, NASM32] }), targetPath: hello.path });
    expect(answered).toContain("TASM · DOS, 16-bit (your choice for this file)");
    expect(answered).toContain('title="Change how this file is built"');
    // What was learned about another file says nothing about this one.
    expect(html({ document: hello, target: target({ starts: false }), targetPath: "C:/tareas/OTHER.ASM" })).not.toContain("run-target");
  });

  it("names the project for a document of the open project", () => {
    const markup = html({ document: { name: "main.asm", path: "src/main.asm", projectRoot: PROJECT.root }, project: PROJECT });
    expect(markup).toContain("Project HELLO: TASM · DOS, 16-bit");
    expect(disabledButtons(markup)).toEqual([]);
  });

  it("disables Run for an include file and for a module, and stops a running session instead", () => {
    expect(disabledButtons(html({ document: { ...hello, name: "CODES.INC" } }))).toEqual(["run-action", "run-more"]);

    const module = html({ document: hello, target: target({ starts: false }), targetPath: hello.path });
    expect(disabledButtons(module)).toEqual(["run-action", "run-more"]);
    expect(module).toContain("it does not say where a program starts");

    const session = { kind: "run" as const, environment: "dosbox", state: "running" as const, exitCode: null, durationMs: null, message: null };
    const running = html({ document: hello, busy: true, session });
    expect(running).toContain('class="icon-button run-stop"');
    expect(running).toContain("Running in dosbox");
    expect(running).not.toContain("run-action");
  });
});

describe("restarting the debug session", () => {
  it("stops it, waits for it to end and debugs again from the start", async () => {
    open([document("src/main.asm", PROJECT.root)], PROJECT);
    await runActive("debug");
    const session = useWorkbench.getState().task;

    const restarted = restartDebugging();
    // A second press while the first is served starts nothing more.
    await restartDebugging();
    expect(calls()).toEqual(["debugStart(C:/hello, debug)", "stopTask(1)"]);

    // The session ends when the backend says so, not when it is asked to.
    useWorkbench.setState({ task: null, lastEndedTask: session!.id });
    await restarted;

    expect(calls()).toEqual(["debugStart(C:/hello, debug)", "stopTask(1)", "debugStart(C:/hello, debug)"]);
    expect(useWorkbench.getState().task).toEqual({ kind: "debug", id: 2 });
  });

  it("does nothing without a debug session, and starts nothing when the session cannot be stopped", async () => {
    open([document("src/main.asm", PROJECT.root)], PROJECT);
    await restartDebugging();
    expect(calls()).toEqual([]);

    await runActive("debug");
    backend.state.stopFails = true;
    await restartDebugging();

    expect(calls()).toEqual(["debugStart(C:/hello, debug)", "stopTask(1)"]);
    expect(status().key).toBe("status.task.failed");
    expect(useRun.getState().starting).toBe(false);
  });
});
