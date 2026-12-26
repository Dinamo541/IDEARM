// One-click Run as pure functions: when the button is enabled, what it would run, how that is put into
// words, and the one question the user may be asked. Nothing here touches the store or the backend.
import type { RunCandidate } from "../contract/generated/RunCandidate";
import type { RunChoice } from "../contract/generated/RunChoice";
import type { RunReason } from "../contract/generated/RunReason";
import type { RunTarget } from "../contract/generated/RunTarget";
import { translate, type Locale, type MessageKey } from "../i18n";
import en from "../i18n/en.json";
import type { ProjectSummary } from "../contract/generated/ProjectSummary";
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

/**
 * `documentName` is the active document's name, or null with nothing open; `target` is what the backend
 * said that document runs as, when it is known. One session at a time.
 */
export function runButton(documentName: string | null, busy: boolean, target: RunTarget | null = null): RunButton {
  if (busy) return { enabled: true, running: true, hint: "run.button.stop" };
  if (documentName === null) return { enabled: false, running: false, hint: "run.button.noFile" };
  if (!isRunnable(documentName)) return { enabled: false, running: false, hint: "run.button.notRunnable" };
  // A module of another program: it does not say where a program starts.
  if (target?.kind === "implicit" && !target.starts) return { enabled: false, running: false, hint: "run.button.noStart" };
  return { enabled: true, running: false, hint: "run.button.run" };
}

/** Whether the user can be asked again how the file is built: where the answer is theirs to give. */
export function canChangeChoice(target: RunTarget | null): target is ImplicitTarget {
  return target?.kind === "implicit" && target.candidates.length > 0 && (target.remembered || target.chosen === null);
}

export interface TargetQuestions {
  describe: (path: string) => Promise<RunTarget>;
  remember: (path: string, toolchain: string, targetProfile: string) => Promise<RunTarget>;
  /** The quick pick; null when the user closes it without answering. */
  ask: (target: ImplicitTarget) => Promise<RunCandidate | null>;
}

export interface ResolvedTarget {
  target: RunTarget;
  /** The user's pick when it could not be remembered: it is passed along with this run only. */
  choice: RunChoice | null;
  /** Why the pick could not be remembered. */
  problem: unknown;
}

/**
 * What the file at `path` runs as. The user is asked only when the backend could not tell and has no
 * answer for the file yet; the answer is remembered. Null when the user did not answer. An answer that
 * cannot be remembered still runs the program this once.
 */
export async function resolveRunTarget(path: string, questions: TargetQuestions): Promise<ResolvedTarget | null> {
  const target = await questions.describe(path);
  const decided = { target, choice: null, problem: null };
  if (target.kind !== "implicit" || target.chosen !== null || target.candidates.length === 0) return decided;
  const answer = await questions.ask(target);
  if (!answer) return null;
  try {
    return { ...decided, target: await questions.remember(path, answer.toolchain, answer.targetProfile) };
  } catch (problem) {
    const choice = { toolchain: answer.toolchain, targetProfile: answer.targetProfile };
    return { target: { ...target, chosen: answer, remembered: false }, choice, problem };
  }
}

/** The text under `prefix.id`, or the id itself when the bundles do not name it. */
export function named(locale: Locale, prefix: string, id: string, ...args: string[]): string {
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

/** An argument of a reason as the user reads it: the ids of toolchains and target profiles get their names. */
function reasonArgument(locale: Locale, argument: string): string {
  const name = (id: string) => {
    const toolchain = named(locale, "run.toolchain", id);
    return toolchain === id ? named(locale, "run.profile", id) : toolchain;
  };
  return argument.split(", ").map(name).join(", ");
}

export function reasonText(locale: Locale, reason: RunReason): string {
  return named(locale, "run.reason", reason.code, ...reason.arguments.map((argument) => reasonArgument(locale, argument)));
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
    case "interrupted":
      // The program had started: its emulator was closed before it ended.
      return translate(locale, "run.pill.interrupted");
    case "failed":
      return translate(locale, "run.pill.failed");
  }
}

/** What the toolbar is made from. */
export interface ToolbarInput {
  /** The active document, or null with nothing open. */
  document: { name: string; path: string; projectRoot: string | null } | null;
  project: ProjectSummary | null;
  /** A task runs, or a press is still being served. */
  busy: boolean;
  /** What the backend said the file at `targetPath` runs as. */
  target: RunTarget | null;
  targetPath: string | null;
  session: ProgramSession | null;
}

export interface ToolbarView {
  button: RunButton;
  /** What IDEARM chose for the document, and why. */
  chosen: { label: string; reasons: string } | null;
  /** Whether the user can be asked again how the file is built. */
  changeable: boolean;
  session: { state: ProgramSession["state"]; pill: string; note: string | undefined } | null;
}

/** What the toolbar shows for a document, with or without one open. */
export function toolbarView(locale: Locale, input: ToolbarInput): ToolbarView {
  const { document, project, busy, session } = input;
  const known = input.target && document && input.targetPath === document.path ? input.target : null;
  const button = runButton(document?.name ?? null, busy, known);
  const ofProject: RunTarget | null =
    document?.projectRoot != null && project
      ? { kind: "project", root: project.root, name: project.name, toolchain: project.toolchain, targetProfile: project.targetProfile, entry: project.entry }
      : null;
  const shown = ofProject ?? known;
  return {
    button,
    chosen: shown && { label: targetLabel(locale, shown), reasons: targetReasons(locale, shown) },
    changeable: !ofProject && !button.running && canChangeChoice(known),
    session: session && { state: session.state, pill: sessionPill(locale, session), note: sessionNote(locale, session)?.text },
  };
}

export interface SessionNote {
  text: string;
  tone: "running" | "succeeded" | "failed";
}

/**
 * What the Console adds under the text of a run while the program is alive. Once it is gone the one line
 * in brackets says how it ended (`programEnding`), and nothing follows it.
 */
export function consoleNote(locale: Locale, session: ProgramSession | null): SessionNote | null {
  const note = sessionNote(locale, session);
  return note?.tone === "running" ? note : null;
}

/** What a run is doing or how it ended, in a sentence: a DOS program prints in DOSBox, not in the panel. */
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
    case "interrupted":
      return { text: translate(locale, "status.run.interrupted", session.exitCode ?? 0), tone: "failed" };
    case "failed":
      return { text: translate(locale, "run.session.failed", session.message ?? ""), tone: "failed" };
  }
}
