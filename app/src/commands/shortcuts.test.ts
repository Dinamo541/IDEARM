// The bindings docs/user/workbench-shortcuts.md marks as done in the Rust app: each one reaches its command.
import { describe, expect, it, vi } from "vitest";

// The editor's models load Monaco, which needs a browser.
vi.mock("../editor/models", () => ({ disposeModel: vi.fn(), documentText: vi.fn(() => null) }));

const { createKeyDispatcher, runFromKeyboard } = await import("./registry");
const { commands } = await import("./workbenchCommands");
const actions = await import("../state/actions");
const { useWorkbench } = await import("../state/store");

const DONE: Record<string, string> = {
  "Ctrl+O": "file.openFile",
  "Ctrl+R": "file.openRecent",
  "Ctrl+S": "file.save",
  "Ctrl+Shift+S": "file.saveAs",
  "Ctrl+K S": "file.saveAll",
  "Ctrl+K Ctrl+O": "file.openProject",
  "Ctrl+Shift+N": "file.newProject",
  "Ctrl+W": "file.close",
  "Ctrl+F4": "file.close",
  "Ctrl+Tab": "view.nextEditor",
  "Ctrl+Shift+Tab": "view.previousEditor",
  "Ctrl+1": "view.focusEditor",
  "Ctrl+B": "view.toggleSideBar",
  "Ctrl+J": "view.togglePanel",
  "Ctrl+`": "view.terminal",
  "Ctrl+Ñ": "view.terminal",
  "Ctrl+Shift+E": "view.explorer",
  "Ctrl+Shift+M": "view.problems",
  "Ctrl+Shift+U": "view.output",
  "Ctrl+Shift+D": "view.debugger",
  "Ctrl+Shift+P": "view.commandPalette",
  F1: "view.commandPalette",
  "Shift+F1": "view.academic",
  "Ctrl+Shift+B": "project.build",
  F7: "project.build",
  "Shift+F7": "project.cleanAndBuild",
  F11: "run.stepInto",
  "Ctrl+Alt+F11": "view.fullScreen",
  F5: "run.debug",
  "Ctrl+F5": "run.run",
  "Shift+F5": "run.stop",
  "Ctrl+Shift+F5": "run.restart",
  F6: "run.pause",
  F9: "run.toggleBreakpoint",
  F10: "run.stepOver",
  "Shift+F11": "run.stepOut",
  "Alt+Z": "edit.wordWrap",
};

describe("documented shortcuts", () => {
  it("reach their commands", () => {
    for (const [keys, id] of Object.entries(DONE)) {
      const dispatch = createKeyDispatcher(commands);
      const match = keys.split(" ").map(dispatch).pop()!;
      expect(match.kind === "command" ? match.command.id : match.kind, keys).toBe(id);
    }
  });

  it("leave the editor's own keys to the editor", () => {
    const dispatch = createKeyDispatcher(commands);
    for (const keys of ["Ctrl+Z", "Ctrl+Y", "Ctrl+Shift+Z", "Ctrl+A", "Ctrl+F", "Ctrl+H", "Ctrl+G", "Ctrl+/", "F12", "Shift+F12"]) {
      expect(dispatch(keys).kind, keys).toBe("none");
      expect(commands.some((command) => command.editorOwned && command.keys?.includes(keys)), keys).toBe(true);
    }
  });

  it("make the F11 key toggle full screen outside a debug session and step into during one", () => {
    const fullScreen = vi.spyOn(actions, "toggleFullScreen").mockImplementation(() => undefined);
    const stepInto = vi.spyOn(actions, "debugStepInto").mockImplementation(() => undefined);
    const f11 = commands.find((command) => command.id === "run.stepInto")!;

    useWorkbench.setState({ task: null });
    runFromKeyboard(f11);
    expect([fullScreen.mock.calls.length, stepInto.mock.calls.length]).toEqual([1, 0]);

    useWorkbench.setState({ task: { kind: "debug", id: 7 } });
    runFromKeyboard(f11);
    expect([fullScreen.mock.calls.length, stepInto.mock.calls.length]).toEqual([1, 1]);
    useWorkbench.setState({ task: null });
    vi.restoreAllMocks();
  });

  it("hide and show every area of the window from the View menu", () => {
    const areas = {
      "view.toggleActivityBar": "activityBarVisible",
      "view.toggleSideBar": "sideBarVisible",
      "view.toggleDebugBar": "debugBarVisible",
      "view.togglePanel": "bottomVisible",
      "view.toggleStatusBar": "statusBarVisible",
      "view.toggleEditorArea": "editorAreaVisible",
    } as const;
    for (const [id, field] of Object.entries(areas)) {
      const command = commands.find((candidate) => candidate.id === id)!;
      expect(command.menu, id).toBe("view");
      const before = useWorkbench.getState().layout[field];
      command.run();
      expect(useWorkbench.getState().layout[field], id).toBe(!before);
      command.run();
    }
  });

  it("keep the command Step Into, in the menu and the palette, to stepping", () => {
    const fullScreen = vi.spyOn(actions, "toggleFullScreen").mockImplementation(() => undefined);
    const stepInto = vi.spyOn(actions, "debugStepInto").mockImplementation(() => undefined);
    useWorkbench.setState({ task: null });
    commands.find((command) => command.id === "run.stepInto")!.run();
    expect([fullScreen.mock.calls.length, stepInto.mock.calls.length]).toEqual([0, 1]);
    // Every other command does from the keyboard what it does from a menu.
    expect(commands.filter((command) => command.runFromKeys).map((command) => command.id)).toEqual(["run.stepInto"]);
    vi.restoreAllMocks();
  });
});
