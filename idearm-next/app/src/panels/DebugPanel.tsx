import { CircleDot, Trash2, X } from "lucide-react";
import { useState } from "react";

import type { Breakpoint } from "../contract/generated/Breakpoint";
import type { CallFrame } from "../contract/generated/CallFrame";
import type { Location } from "../contract/generated/Location";
import { useT } from "../i18n";
import { EmptyState } from "../workbench/EmptyState";

export interface DebugPanelProps {
  breakpoints: Breakpoint[];
  callStack: CallFrame[];
  watches: string[];
  /** What each watch read at the current stop: null when it could not be read, absent while nothing is paused. */
  watchValues: Record<string, string | null>;
  onOpen: (location: Location) => void;
  onRemoveBreakpoint: (breakpoint: Breakpoint) => void;
  onEnableBreakpoint: (breakpoint: Breakpoint, enabled: boolean) => void;
  onClearBreakpoints: () => void;
  onAddWatch: (expression: string) => void;
  onRemoveWatch: (expression: string) => void;
}

const at = (path: string, line: number): Location => ({ path, line, column: 1, length: null });

/** The Debugger tab of the bottom panel: breakpoints, watches and the call stack side by side. */
export function DebugPanel(props: DebugPanelProps) {
  const { breakpoints, callStack, watches, watchValues, onOpen, onRemoveBreakpoint, onEnableBreakpoint, onClearBreakpoints } = props;
  const t = useT();
  const [expression, setExpression] = useState("");
  const addWatch = () => {
    props.onAddWatch(expression);
    setExpression("");
  };
  return (
    <div className="debug-panel">
      <section>
        <div className="section-title">
          {t("debugger.breakpoints.title")}
          {breakpoints.length > 0 && (
            <button
              className="icon-button"
              title={t("menu.run.clearBreakpoints")}
              aria-label={t("menu.run.clearBreakpoints")}
              onClick={onClearBreakpoints}
            >
              <Trash2 size={14} />
            </button>
          )}
        </div>
        {breakpoints.length === 0 ? (
          <EmptyState title={t("debugger.breakpoints.empty")} />
        ) : (
          <ul className="tree">
            {breakpoints.map((breakpoint) => (
              <li key={`${breakpoint.path}:${breakpoint.line}`} className="row-with-action">
                <input
                  type="checkbox"
                  checked={breakpoint.enabled}
                  aria-label={t("debugger.breakpoints.enabled", breakpoint.path, breakpoint.line)}
                  onChange={(event) => onEnableBreakpoint(breakpoint, event.target.checked)}
                />
                <button className="tree-row" onClick={() => onOpen(at(breakpoint.path, breakpoint.line))}>
                  <CircleDot size={14} className={`icon-breakpoint${breakpoint.enabled ? "" : " disabled"}`} />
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
        <div className="section-title">{t("debugger.watches.title")}</div>
        <form
          className="watch-form"
          onSubmit={(event) => {
            event.preventDefault();
            addWatch();
          }}
        >
          <input
            className="mono"
            value={expression}
            placeholder={t("debugger.watches.prompt")}
            aria-label={t("debugger.watches.prompt")}
            spellCheck={false}
            onChange={(event) => setExpression(event.target.value)}
          />
          <button className="button" type="submit" disabled={expression.trim() === ""}>
            {t("debugger.watches.add")}
          </button>
        </form>
        {watches.length === 0 ? (
          <EmptyState title={t("debugger.watches.empty")} />
        ) : (
          <ul className="tree">
            {watches.map((watch) => (
              <li key={watch} className="row-with-action">
                <div className="tree-row watch-row">
                  <span className="tree-label mono">{watch}</span>
                  <WatchValue value={watchValues[watch]} />
                </div>
                <button
                  className="icon-button"
                  title={t("debugger.watches.remove", watch)}
                  aria-label={t("debugger.watches.remove", watch)}
                  onClick={() => props.onRemoveWatch(watch)}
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

function WatchValue({ value }: { value: string | null | undefined }) {
  const t = useT();
  if (value === undefined) return <span className="watch-value" />;
  if (value === null) return <span className="watch-value tree-detail">{t("debugger.watches.unreadable")}</span>;
  return <span className="watch-value mono">{value}</span>;
}
