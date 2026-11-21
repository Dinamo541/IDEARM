import { CircleCheck, CircleX, Info, TriangleAlert } from "lucide-react";

import type { Diagnostic } from "../contract/generated/Diagnostic";
import type { Location } from "../contract/generated/Location";
import type { Severity } from "../contract/generated/Severity";
import { useT } from "../i18n";
import { EmptyState } from "../workbench/EmptyState";

export interface ProblemsPanelProps {
  diagnostics: Diagnostic[];
  onOpen: (location: Location) => void;
}

const ICON: Record<Severity, typeof Info> = {
  info: Info,
  warning: TriangleAlert,
  error: CircleX,
  fatal: CircleX,
};

export function ProblemsPanel({ diagnostics, onOpen }: ProblemsPanelProps) {
  const t = useT();
  if (diagnostics.length === 0) {
    return <EmptyState icon={<CircleCheck size={22} />} title={t("panel.problems.empty")} hint={t("panel.problems.emptyHint")} />;
  }
  return (
    <table className="data-table">
      <thead>
        <tr>
          <th>{t("panel.problems.severity")}</th>
          <th>{t("panel.problems.file")}</th>
          <th>{t("panel.problems.line")}</th>
          <th>{t("panel.problems.code")}</th>
          <th>{t("panel.problems.message")}</th>
        </tr>
      </thead>
      <tbody>
        {diagnostics.map((diagnostic, index) => {
          const Icon = ICON[diagnostic.severity];
          const { location } = diagnostic;
          return (
            <tr key={index} className="clickable" onClick={() => location && onOpen(location)}>
              <td className={`severity severity-${diagnostic.severity}`}>
                <Icon size={14} />
                {t(`severity.${diagnostic.severity}`)}
              </td>
              <td>{location?.path}</td>
              <td>{location?.line}</td>
              <td className="mono">{diagnostic.code}</td>
              <td>{diagnostic.message}</td>
            </tr>
          );
        })}
      </tbody>
    </table>
  );
}
