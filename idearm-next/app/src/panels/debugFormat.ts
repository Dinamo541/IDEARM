// Formatting and parsing shared by the debugger views.
import type { MemoryAddress } from "../contract/generated/MemoryAddress";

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
