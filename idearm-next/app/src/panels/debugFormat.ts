// Formatting and parsing shared by the debugger views.
import type { MemoryAddress } from "../contract/generated/MemoryAddress";
import type { RegisterState } from "../contract/generated/RegisterState";

/** The 16-bit registers the Registers view lists, as the fields of a register state. */
export const GENERAL_REGISTERS = ["ax", "bx", "cx", "dx", "si", "di", "bp", "sp", "ip", "cs", "ds", "es", "ss"] as const;

/** Bits of the 8086 FLAGS register, in the order students read them. */
export const FLAG_BITS: ReadonlyArray<readonly [name: string, bit: number]> = [
  ["OF", 11],
  ["DF", 10],
  ["IF", 9],
  ["SF", 7],
  ["ZF", 6],
  ["AF", 4],
  ["PF", 2],
  ["CF", 0],
];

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

const HEX = /^[0-9a-f]+$/i;

/**
 * Parses what the user typed in the memory view. Segmented: `0B3F:0010` (hexadecimal). Flat: a hexadecimal
 * address or a register name, which the debugger resolves.
 */
export function parseMemoryAddress(input: string, segmented: boolean): MemoryAddress | null {
  const text = input.trim().replace(/^0x/i, "");
  if (!segmented) return text ? { kind: "flat", address: text } : null;
  const [segment, offset, ...rest] = text.split(":");
  if (rest.length > 0 || !offset || !HEX.test(segment) || !HEX.test(offset)) return null;
  const address = { segment: parseInt(segment, 16), offset: parseInt(offset, 16) };
  return address.segment <= 0xffff && address.offset <= 0xffff ? { kind: "segmented", ...address } : null;
}
