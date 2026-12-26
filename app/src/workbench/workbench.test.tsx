// The workbench's own pieces, without a browser: components that only translate are called as functions and
// their element trees searched and clicked; the ones that read the store are rendered to markup.
import { isValidElement, type ReactElement, type ReactNode } from "react";
import { renderToStaticMarkup } from "react-dom/server";
import { beforeEach, describe, expect, it, vi } from "vitest";

import type { Diagnostic } from "../contract/generated/Diagnostic";
import type { OutlineItem } from "../contract/generated/OutlineItem";
import type { ToolStatus } from "../contract/generated/ToolStatus";
import type { DebugEvent } from "../contract/generated/DebugEvent";
import type { OpenDocument } from "../state/documents";
import type { DebugPhase } from "../state/session";

vi.mock("../i18n", async (original) => {
  const actual = await original<typeof import("../i18n")>();
  const useT = (): typeof actual.translate extends (locale: never, ...rest: infer Rest) => string ? (...rest: Rest) => string : never =>
    (key, ...args) => actual.translate("en", key, ...args);
  return { ...actual, useT };
});

// The editor's models load Monaco, which needs a browser.
vi.mock("../editor/models", () => ({ disposeModel: vi.fn(), documentText: vi.fn(() => null) }));

const { api } = await import("../contract/api");
const { useWorkbench } = await import("../state/store");
const actions = await import("../state/actions");const { Breadcrumbs, pathCrumbs, symbolsAt } = await import("./Breadcrumbs");
const { TABS, visibleTabs } = await import("./BottomPanel");
const { Welcome } = await import("./Welcome");
const { NothingShown } = await import("./NothingShown");
const { EditorTabs, fullPath } = await import("./EditorTabs");
const { StatusBar, statusBarClass } = await import("./StatusBar");
const { applyDebugEvent } = await import("../state/session");
const { CommandCenter, MenuBackdrop, WINDOW_CONTROLS, WindowControls } = await import("./TitleBar");
const { coversWindow, windowCovered } = await import("./windowState");
const { ConfirmDelete, DialogHost } = await import("./Dialogs");
const { ProblemsPanel, knowledgeSubject, needsToolDoctor } = await import("../panels/ProblemsPanel");
const { buildSummary } = await import("../panels/buildSummary");

type Props = Record<string, unknown> & { children?: ReactNode };

/** Every element of a tree, components that use no hooks unfolded. */
function elements(node: ReactNode): ReactElement<Props>[] {
  if (Array.isArray(node)) return node.flatMap(elements);
  if (!isValidElement<Props>(node)) return [];
  if (typeof node.type === "function") return elements((node.type as (props: Props) => ReactNode)(node.props));
  return [node, ...elements(node.props.children)];
}

const withClass = (tree: ReactNode, name: string) =>
  elements(tree).filter((element) => String(element.props.className ?? "").split(" ").includes(name));

const click = (element: ReactElement<Props>) =>
  (element.props.onClick as (event: unknown) => void)({ stopPropagation: () => undefined });

const document = (name: string, changes: Partial<OpenDocument> = {}): OpenDocument => ({
  key: `C:\\course\\hello|src/${name}`,
  projectRoot: "C:\\course\\hello",
  path: `src/${name}`,
  name,
  encoding: "utf-8",
  lineEnding: "LF",
  untitled: false,
  savedText: "",
  dirty: false,
  ...changes,
});

const item = (name: string, kind: string, line: number, endLine = line): OutlineItem => ({ name, kind, line, column: 1, endLine, children: [] });

const HELLO = [item("STACK", "segment", 4), item("DATA", "segment", 6), item("CODE", "segment", 9), item("main", "procedure", 10, 18)];

beforeEach(() => {
  useWorkbench.setState({ paletteOpen: false, debugPhase: "idle", documents: [], activeKey: null });
});

