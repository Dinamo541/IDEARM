// Formatting and parsing shared by the debugger views.
import type { DebugCapability } from "../contract/generated/DebugCapability";
import type { MemoryAddress } from "../contract/generated/MemoryAddress";
import type { MemoryView } from "../contract/generated/MemoryView";
import type { RegisterState } from "../contract/generated/RegisterState";

/** The 16-bit registers the Registers view lists, as the fields of a register state. */
export const GENERAL_REGISTERS = ["ax", "bx", "cx", "dx", "si", "di", "bp", "sp", "ip", "cs", "ds", "es", "ss"] as const;

/** Bits of the 8086 FLAGS register, in the order students read them. */
export type FlagName = "OF" | "DF" | "IF" | "SF" | "ZF" | "AF" | "PF" | "CF";

export const FLAG_BITS: ReadonlyArray<readonly [name: FlagName, bit: number]> = [
  ["OF", 11],
  ["DF", 10],
  ["IF", 9],
  ["SF", 7],
  ["ZF", 6],
  ["AF", 4],
  ["PF", 2],
  ["CF", 0],
];

const HEX = /^[0-9a-f]+$/i;

/** What a stop changed: the names of the registers (as the view lists them) and of the flags. */
export interface RegisterChanges {
  registers: string[];
  flags: string[];
}

export const NO_REGISTER_CHANGES: RegisterChanges = { registers: [], flags: [] };

/**
 * The registers and flags whose value differs between two stops of a program. The first stop of a session
 * has nothing to be compared with, so it changes nothing.
 */
export function registerChanges(previous: RegisterState | null, current: RegisterState): RegisterChanges {
  if (!previous) return NO_REGISTER_CHANGES;
  const before = new Map(previous.extended.map(({ name, value }) => [name, value]));
  return {
    registers: [
      ...GENERAL_REGISTERS.filter((name) => previous[name] !== current[name]),
      ...current.extended.filter(({ name, value }) => before.get(name) !== value).map(({ name }) => name),
    ],
    flags: FLAG_BITS.filter(([, bit]) => ((previous.flags ^ current.flags) >> bit) & 1).map(([name]) => name),
  };
}

/** Sixteen bits in groups of four, as they are read aloud. */
export function binary16(value: number): string {
  const bits = value.toString(2).padStart(16, "0");
  return [0, 4, 8, 12].map((start) => bits.slice(start, start + 4)).join(" ");
}

/** The decimal value of a wide register that came as hex digits; anything else is shown as it came. */
export function decimalOfHex(value: string): string {
  return HEX.test(value) ? BigInt(`0x${value}`).toString() : value;
}

/** How many bytes the memory view reads at a time. */
export const MEMORY_LENGTH = 128;

/**
 * Where the memory view opens by itself, as in the Java product: the data segment of a DOS program, or the
 * top of the stack of a 32/64-bit one. Null when the registers do not name a stack pointer.
 */
export function firstMemoryAddress(registers: RegisterState): MemoryAddress | null {
  if (registers.extended.length === 0) return { kind: "segmented", segment: registers.ds, offset: 0 };
  const pointer = registers.extended.find(({ name }) => /^[re]sp$/i.test(name));
  return pointer ? { kind: "flat", address: pointer.name } : null;
}

/** The address a memory view starts at, to read the same bytes again after a step. */
export function addressOfView(memory: MemoryView): MemoryAddress {
  return memory.address === null
    ? { kind: "segmented", segment: memory.segment, offset: memory.offset }
    : { kind: "flat", address: memory.address };
}

/**
 * Whether the session can do something. Until it says what it can do, everything is offered: the emulator
 * stops on its first line before it is attached.
 */
export function sessionCan(views: { attached: boolean; capabilities: DebugCapability[] }, capability: DebugCapability): boolean {
  return !views.attached || views.capabilities.includes(capability);
}

/** True for a session that does nothing from here: its debugger drives the program in a window of its own. */
export function drivenElsewhere(views: { attached: boolean; capabilities: DebugCapability[] }): boolean {
  return views.attached && views.capabilities.length === 0;
}

export function hex(value: number, width: number): string {
  return value.toString(16).toUpperCase().padStart(width, "0");
}

/**
 * The address of a row of a flat memory view: the view's hex address plus the row's offset, with 8 digits
 * for a 32-bit address and 16 beyond, as the debugger's own dumps show it.
 */
export function flatRowAddress(address: string, offset: number): string {
  const row = BigInt(`0x${address}`) + BigInt(offset);
  return row.toString(16).toUpperCase().padStart(row > 0xffff_ffffn ? 16 : 8, "0");
}

/**
 * Parses what the user typed in the memory view. Segmented: `0B3F:0010`, each part in hexadecimal or the
 * name of a 16-bit register, which stands for the value it has now: `SS:0000`, `DS:SI`. No register name
 * reads as a hexadecimal number. Flat: a hexadecimal address or a register name, which the debugger resolves.
 */
export function parseMemoryAddress(input: string, segmented: boolean, registers: RegisterState | null = null): MemoryAddress | null {
  const text = input.trim().replace(/^0x/i, "");
  if (!segmented) return text ? { kind: "flat", address: text } : null;
  const parts = text.split(":").map((part) => {
    const word = part.trim();
    const register = GENERAL_REGISTERS.find((name) => name === word.toLowerCase());
    if (register) return registers ? registers[register] : NaN;
    return HEX.test(word) ? parseInt(word, 16) : NaN;
  });
  const valid = parts.length === 2 && parts.every((part) => part >= 0 && part <= 0xffff);
  return valid ? { kind: "segmented", segment: parts[0], offset: parts[1] } : null;
}
