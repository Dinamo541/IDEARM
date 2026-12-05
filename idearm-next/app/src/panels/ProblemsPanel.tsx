import { BookOpen, CircleCheck, CircleX, Info, TriangleAlert } from "lucide-react";

import type { Diagnostic } from "../contract/generated/Diagnostic";
import type { Location } from "../contract/generated/Location";
import type { Severity } from "../contract/generated/Severity";
import { translateCode, useT } from "../i18n";
import { useWorkbench } from "../state/store";
import { EmptyState } from "../workbench/EmptyState";

export interface ProblemsPanelProps {
  diagnostics: Diagnostic[];
  onOpen: (location: Location) => void;
  /** Opens the Academic Center entry of what a diagnostic is about: its first argument. */
  onShowInAcademicCenter: (reference: string) => void;
}

const ICON: Record<Severity, typeof Info> = {
  info: Info,
  warning: TriangleAlert,
  error: CircleX,
  fatal: CircleX,
};

export function ProblemsPanel({ diagnostics, onOpen, onShowInAcademicCenter }: ProblemsPanelProps) {
  const t = useT();
  const locale = useWorkbench((state) => state.locale);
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
          <th />
        </tr>
      </thead>
      <tbody>
        {diagnostics.map((diagnostic, index) => {
          const Icon = ICON[diagnostic.severity];
          const { location } = diagnostic;
          const subject = diagnostic.arguments[0];
          const message = translateCode(locale, diagnostic.code, diagnostic.arguments, diagnostic.message);
          return (
            <tr key={index} className="clickable" onClick={() => location && onOpen(location)}>
              <td className={`severity severity-${diagnostic.severity}`}>
                <Icon size={14} />
                {t(`severity.${diagnostic.severity}`)}
              </td>
              <td>{location?.path}</td>
              <td>{location?.line}</td>
              <td className="mono">{diagnostic.code}</td>
              {/* A translated message tells its original English text on hover, to search for it, and says it is English. */}
              <td title={message === diagnostic.message ? undefined : t("panel.problems.original", diagnostic.message)}>{message}</td>
              <td>
                {subject && (
                  <button
                    className="icon-button"
                    title={t("editor.context.showInAcademicCenter")}
                    aria-label={t("editor.context.showInAcademicCenter")}
                    onClick={(event) => {
                      event.stopPropagation();
                      onShowInAcademicCenter(subject);
                    }}
                  >
                    <BookOpen size={14} />
                  </button>
                )}
              </td>
            </tr>
          );
        })}
      </tbody>
    </table>
  );
}
