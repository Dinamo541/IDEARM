import { beforeEach, describe, expect, it, vi } from "vitest";

// The editor's models load Monaco, which needs a browser.
vi.mock("../editor/models", () => ({ disposeModel: vi.fn(), documentText: vi.fn(() => null) }));

const { api } = await import("../contract/api");
const actions = await import("../state/actions");
const { defaultLayout, migratePersisted, useWorkbench } = await import("../state/store");
const chrome = await import("./chrome");
const { tooltipPlace, activityTarget, dragRegionProps, fitLayout, keepsNativeMenu, maximizeButtonBounds, maximizeButtonShown, toggleOutlineSection } = chrome;

describe("a tooltip", () => {
  const viewport = { width: 800, height: 600 };
  const size = { width: 100, height: 24 };

  it("goes under its control, centred on it", () => {
    expect(tooltipPlace({ left: 300, top: 100, width: 40, height: 20 }, size, viewport)).toEqual({ left: 270, top: 126 });
  });

  it("stays inside the window: pushed in from an edge, and over the control at the bottom", () => {
    expect(tooltipPlace({ left: 2, top: 100, width: 20, height: 20 }, size, viewport).left).toBe(4);
    expect(tooltipPlace({ left: 780, top: 100, width: 20, height: 20 }, size, viewport).left).toBe(696);
    expect(tooltipPlace({ left: 300, top: 570, width: 40, height: 22 }, size, viewport).top).toBe(540);
  });
});

describe("the place of the maximize button", () => {
  // The button of a 1264 px wide window: 46 px wide, 35 high, second from the right.
  const button = { left: 1172, top: 0, width: 46, height: 35 };

  it("is told in physical pixels at 100 %, 125 % and 150 %", () => {
    expect(maximizeButtonBounds(button, 1, true)).toEqual({ x: 1172, y: 0, width: 46, height: 35 });
    expect(maximizeButtonBounds(button, 1.25, true)).toEqual({ x: 1465, y: 0, width: 58, height: 44 });
    expect(maximizeButtonBounds(button, 1.5, true)).toEqual({ x: 1758, y: 0, width: 69, height: 53 });
  });

  it("rounds the edges, so a button at a fractional place keeps its right edge", () => {
    const bounds = maximizeButtonBounds({ left: 1011.2, top: 0, width: 46, height: 35 }, 1.25, true);
    expect(bounds.x + bounds.width).toBe(Math.round((1011.2 + 46) * 1.25));
  });

  it("has no area while the button is covered or not shown", () => {
    expect(maximizeButtonBounds(button, 1.5, false)).toEqual({ x: 0, y: 0, width: 0, height: 0 });
    const free = { fullScreen: false, paletteOpen: false, dialogOpen: false, menuOpen: false };
    expect(maximizeButtonShown(free)).toBe(true);
    for (const cover of ["fullScreen", "paletteOpen", "dialogOpen", "menuOpen"] as const) {
      expect(maximizeButtonShown({ ...free, [cover]: true }), cover).toBe(false);
    }
  });
});

describe("the context menu of the system", () => {
  it("is kept for text boxes, the editor and the terminal, and nowhere else", () => {
    const inside = (selectors: string[]) => ({ closest: (wanted: string) => (selectors.some((selector) => wanted.includes(selector)) ? {} : null) });
    for (const place of ["input", "textarea", ".monaco-editor", ".xterm"]) expect(keepsNativeMenu(inside([place])), place).toBe(true);
    expect(keepsNativeMenu(inside([".side-section-header"]))).toBe(false);
    expect(keepsNativeMenu(null)).toBe(false);
  });
});

describe("Ctrl+K", () => {
  const inside = (selector: string) => ({ closest: (wanted: string) => (wanted === selector ? {} : null) });

  it("belongs to the Academic Center while the focus is inside it, and starts a chord everywhere else", () => {
    expect(chrome.centerKeepsKey(inside(".academic-center"), "Ctrl+K")).toBe(true);
    expect(chrome.centerKeepsKey(inside(".monaco-editor"), "Ctrl+K")).toBe(false);
    expect(chrome.centerKeepsKey(inside(".academic-center"), "Ctrl+S")).toBe(false);
    expect(chrome.centerKeepsKey(null, "Ctrl+K")).toBe(false);
  });
});

