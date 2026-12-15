import { CircleX, Cpu, Languages, TriangleAlert } from "lucide-react";

import { runCommand } from "../commands/workbenchCommands";
import { LANGUAGES, useT } from "../i18n";
import type { DebugPhase } from "../state/session";
import { activeDocument, useWorkbench } from "../state/store";
import { useAllDiagnostics } from "./BottomPanel";

/** The bar takes the debugging colour from the moment a debug session starts until it ends. */
export function statusBarClass(debugPhase: DebugPhase): string {
  return debugPhase === "idle" ? "status-bar" : "status-bar debugging";
}

/** Session status on the left; target profile, toolchain, cursor, encoding and language on the right. */
export function StatusBar() {
  const t = useT();
  const status = useWorkbench((state) => state.status);
  const project = useWorkbench((state) => state.project);
  const cursor = useWorkbench((state) => state.cursor);
  const active = useWorkbench(activeDocument);
  const locale = useWorkbench((state) => state.locale);
  const debugPhase = useWorkbench((state) => state.debugPhase);
  const appInfo = useWorkbench((state) => state.appInfo);
  const diagnostics = useAllDiagnostics();
  const errors = diagnostics.filter((diagnostic) => diagnostic.severity === "error" || diagnostic.severity === "fatal").length;
  const warnings = diagnostics.filter((diagnostic) => diagnostic.severity === "warning").length;

  return (
    <footer className={statusBarClass(debugPhase)}>
      <span className="status-message">{t(status.key, ...status.args)}</span>
      <button className="status-item" title={t("status.problems", errors, warnings)} onClick={() => runCommand("view.problems")}>
        <CircleX size={14} /> {errors}
        <TriangleAlert size={14} /> {warnings}
      </button>
      {/* The one line of the Run session's status (roadmap package C) mounts here. */}
      <span className="status-session" />
      <span className="status-spacer" />
      <span className="status-item wide-only" title={t("status.targetProfile")}>
        <Cpu size={14} />
        {project ? `${project.targetProfile} · ${project.cpu}` : t("status.noProject")}
      </span>
      {project && (
        <span className="status-item wide-only" title={t("status.toolchain")}>
          {project.toolchain}
        </span>
      )}
      {active && (
        <>
          <span className="status-item">{t("status.caret", cursor.line, cursor.column)}</span>
          <button className="status-item" title={t("status.encoding")} onClick={() => runCommand("file.reopenWithEncoding")}>
            {`${active.encoding.toUpperCase()} · ${active.lineEnding}`}
          </button>
        </>
      )}
      <button className="status-item" title={t("action.switchLanguage")} aria-haspopup="menu" onClick={() => runCommand("view.switchLanguage")}>
        <Languages size={14} />
        {LANGUAGES.find((language) => language.locale === locale)?.name}
      </button>
      {appInfo && <span className="status-item">{`${appInfo.name} ${appInfo.version}`}</span>}
    </footer>
  );
}
