import { beforeAll, describe, expect, it, vi } from "vitest";

import type { SessionState } from "../contract/generated/SessionState";

const backend = vi.hoisted(() => ({ saved: [] as unknown[], ready: 0 }));
const last: SessionState = {
  folder: "/hello",
  documents: [
    { projectRoot: "/hello", path: "src/main.asm", caret: { line: 7, column: 3 } },
    { projectRoot: "/hello", path: "src/gone.asm", caret: { line: 2, column: 1 } },
    { projectRoot: "/other", path: "src/main.asm", caret: { line: 1, column: 1 } },
    { projectRoot: null, path: "/notes/alone.asm", caret: { line: 4, column: 9 } },
  ],
  active: 0,
};

vi.mock("../editor/models", () => {
  const carets = new Map<string, unknown>();
  return {
    caretOf: (key: string) => carets.get(key),
    setCaret: (key: string, caret: unknown) => carets.set(key, caret),
    disposeModel: () => undefined,
    documentText: () => null,
    renameModel: () => undefined,
    replaceDocumentText: () => undefined,
  };
});
vi.mock("../contract/api", () => {
  const subscribed = () => Promise.resolve(() => {});
  return {
    api: {
      loadSession: () => Promise.resolve(last),
      startupReady: () => {
        backend.ready += 1;
        return Promise.resolve();
      },
      saveSession: (session: unknown) => {
        backend.saved.push(session);
        return Promise.resolve();
      },
      surveyFolder: () => Promise.resolve({ hasDescription: true }),
      openProject: (root: string) =>
        Promise.resolve({ root, name: "hello", entry: "src/main.asm", configurations: ["debug"] }),
      addRecentItem: () => Promise.resolve([]),
      listBreakpoints: () => Promise.resolve([]),
      watchProject: () => Promise.resolve(),
      readFile: (_root: string | null, path: string) =>
        path.includes("gone")
          ? Promise.reject({ code: "file.missing", message: "", arguments: [] })
          : Promise.resolve({ text: "mov ax, 1\n", encoding: "UTF-8", lineEnding: "LF" }),
    },
    events: { onBuild: subscribed },
  };
});

import { caretOf } from "../editor/models";
import { caretMoved, restoreSession, saveSession } from "./actions";
import { documentKey } from "./documents";
import { useWorkbench } from "./store";

describe("the last session", () => {
  beforeAll(() => {
    vi.useFakeTimers();
  });

  it("is not saved before it is restored", async () => {
    await saveSession();
    expect(backend.saved).toEqual([]);
  });

  it("comes back with its project, the tabs that still exist, their carets and the tab that was showing", async () => {
    // As at a start of the app: placeholders show until the session is back, and then the shell is told once.
    useWorkbench.setState({ starting: true });
    await Promise.all([restoreSession(), restoreSession()]);
    expect(useWorkbench.getState().starting).toBe(false);
    expect(backend.ready).toBe(1);

    const state = useWorkbench.getState();
    expect(state.project?.root).toBe("/hello");
    // The file that is gone and the one of a project that is not open are left out; the main file is not opened twice.
    expect(state.documents.map((document) => document.key)).toEqual(["/hello|src/main.asm", "|/notes/alone.asm"]);
    expect(state.activeKey).toBe("/hello|src/main.asm");
    expect(caretOf(documentKey({ projectRoot: null, path: "/notes/alone.asm" }))).toEqual({ line: 4, column: 9 });
    expect(state.status?.key).toBe("status.project.opened");
  });

  it("is saved a moment after a tab or a caret changes, and only then", async () => {
    await vi.advanceTimersByTimeAsync(600);
    // What was restored differs from what was saved: two documents are gone.
    expect(backend.saved).toHaveLength(1);

    caretMoved("/hello|src/main.asm", { line: 9, column: 1 });
    useWorkbench.setState({ activeKey: "|/notes/alone.asm" });
    expect(backend.saved).toHaveLength(1);
    await vi.advanceTimersByTimeAsync(600);
    expect(backend.saved).toHaveLength(2);
    expect(backend.saved[1]).toEqual({
      folder: "/hello",
      documents: [
        { projectRoot: "/hello", path: "src/main.asm", caret: { line: 9, column: 1 } },
        { projectRoot: null, path: "/notes/alone.asm", caret: { line: 4, column: 9 } },
      ],
      active: 1,
    });

    useWorkbench.setState({ explorerRevision: 5 });
    await vi.advanceTimersByTimeAsync(600);
    expect(backend.saved).toHaveLength(2);
  });
});