describe("editor tabs", () => {
  const saved = document("main.asm");
  const edited = document("macros.inc", { dirty: true });
  const render = (onSelect = vi.fn(), onClose = vi.fn()) =>
    EditorTabs({ documents: [saved, edited], activeKey: saved.key, onSelect, onClose });

  it("mark the active file and show a dot only on a document with unsaved changes", () => {
    const tabs = withClass(render(), "editor-tab");
    expect(tabs.map((tab) => tab.props.className)).toEqual(["editor-tab active", "editor-tab"]);
    expect(withClass(render(), "tab-close").map((close) => close.props.className)).toEqual(["tab-close", "tab-close dirty"]);
  });

  it("name the full path in the tooltip, and the unsaved changes with it", () => {
    const [first, second] = withClass(render(), "editor-tab");
    expect(first.props.title).toBe("C:\\course\\hello\\src\\main.asm");
    expect(second.props.title).toBe("C:\\course\\hello\\src\\macros.inc\nUnsaved changes");
    expect(fullPath({ projectRoot: null, path: "/home/ana/loose.asm", untitled: false })).toBe("/home/ana/loose.asm");
    expect(fullPath({ projectRoot: "/home/ana/hello", path: "src/main.asm", untitled: false })).toBe("/home/ana/hello/src/main.asm");
  });

  // Hand check W26: a file deleted on disk kept its tab with no mark.
  it("strike out a file that was deleted on disk and say so in the tooltip", () => {
    const gone = document("extra.inc", { deleted: true });
    const [tab] = withClass(EditorTabs({ documents: [gone], activeKey: null, onSelect: vi.fn(), onClose: vi.fn() }), "editor-tab");
    expect(tab.props.className).toBe("editor-tab deleted");
    expect(tab.props.title).toBe("C:\\course\\hello\\src\\extra.inc\nDeleted on disk");
  });

  it("select on a click and close from the close button without selecting", () => {
    const onSelect = vi.fn();
    const onClose = vi.fn();
    const tree = render(onSelect, onClose);
    click(withClass(tree, "editor-tab")[1]);
    expect(onSelect).toHaveBeenCalledWith(edited.key);
    click(withClass(tree, "tab-close")[1]);
    expect(onClose).toHaveBeenCalledWith(edited.key);
    expect(onSelect).toHaveBeenCalledTimes(1);
  });
});

describe("breadcrumbs", () => {
  const names = (items: OutlineItem[], line: number) => symbolsAt(items, line).map((symbol) => symbol.name);

  it("follow the caret: a simplified segment runs until the next one, a procedure until its ENDP", () => {
    expect(names(HELLO, 2)).toEqual([]);
    expect(names(HELLO, 7)).toEqual(["DATA"]);
    expect(names(HELLO, 9)).toEqual(["CODE"]);
    expect(names(HELLO, 10)).toEqual(["CODE", "main"]);
    expect(names(HELLO, 18)).toEqual(["CODE", "main"]);
    expect(names(HELLO, 19)).toEqual(["CODE"]);
  });

  it("end a classical segment at its ENDS", () => {
    const items = [item("CSEG", "segment", 3, 20), item("start", "procedure", 5, 10)];
    expect(names(items, 7)).toEqual(["CSEG", "start"]);
    expect(names(items, 12)).toEqual(["CSEG"]);
    expect(names(items, 22)).toEqual([]);
  });

  it("read folder, file, segment, procedure", () => {
    const crumbs = (line: number) =>
      withClass(Breadcrumbs({ document: document("main.asm"), outline: HELLO, line, onJump: vi.fn() }), "breadcrumb").map((crumb) =>
        [crumb.props.children].flat().filter((child) => typeof child === "string").join(""),
      );
    expect(crumbs(12)).toEqual(["src", "main.asm", "CODE", "main"]);
    expect(crumbs(7)).toEqual(["src", "main.asm", "DATA"]);
    expect(pathCrumbs({ projectRoot: null, path: "C:\\course\\loose\\one.asm" })).toEqual(["loose", "one.asm"]);
  });

  it("jump to the symbol that is clicked", () => {
    const onJump = vi.fn();
    const symbols = withClass(Breadcrumbs({ document: document("main.asm"), outline: HELLO, line: 12, onJump }), "symbol");
    click(symbols[1]);
    expect(onJump).toHaveBeenCalledWith(HELLO[3]);
  });
});

