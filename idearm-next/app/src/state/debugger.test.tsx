// Breakpoints that are disabled or cleared and the watches, against the in-memory backend.
import { renderToStaticMarkup } from "react-dom/server";
import { beforeEach, describe, expect, it, vi } from "vitest";

// The editor's models load Monaco, which needs a browser.
vi.mock("../editor/models", () => ({ disposeModel: vi.fn(), documentText: vi.fn(() => null), renameModel: vi.fn(), replaceDocumentText: vi.fn() }));

const { api } = await import("../contract/api");
const { commands } = await import("../commands/workbenchCommands");
const { DebugPanel } = await import("../panels/DebugPanel");
const actions = await import("./actions");
const { emptyDebugViews, useWorkbench } = await import("./store");

vi.stubGlobal("window", { setTimeout, clearTimeout });

const get = useWorkbench.getState;
const ROOT = "C:/course/debugged";
const MAIN = { projectRoot: ROOT, path: "src/main.asm" };
const flags = () => get().breakpoints.map((breakpoint) => [breakpoint.line, breakpoint.enabled]);
const run = (id: string) => commands.find((command) => command.id === id)!.run();

beforeEach(async () => {
  vi.restoreAllMocks();
  await api.clearBreakpoints(ROOT);
  useWorkbench.setState({
    project: await api.openProject(ROOT),
    breakpoints: [],
    watches: [],
    task: null,
    debugPhase: "idle",
    debugViews: emptyDebugViews,
    locale: "en",
  });
});

describe("the breakpoints of a project", () => {
  it("are disabled where they are, which the backend keeps, and enabled again", async () => {
    actions.toggleBreakpointAt(MAIN, 11);
    actions.toggleBreakpointAt(MAIN, 14);
    await vi.waitFor(async () => expect(await api.listBreakpoints(ROOT)).toHaveLength(2));

    actions.setBreakpointEnabled(get().breakpoints[0], false);
    expect(flags()).toEqual([[11, false], [14, true]]);
    await vi.waitFor(async () => expect((await api.listBreakpoints(ROOT))[0].enabled).toBe(false));

    actions.setBreakpointEnabled(get().breakpoints[0], true);
    expect(flags()).toEqual([[11, true], [14, true]]);
  });

  it("are all removed by Clear All Breakpoints", async () => {
    actions.toggleBreakpointAt(MAIN, 11);
    actions.toggleBreakpointAt(MAIN, 14);
    await vi.waitFor(async () => expect(await api.listBreakpoints(ROOT)).toHaveLength(2));

    run("run.clearBreakpoints");

    expect(get().breakpoints).toEqual([]);
    await vi.waitFor(async () => expect(await api.listBreakpoints(ROOT)).toEqual([]));
  });

  it("of a file on its own are kept by the workbench alone", () => {
    useWorkbench.setState({ project: null });
    const change = vi.spyOn(api, "setBreakpointEnabled");
    actions.toggleBreakpointAt({ projectRoot: null, path: "C:/loose.asm" }, 3);

    actions.setBreakpointEnabled(get().breakpoints[0], false);

    expect(flags()).toEqual([[3, false]]);
    expect(change).not.toHaveBeenCalled();
  });
});

describe("the watches", () => {
  it("are added once, without the blanks around them, and removed", () => {
    actions.addWatch("  AX ");
    actions.addWatch("AX");
    actions.addWatch("   ");
    actions.addWatch("[SI]");
    expect(get().watches).toEqual(["AX", "[SI]"]);

    actions.removeWatch("AX");
    expect(get().watches).toEqual(["[SI]"]);
  });

  it("are read at once when added while the program is paused, and not while it runs", async () => {
    const evaluate = vi.spyOn(api, "debugEvaluate").mockImplementation((_task, expression) => Promise.resolve(expression === "AX" ? "0x4C00" : null));
    useWorkbench.setState({ task: { kind: "debug", id: 7 }, debugPhase: "paused" });

    actions.addWatch("AX");
    actions.addWatch("[nowhere]");
    await vi.waitFor(() => expect(get().debugViews.watchValues).toEqual({ AX: "0x4C00", "[nowhere]": null }));
    expect(evaluate).toHaveBeenCalledWith(7, "AX");

    useWorkbench.setState({ debugPhase: "running" });
    actions.addWatch("BX");
    expect(evaluate).toHaveBeenCalledTimes(2);
  });
});

describe("the Debugger tab", () => {
  const panel = (change: object = {}) =>
    renderToStaticMarkup(
      <DebugPanel
        breakpoints={[
          { path: "src/main.asm", line: 11, enabled: true },
          { path: "src/main.asm", line: 14, enabled: false },
        ]}
        callStack={[]}
        watches={["AX", "[nowhere]", "BX"]}
        watchValues={{ AX: "0x4C00", "[nowhere]": null }}
        onOpen={() => {}}
        onRemoveBreakpoint={() => {}}
        onEnableBreakpoint={() => {}}
        onClearBreakpoints={() => {}}
        onAddWatch={() => {}}
        onRemoveWatch={() => {}}
        {...change}
      />,
    );

  it("has a check box per breakpoint, unticked for a disabled one, and Clear All Breakpoints", () => {
    const markup = panel();
    expect(markup).toContain('<input type="checkbox" aria-label="Stop at src/main.asm, line 11" checked=""/>');
    expect(markup).toContain('<input type="checkbox" aria-label="Stop at src/main.asm, line 14"/>');
    expect(markup).toContain('title="Clear All Breakpoints"');
    expect(panel({ breakpoints: [] })).not.toContain("Clear All Breakpoints");
  });

  it("shows each watch with its value, says which one cannot be read and leaves the others blank", () => {
    const markup = panel();
    expect(markup).toContain('<span class="watch-value mono">0x4C00</span>');
    expect(markup).toContain('<span class="watch-value tree-detail">cannot be read here</span>');
    expect(markup).toContain('<span class="tree-label mono">BX</span><span class="watch-value"></span>');
    expect(markup).toContain('title="Remove AX"');
    expect(panel({ watches: [] })).toContain("No watch expressions.");
  });
});
