// The lines that close the build log: the errors, then how the build ended, so the log answers
// "what happened?" without the reader having to look anywhere else.
import { translate, translateCode, type Locale, type MessageKey } from "../i18n";
import type { BuildOutcome } from "../state/session";

const ENDING: Record<BuildOutcome["status"], MessageKey> = {
  succeeded: "build.log.succeeded",
  failed: "build.log.failed",
  cancelled: "build.log.cancelled",
  timedOut: "build.log.timedOut",
};

export function buildSummary(locale: Locale, outcome: BuildOutcome): string[] {
  const errors = outcome.errors.map((error) => {
    const { location } = error;
    const place = location ? `${location.path}${location.line ? `:${location.line}` : ""}: ` : "";
    return `${place}${translateCode(locale, error.code, error.arguments, error.message)}`;
  });
  const ending = translate(locale, ENDING[outcome.status], outcome.configuration, outcome.errors.length, outcome.warnings);
  const artifacts = outcome.status === "succeeded" ? outcome.artifacts.map((artifact) => `  -> ${artifact}`) : [];
  return [...errors, ending, ...artifacts];
}