describe("title bar", () => {
  it("opens the command palette from the Command Center", () => {
    const [center] = withClass(CommandCenter({ label: "hello" }), "command-center");
    expect(center.props["aria-label"]).toBe("Search commands");
    expect(useWorkbench.getState().paletteOpen).toBe(false);
    click(center);
    expect(useWorkbench.getState().paletteOpen).toBe(true);
  });

  it("asks the window to minimize, maximize and close from its own buttons", () => {
    const minimize = vi.spyOn(api, "windowMinimize").mockResolvedValue();
    const maximize = vi.spyOn(api, "windowToggleMaximize").mockResolvedValue();
    const close = vi.spyOn(api, "windowClose").mockResolvedValue();
    const controls = withClass(WindowControls({ maximized: false }), "window-control");
    expect(controls.map((control) => control.props["aria-label"])).toEqual(["Minimize", "Maximize", "Close"]);

    click(controls[0]);
    expect([minimize, maximize, close].map((spy) => spy.mock.calls.length)).toEqual([1, 0, 0]);
    click(controls[1]);
    click(controls[2]);
    expect([minimize, maximize, close].map((spy) => spy.mock.calls.length)).toEqual([1, 1, 1]);
    expect(Object.keys(WINDOW_CONTROLS)).toEqual(["minimize", "maximize", "close"]);
  });

  it("lets the window close only when no document has unsaved changes", async () => {
    const destroy = vi.spyOn(api, "windowDestroy").mockResolvedValue();
    useWorkbench.setState({ dialog: null, documents: [document("main.asm")] });
    expect(actions.requestQuit()).toBe(true);
    expect(useWorkbench.getState().dialog).toBeNull();

    useWorkbench.setState({ documents: [document("main.asm"), document("macros.inc", { dirty: true })] });
    expect(actions.requestQuit()).toBe(false);
    expect(useWorkbench.getState().dialog).toEqual({ kind: "confirmQuit" });

    // The editor's text cannot be read here, so the save fails and the window must stay open.
    await actions.saveAllAndQuit();
    expect(destroy).not.toHaveBeenCalled();
    useWorkbench.setState({ documents: [document("main.asm")] });
    await actions.saveAllAndQuit();
    expect(destroy).toHaveBeenCalledTimes(1);
  });

  it("closes an open menu, and does nothing else, with a click outside it", () => {
    const onClose = vi.fn();
    const [backdrop] = withClass(MenuBackdrop({ onClose }), "menu-backdrop");
    click(backdrop);
    expect(onClose).toHaveBeenCalledTimes(1);
  });

  it("counts the window as covered while a backdrop is shown, so the maximize button's place is not live", () => {
    const [backdrop] = withClass(MenuBackdrop({ onClose: vi.fn() }), "menu-backdrop");
    const ref = backdrop.props.ref as (element: Element | null) => void;
    expect(ref).toBe(coversWindow);
    expect(windowCovered()).toBe(false);
    ref({} as Element);
    ref({} as Element);
    expect(windowCovered()).toBe(true);
    ref(null);
    expect(windowCovered()).toBe(true);
    ref(null);
    expect(windowCovered()).toBe(false);
  });

  it("offers to restore a maximized window, and shows the hover the shell reports", () => {
    const [, restore] = withClass(WindowControls({ maximized: true, maximizeHovered: true }), "window-control");
    expect(restore.props["aria-label"]).toBe("Restore Down");
    expect(restore.props.className).toContain(" hover");
  });
});

describe("status bar", () => {
  it("changes colour while a debug session is live", () => {
    expect(renderToStaticMarkup(<StatusBar />)).toContain('<footer class="status-bar">');
    expect(["idle", "running", "paused"].map((phase) => statusBarClass(phase as DebugPhase))).toEqual([
      "status-bar",
      "status-bar debugging",
      "status-bar debugging",
    ]);
    // A debug session that starts is what moves the phase.
    const started = applyDebugEvent(useWorkbench.getState(), { task: 1, event: { type: "started", projectRoot: "hello" } as DebugEvent });
    expect(statusBarClass(started.debugPhase)).toBe("status-bar debugging");
  });

  it("leaves a place for the status of the Run session", () => {
    expect(renderToStaticMarkup(<StatusBar />)).toContain('class="status-session"');
  });
});

