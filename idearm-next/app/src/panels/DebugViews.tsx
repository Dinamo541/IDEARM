// The inspection views of the debug side bar. Each one renders contract data it is given and nothing else.
import { useState } from "react";

import type { DisasmLine } from "../contract/generated/DisasmLine";
import type { MemoryAddress } from "../contract/generated/MemoryAddress";
import type { MemoryView as MemoryData } from "../contract/generated/MemoryView";
import type { RegisterState } from "../contract/generated/RegisterState";
import type { StackFrame } from "../contract/generated/StackFrame";
import { useT } from "../i18n";
import { EmptyState } from "../workbench/EmptyState";
import "./debug.css";
import {
  FLAG_BITS,
  GENERAL_REGISTERS,
  MEMORY_LENGTH,
  NO_REGISTER_CHANGES,
  binary16,
  decimalOfHex,
  flatRowAddress,
  hex,
  parseMemoryAddress,
  type RegisterChanges,
} from "./debugFormat";

export interface RegistersViewProps {
  registers: RegisterState | null;
  /** What the last stop changed, which is highlighted. */
  changes?: RegisterChanges;
}

export function RegistersView({ registers, changes = NO_REGISTER_CHANGES }: RegistersViewProps) {
  const t = useT();
  if (!registers) return <EmptyState title={t("debugger.idle")} />;
  const changed = (name: string) => (changes.registers.includes(name) ? "register-changed" : undefined);
  // A 32 or 64-bit program shows the registers its debugger names (RAX, RSP, RIP): the 16-bit fields
  // only hold their low words.
  const general = registers.extended.length === 0 ? GENERAL_REGISTERS : [];
  return (
    <>
      <table className="data-table mono">
        <thead>
          <tr>
            <th>{t("debugger.registers.name")}</th>
            <th>{t("debugger.registers.hex")}</th>
            <th>{t("debugger.registers.dec")}</th>
            <th>{t("debugger.registers.bin")}</th>
          </tr>
        </thead>
        <tbody>
          {general.map((name) => (
            <tr key={name} className={changed(name)}>
              <td className="register-name">{name.toUpperCase()}</td>
              <td>{hex(registers[name], 4)}</td>
              <td>{registers[name]}</td>
              <td>{binary16(registers[name])}</td>
            </tr>
          ))}
          {registers.extended.map(({ name, value }) => (
            <tr key={name} className={changed(name)}>
              <td className="register-name">{name.toUpperCase()}</td>
              <td>{value}</td>
              <td colSpan={2}>{decimalOfHex(value)}</td>
            </tr>
          ))}
        </tbody>
      </table>
      <div className="section-title">{t("debugger.flags.title")}</div>
      <div className="flags">
        {FLAG_BITS.map(([name, bit]) => {
          const on = (registers.flags >> bit) & 1;
          return (
            <span
              key={name}
              title={t(`debugger.flags.${name}`)}
              className={`flag${on ? " on" : ""}${changes.flags.includes(name) ? " register-changed" : ""}`}
            >
              {name} {on}
            </span>
          );
        })}
      </div>
    </>
  );
}

export interface MemoryViewProps {
  memory: MemoryData | null;
  /** Whether the session addresses memory as `segment:offset` or by one flat address, as it reports. */
  segmented: boolean;
  /** The registers of the last stop: an address may name one of them. */
  registers?: RegisterState | null;
  canRead: boolean;
  onRead: (address: MemoryAddress, length: number) => void;
}

const BYTES_PER_ROW = 8;

export function MemoryView({ memory, segmented, registers = null, canRead, onRead }: MemoryViewProps) {
  const t = useT();
  const [input, setInput] = useState("");
  const label = t(segmented ? "debugger.memory.address" : "debugger.memory.flatAddress");
  const address = parseMemoryAddress(input, segmented, registers);
  const rows = memory
    ? Array.from({ length: Math.ceil(memory.bytes.length / BYTES_PER_ROW) }, (_, row) =>
        memory.bytes.slice(row * BYTES_PER_ROW, (row + 1) * BYTES_PER_ROW),
      )
    : [];
  return (
    <>
      <form
        className="inline-form"
        onSubmit={(event) => {
          event.preventDefault();
          if (address && canRead) onRead(address, MEMORY_LENGTH);
        }}
      >
        <input className="mono" value={input} placeholder={label} aria-label={label} onChange={(event) => setInput(event.target.value)} />
        <button className="button" disabled={!canRead || !address}>
          {t("debugger.memory.read")}
        </button>
      </form>
      {memory ? (
        <table className="data-table mono memory">
          <tbody>
            {rows.map((bytes, row) => (
              <tr key={row}>
                <td className="register-name">
                  {memory.address === null
                    ? `${hex(memory.segment, 4)}:${hex(memory.offset + row * BYTES_PER_ROW, 4)}`
                    : flatRowAddress(memory.address, row * BYTES_PER_ROW)}
                </td>
                <td>{bytes.map((byte) => hex(byte, 2)).join(" ")}</td>
                <td>{bytes.map((byte) => (byte >= 32 && byte < 127 ? String.fromCharCode(byte) : ".")).join("")}</td>
              </tr>
            ))}
          </tbody>
        </table>
      ) : (
        <EmptyState title={t("debugger.memory.empty")} />
      )}
    </>
  );
}

export interface StackViewProps {
  frames: StackFrame[];
}

export function StackView({ frames }: StackViewProps) {
  const t = useT();
  if (frames.length === 0) return <EmptyState title={t("debugger.stack.empty")} />;
  return (
    <table className="data-table mono">
      <thead>
        <tr>
          <th>{t("debugger.column.offset")}</th>
          <th>{t("debugger.column.address")}</th>
          <th>{t("debugger.column.value")}</th>
        </tr>
      </thead>
      <tbody>
        {frames.map((frame) => (
          <tr key={frame.offsetFromSp}>
            <td className="register-name">SP+{hex(frame.offsetFromSp, 2)}</td>
            <td>
              {hex(frame.segment, 4)}:{hex(frame.offset, 4)}
            </td>
            <td>{hex(frame.value, 4)}</td>
          </tr>
        ))}
      </tbody>
    </table>
  );
}

export interface DisassemblyViewProps {
  lines: DisasmLine[];
}

export function DisassemblyView({ lines }: DisassemblyViewProps) {
  const t = useT();
  if (lines.length === 0) return <EmptyState title={t("debugger.disasm.empty")} />;
  return (
    <table className="data-table mono">
      <tbody>
        {lines.map((line) => (
          <tr key={line.location} className={line.current ? "current" : undefined}>
            <td className="register-name">{line.location}</td>
            <td className="muted">{line.bytes}</td>
            <td>{line.text}</td>
          </tr>
        ))}
      </tbody>
    </table>
  );
}
