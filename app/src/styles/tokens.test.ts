// The theme files as text: every theme defines every colour token, the workbench uses only tokens, and the
// welcome page keeps the layout that lets a short window scroll it.
import { describe, expect, it } from "vitest";

// @ts-expect-error type error without @types/node package
import { readFileSync } from "node:fs";

import { THEMES } from "../editor/themes";

// The test runner hands style sheets over empty, so they are read from disk.
const read = (name: string): string =>
  String(readFileSync(new URL(name, import.meta.url), "utf8")).replace(/\/\*[\s\S]*?\*\//g, "");
const tokens = read("./tokens.css");
const workbench = read("./workbench.css");
const editor = read("../editor/editor.css");

/** The body of the first rule whose selector list contains the selector. */
function rule(css: string, selector: string): string {
  const found = [...css.matchAll(/([^{}]+)\{([^{}]*)\}/g)].find((match) => match[1].split(",").some((part) => part.trim() === selector));
  if (!found) throw new Error(`no rule for ${selector}`);
  return found[2];
}

const names = (body: string) => [...body.matchAll(/(--[\w-]+)\s*:/g)].map((match) => match[1]).sort();

describe("themes", () => {
  it("define the same colour tokens in dark, light and Midnight", () => {
    const dark = names(rule(tokens, ':root[data-theme="dark"]'));
    expect(dark.length).toBeGreaterThan(50);
    expect(THEMES).toEqual(["dark", "light", "midnight"]);
    for (const theme of THEMES) expect(names(rule(tokens, `:root[data-theme="${theme}"]`)), theme).toEqual(dark);
  });

  it("define every token the styles use", () => {
    const defined = new Set([...names(rule(tokens, ":root")), ...names(rule(tokens, ':root[data-theme="dark"]'))]);
    for (const css of [workbench, editor]) {
      for (const [, used] of css.matchAll(/var\((--[\w-]+)/g)) expect(defined.has(used), used).toBe(true);
    }
  });

  it("keep every colour of the workbench in a token", () => {
    for (const css of [workbench, editor]) {
      expect(css.match(/#[0-9a-f]{3,8}\b|\brgba?\(|\bhsla?\(/gi) ?? []).toEqual([]);
    }
  });
});

describe("sizes", () => {
  it("are the ones measured from VS Code at 100 % scaling (ADR-021)", () => {
    const sizes = rule(tokens, ":root");
    const size = (name: string) => sizes.match(new RegExp(`--size-${name}:\\s*(\\d+)px`))?.[1];
    expect(["title-bar", "tab", "breadcrumbs", "tree-row", "panel-header", "window-button"].map(size)).toEqual(["35", "32", "22", "22", "32", "46"]);
    expect(sizes).toContain('--font-ui: "Segoe UI", system-ui');
  });
});

describe("welcome page in a short window", () => {
  it("scrolls from its logo down instead of losing its top", () => {
    const page = rule(workbench, ".welcome");
    expect(page).toMatch(/overflow:\s*auto/);
    // Centring a taller flex item in its container cuts its top off; an auto margin does not.
    expect(page).not.toMatch(/justify-content|align-items/);
    expect(rule(workbench, ".welcome-content")).toMatch(/margin:\s*auto/);
    expect(workbench).toMatch(/@container editor \(max-height: \d+px\)\s*\{\s*\.welcome-logo/);
  });
});

describe("status bar", () => {
  it("takes the debugging colours while a debug session is live", () => {
    const debugging = rule(workbench, ".status-bar.debugging");
    expect(debugging).toContain("var(--status-debug)");
    expect(debugging).toContain("var(--status-debug-fg)");
  });
});

describe("title bar", () => {
  it("drags the window, except from its buttons", () => {
    expect(rule(workbench, ".title-bar")).toMatch(/app-region:\s*drag/);
    expect(rule(workbench, ".title-bar button")).toMatch(/app-region:\s*no-drag/);
    // What opens over the bar must not drag the window either.
    for (const selector of [".menu-popup", ".overlay", ".palette", ".dialog"]) {
      expect(rule(workbench, selector), selector).toMatch(/app-region:\s*no-drag/);
    }
  });

  it("shows the focus on a button filled with the accent, where the focus border would not show", () => {
    for (const theme of THEMES) {
      const colours = rule(tokens, `:root[data-theme="${theme}"]`);
      const value = (name: string) => colours.match(new RegExp(`${name}:\\s*([^;]+);`))?.[1];
      expect(value("--focus-border"), theme).toBe(value("--accent-emphasis"));
    }
    for (const selector of [".button.accent:focus-visible", ".segmented button.active:focus-visible"]) {
      expect(rule(workbench, selector), selector).toMatch(/outline-offset:\s*2px/);
    }
  });

  it("dims while the window is not focused", () => {
    expect(rule(workbench, ".workbench.unfocused .title-bar")).toContain("var(--title-bar-inactive-fg)");
  });
});
