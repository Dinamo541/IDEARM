import { CornerDownRight, RotateCcw, Trash2 } from "lucide-react";
import { useEffect, useRef, useState } from "react";

import { useT } from "../i18n";
import { LogView } from "./OutputPanel";

export interface TerminalPanelProps {
  /** What the shell wrote. */
  text: string;
  running: boolean;
  /** Sends what the user typed to the shell. */
  onWrite: (text: string) => void;
  /** Reports how many characters fit in the panel, whenever that changes. */
  onResize: (columns: number, rows: number) => void;
  onRestart: () => void;
  onClear: () => void;
}

/** The size of the log in character cells, from its font and the room it has. */
function cellsOf(body: HTMLElement): [columns: number, rows: number] | null {
  const log = body.querySelector(".log");
  const context = document.createElement("canvas").getContext("2d");
  if (!log || !context) return null;
  const style = getComputedStyle(log);
  context.font = `${style.fontSize} ${style.fontFamily}`;
  const cellWidth = context.measureText("0").width;
  const cellHeight = parseFloat(style.lineHeight);
  if (!cellWidth || !cellHeight) return null;
  const width = log.clientWidth - parseFloat(style.paddingLeft) - parseFloat(style.paddingRight);
  return [Math.max(1, Math.floor(width / cellWidth)), Math.max(1, Math.floor(body.clientHeight / cellHeight))];
}

/** The host shell: its output, a line to type commands in, and the controls of the session. */
export function TerminalPanel({ text, running, onWrite, onResize, onRestart, onClear }: TerminalPanelProps) {
  const t = useT();
  const [line, setLine] = useState("");
  const body = useRef<HTMLDivElement>(null);

  useEffect(() => {
    const element = body.current;
    if (!element) return;
    const observer = new ResizeObserver(() => {
      const cells = cellsOf(element);
      if (cells) onResize(...cells);
    });
    observer.observe(element);
    return () => observer.disconnect();
  }, [onResize]);

  return (
    <div className="console">
      <div ref={body}>
        <LogView text={text} />
      </div>
      <form
        className="console-input"
        onSubmit={(event) => {
          event.preventDefault();
          onWrite(`${line}\n`);
          setLine("");
        }}
      >
        <CornerDownRight size={14} />
        <input
          className="mono"
          value={line}
          disabled={!running}
          placeholder={t("terminal.input.placeholder")}
          aria-label={t("terminal.input.placeholder")}
          onChange={(event) => setLine(event.target.value)}
        />
        <span className={`badge${running ? " running" : ""}`}>{t(running ? "terminal.status.running" : "terminal.status.stopped")}</span>
        <button type="button" className="icon-button" title={t("terminal.restart.tooltip")} aria-label={t("terminal.restart.tooltip")} onClick={onRestart}>
          <RotateCcw size={14} />
        </button>
        <button type="button" className="icon-button" title={t("terminal.clear.tooltip")} aria-label={t("terminal.clear.tooltip")} onClick={onClear}>
          <Trash2 size={14} />
        </button>
      </form>
    </div>
  );
}
