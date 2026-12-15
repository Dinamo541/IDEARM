import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import { api } from "../contract/api";
import type { ProjectSummary } from "../contract/generated/ProjectSummary";
import { useWorkbench } from "../state/store";
import { shellOwnsStroke } from "./keys";
import type { Screen } from "./screen";
import {
  closeTerminal,
  mountTerminal,
  openTerminal,
  resetTerminals,
  selectTerminal,
  setScreenFactory,
  toggleTerminalPanel,
  useTerminals,
} from "./sessions";

/** A screen without a DOM: it remembers what was drawn and lets the test type and resize. */
class FakeScreen implements Screen {
  written = "";
  columns = 80;
  rows = 24;
  mounted = false;
  focused = false;
  disposed = false;
  private data: (text: string) => void = () => undefined;
  private resized: (columns: number, rows: number) => void = () => undefined;

  write(text: string) {
    this.written += text;
  }
  onData(handler: (text: string) => void) {
    this.data = handler;
  }
  onResize(handler: (columns: number, rows: number) => void) {
    this.resized = handler;
  }
  size() {
    return { columns: this.columns, rows: this.rows };
  }
  mount() {
    this.mounted = true;
    // The panel has room for more than the 80x24 a screen starts with.
    if (this.columns === 80) this.fit(120, 30);
    return () => {
      this.mounted = false;
      this.focused = false;
    };
  }
  focus() {
    this.focused = true;
  }
  hasFocus() {
    return this.focused;
  }
  dispose() {
    this.disposed = true;
  }
  type(text: string) {
    this.data(text);
  }
  fit(columns: number, rows: number) {
    this.columns = columns;
    this.rows = rows;
    this.resized(columns, rows);
  }
}

const host = {} as HTMLElement;
const settled = () => new Promise((resolve) => setTimeout(resolve, 0));
const tabs = () => useTerminals.getState().tabs;
const activeKey = () => useTerminals.getState().activeKey;

let screens: FakeScreen[] = [];

/** Opens a terminal and shows it, as the panel does, and waits for its shell. */
async function shown(): Promise<[key: number, screen: FakeScreen]> {
  const key = openTerminal();
  mountTerminal(key, host);
  await settled();
  return [key, screens[screens.length - 1]];
}

beforeEach(() => {
  screens = [];
  setScreenFactory(() => {
    const screen = new FakeScreen();
    screens.push(screen);
    return screen;
  });
  useWorkbench.setState({ project: { root: "/hello" } as ProjectSummary });
});

afterEach(() => {
  resetTerminals();
  vi.restoreAllMocks();
});

