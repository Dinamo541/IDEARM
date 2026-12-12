import { CornerDownRight } from "lucide-react";
import { useEffect, useRef, useState, type ReactNode } from "react";

import { useT } from "../i18n";
import type { BuildOutcome } from "../state/session";
import { useWorkbench } from "../state/store";
import { EmptyState } from "../workbench/EmptyState";
import { buildSummary } from "./buildSummary";

export interface LogViewProps {
  text: string;
  /** What the IDE adds after the text, on lines of its own. */
  note?: { text: string; tone: "running" | "succeeded" | "failed" };
}

/** A log that follows its end as text arrives. */
export function LogView({ text, note }: LogViewProps) {
  const end = useRef<HTMLSpanElement>(null);
  useEffect(() => {
    end.current?.scrollIntoView({ block: "end" });
  }, [text, note?.text]);
  return (
    <pre className="log">
      {text}
      {note && (
        <span className={`log-note ${note.tone}`}>
          {text && !text.endsWith("\n") ? "\n" : ""}
          {note.text}
        </span>
      )}
      <span ref={end} />
    </pre>
  );
}

export interface OutputPanelProps {
  /** The build log: the commands that ran and what the assembler and the linker printed. */
  text: string;
  icon: ReactNode;
  /** A build is running. */
  building: boolean;
  /** How the last build ended. */
  outcome: BuildOutcome | null;
}

export function OutputPanel({ text, icon, building, outcome }: OutputPanelProps) {
  const t = useT();
  const locale = useWorkbench((state) => state.locale);
  if (building) return <LogView text={text} note={{ text: t("build.log.running"), tone: "running" }} />;
  if (outcome) {
    const tone = outcome.status === "succeeded" ? "succeeded" : "failed";
    return <LogView text={text} note={{ text: buildSummary(locale, outcome).join("\n"), tone }} />;
  }
  if (!text) return <EmptyState icon={icon} title={t("panel.build.empty")} hint={t("panel.build.emptyHint")} />;
  return <LogView text={text} />;
}

export interface ConsolePanelProps {
  /** What the running program printed. */
  text: string;
  /** What the IDE says about the session: that it runs, and how it ended. */
  note?: LogViewProps["note"];
  icon: ReactNode;
  /** A program is running and can take keyboard input. */
  acceptsInput: boolean;
  /** The program is blocked waiting for the keyboard. */
  waitingForInput: boolean;
  onSend: (text: string) => void;
}

export function ConsolePanel({ text, note, icon, acceptsInput, waitingForInput, onSend }: ConsolePanelProps) {
  const t = useT();
  const [line, setLine] = useState("");
  return (
    <div className="console">
      {text || acceptsInput || note ? (
        <LogView text={text} note={note} />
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
