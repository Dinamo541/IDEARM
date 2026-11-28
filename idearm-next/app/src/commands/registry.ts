// The command registry: every action of the workbench is a command with a title, an optional menu and
// optional key bindings. Menus, the command palette and the keyboard all read this one list.
import type { MessageKey } from "../i18n";

export type MenuId = "file" | "edit" | "view" | "project" | "run" | "help";

export interface Command {
  id: string;
  title: MessageKey;
  menu?: MenuId;
  /** Commands of a menu with different groups are separated by a line. */
  group?: number;
  /**
   * Key bindings such as `Ctrl+Shift+P`. A chord is two strokes separated by a space: `Ctrl+K S`.
   * The first one is the one menus show.
   */
  keys?: string[];
  /** The editor handles these keys itself while it has focus; the workbench only displays them. */
  editorOwned?: boolean;
  run: () => void;
  /** What its keys do when that is more than the command itself, such as a key shared with another action. */
  runFromKeys?: () => void;
}

/** Runs a command the keyboard reached. Menus and the palette call `run`. */
export function runFromKeyboard(command: Command) {
  (command.runFromKeys ?? command.run)();
}

/** How long the first stroke of a chord waits for the second one. */
export const CHORD_TIMEOUT_MS = 2000;

const MODIFIER_KEYS = new Set(["Control", "Shift", "Alt", "Meta", "AltGraph"]);

export interface KeyStroke {
  key: string;
  code: string;
  ctrlKey: boolean;
  shiftKey: boolean;
  altKey: boolean;
  metaKey: boolean;
}

/**
 * The binding notation of a key press, or null for a bare modifier. Letters, digits and the backtick come
 * from the physical key, so a binding does not move with Shift or the keyboard layout.
 */
export function strokeOf(event: KeyStroke): string | null {
  if (MODIFIER_KEYS.has(event.key)) return null;
  const physical = event.code.match(/^(?:Key|Digit)(.)$/);
  const name = physical
    ? physical[1]
    : event.code === "Backquote"
      ? "`"
      : event.key.length === 1
        ? event.key.toUpperCase()
        : event.key;
  return [event.ctrlKey || event.metaKey ? "Ctrl+" : "", event.shiftKey ? "Shift+" : "", event.altKey ? "Alt+" : "", name].join("");
}

export type KeyMatch = { kind: "command"; command: Command } | { kind: "pending" } | { kind: "none" };

/** Resolves strokes to commands, remembering the first stroke of a chord until it times out. */
export function createKeyDispatcher(commands: readonly Command[], now: () => number = Date.now) {
  const bindings = commands
    .filter((command) => !command.editorOwned)
    .flatMap((command) => (command.keys ?? []).map((keys) => ({ keys, command })));
  let pending: { stroke: string; at: number } | null = null;

  return (stroke: string): KeyMatch => {
    const prefix = pending && now() - pending.at <= CHORD_TIMEOUT_MS ? pending.stroke : null;
    pending = null;
    if (prefix) {
      const chord = bindings.find((binding) => binding.keys === `${prefix} ${stroke}`);
      return chord ? { kind: "command", command: chord.command } : { kind: "none" };
    }
    const exact = bindings.find((binding) => binding.keys === stroke);
    if (exact) return { kind: "command", command: exact.command };
    if (bindings.some((binding) => binding.keys.startsWith(`${stroke} `))) {
      pending = { stroke, at: now() };
      return { kind: "pending" };
    }
    return { kind: "none" };
  };
}

/** Case-insensitive match of every word of the query, for the command palette. */
export function filterCommands<T extends { label: string }>(entries: readonly T[], query: string): T[] {
  const words = query.toLowerCase().split(/\s+/).filter(Boolean);
  return entries.filter((entry) => words.every((word) => entry.label.toLowerCase().includes(word)));
}