describe("a terminal", () => {
  it("starts its shell in the project folder, with the size the screen has once it is shown", async () => {
    const start = vi.spyOn(api, "terminalStart");

    const key = openTerminal();
    expect(start).not.toHaveBeenCalled();
    expect(tabs()).toEqual([{ key, id: null, shell: "", phase: "starting", exitCode: null }]);

    mountTerminal(key, host);
    await settled();

    expect(start).toHaveBeenCalledExactlyOnceWith("/hello", 120, 30);
    expect(tabs()[0]).toMatchObject({ shell: "mock", phase: "running" });
    // The shell wrote its prompt before the window knew the terminal's number; nothing of it is lost.
    expect(screens[0].written).toContain("mock> ");
    expect(screens[0].focused).toBe(true);
  });

  it("leaves the keyboard where it is when the panel opens it by itself", async () => {
    const key = openTerminal(false);
    mountTerminal(key, host);
    await settled();
    expect(screens[0].focused).toBe(false);
  });

  it("starts in the user's home when no project is open", async () => {
    useWorkbench.setState({ project: null });
    const start = vi.spyOn(api, "terminalStart");
    await shown();
    expect(start).toHaveBeenCalledExactlyOnceWith(null, 120, 30);
  });

  // Hand check 2026-12-05: after opening another project the terminal was still in the folder of the first.
  it("is replaced by one in the new folder when another project is opened", async () => {
    const start = vi.spyOn(api, "terminalStart");
    const close = vi.spyOn(api, "terminalClose");
    const [first] = await shown();
    const id = tabs()[0].id;

    useWorkbench.setState({ project: { root: "/other" } as ProjectSummary });

    expect(close).toHaveBeenCalledWith(id);
    expect(tabs().map((tab) => tab.key)).not.toContain(first);
    expect(tabs()).toHaveLength(1);
    mountTerminal(tabs()[0].key, host);
    await settled();
    expect(start.mock.lastCall?.[0]).toBe("/other");
    // The same project told anew (its description was saved) leaves the shells alone.
    useWorkbench.setState({ project: { root: "/other" } as ProjectSummary });
    expect(close).toHaveBeenCalledTimes(1);
  });

  it("sends each key as it is typed and draws what the shell answers", async () => {
    const write = vi.spyOn(api, "terminalWrite");
    const [key, screen] = await shown();
    const id = tabs().find((tab) => tab.key === key)?.id;

    screen.type("si");
    screen.type("ze\r");
    screen.type("\u001b[A");

    // No line is assembled and no line end is added: the pseudo-terminal gets the keys.
    expect(write.mock.calls).toEqual([[id, "si"], [id, "ze\r"], [id, "\u001b[A"]]);
    expect(screen.written).toContain("size\r\n120x30\r\n");
  });

  it("tells the shell when the number of cells that fit changes", async () => {
    const resize = vi.spyOn(api, "terminalResize");
    const [key, screen] = await shown();
    const id = tabs().find((tab) => tab.key === key)?.id;

    screen.fit(90, 20);
    screen.type("size\r");

    expect(resize).toHaveBeenCalledExactlyOnceWith(id, 90, 20);
    expect(screen.written).toContain("90x20");
  });

  it("keeps its shell and its text while another panel is in front", async () => {
    const start = vi.spyOn(api, "terminalStart");
    const key = openTerminal();
    const hide = mountTerminal(key, host);
    await settled();

    hide();
    expect(screens[0].mounted).toBe(false);
    mountTerminal(key, host);
    await settled();

    expect(start).toHaveBeenCalledTimes(1);
    expect(screens[0]).toMatchObject({ mounted: true, disposed: false });
  });

  it("reports a shell that cannot start and leaves no tab", async () => {
    vi.spyOn(api, "terminalStart").mockRejectedValue({ code: "terminal.launch.failed", message: "No shell.", arguments: ["denied"] });

    await shown();

    expect(tabs()).toEqual([]);
    expect(useWorkbench.getState().status).toEqual({
      key: "status.task.failed",
      args: ["The terminal shell could not start: denied"],
    });
  });

  it("learns that its shell ended before the window knew the terminal's number", async () => {
    const start = api.terminalStart;
    vi.spyOn(api, "terminalStart").mockImplementation(async (...size) => {
      const id = await start(...size);
      await api.terminalWrite(id, "exit\r");
      return id;
    });

    await shown();

    expect(tabs()).toEqual([]);
  });

  it("reports a subscription to the shells that fails, and subscribes again for the next terminal", async () => {
    vi.resetModules();
    const fresh = await import("./sessions");
    const contract = await import("../contract/api");
    const start = vi.spyOn(contract.api, "terminalStart");
    vi.spyOn(contract.events, "onTerminal").mockRejectedValueOnce("no events");
    fresh.setScreenFactory(() => new FakeScreen());
    const freshTabs = () => fresh.useTerminals.getState().tabs;

    fresh.mountTerminal(fresh.openTerminal(), host);
    await settled();
    expect(freshTabs()).toEqual([]);
    expect(start).not.toHaveBeenCalled();

    fresh.mountTerminal(fresh.openTerminal(), host);
    await settled();
    expect(freshTabs()[0]).toMatchObject({ shell: "mock", phase: "running" });
    fresh.resetTerminals();
  });
});

