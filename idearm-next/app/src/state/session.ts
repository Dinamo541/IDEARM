// What the backend's build, run and debug events do to the workbench state, as pure reducers.
import type { Breakpoint } from "../contract/generated/Breakpoint";
import type { BuildEvent } from "../contract/generated/BuildEvent";
import type { BuildResult } from "../contract/generated/BuildResult";
import type { DebugEvent } from "../contract/generated/DebugEvent";
import type { Diagnostic } from "../contract/generated/Diagnostic";
import type { ExitInfo } from "../contract/generated/ExitInfo";
import type { RegisterState } from "../contract/generated/RegisterState";
import type { RunEvent } from "../contract/generated/RunEvent";
import type { TaskEvent } from "../contract/generated/TaskEvent";
import type { TaskId } from "../contract/generated/TaskId";
import type { MessageKey } from "../i18n";
import { NO_REGISTER_CHANGES, registerChanges, type RegisterChanges } from "../panels/debugFormat";
import { fileName, samePath } from "./documents";

export type TaskKind = "build" | "run" | "debug";
export type DebugPhase = "idle" | "running" | "paused";

/** A status-bar message, kept as key and arguments so it follows a language switch. */
export interface StatusMessage {
  key: MessageKey;
  args: Array<string | number>;
}

/** How the last build ended, for the line that closes the build log. */
export type BuildOutcome = Pick<BuildResult, "status" | "configuration" | "artifacts"> & {
  errors: Diagnostic[];
  warnings: number;
};

/** The program the IDE started last: that it runs, and how it ended. */
export interface ProgramSession {
  kind: "run" | "debug";
  /** What the program runs in, such as `dosbox`; empty until it starts. */
  environment: string;
  /** `starting` covers the build that comes first. */
  /** `interrupted`: the emulator was closed before the program ended; `exitCode` is then the emulator's own. */
  state: "starting" | "running" | "exited" | "stopped" | "interrupted" | "failed";
  exitCode: number | null;
  durationMs: number | null;
  /** Why it never started. */
  message: string | null;
}

export const startingSession = (kind: ProgramSession["kind"]): ProgramSession => ({
  kind,
  environment: "",
  state: "starting",
  exitCode: null,
  durationMs: null,
  message: null,
});

/**
 * Whether what went away before the program ended was its debugger. GDB runs the program on the machine
 * itself; every other session cut short lost its emulator.
 */
export const debuggerClosed = (session: ProgramSession): boolean =>
  session.state === "interrupted" && session.kind === "debug" && session.environment === "gdb";

export interface SessionState {
  task: { kind: TaskKind; id: TaskId } | null;
  /** The newest task that ended, so a task that ends before its command answers is not taken as running. */
  lastEndedTask: TaskId;
  programSession: ProgramSession | null;
  buildLog: string;
  /** Null while a build runs and until the first one ends. */
  buildOutcome: BuildOutcome | null;
  programOutput: string;
  buildDiagnostics: Diagnostic[];
  debugPhase: DebugPhase;
  /** Where the debugger is stopped. */
  debugLocation: { file: string; line: number } | null;
  registers: RegisterState | null;
  /** What the last stop changed in the registers, compared with the stop before it. */
  registerChanges: RegisterChanges;
  waitingForInput: boolean;
  status: StatusMessage;
}

export const initialSession: SessionState = {
  task: null,
  lastEndedTask: 0,
  programSession: null,
  buildLog: "",
  buildOutcome: null,
  programOutput: "",
  buildDiagnostics: [],
  debugPhase: "idle",
  debugLocation: null,
  registers: null,
  registerChanges: NO_REGISTER_CHANGES,
  waitingForInput: false,
  status: { key: "status.ready", args: [] },
};

const status = (key: MessageKey, ...args: Array<string | number>): StatusMessage => ({ key, args });

const isError = (diagnostic: Diagnostic) => diagnostic.severity === "error" || diagnostic.severity === "fatal";

/** The line that closes the log of a build, whether Build or Run started it. */
const buildOutcome = (result: BuildResult): BuildOutcome => ({
  status: result.status,
  configuration: result.configuration,
  artifacts: result.artifacts,
  errors: result.diagnostics.filter(isError),
  warnings: result.diagnostics.filter((diagnostic) => diagnostic.severity === "warning").length,
});

export function applyBuildEvent<S extends SessionState>(state: S, { task, event }: TaskEvent<BuildEvent>): S {
  switch (event.type) {
    case "started":
      return {
        ...state,
        task: { kind: "build", id: task },
        buildLog: "",
        buildOutcome: null,
        buildDiagnostics: [],
        status: status("status.build.running", fileName(event.projectRoot)),
      };
    case "output":
      return { ...state, buildLog: state.buildLog + event.text };
    case "diagnosticsPublished":
      return { ...state, buildDiagnostics: event.diagnostics };
    case "finished": {
      const { result } = event;
      const outcome =
        result.status === "succeeded"
          ? status("status.build.succeeded")
          : result.status === "failed"
            ? status("status.build.failed", result.diagnostics.filter(isError).length)
            : status("status.task.failed", result.status);
      return {
        ...state,
        task: state.task?.id === task ? null : state.task,
        lastEndedTask: Math.max(state.lastEndedTask, task),
        buildOutcome: buildOutcome(result),
        buildDiagnostics: result.diagnostics,
        status: outcome,
      };
    }
  }
}

