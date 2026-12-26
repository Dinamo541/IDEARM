import { describe, expect, it } from "vitest";

import { tabTarget } from "./focusTrap";

// Hand checks N18 and N33: with a dialog open, the first Tab went to File and Run in the menu bar.
describe("Tab in a dialog", () => {
  it("comes into the dialog from the page behind it", () => {
    expect(tabTarget(3, -1, false)).toBe(0);
    expect(tabTarget(3, -1, true)).toBe(2);
  });

  it("goes round from the last control to the first, and back", () => {
    expect(tabTarget(3, 2, false)).toBe(0);
    expect(tabTarget(3, 0, true)).toBe(2);
  });

  it("is left to the browser between two controls of the dialog", () => {
    expect(tabTarget(3, 0, false)).toBeNull();
    expect(tabTarget(3, 1, false)).toBeNull();
    expect(tabTarget(3, 2, true)).toBeNull();
  });

  it("stays on the dialog itself when it has no control", () => {
    expect(tabTarget(0, -1, false)).toBe(-1);
  });
});
