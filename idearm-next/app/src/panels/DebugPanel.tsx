import { CircleDot, X } from "lucide-react";

import type { Breakpoint } from "../contract/generated/Breakpoint";
import type { CallFrame } from "../contract/generated/CallFrame";
import type { Location } from "../contract/generated/Location";
import { useT } from "../i18n";
import { EmptyState } from "../workbench/EmptyState";

export interface DebugPanelProps {
  breakpoints: Breakpoint[];
  callStack: CallFrame[];
  onOpen: (location: Location) => void;
  onRemoveBreakpoint: (breakpoint: Breakpoint) => void;
}

const at = (path: string, line: number): Location => ({ path, line, column: 1, length: null });

/** The Debugger tab of the bottom panel: breakpoints beside the call stack. */
export function DebugPanel({ breakpoints, callStack, onOpen, onRemoveBreakpoint }: DebugPanelProps) {
  const t = useT();
  return (
    <div className="debug-panel">
      <section>
        <div className="section-title">{t("debugger.breakpoints.title")}</div>
        {breakpoints.length === 0 ? (
          <EmptyState title={t("debugger.breakpoints.empty")} />
        ) : (
          <ul className="tree">
            {breakpoints.map((breakpoint) => (
              <li key={`${breakpoint.path}:${breakpoint.line}`} className="row-with-action">
                <button className="tree-row" onClick={() => onOpen(at(breakpoint.path, breakpoint.line))}>
                  <CircleDot size={14} className="icon-breakpoint" />
                  <span className="tree-label">{breakpoint.path}</span>
                  <span className="tree-detail">{t("status.caret", breakpoint.line, 1)}</span>
                </button>
                <button
                  className="icon-button"
                  title={t("menu.run.toggleBreakpoint")}
                  aria-label={t("menu.run.toggleBreakpoint")}
                  onClick={() => onRemoveBreakpoint(breakpoint)}
                >
                  <X size={14} />
                </button>
              </li>
            ))}
          </ul>
        )}
      </section>
      <section>
        <div className="section-title">{t("debugger.callStack.title")}</div>
        {callStack.length === 0 ? (
          <EmptyState title={t("debugger.stack.empty")} />
        ) : (
          <ul className="tree">
            {callStack.map((frame) => (
              <li key={frame.level}>
                <button className="tree-row" disabled={frame.line === 0} onClick={() => onOpen(at(frame.file, frame.line))}>
                  <span className="badge">{frame.level}</span>
                  <span className="tree-label mono">{frame.function}</span>
                  <span className="tree-detail mono">{frame.address}</span>
                </button>
              </li>
            ))}
          </ul>
        )}
      </section>
    </div>
  );
}
