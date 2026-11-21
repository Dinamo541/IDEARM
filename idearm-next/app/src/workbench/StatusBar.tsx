import { CircleX, Cpu, TriangleAlert } from "lucide-react";

import { runCommand } from "../commands/workbenchCommands";
import { useT } from "../i18n";
import { activeDocument, useWorkbench } from "../state/store";
import { useAllDiagnostics } from "./BottomPanel";

/** Session status on the left; target profile, toolchain, cursor, encoding and language on the right. */
export function StatusBar() {
  const t = useT();
  const status = useWorkbench((state) => state.status);
  const project = useWorkbench((state) => state.project);
  const cursor = useWorkbench((state) => state.cursor);
  const active = useWorkbench(activeDocument);
  const locale = useWorkbench((state) => state.locale);
  const debugging = useWorkbench((state) => state.debugPhase !== "idle");
  const appInfo = useWorkbench((state) => state.appInfo);
  const diagnostics = useAllDiagnostics();
  const errors = diagnostics.filter((diagnostic) => diagnostic.severity === "error" || diagnostic.severity === "fatal").length;
  const warnings = diagnostics.filter((diagnostic) => diagnostic.severity === "warning").length;

  return (
    <footer className={`status-bar${debugging ? " debugging" : ""}`}>
      <span className="status-message">{t(status.key, ...status.args)}</span>
      <button className="status-item" title={t("status.problems", errors, warnings)} onClick={() => runCommand("view.problems")}>
        <CircleX size={13} /> {errors}
        <TriangleAlert size={13} /> {warnings}
      </button>
      <span className="status-spacer" />
      <span className="status-item" title={t("status.targetProfile")}>
        <Cpu size={13} />
        {project ? `${project.targetProfile} · ${project.cpu}` : t("status.noProject")}
      </span>
      {project && (
        <span className="status-item" title={t("status.toolchain")}>
          {project.toolchain}
        </span>
      )}
      {active && (
        <>
          <span className="status-item">{t("status.caret", cursor.line, cursor.column)}</span>
          <span className="status-item" title={t("status.encoding")}>
            {active.encoding.toUpperCase()}
          </span>
        </>
      )}
      <button className="status-item" title={t("action.switchLanguage")} onClick={() => runCommand("view.switchLanguage")}>
        {locale.toUpperCase()}
      </button>
      {appInfo && <span className="status-item">{`${appInfo.name} ${appInfo.version}`}</span>}
    </footer>
  );
}