describe("bottom panel", () => {
  it("has the tabs Problems, Build Log, Debug Console and Terminal", () => {
    const labels = (active: Parameters<typeof visibleTabs>[0], debugging: boolean) => visibleTabs(active, debugging).map((tab) => tab.label);
    expect(labels("problems", false)).toEqual(["panel.problems.title", "panel.build.title", "panel.console.title", "panel.terminal.title"]);
    expect(labels("terminal", true)).toHaveLength(TABS.length);
    expect(labels("debug", false)).toContain("panel.debug.title");
  });
});

describe("problems panel", () => {
  const problem = (changes: Partial<Diagnostic>): Diagnostic => ({
    severity: "error",
    code: "tasm.undefined-symbol",
    message: "Undefined symbol: COUNT",
    location: { path: "src/main.asm", line: 12, column: null, length: null },
    tool: "tasm",
    rawLine: "",
    arguments: [],
    ...changes,
  });
  const panel = (diagnostics: Diagnostic[]) =>
    renderToStaticMarkup(<ProblemsPanel diagnostics={diagnostics} onOpen={() => undefined} onShowInAcademicCenter={() => undefined} onOpenToolDoctor={() => undefined} />);

  it("lists what the build and the checks while typing reported, each with its file, line and code", () => {
    const lint = problem({ severity: "warning", code: "lint.cpu-baseline", message: "PUSHA needs an 80186", tool: "idearm-linter", arguments: ["PUSHA", "80186", "8086"] });
    const markup = panel([lint, problem({})]);
    expect(markup.match(/<tr class="clickable"/g)).toHaveLength(2);
    expect(markup).toContain("Undefined symbol: COUNT");
    expect(markup).toContain("src/main.asm</td><td>12</td>");
    expect(markup).toContain("lint.cpu-baseline");
    // Only a problem that names an instruction or a register offers its page of the Academic Center.
    expect(markup.match(/Show in Academic Center/g)).toHaveLength(2);
    expect(markup).not.toContain("Open Tool Doctor");
  });

  it("offers the Academic Center only for the instruction or the register a problem names", () => {
    const lint = (code: string, ...args: string[]) => problem({ code, tool: "idearm-linter", arguments: args });
    expect(knowledgeSubject(lint("lint.cpu-baseline-register32", "EAX", "8086"))).toBe("EAX");
    expect(knowledgeSubject(lint("lint.unknown-instruction-suggestion", "MOVE", "MOV"))).toBe("MOV");
    // A word no instruction has, a label, a path and the id of a tool are not entries.
    expect(knowledgeSubject(lint("lint.unknown-instruction", "MOVE"))).toBeUndefined();
    expect(knowledgeSubject(lint("lint.undefined-target", "fin"))).toBeUndefined();
    expect(knowledgeSubject(problem({ code: "build.source-not-found", arguments: ["src/main.asm"] }))).toBeUndefined();
    expect(knowledgeSubject(problem({ code: "toolchain.not-found", arguments: ["tasm"] }))).toBeUndefined();
  });

  it("sends a build that misses a tool to the Tool Doctor, in words and with a button", () => {
    const missing = problem({ code: "toolchain.not-found", message: "Register your own tasm installation before building.", location: null, arguments: ["tasm"] });
    const markup = panel([missing]);
    expect(markup).toContain("tasm is not registered. Choose Help &gt; Tool Doctor and use Add Tools Folder to register your own tasm installation.");
    expect(markup.match(/Open Tool Doctor/g)).toHaveLength(2);
    expect(markup).not.toContain("Show in Academic Center");
    // The build log closes with the same words.
    const outcome = { status: "failed" as const, configuration: "debug", artifacts: [], errors: [missing], warnings: 0 };
    expect(buildSummary("en", outcome)[0]).toContain("Choose Help > Tool Doctor and use Add Tools Folder");
    expect(buildSummary("es", outcome)[0]).toContain("Elige Ayuda > Doctor de herramientas y usa Agregar carpeta de herramientas");
    for (const code of ["toolchain.invalid-path", "toolchain.missing-tool"]) expect(needsToolDoctor(problem({ code })), code).toBe(true);
    expect(needsToolDoctor(problem({}))).toBe(false);
  });

  it("tells on hover the text the backend wrote when the bundle words it another way, and says when there is no problem", () => {
    const markup = panel([problem({ code: "explorer.entry.missing", message: "Entry not found: old.asm", arguments: ["old.asm"] })]);
    expect(markup).toContain('<td title="Original message (English): Entry not found: old.asm">old.asm no longer exists.</td>');
    expect(panel([problem({})])).not.toContain("<td title=");
    expect(panel([])).toContain("No problems");
  });
});

