import { CornerDownRight } from "lucide-react";
import { useEffect, useRef, useState, type ReactNode } from "react";

import { useT } from "../i18n";
import { EmptyState } from "../workbench/EmptyState";

/** A log that follows its end as text arrives. */
export function LogView({ text }: { text: string }) {
  const end = useRef<HTMLSpanElement>(null);
  useEffect(() => {
    end.current?.scrollIntoView({ block: "end" });
  }, [text]);
  return (
    <pre className="log">
      {text}
      <span ref={end} />
    </pre>
  );
}

export interface OutputPanelProps {
  /** The build log: what the assembler and the linker printed. */
  text: string;
  icon: ReactNode;
}

export function OutputPanel({ text, icon }: OutputPanelProps) {
  const t = useT();
  if (!text) return <EmptyState icon={icon} title={t("panel.build.empty")} hint={t("panel.build.emptyHint")} />;
  return <LogView text={text} />;
}

export interface ConsolePanelProps {
  /** What the running program printed. */
  text: string;
  icon: ReactNode;
  /** A program is running and can take keyboard input. */
  acceptsInput: boolean;
  /** The program is blocked waiting for the keyboard. */
  waitingForInput: boolean;
  onSend: (text: string) => void;
}

export function ConsolePanel({ text, icon, acceptsInput, waitingForInput, onSend }: ConsolePanelProps) {
  const t = useT();
  const [line, setLine] = useState("");
  return (
    <div className="console">
      {text || acceptsInput ? (
        <LogView text={text} />
      ) : (
        <EmptyState icon={icon} title={t("panel.output.empty")} hint={t("panel.output.emptyHint")} />
      )}
      <form
        className={`console-input${waitingForInput ? " waiting" : ""}`}
        onSubmit={(event) => {
          event.preventDefault();
          onSend(`${line}\r`);
          setLine("");
        }}
      >
        <CornerDownRight size={14} />
        <input
          className="mono"
          value={line}
          disabled={!acceptsInput}
          placeholder={t("output.programInput.line")}
          aria-label={t("output.programInput.line")}
          onChange={(event) => setLine(event.target.value)}
        />
      </form>
    </div>
  );
}