export function applyRunEvent<S extends SessionState>(state: S, { task, event }: TaskEvent<RunEvent>): S {
  switch (event.type) {
    case "started":
      return {
        ...state,
        task: { kind: "run", id: task },
        programSession: { ...startingSession("run"), environment: event.environment, state: "running" },
        programOutput: "",
        status: status("status.run.running", fileName(event.projectRoot)),
      };
    case "output":
      // The log of the build a run starts; the line that closed an earlier build no longer describes it.
      return { ...state, buildLog: state.buildLog + event.text, buildOutcome: null };
    case "built":
      return { ...state, buildOutcome: buildOutcome(event.result), buildDiagnostics: event.result.diagnostics };
    case "programOutput":
      return { ...state, programOutput: state.programOutput + event.text };
    case "exited":
      return {
        ...state,
        task: state.task?.id === task ? null : state.task,
        lastEndedTask: Math.max(state.lastEndedTask, task),
        programSession: endedSession(state.programSession, "run", event.exitInfo),
        status: exitStatus(event.exitInfo, "status.run.stopped", "status.run.finished"),
      };
    case "failed":
      return {
        ...state,
        task: state.task?.id === task ? null : state.task,
        lastEndedTask: Math.max(state.lastEndedTask, task),
        // Never the session before it: a run that fails before it starts has no environment and no exit code.
        programSession: { ...startingSession("run"), state: "failed", message: event.message },
        buildDiagnostics: event.diagnostics,
        status: status("status.run.failed", event.message),
      };
  }
}

export function applyDebugEvent<S extends SessionState>(state: S, { task, event }: TaskEvent<DebugEvent>): S {
  const ended = {
    task: state.task?.id === task ? null : state.task,
    lastEndedTask: Math.max(state.lastEndedTask, task),
    debugPhase: "idle" as const,
    debugLocation: null,
    registerChanges: NO_REGISTER_CHANGES,
    waitingForInput: false,
  };
  switch (event.type) {
    case "started":
      return {
        ...state,
        task: { kind: "debug", id: task },
        programSession: { ...startingSession("debug"), environment: event.debugger, state: "running" },
        programOutput: "",
        debugPhase: "running",
        debugLocation: null,
        registers: null,
        registerChanges: NO_REGISTER_CHANGES,
        status: status("status.debug.running", fileName(event.projectRoot)),
      };
    case "paused":
      return {
        ...state,
        debugPhase: "paused",
        debugLocation: { file: event.file, line: event.line },
        registers: event.registers,
        registerChanges: registerChanges(state.registers, event.registers),
        waitingForInput: false,
      };
    case "attached":
      return state;
    case "resumed":
      return { ...state, debugPhase: "running", debugLocation: null };
    case "output":
      return { ...state, programOutput: state.programOutput + event.text };
    case "waitingForInput":
      return { ...state, waitingForInput: true, status: status("status.debug.waitingInput") };
    case "problem":
      return { ...state, buildDiagnostics: [...state.buildDiagnostics, event.diagnostic] };
    case "stopped":
      return {
        ...state,
        ...ended,
        programSession: { ...(state.programSession ?? startingSession("debug")), state: "stopped" },
        status: status("status.debug.stopped"),
      };
    case "exited": {
      const programSession = endedSession(state.programSession, "debug", event.exitInfo);
      return {
        ...state,
        ...ended,
        programSession,
        status: debuggerClosed(programSession)
          ? status("status.debug.debuggerClosed", event.exitInfo.exitCode)
          : exitStatus(event.exitInfo, "status.debug.stopped", "status.debug.finished"),
      };
    }
    case "failed":
      return {
        ...state,
        ...ended,
        programSession: { ...startingSession("debug"), state: "failed", message: event.message },
        buildDiagnostics: event.diagnostics,
        status: status("status.debug.failed", event.message),
      };
  }
}

function endedSession(session: ProgramSession | null, kind: ProgramSession["kind"], exit: ExitInfo): ProgramSession {
  return {
    ...(session ?? startingSession(kind)),
    state: exit.wasStopped ? "stopped" : exit.interrupted ? "interrupted" : "exited",
    exitCode: exit.wasStopped ? null : exit.exitCode,
    durationMs: exit.durationMs,
  };
}

function exitStatus(exit: ExitInfo, stopped: MessageKey, finished: MessageKey): StatusMessage {
  if (exit.interrupted) return status("status.run.interrupted", exit.exitCode);
  return exit.wasStopped ? status(stopped) : status(finished, exit.exitCode);
}

/** Adds a breakpoint on the line, or removes the one that is there. */
export function toggleBreakpoint(breakpoints: Breakpoint[], path: string, line: number): Breakpoint[] {
  const at = (breakpoint: Breakpoint) => samePath(breakpoint.path, path) && breakpoint.line === line;
  return breakpoints.some(at)
    ? breakpoints.filter((breakpoint) => !at(breakpoint))
    : [...breakpoints, { path, line, enabled: true }];
}

/** Lines of a document that carry an enabled breakpoint, or the disabled ones. */
export function breakpointLines(breakpoints: Breakpoint[], path: string, enabled = true): number[] {
  return breakpoints
    .filter((breakpoint) => breakpoint.enabled === enabled && samePath(breakpoint.path, path))
    .map((breakpoint) => breakpoint.line);
}

/** Enables or disables the breakpoint of a line; it stays on its line either way. */
export function withBreakpointEnabled(breakpoints: Breakpoint[], path: string, line: number, enabled: boolean): Breakpoint[] {
  return breakpoints.map((breakpoint) =>
    samePath(breakpoint.path, path) && breakpoint.line === line ? { ...breakpoint, enabled } : breakpoint,
  );
}