describe("Esc in full screen", () => {
  const inside = (selectors: string[]) => ({ closest: (wanted: string) => (selectors.some((selector) => wanted.includes(selector)) ? {} : null) });

  it("is free to leave it from the editor and from the panels, not from a text box, a terminal or under a dialog", () => {
    expect(chrome.escapeIsFree(inside([".explorer"]), false)).toBe(true);
    expect(chrome.escapeIsFree(null, false)).toBe(true);
    // The editor types into a text box of its own.
    expect(chrome.escapeIsFree(inside(["textarea", ".monaco-editor"]), false)).toBe(true);
    for (const place of ["input", "textarea", "select", ".xterm"]) expect(chrome.escapeIsFree(inside([place]), false), place).toBe(false);
    expect(chrome.escapeIsFree(inside([".explorer"]), true)).toBe(false);
  });

  it("leaves full screen and never enters it", async () => {
    const toggle = vi.spyOn(api, "toggleFullScreen").mockResolvedValue(undefined);
    const fullScreen = vi.spyOn(api, "windowIsFullScreen").mockResolvedValue(false);
    actions.leaveFullScreen();
    await Promise.resolve();
    expect(toggle).not.toHaveBeenCalled();

    fullScreen.mockResolvedValue(true);
    actions.leaveFullScreen();
    await Promise.resolve();
    expect(toggle).toHaveBeenCalledTimes(1);
    vi.restoreAllMocks();
  });
});

describe("dragging the window", () => {
  it("uses one mechanism per system", () => {
    expect(dragRegionProps("Mozilla/5.0 (Windows NT 10.0; Win64; x64) Edg/141.0")).toEqual({});
    expect(dragRegionProps("Mozilla/5.0 (X11; Linux x86_64) AppleWebKit/605.1.15")).toEqual({ "data-tauri-drag-region": true });
  });
});

describe("fitting the panes into the window", () => {
  const all = { ...defaultLayout, debugBarVisible: true };

  it("gives each pane what it asks for in a roomy window", () => {
    expect(fitLayout(all, { width: 1600, height: 900 })).toEqual({ sideBarWidth: 300, debugBarWidth: 380, bottomHeight: 290 });
  });

  it("shrinks the panes before the editor loses its minimum", () => {
    const fitted = fitLayout(defaultLayout, { width: 560, height: 420 });
    expect(fitted).toEqual({ sideBarWidth: 261, debugBarWidth: null, bottomHeight: 221 });
    expect(560 - 59 - fitted.sideBarWidth!).toBeGreaterThanOrEqual(chrome.EDITOR_MIN_WIDTH);
  });

  it("holds at the minimum window size: the editor keeps 240 x 120", () => {
    const fitted = fitLayout(defaultLayout, { width: 500, height: 360 });
    expect(fitted).toEqual({ sideBarWidth: 201, debugBarWidth: null, bottomHeight: 161 });
    expect(360 - 67 - 6 - 6 - fitted.bottomHeight!).toBeGreaterThanOrEqual(chrome.EDITOR_MIN_HEIGHT);
  });

  it("leaves out a pane that cannot fit, the side bar before the debug side bar", () => {
    expect(fitLayout(all, { width: 640, height: 600 })).toMatchObject({ sideBarWidth: null, debugBarWidth: 335 });
    expect(fitLayout(all, { width: 500, height: 600 })).toMatchObject({ sideBarWidth: null, debugBarWidth: null });
    expect(fitLayout(all, { width: 900, height: 250 }).bottomHeight).toBeNull();
  });

  // Hand check D18: in a window that cannot hold both bars the edge of the side bar could not be dragged wider.
  it("takes the room from the debug side bar when the edge of the side bar is dragged wider", () => {
    const viewport = { width: 796, height: 600 };
    expect(fitLayout(all, viewport)).toMatchObject({ sideBarWidth: 170, debugBarWidth: 321 });
    // Before, the wanted width was kept and fitted away again: the bar stayed at 170.
    expect(fitLayout({ ...all, sideBarWidth: 250 }, viewport).sideBarWidth).toBe(170);
    const dragged = chrome.dragSideBar(all, viewport.width, 250);
    expect(dragged).toEqual({ sideBarWidth: 250, debugBarWidth: 241 });
    expect(fitLayout({ ...all, ...dragged }, viewport)).toMatchObject(dragged);
    // The debug side bar keeps its minimum, and a roomy window or a hidden bar changes nothing.
    expect(chrome.dragSideBar(all, viewport.width, 400)).toEqual({ sideBarWidth: 251, debugBarWidth: 240 });
    expect(chrome.dragSideBar(all, 1600, 400)).toEqual({ sideBarWidth: 400, debugBarWidth: 380 });
    expect(chrome.dragSideBar(defaultLayout, viewport.width, 400)).toEqual({ sideBarWidth: 400, debugBarWidth: 380 });
  });

  it("gives the room of a hidden activity bar and status bar to the panes", () => {
    const bare = { ...defaultLayout, activityBarVisible: false, statusBarVisible: false };
    expect(fitLayout(defaultLayout, { width: 560, height: 420 })).toEqual({ sideBarWidth: 261, debugBarWidth: null, bottomHeight: 221 });
    expect(fitLayout(bare, { width: 560, height: 420 })).toEqual({ sideBarWidth: 300, debugBarWidth: null, bottomHeight: 253 });
  });

  it("keeps a hidden pane hidden", () => {
    expect(fitLayout({ ...defaultLayout, sideBarVisible: false, bottomVisible: false }, { width: 1600, height: 900 })).toEqual({
      sideBarWidth: null,
      debugBarWidth: null,
      bottomHeight: null,
    });
  });
});

