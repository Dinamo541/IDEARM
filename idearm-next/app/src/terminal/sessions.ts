// The terminals of the bottom panel: one tab per shell session. A tab owns a screen; what is typed on the
// screen goes to the shell's pseudo-terminal as it is, and what the shell writes goes to the screen as it
// arrives. Nothing here needs a DOM, so the tests drive it with the mock backend and a screen without one.
import { create } from "zustand";

import { api, events } from "../contract/api";
import type { CommandError } from "../contract/generated/CommandError";
import type { TerminalEvent } from "../contract/generated/TerminalEvent";
import type { TerminalId } from "../contract/generated/TerminalId";
import type { TerminalMessage } from "../contract/generated/TerminalMessage";
import { translateCode } from "../i18n";
import { useWorkbench } from "../state/store";
import type { Screen } from "./screen";

export interface TerminalTab {
  /** Identifies the tab in the panel; the number shown beside the shell's name. */
  key: number;
  /** The backend's session; null until the shell started. */
  id: TerminalId | null;
  /** The shell's name, such as `powershell`; empty until the shell started. */
  shell: string;
  /** A shell that ended on its own with an error keeps its tab, so what it wrote can be read. */
  phase: "starting" | "running" | "exited";
  exitCode: number | null;
}

interface TerminalsState {
  tabs: TerminalTab[];
  activeKey: number | null;
}

export const useTerminals = create<TerminalsState>(() => ({ tabs: [], activeKey: null }));

const get = useTerminals.getState;
const set = useTerminals.setState;

let createScreen: (() => Screen) | null = null;
let nextKey = 1;
/** The one subscription to the shells' events, which every terminal shares. */
let listening: Promise<unknown> | null = null;
/** How many shells are starting: only then can an event be of a session whose number is not known yet. */
let starting = 0;
/** The terminal should take the keyboard the next time it is shown. */
let focusWanted = false;
const screens = new Map<number, Screen>();
const launched = new Set<number>();
/** The folder each shell was started in; null is the user's home. */
const roots = new Map<number, string | null>();
const keyOfId = new Map<TerminalId, number>();
/** What a shell reported before the window learned its number: `terminal_start` answers after them. */
const unclaimed = new Map<TerminalId, TerminalEvent[]>();

/** Chooses what draws a terminal: xterm.js in the application, a stand-in in tests. */
export function setScreenFactory(factory: () => Screen) {
  createScreen = factory;
}

const workspaceRoot = (state: ReturnType<typeof useWorkbench.getState>) => (state.project ?? state.folder)?.root ?? null;

const tabOf = (key: number) => get().tabs.find((tab) => tab.key === key);

function update(key: number, change: Partial<TerminalTab>) {
  set((state) => ({ tabs: state.tabs.map((tab) => (tab.key === key ? { ...tab, ...change } : tab)) }));
}

function reportFailure(error: unknown) {
  let text = String(error);
  if (typeof error === "object" && error !== null && "message" in error) {
    const { code, message, arguments: args } = error as Partial<CommandError>;
    text = code ? translateCode(useWorkbench.getState().locale, code, args ?? [], String(message)) : String(message);
  }
  useWorkbench.setState({ status: { key: "status.task.failed", args: [text] } });
}

function remove(key: number) {
  const { tabs, activeKey } = get();
  const index = tabs.findIndex((tab) => tab.key === key);
  if (index < 0) return;
  const id = tabs[index].id;
  if (id !== null) keyOfId.delete(id);
  const left = tabs.filter((tab) => tab.key !== key);
  // The neighbour takes the place of a closed tab that was in front.
  const neighbour = left[Math.min(index, left.length - 1)]?.key ?? null;
  set({ tabs: left, activeKey: activeKey === key ? neighbour : activeKey });
  screens.get(key)?.dispose();
  screens.delete(key);
  launched.delete(key);
  roots.delete(key);
}

function apply(key: number, event: TerminalEvent) {
  if (event.type === "started") update(key, { shell: event.shell, phase: "running" });
  else if (event.type === "output") screens.get(key)?.write(event.text);
  // A shell that was closed, or that ended well (`exit`), takes its tab with it, as in VS Code.
  else if (event.exitCode === null || event.exitCode === 0) remove(key);
  else update(key, { phase: "exited", exitCode: event.exitCode });
}

function receive({ terminal, event }: TerminalMessage) {
  const key = keyOfId.get(terminal);
  if (key !== undefined) apply(key, event);
  // The end is kept too: a shell may die before `terminal_start` answers, and its tab must learn it.
  else if (starting > 0) unclaimed.set(terminal, [...(unclaimed.get(terminal) ?? []), event]);
}

