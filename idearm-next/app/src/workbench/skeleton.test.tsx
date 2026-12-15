// The start of the app: the frame index.html shows before any script of the app has run, and the
// placeholders the workbench shows until the last session is back.
import { renderToStaticMarkup } from "react-dom/server";
import { describe, expect, it } from "vitest";

import { EditorSkeleton, ExplorerSkeleton } from "./Skeleton";

import page from "../../index.html?raw";
import shownScript from "../../public/startup-shown.js?raw";
import themeScript from "../../public/startup-theme.js?raw";
// @ts-expect-error type error without @types/node package
import { readFileSync } from "node:fs";

// The test runner hands style sheets over empty, so this one is read from disk.
const styles = String(readFileSync(new URL("../styles/skeleton.css", import.meta.url), "utf8"));

describe("the first thing the window shows", () => {
  it("is a frame with a placeholder for every part of the workbench, inside the root React draws over", () => {
    const root = page.slice(page.indexOf('<div id="root">'), page.indexOf('<script src="/startup-shown.js">'));
    for (const part of ["title", "rail", "explorer", "editor", "panel", "status"]) {
      expect(root, part).toContain(`skeleton-${part}`);
      expect(styles, part).toContain(`.skeleton-${part}`);
    }
    expect(root).toContain('class="skeleton" aria-hidden="true"');
  });

  it("gets its colours and its theme before the app's script, and tells the shell once it is in the page", () => {
    const order = ["/src/styles/tokens.css", "/src/styles/skeleton.css", "/startup-theme.js", 'id="root"', "/startup-shown.js", "/src/main.tsx"];
    const places = order.map((piece) => page.indexOf(piece));
    expect(places.every((place) => place >= 0)).toBe(true);
    expect([...places].sort((a, b) => a - b)).toEqual(places);
    // Only the bundle is a module: the two small scripts must not wait for it.
    expect(page.match(/type="module"/g)).toHaveLength(1);
    expect(themeScript).toContain('localStorage.getItem("idearm.workbench")');
    expect(shownScript).toContain('"startup_painted"');
  });

  it("uses only colours of the theme, so it never flashes another one", () => {
    expect(styles).not.toMatch(/#[0-9a-f]{3,8}\b|rgb\(/i);
    expect(styles).toContain("prefers-reduced-motion");
  });

  it("shows rows in the Explorer and lines in the editor while the session comes back, hidden from a screen reader", () => {
    expect(renderToStaticMarkup(<ExplorerSkeleton />)).toMatch(/^<div class="skeleton-rows" aria-hidden="true">(<i><\/i>){7}<\/div>$/);
    expect(renderToStaticMarkup(<EditorSkeleton />)).toMatch(/^<div class="skeleton-rows lines" aria-hidden="true">(<i><\/i>){8}<\/div>$/);
  });
});
