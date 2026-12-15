import { renderToStaticMarkup } from "react-dom/server";
import { describe, expect, it } from "vitest";

import type { RegisterState } from "../contract/generated/RegisterState";
import { applyDebugEvent, initialSession, type SessionState } from "../state/session";
import { RegistersView } from "./DebugViews";
import { parseMemoryAddress, addressOfView, binary16, decimalOfHex, drivenElsewhere, firstMemoryAddress, registerChanges, sessionCan } from "./debugFormat";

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
  const flags = [...html.matchAll(/<span title="[^"]*" class="flag[^"]* register-changed">(\w+) /g)].map((found) => found[1]);
  return [...rows, ...flags];
}

describe("the registers view", () => {
  const wide: RegisterState = { ...zero, extended: [{ name: "RAX", value: "FFFFFFFFFFFFFFFF" }, { name: "RSP", value: "7FFE0" }] };

  it("shows a 16-bit register in hex, decimal and binary", () => {
    const html = renderToStaticMarkup(<RegistersView registers={{ ...zero, ax: 0x1012 }} />);
    expect(html).toContain("<td class=\"register-name\">AX</td><td>1012</td><td>4114</td><td>0001 0000 0001 0010</td>");
    expect(binary16(0xffff)).toBe("1111 1111 1111 1111");
  });

  it("shows a wide register in hex and decimal, however large", () => {
    const html = renderToStaticMarkup(<RegistersView registers={wide} />);
    expect(html).toContain("<td class=\"register-name\">RAX</td><td>FFFFFFFFFFFFFFFF</td><td colSpan=\"2\">18446744073709551615</td>");
    expect(decimalOfHex("not hex")).toBe("not hex");
  });

  // Hand check D19: a 64-bit program listed AX, SP and IP, the low words, above its own registers.
  it("lists the registers of a wide program instead of the 16-bit ones", () => {
    const html = renderToStaticMarkup(<RegistersView registers={{ ...wide, ax: 0xffff, sp: 0xffe0 }} />);
    const names = [...html.matchAll(/class="register-name">(\w+)</g)].map((found) => found[1]);
    expect(names).toEqual(["RAX", "RSP"]);
  });

  it("explains each flag where the pointer rests on it", () => {
    const html = renderToStaticMarkup(<RegistersView registers={zero} />);
    const explained = [...html.matchAll(/<span title="(\w\w) — [^"]+" class="flag/g)].map((found) => found[1]);
    expect(explained).toEqual(["OF", "DF", "IF", "SF", "ZF", "AF", "PF", "CF"]);
  });

  it("opens the memory at the data segment of a DOS program and at the stack pointer of a wide one", () => {
    expect(firstMemoryAddress(zero)).toEqual({ kind: "segmented", segment: 0x1000, offset: 0 });
    expect(firstMemoryAddress(wide)).toEqual({ kind: "flat", address: "RSP" });
    expect(firstMemoryAddress({ ...zero, extended: [{ name: "RAX", value: "0" }] })).toBeNull();
    expect(addressOfView({ segment: 0, offset: 0, address: "7FFE0", bytes: [] })).toEqual({ kind: "flat", address: "7FFE0" });
  });
});

describe("an address typed in the memory view", () => {
  it("takes hexadecimal numbers and the registers as they are now", () => {
    const registers = { ...zero, ss: 0x1015, si: 0x20 };
    expect(parseMemoryAddress("SS:0000", true, registers)).toEqual({ kind: "segmented", segment: 0x1015, offset: 0 });
    expect(parseMemoryAddress(" ds : si ", true, registers)).toEqual({ kind: "segmented", segment: 0x1000, offset: 0x20 });
    expect(parseMemoryAddress("0B3F:0010", true, registers)).toEqual({ kind: "segmented", segment: 0x0b3f, offset: 0x10 });
    // Without a stop there is no value to give a register; half an address or too large a number is none.
    expect(parseMemoryAddress("SS:0000", true, null)).toBeNull();
    for (const wrong of ["", "1000", "1000:", "1000:0:0", "10000:0", "XY:0"]) expect(parseMemoryAddress(wrong, true, registers)).toBeNull();
    expect(parseMemoryAddress("rsp", false)).toEqual({ kind: "flat", address: "rsp" });
  });
});

describe("what a session can do", () => {
  it("is everything until it says so, then what it names; a session that names nothing is driven elsewhere", () => {
    const unknown = { attached: false, capabilities: [] };
    const emulator = { attached: true, capabilities: ["step" as const, "memory" as const] };
    const dosbox = { attached: true, capabilities: [] };
    expect([sessionCan(unknown, "step"), sessionCan(emulator, "step"), sessionCan(emulator, "pause"), sessionCan(dosbox, "step")]).toEqual([true, true, false, false]);
    expect([drivenElsewhere(unknown), drivenElsewhere(emulator), drivenElsewhere(dosbox)]).toEqual([false, false, true]);
  });
});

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
