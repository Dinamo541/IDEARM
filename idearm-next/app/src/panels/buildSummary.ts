// The lines that close the build log: the errors, then how the build ended, so the log answers
// "what happened?" without the reader having to look anywhere else.
import { translate, translateCode, type Locale, type MessageKey } from "../i18n";
import { debuggerClosed, type BuildOutcome, type ProgramSession } from "../state/session";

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
  // A build that fails with nothing to show in Problems says so: its tool closed or reported nothing.
  const silent = outcome.status === "failed" && outcome.errors.length === 0;
  const ending = translate(locale, silent ? "build.log.failedSilently" : ENDING[outcome.status], outcome.configuration, outcome.errors.length, outcome.warnings);
  const artifacts = outcome.status === "succeeded" ? outcome.artifacts.map((artifact) => `  -> ${artifact}`) : [];
  return [...errors, ending, ...artifacts];
}

/**
 * The line that closes the Debug Console once the program or its debugger is gone: what ended and how. The
 * text above it stays, so what a session that died printed can still be read. Null while it is alive.
 */
export function programEnding(locale: Locale, session: ProgramSession | null): string | null {
  switch (session?.state) {
    case "exited":
      return translate(locale, "console.ended.exited", session.exitCode ?? 0, session.durationMs ?? 0);
    case "stopped":
      return translate(locale, "console.ended.stopped");
    case "interrupted":
      return translate(locale, debuggerClosed(session) ? "console.ended.debuggerClosed" : "console.ended.interrupted", session.exitCode ?? 0);
    case "failed":
      return translate(locale, "console.ended.failed", session.message?.trim() || translate(locale, "console.ended.noReason"));
    default:
      return null;
  }
}
