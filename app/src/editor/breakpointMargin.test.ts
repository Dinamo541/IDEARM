import { describe, expect, it } from "vitest";

import { ghostBreakpointLine } from "./breakpointMargin";

describe("the ghost breakpoint of the margin", () => {
  it("shows on the line under the pointer when that line has no breakpoint", () => {
    expect(ghostBreakpointLine(4, 10, [2], [7])).toBe(4);
  });

  it("does not show on a line with an enabled breakpoint", () => {
    expect(ghostBreakpointLine(2, 10, [2], [7])).toBeNull();
  });

  it("does not show on a line with a disabled breakpoint", () => {
    expect(ghostBreakpointLine(7, 10, [2], [7])).toBeNull();
  });

  it("follows the pointer from one line to the next", () => {
    const lines = [1, 2, 3].map((pointerLine) => ghostBreakpointLine(pointerLine, 10, [2], []));
    expect(lines).toEqual([1, null, 3]);
  });

  it("goes away when the pointer leaves the margin", () => {
    expect(ghostBreakpointLine(null, 10, [2], [7])).toBeNull();
  });

  it("gives way to the real mark once its line gets a breakpoint", () => {
    expect(ghostBreakpointLine(4, 10, [], [])).toBe(4);
    expect(ghostBreakpointLine(4, 10, [4], [])).toBeNull();
  });

  it("does not show on a line the document does not have", () => {
    expect(ghostBreakpointLine(11, 10, [], [])).toBeNull();
  });
});