/** Starts the shell of a tab in the project folder, with the size its screen has now. */
async function launch(key: number) {
  const screen = screens.get(key);
  if (!screen) return;
  starting++;
  try {
    // A subscription that failed is tried again by the next terminal.
    listening ??= events.onTerminal(receive).catch((error: unknown) => {
      listening = null;
      throw error;
    });
    await listening;
    const started = screen.size();
    const root = workspaceRoot(useWorkbench.getState());
    roots.set(key, root);
    const id = await api.terminalStart(root, started.columns, started.rows);
    if (!tabOf(key)) {
      // The tab was closed while its shell was starting.
      unclaimed.delete(id);
      await api.terminalClose(id);
      return;
    }
    keyOfId.set(id, key);
    update(key, { id });
    const early = unclaimed.get(id) ?? [];
    unclaimed.delete(id);
    early.forEach((event) => apply(key, event));
    const now = screen.size();
    if (tabOf(key) && (now.columns !== started.columns || now.rows !== started.rows)) {
      await api.terminalResize(id, now.columns, now.rows);
    }
  } catch (error) {
    remove(key);
    reportFailure(error);
  } finally {
    // Every shell that was starting has its number now, so nobody is left to claim what remains.
    if (--starting === 0) unclaimed.clear();
  }
}

/**
 * Adds a terminal tab and brings it to the front. Its shell starts when the panel first shows it. The
 * terminal takes the keyboard unless `focus` is false.
 */
export function openTerminal(focus = true): number {
  if (!createScreen) throw new Error("No screen factory: call setScreenFactory first.");
  const key = nextKey++;
  const screen = createScreen();
  screens.set(key, screen);
  // The keys go to the shell as typed. A shell that just ended has nobody to type to.
  screen.onData((text) => {
    const tab = tabOf(key);
    if (tab?.id != null && tab.phase === "running") void api.terminalWrite(tab.id, text).catch(() => undefined);
  });
  screen.onResize((columns, rows) => {
    const tab = tabOf(key);
    if (tab?.id != null && tab.phase === "running") void api.terminalResize(tab.id, columns, rows).catch(() => undefined);
  });
  set((state) => ({
    tabs: [...state.tabs, { key, id: null, shell: "", phase: "starting", exitCode: null }],
    activeKey: key,
  }));
  focusWanted ||= focus;
  return key;
}

/**
 * Shows the terminal inside the host until the returned function is called. The first time, its shell
 * starts, so the pseudo-terminal is created with the size the screen really has.
 */
export function mountTerminal(key: number, host: HTMLElement): () => void {
  const screen = screens.get(key);
  if (!screen) return () => undefined;
  const unmount = screen.mount(host);
  if (!launched.has(key)) {
    launched.add(key);
    void launch(key);
  }
  if (focusWanted) {
    focusWanted = false;
    screen.focus();
  }
  return () => {
    // Taken down with the keyboard, it gets the keyboard back when it is shown again: React mounts a
    // panel twice in development, and the second mount would otherwise leave the keyboard nowhere.
    focusWanted ||= screen.hasFocus();
    unmount();
  };
}

export function selectTerminal(key: number) {
  if (!tabOf(key)) return;
  if (key === get().activeKey) {
    // It is already shown, so nothing will mount it again to hand it the keyboard.
    screens.get(key)?.focus();
    return;
  }
  focusWanted = true;
  set({ activeKey: key });
}

/** Closes the tab and ends its shell with everything it started. */
export function closeTerminal(key: number) {
  const tab = tabOf(key);
  if (!tab) return;
  if (tab.id !== null && tab.phase === "running") void api.terminalClose(tab.id).catch(() => undefined);
  remove(key);
}

/**
 * Ctrl+`: brings the terminal to the front and gives it the keyboard; pressed while the terminal has the
 * keyboard, it hides the panel again.
 */
export function toggleTerminalPanel(focusEditor: () => void) {
  const { layout, setLayout } = useWorkbench.getState();
  const active = get().activeKey;
  const shown = layout.bottomVisible && layout.bottomTab === "terminal";
  if (shown && active !== null && screens.get(active)?.hasFocus()) {
    setLayout({ bottomVisible: false });
    focusEditor();
    return;
  }
  if (shown && active !== null) screens.get(active)?.focus();
  // The panel opens a terminal only when it first appears; with its last one closed, this does.
  else if (shown) openTerminal();
  else focusWanted = true;
  setLayout({ bottomVisible: true, bottomTab: "terminal" });
}

/**
 * Another project or folder was opened: the shells that were started in the one before are closed, as when
 * VS Code opens another folder, and a new terminal takes their place. It starts in the new folder.
 */
useWorkbench.subscribe((state, before) => {
  const root = workspaceRoot(state);
  if (root === workspaceRoot(before)) return;
  const elsewhere = get().tabs.filter((tab) => roots.has(tab.key) && roots.get(tab.key) !== root);
  elsewhere.forEach((tab) => closeTerminal(tab.key));
  if (elsewhere.length > 0 && get().tabs.length === 0) openTerminal(false);
});

/** Closes every terminal; for tests. */
export function resetTerminals() {
  [...get().tabs].forEach((tab) => closeTerminal(tab.key));
  focusWanted = false;
}
