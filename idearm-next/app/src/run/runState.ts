// One-click Run as pure functions: when the button is enabled, what it would run, how that is put into
// words, and the one question the user may be asked. Nothing here touches the store or the backend.
import type { RunCandidate } from "../contract/generated/RunCandidate";
import type { RunReason } from "../contract/generated/RunReason";
import type { RunTarget } from "../contract/generated/RunTarget";
import { translate, type Locale, type MessageKey } from "../i18n";
import en from "../i18n/en.json";
import type { ProgramSession } from "../state/session";

export type RunAction = "run" | "debug" | "build";
export type ImplicitTarget = Extract<RunTarget, { kind: "implicit" }>;

/** A source that is a program by itself: an `.asm` file, never an include file. */
export function isRunnable(name: string | null | undefined): boolean {
  return typeof name === "string" && /\.asm$/i.test(name);
}

export interface RunButton {
  enabled: boolean;
  /** A session runs or is starting: the button stops it instead. */
  running: boolean;
  /** The tooltip, which also says why the button is disabled. */
  hint: MessageKey;
}

/** `documentName` is the active document's name, or null with nothing open. One session at a time. */
export function runButton(documentName: string | null, busy: boolean): RunButton {
  if (busy) return { enabled: true, running: true, hint: "run.button.stop" };
  if (documentName === null) return { enabled: false, running: false, hint: "run.button.noFile" };
  if (!isRunnable(documentName)) return { enabled: false, running: false, hint: "run.button.notRunnable" };
  return { enabled: true, running: false, hint: "run.button.run" };
}

export interface TargetQuestions {
  describe: (path: string) => Promise<RunTarget>;
  remember: (path: string, toolchain: string, targetProfile: string) => Promise<RunTarget>;
  /** The quick pick; null when the user closes it without answering. */
  ask: (target: ImplicitTarget) => Promise<RunCandidate | null>;
}

/**
 * What the file at `path` runs as. The user is asked only when the backend could not tell and has no
 * answer for the folder yet; the answer is remembered there. Null when the user did not answer.
 */
export async function resolveRunTarget(path: string, questions: TargetQuestions): Promise<RunTarget | null> {
  const target = await questions.describe(path);
  if (target.kind !== "implicit" || target.chosen !== null || target.candidates.length === 0) return target;
  const answer = await questions.ask(target);
  return answer ? questions.remember(path, answer.toolchain, answer.targetProfile) : null;
}

/** The text under `prefix.id`, or the id itself when the bundles do not name it. */
function named(locale: Locale, prefix: string, id: string, ...args: string[]): string {
  const key = `${prefix}.${id}`;
  return key in en ? translate(locale, key as MessageKey, ...args) : id;
}

/** Such as `TASM · DOS, 16-bit`. */
export function candidateLabel(locale: Locale, candidate: Pick<RunCandidate, "toolchain" | "targetProfile">): string {
  return `${named(locale, "run.toolchain", candidate.toolchain)} · ${named(locale, "run.profile", candidate.targetProfile)}`;
}

/** What IDEARM chose for the file, for the label beside the button. */
export function targetLabel(locale: Locale, target: RunTarget): string {
  if (target.kind === "project") return translate(locale, "run.target.project", target.name, candidateLabel(locale, target));
  if (target.chosen === null) {
    return translate(locale, target.candidates.length > 0 ? "run.target.undecided" : "run.target.unsupported");
  }
  const label = candidateLabel(locale, target.chosen);
  return target.remembered ? translate(locale, "run.target.remembered", label) : label;
}

export function reasonText(locale: Locale, reason: RunReason): string {
  return named(locale, "run.reason", reason.code, ...reason.arguments);
}

/** Why the target is what it is, one reason per line, for the label's tooltip. */
export function targetReasons(locale: Locale, target: RunTarget): string {
  if (target.kind === "project") return translate(locale, "run.target.project.entry", target.entry);
  return target.reasons.map((reason) => reasonText(locale, reason)).join("\n");
}

const seconds = (milliseconds: number | null) => ((milliseconds ?? 0) / 1000).toFixed(1);

/** The few words beside the button that say a session runs or how it ended. */
export function sessionPill(locale: Locale, session: ProgramSession): string {
  switch (session.state) {
    case "starting":
      return translate(locale, "run.pill.starting");
    case "running":
      return translate(locale, session.kind === "debug" ? "run.pill.debugging" : "run.pill.running", session.environment);
    case "exited":
      return translate(locale, "run.pill.exited", session.exitCode ?? 0);
    case "stopped":
      return translate(locale, "run.pill.stopped");
    case "failed":
      return translate(locale, "run.pill.failed");
  }
}

export interface SessionNote {
  text: string;
  tone: "running" | "succeeded" | "failed";
}

/** The line the Console shows for a run: a DOS program prints in DOSBox, so the panel would be empty. */
export function sessionNote(locale: Locale, session: ProgramSession | null): SessionNote | null {
  if (session?.kind !== "run") return null;
  switch (session.state) {
    case "starting":
      return { text: translate(locale, "run.session.starting"), tone: "running" };
    case "running":
      return { text: translate(locale, "run.session.running", session.environment), tone: "running" };
    case "exited":
      return {
        text: translate(locale, "run.session.exited", session.exitCode ?? 0, seconds(session.durationMs)),
        tone: session.exitCode === 0 ? "succeeded" : "failed",
      };
    case "stopped":
      return { text: translate(locale, "run.session.stopped"), tone: "failed" };
    case "failed":
      return { text: translate(locale, "run.session.failed", session.message ?? ""), tone: "failed" };
  }
}
