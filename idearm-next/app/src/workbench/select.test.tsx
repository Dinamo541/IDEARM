import { renderToStaticMarkup } from "react-dom/server";
import { describe, expect, it } from "vitest";

import { Select, movedOption, typedOption } from "./Select";

describe("the app's own list of choices", () => {
  const markup = renderToStaticMarkup(
    <Select value="nasm" options={[["tasm", "TASM"], ["nasm", "NASM"]]} onChange={() => undefined} labelledBy="toolchain-label" />,
  );

  it("is a combobox that names itself by its label and its value, with a list box of options beside it", () => {
    expect(markup).toMatch(/<button type="button" class="select" role="combobox" aria-haspopup="listbox" aria-expanded="false"/);
    expect(markup).toMatch(/aria-labelledby="toolchain-label [^"]+-value"/);
    expect(markup).toMatch(/<span id="[^"]+-value">NASM<\/span>/);
    // The system's list is gone, and the closed list is out of sight and out of the accessibility tree.
    expect(markup).not.toContain("<select");
    expect(markup).toMatch(/<ul id="[^"]+-list" class="select-list" role="listbox" aria-labelledby="toolchain-label" hidden=""/);
    expect(markup.match(/role="option"/g)).toHaveLength(2);
    expect(markup).toMatch(/role="option" aria-selected="true"[^>]*>NASM</);
    expect(markup).toMatch(/role="option" aria-selected="false"[^>]*>TASM</);
  });

  it("moves with the arrows, Home and End, and stops at both ends", () => {
    expect(movedOption("ArrowDown", 0, 3)).toBe(1);
    expect(movedOption("ArrowDown", 2, 3)).toBe(2);
    expect(movedOption("ArrowUp", 0, 3)).toBe(0);
    expect(movedOption("Home", 2, 3)).toBe(0);
    expect(movedOption("End", 0, 3)).toBe(2);
    expect(movedOption("a", 0, 3)).toBeNull();
    expect(movedOption("ArrowDown", 0, 0)).toBeNull();
  });

  it("finds an option by the letters typed, and the same letter again walks the ones that start with it", () => {
    const texts = ["TASM", "Turbo Debugger", "NASM", "GDB"];
    expect(typedOption(texts, "n", 0)).toBe(2);
    expect(typedOption(texts, "t", 0)).toBe(1);
    expect(typedOption(texts, "tt", 1)).toBe(0);
    expect(typedOption(texts, "tu", 0)).toBe(1);
    expect(typedOption(texts, "x", 0)).toBeNull();
    expect(typedOption(texts, "", 0)).toBeNull();
  });
});