describe("terminal tabs", () => {
  it("give each terminal a shell and a screen of its own", async () => {
    const [first, firstScreen] = await shown();
    const [second, secondScreen] = await shown();

    expect(tabs().map((tab) => tab.key)).toEqual([first, second]);
    expect(new Set(tabs().map((tab) => tab.id)).size).toBe(2);
    expect(activeKey()).toBe(second);

    firstScreen.type("only-first");
    expect(firstScreen.written).toContain("only-first");
    expect(secondScreen.written).not.toContain("only-first");

    selectTerminal(first);
    expect(activeKey()).toBe(first);
  });

  it("give the keyboard to the tab in front when it is chosen again", async () => {
    const [key, screen] = await shown();
    screen.focused = false;

    selectTerminal(key);
    expect(screen.focused).toBe(true);

    // Nothing was left asking for the keyboard: a terminal that opens by itself does not take it.
    mountTerminal(openTerminal(false), host);
    expect(screens[1].focused).toBe(false);
  });

  it("end the shell of a closed tab and bring its neighbour to the front", async () => {
    const close = vi.spyOn(api, "terminalClose");
    const [first] = await shown();
    const [second, secondScreen] = await shown();
    const id = tabs().find((tab) => tab.key === second)?.id;

    closeTerminal(second);
    await settled();

    expect(close).toHaveBeenCalledExactlyOnceWith(id);
    expect(tabs().map((tab) => tab.key)).toEqual([first]);
    expect(activeKey()).toBe(first);
    expect(secondScreen.disposed).toBe(true);
  });

  it("close the tab of a shell that ends on its own", async () => {
    const [, screen] = await shown();

    screen.type("exit\r");

    expect(tabs()).toEqual([]);
    expect(activeKey()).toBeNull();
  });

  it("end a shell whose tab was closed while it was starting", async () => {
    const close = vi.spyOn(api, "terminalClose");
    const key = openTerminal();
    mountTerminal(key, host);
    closeTerminal(key);
    await settled();

    expect(tabs()).toEqual([]);
    expect(close).toHaveBeenCalledTimes(1);
  });
});

describe("Ctrl+`", () => {
  const layout = () => useWorkbench.getState().layout;

  it("shows the terminal, and hides the panel again when the terminal has the keyboard", async () => {
    const focusEditor = vi.fn();
    useWorkbench.getState().setLayout({ bottomVisible: false, bottomTab: "problems" });

    toggleTerminalPanel(focusEditor);
    expect(layout()).toMatchObject({ bottomVisible: true, bottomTab: "terminal" });
    // The panel that just appeared opens the first terminal by itself; Ctrl+` asked for the keyboard.
    const key = openTerminal(false);
    mountTerminal(key, host);
    await settled();
    const screen = screens[0];
    expect(screen.focused).toBe(true);

    toggleTerminalPanel(focusEditor);
    expect(layout().bottomVisible).toBe(false);
    expect(focusEditor).toHaveBeenCalledOnce();
  });

  it("keeps the keyboard in a terminal that is shown, taken down and shown again at once", async () => {
    const [key, screen] = await shown();
    useWorkbench.getState().setLayout({ bottomVisible: false });
    screen.focused = false;

    toggleTerminalPanel(() => undefined);
    // What React does to a panel that appears in development: mount, unmount, mount.
    mountTerminal(key, host)();
    expect(screen.focused).toBe(false);
    mountTerminal(key, host);

    expect(screen.focused).toBe(true);
  });

  it("gives the keyboard to a terminal that is in front without it", async () => {
    const [, screen] = await shown();
    useWorkbench.getState().setLayout({ bottomVisible: true, bottomTab: "terminal" });
    screen.focused = false;

    toggleTerminalPanel(() => undefined);

    expect(screen.focused).toBe(true);
    expect(layout().bottomVisible).toBe(true);
  });

  it("opens a terminal when the panel is in front with none left", async () => {
    const [key] = await shown();
    useWorkbench.getState().setLayout({ bottomVisible: true, bottomTab: "terminal" });
    closeTerminal(key);
    expect(tabs()).toEqual([]);

    toggleTerminalPanel(() => undefined);

    expect(tabs()).toHaveLength(1);
    mountTerminal(tabs()[0].key, host);
    expect(screens[1].focused).toBe(true);
  });
});

describe("keys of a focused terminal", () => {
  it("belong to the shell when they are Ctrl with a letter", () => {
    expect(["Ctrl+C", "Ctrl+R", "Ctrl+W", "Ctrl+S", "Ctrl+N", "Ctrl+K"].every(shellOwnsStroke)).toBe(true);
  });

  it("still run the workbench's commands otherwise", () => {
    expect(["Ctrl+`", "Ctrl+J", "Ctrl+B", "F5", "Ctrl+Shift+P", "Ctrl+Tab", "Ctrl+1"].some(shellOwnsStroke)).toBe(false);
  });
});