describe("a window with every area hidden", () => {
  it("says, in the language of the UI, which keys and which menu bring an area back", () => {
    const [hint] = withClass(NothingShown(), "workbench-hint");
    expect(hint.props.children).toBe(
      "Nothing is shown here. Press Ctrl+B to show the side bar or Ctrl+J to show the bottom panel, or use the View menu to bring back any area.",
    );
  });
});

describe("welcome page", () => {
  it("wraps its content in the block that scrolls from the logo down", () => {
    const markup = renderToStaticMarkup(<Welcome />);
    expect(markup).toMatch(/^<div class="welcome"><div class="welcome-content"><img class="welcome-logo"/);
  });
});

describe("deleting from the explorer", () => {
  const entry = { name: "lib", path: "src/lib", directory: true };
  const texts = (tree: ReactNode) =>
    elements(tree).flatMap((element) => [element.props.children, element.props["aria-label"]].flat().filter((child) => typeof child === "string"));

  it("offers the recycle bin when there is one", () => {
    const shown = texts(ConfirmDelete({ kind: "confirmDelete", entry, trash: true }));
    expect(shown).toContain("Are you sure you want to delete lib and its contents?");
    expect(shown).toContain("You can restore it from the Recycle Bin.");
    expect(shown).toContain("Move to Recycle Bin");
  });

  it("says that the entry is gone for good when there is none, or when it did not take the entry", () => {
    const permanent = texts(ConfirmDelete({ kind: "confirmDelete", entry, trash: false }));
    expect(permanent).toContain("Are you sure you want to permanently delete lib?");
    expect(permanent).toContain("This action is irreversible.");
    expect(permanent).toContain("Delete Permanently");
    const failed = texts(ConfirmDelete({ kind: "confirmDelete", entry, trash: false, trashFailed: true }));
    expect(failed).toContain("lib could not be moved to the Recycle Bin. Delete it permanently?");
  });

  it("deletes what was asked, permanently only without the recycle bin", () => {
    const remove = vi.spyOn(actions, "deleteEntry").mockResolvedValue();
    for (const trash of [true, false]) {
      const [confirm] = withClass(ConfirmDelete({ kind: "confirmDelete", entry, trash }), "accent");
      click(confirm);
      expect(remove).toHaveBeenLastCalledWith(entry, !trash);
    }
    remove.mockRestore();
  });
});

describe("tool doctor dialog", () => {
  const tool = { role: "tasm", toolId: "tasm", version: "4.1", hostKind: "DOS_REAL", path: "C:/TASM/BIN/TASM.EXE", ready: true };
  const render = (tools: ToolStatus[] | null, feedback?: string) =>
    renderToStaticMarkup(<DialogHost dialog={{ kind: "toolDoctor", tools, feedback }} />);

  it("lists each tool with its role, version, kind, state and path", () => {
    const dosbox = { ...tool, role: "dosbox", toolId: "dosbox-x", version: "unknown", hostKind: "WIN64", ready: false };

    const markup = render([dosbox, tool], "Tool scan completed.");

    expect(markup).toContain("<td>dosbox (dosbox-x)</td><td>Unknown</td><td>WIN64</td><td class=\"tool-unusable\">Files missing</td>");
    expect(markup).toContain("<td>tasm</td><td>4.1</td><td>DOS_REAL</td><td class=\"tool-ready\">Ready</td><td class=\"mono\">C:/TASM/BIN/TASM.EXE</td>");
    expect(markup).toContain("<p role=\"status\">Tool scan completed.</p>");
    expect(markup).not.toContain("disabled");
  });

  it("says that it is scanning, with its buttons off, and that nothing was found", () => {
    const scanning = render(null);
    expect(scanning).toContain("Scanning for tools...");
    expect(scanning.match(/disabled=""/g)).toHaveLength(2);
    expect(render([])).toContain("No external tools found.");
  });
});
