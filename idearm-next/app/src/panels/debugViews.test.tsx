import { renderToStaticMarkup } from "react-dom/server";
import { describe, expect, it } from "vitest";

import type { RegisterState } from "../contract/generated/RegisterState";
import { applyDebugEvent, initialSession, type SessionState } from "../state/session";
import { RegistersView } from "./DebugViews";
import { registerChanges } from "./debugFormat";

const zero: RegisterState = {
  ax: 0, bx: 0, cx: 0, dx: 0, si: 0, di: 0, bp: 0, sp: 0x100, ip: 0, cs: 0x1010, ds: 0x1000, es: 0x1000, ss: 0x1014,
  flags: 0x0202,
  extended: [],
};

const paused = (state: SessionState, registers: RegisterState) =>
  applyDebugEvent(state, { task: 1, event: { type: "paused", file: "src/main.asm", line: 1, registers } });

/** The names of the rows and flags the view highlights. */
function highlighted(state: SessionState): string[] {
  const html = renderToStaticMarkup(<RegistersView registers={state.registers} changes={state.registerChanges} />);
  const rows = [...html.matchAll(/<tr class="register-changed"><td class="register-name">(\w+)</g)].map((found) => found[1]);
  const flags = [...html.matchAll(/<span class="flag[^"]* register-changed">(\w+) /g)].map((found) => found[1]);
  return [...rows, ...flags];
}

describe("the registers a stop changed", () => {
  it("are highlighted until a stop that leaves them as they were", () => {
    let state = applyDebugEvent(initialSession, { task: 1, event: { type: "started", projectRoot: "/hello", debugger: "emu8086" } });
    // The first stop has nothing before it to differ from.
    state = paused(state, zero);
    expect(highlighted(state)).toEqual([]);

    // mov ax, 1012h
    state = paused(state, { ...zero, ax: 0x1012, ip: 3 });
    expect(highlighted(state)).toEqual(["AX", "IP"]);

    // mov ds, ax: AX keeps its value and loses the highlight.
    state = paused(state, { ...zero, ax: 0x1012, ds: 0x1012, ip: 5 });
    expect(highlighted(state)).toEqual(["IP", "DS"]);

    // mov dx, 0 writes the value DX already had: only IP moves.
    state = paused(state, { ...zero, ax: 0x1012, ds: 0x1012, ip: 8 });
    expect(highlighted(state)).toEqual(["IP"]);

    // A run between two stops does not forget the stop before it.
    state = applyDebugEvent(state, { task: 1, event: { type: "resumed" } });
    state = paused(state, { ...zero, ax: 0x1012, ds: 0x1012, ip: 8, flags: 0x0243 });
    expect(highlighted(state)).toEqual(["ZF", "CF"]);

    // A new session starts with nothing highlighted.
    state = applyDebugEvent(state, { task: 1, event: { type: "stopped" } });
    expect(state.registerChanges).toEqual({ registers: [], flags: [] });
    state = applyDebugEvent(state, { task: 2, event: { type: "started", projectRoot: "/hello", debugger: "emu8086" } });
    expect(highlighted(paused(state, { ...zero, ax: 7 }))).toEqual([]);
  });

  it("include the wide registers of a 32/64-bit program, compared by name", () => {
    const wide = (rax: string, rip: string): RegisterState => ({
      ...zero,
      extended: [
        { name: "RAX", value: rax },
        { name: "RIP", value: rip },
      ],
    });
    expect(registerChanges(wide("0", "401000"), wide("0", "401005"))).toEqual({ registers: ["RIP"], flags: [] });
  });
});