describe("the Outline section of the Explorer", () => {
  it("unfolds again on Show Outline after it was folded", () => {
    // "Show Outline" made the view `outline`; folding the section returns it to the Explorer…
    expect(toggleOutlineSection(true, "outline")).toEqual({ open: false, sideView: "explorer" });
    // …so the next "Show Outline" changes the view again, which is what unfolds the section.
    expect(toggleOutlineSection(false, "explorer")).toEqual({ open: true, sideView: "explorer" });
  });

  it("lets one click on the lit Explorer icon hide the side bar while the outline view is on", () => {
    expect(activityTarget(["explorer", "outline"], "outline", "explorer")).toBe("outline");
    expect(activityTarget(["explorer", "outline"], "academic", "explorer")).toBe("explorer");
    useWorkbench.getState().setLayout({ sideBarVisible: true, sideView: "outline" });
    actions.toggleSideView(activityTarget(["explorer", "outline"], "outline", "explorer"));
    expect(useWorkbench.getState().layout.sideBarVisible).toBe(false);
  });
});

describe("the saved theme", () => {
  it("keeps the look of whoever saved `dark` when it meant Midnight", () => {
    expect(migratePersisted({ theme: "dark", locale: "es" }, 1)).toEqual({ theme: "midnight", locale: "es" });
    expect(migratePersisted({ theme: "light" }, 1)).toEqual({ theme: "light" });
  });

  it("leaves what the current version saved as it is", () => {
    expect(migratePersisted({ theme: "dark" }, 2)).toEqual({ theme: "dark" });
  });

  it("is named in the status bar when the theme command changes it", () => {
    useWorkbench.setState({ theme: "dark", locale: "es" });
    actions.toggleTheme();
    expect(useWorkbench.getState()).toMatchObject({ theme: "light", status: { key: "status.theme", args: ["Claro"] } });
    actions.toggleTheme();
    actions.toggleTheme();
    expect(useWorkbench.getState().theme).toBe("dark");
    useWorkbench.setState({ locale: "en" });
  });
});

describe("recent items", () => {
  beforeEach(() => useWorkbench.setState({ documents: [], activeKey: null, recentItems: [] }));

  it("remember a file the user opens, and not a new document that has no file", async () => {
    const remember = vi.spyOn(api, "rememberOpenedFile");
    await actions.openFile("C:\\projects\\hello", "src/main.asm");
    expect(remember).toHaveBeenCalledWith("C:\\projects\\hello", "src/main.asm");
    await vi.waitFor(() => expect(useWorkbench.getState().recentItems.map((item) => item.name)).toEqual(["main.asm"]));

    remember.mockClear();
    actions.newFile();
    const untitled = useWorkbench.getState().documents.find((document) => document.untitled)!;
    await actions.openFile(untitled.projectRoot, untitled.path);
    expect(remember).not.toHaveBeenCalled();
  });
});
