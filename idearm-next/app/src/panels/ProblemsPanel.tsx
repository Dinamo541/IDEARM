import { BookOpen, CircleCheck, CircleX, Info, TriangleAlert, Wrench } from "lucide-react";

import type { Diagnostic } from "../contract/generated/Diagnostic";
import type { Location } from "../contract/generated/Location";
import type { Severity } from "../contract/generated/Severity";
import { translateCode, useT } from "../i18n";
import { useWorkbench } from "../state/store";
import { EmptyState } from "../workbench/EmptyState";

export interface ProblemsPanelProps {
  diagnostics: Diagnostic[];
  onOpen: (location: Location) => void;
  /** Opens the Academic Center entry of the instruction or register a diagnostic is about. */
  onShowInAcademicCenter: (reference: string) => void;
  /** Opens the Tool Doctor, where a tool that a build misses is registered. */
  onOpenToolDoctor: () => void;
}

/**
 * The codes whose diagnostic names an instruction or a register, with the argument that holds it. The first
 * argument of any other code is a path, a label, a number or the id of a tool: nothing the Academic Center
 * documents.
 */
const KNOWLEDGE_ARGUMENT: Record<string, number> = {
  "lint.cpu-baseline": 0,
  "lint.long-mode-invalid": 0,
  "lint.cpu-baseline-register32": 0,
  "lint.cpu-baseline-register64": 0,
  "lint.cpu-baseline-segment386": 0,
  "lint.unknown-instruction-suggestion": 1,
};

/** What Problems offers the Academic Center entry of, or undefined when the diagnostic names none. */
export function knowledgeSubject(diagnostic: Diagnostic): string | undefined {
  const index = KNOWLEDGE_ARGUMENT[diagnostic.code];
  return index === undefined ? undefined : diagnostic.arguments[index];
}

/** The build stopped because a tool is not registered, or its program is gone: the Tool Doctor fixes it. */
const TOOL_DOCTOR_CODES = new Set(["toolchain.not-found", "toolchain.invalid-path", "toolchain.missing-tool"]);

export const needsToolDoctor = (diagnostic: Diagnostic) => TOOL_DOCTOR_CODES.has(diagnostic.code);

const ICON: Record<Severity, typeof Info> = {
  info: Info,
  warning: TriangleAlert,
  error: CircleX,
  fatal: CircleX,
};

export function ProblemsPanel({ diagnostics, onOpen, onShowInAcademicCenter, onOpenToolDoctor }: ProblemsPanelProps) {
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
          const subject = knowledgeSubject(diagnostic);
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
                {needsToolDoctor(diagnostic) && (
                  <button
                    className="icon-button"
                    title={t("project.toolchain.doctor")}
                    aria-label={t("project.toolchain.doctor")}
                    onClick={(event) => {
                      event.stopPropagation();
                      onOpenToolDoctor();
                    }}
                  >
                    <Wrench size={14} />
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
