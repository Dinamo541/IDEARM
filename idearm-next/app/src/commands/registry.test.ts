import { describe, expect, it } from "vitest";

import { CHORD_TIMEOUT_MS, createKeyDispatcher, filterCommands, strokeOf, type Command } from "./registry";

type Modifiers = Partial<Record<"ctrlKey" | "shiftKey" | "altKey" | "metaKey", boolean>>;

const press = (key: string, code: string, modifiers: Modifiers = {}) =>
  strokeOf({ key, code, ctrlKey: false, shiftKey: false, altKey: false, metaKey: false, ...modifiers });

describe("strokeOf", () => {
  it("names letters by their physical key, whatever Shift does to the character", () => {
    expect(press("P", "KeyP", { ctrlKey: true, shiftKey: true })).toBe("Ctrl+Shift+P");
    expect(press("s", "KeyS", { ctrlKey: true })).toBe("Ctrl+S");
    // The editor takes this stroke as redo (hand check W10).
    expect(press("Z", "KeyZ", { ctrlKey: true, shiftKey: true })).toBe("Ctrl+Shift+Z");
  });

  it("names function keys, digits and the backtick", () => {
    expect(press("F5", "F5", { shiftKey: true })).toBe("Shift+F5");
    expect(press("1", "Digit1", { ctrlKey: true })).toBe("Ctrl+1");
    expect(press("Dead", "Backquote", { ctrlKey: true })).toBe("Ctrl+`");
    // The Spanish layout: its º key is the physical backtick, and Ñ is where VS Code puts the terminal there.
    expect(press("º", "Backquote", { ctrlKey: true })).toBe("Ctrl+`");
    expect(press("ñ", "Semicolon", { ctrlKey: true })).toBe("Ctrl+Ñ");
    expect(press("z", "KeyZ", { altKey: true })).toBe("Alt+Z");
  });

  it("ignores a bare modifier", () => {
    expect(press("Control", "ControlLeft", { ctrlKey: true })).toBeNull();
  });
});

const command = (id: string, keys: string[], editorOwned = false): Command => ({
  id,
  title: "menu.file.save",
  keys,
  editorOwned,
  run: () => undefined,
});
const commands = [
  command("save", ["Ctrl+S"]),
  command("saveAll", ["Ctrl+K S"]),
  command("openProject", ["Ctrl+K Ctrl+O"]),
  command("find", ["Ctrl+F"], true),
];
const idOf = (match: ReturnType<ReturnType<typeof createKeyDispatcher>>) =>
  match.kind === "command" ? match.command.id : match.kind;

describe("key dispatcher", () => {
  it("runs a single-stroke binding", () => {
    expect(idOf(createKeyDispatcher(commands)("Ctrl+S"))).toBe("save");
  });

  it("waits for the second stroke of a chord", () => {
    const dispatch = createKeyDispatcher(commands);
    expect(idOf(dispatch("Ctrl+K"))).toBe("pending");
    expect(idOf(dispatch("S"))).toBe("saveAll");
    expect(idOf(dispatch("Ctrl+K"))).toBe("pending");
    expect(idOf(dispatch("Ctrl+O"))).toBe("openProject");
  });

  it("drops a chord that is not completed with a bound key", () => {
    const dispatch = createKeyDispatcher(commands);
    dispatch("Ctrl+K");
    expect(idOf(dispatch("Ctrl+S"))).toBe("none");
    expect(idOf(dispatch("Ctrl+S"))).toBe("save");
  });

  it("forgets the first stroke after the timeout", () => {
    let now = 0;
    const dispatch = createKeyDispatcher(commands, () => now);
    dispatch("Ctrl+K");
    now = CHORD_TIMEOUT_MS + 1;
    expect(idOf(dispatch("S"))).toBe("none");
  });

  it("leaves the editor's own keys to the editor", () => {
    expect(idOf(createKeyDispatcher(commands)("Ctrl+F"))).toBe("none");
  });
});

describe("filterCommands", () => {
  const entries = [{ label: "Build Project" }, { label: "Clean Project" }, { label: "Toggle Breakpoint" }];

  it("matches every word, in any order and case", () => {
    expect(filterCommands(entries, "proj BUILD")).toEqual([{ label: "Build Project" }]);
    expect(filterCommands(entries, "")).toHaveLength(3);
    expect(filterCommands(entries, "xyz")).toEqual([]);
  });
});
