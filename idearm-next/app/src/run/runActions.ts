// One-click Run of the active file: save, then build, then run. A document of the open project runs the
// project; a file opened on its own runs as an implicit project, which the backend works out (ADR-019).
import { create } from "zustand";

import { api } from "../contract/api";
import type { RunCandidate } from "../contract/generated/RunCandidate";
import type { RunChoice } from "../contract/generated/RunChoice";
import type { RunTarget } from "../contract/generated/RunTarget";
import * as actions from "../state/actions";
import type { OpenDocument } from "../state/documents";
import { activeDocument, useWorkbench, type BottomTab } from "../state/store";
import { isRunnable, resolveRunTarget, type ImplicitTarget, type RunAction, type TargetQuestions } from "./runState";

interface RunState {
  /** What the file at `targetPath` runs as; null for a document of a project or while it is not known. */
  target: RunTarget | null;
  targetPath: string | null;
  /** Between the press and the backend's answer: the save, the question and the start of the task. */
  starting: boolean;
  /** The question on screen. */
  pick: { target: ImplicitTarget; answer: (candidate: RunCandidate | null) => void } | null;
}

export const useRun = create<RunState>()(() => ({ target: null, targetPath: null, starting: false, pick: null }));

const get = useWorkbench.getState;

type FileTask = (path: string, configuration: string, choice: RunChoice | null) => Promise<number>;

const TASK: Record<RunAction, { kind: "run" | "debug" | "build"; tab: BottomTab; file: FileTask }> = {
  run: { kind: "run", tab: "console", file: (...task) => api.runFile(...task) },
  debug: { kind: "debug", tab: "debug", file: (...task) => api.debugFile(...task) },
  build: { kind: "build", tab: "output", file: (...task) => api.buildFile(...task) },
};

/** A file opened on its own has no configurations to choose from. */
const IMPLICIT_CONFIGURATION = "debug";

/** Shows the quick pick and resolves with the user's answer. */
function ask(target: ImplicitTarget): Promise<RunCandidate | null> {
  return new Promise((resolve) => {
    const answer = (candidate: RunCandidate | null) => {
      useRun.setState({ pick: null });
      resolve(candidate);
    };
    useRun.setState({ pick: { target, answer } });
  });
}

const questions: TargetQuestions = {
  describe: (path) => api.describeRunTarget(path),
  remember: (path, toolchain, targetProfile) => api.rememberRunChoice(path, toolchain, targetProfile),
  ask,
};

/** Resolves once the task of the open project was started, or refused. */
function projectTask(action: RunAction): Promise<void> {
  if (action === "build") return actions.buildProject();
  if (action === "run") return actions.runProject();
  return actions.debugStartOrContinue();
}

async function start(action: RunAction, forProject: boolean) {
  const state = get();
  const active = activeDocument(state);
  if (!active || !isRunnable(active.name)) {
    // The keyboard still works on the open project from any of its documents.
    if (state.project) return projectTask(action);
    return actions.setStatus(active ? "run.button.notRunnable" : "run.button.noFile");
  }
  // "Build Project" builds the project that is open, also while a file from outside it is in the editor.
  if (forProject && state.project && active.projectRoot === null) return projectTask(action);
  if (!(await actions.saveBeforeTask())) return;
  // Saving a new document reopens it under the name it was given.
  const document = activeDocument(get());
  if (!document || document.untitled || !isRunnable(document.name)) return;
  if (document.projectRoot !== null) return projectTask(action);
  const resolved = await resolveRunTarget(document.path, questions);
  if (!resolved) return;
  const { target, choice, problem } = resolved;
  useRun.setState({ target, targetPath: document.path });
  if (target.kind === "implicit" && !target.starts) return actions.setStatus("run.button.noStart");
  actions.showBottomTab(TASK[action].tab);
  actions.taskStarted(TASK[action].kind, await TASK[action].file(document.path, IMPLICIT_CONFIGURATION, choice));
  // Said last, so the start of the task does not replace it: the pick was used, and not kept.
  if (problem) actions.setStatus("status.task.failed", actions.errorMessage(problem));
}

/**
 * Runs, debugs or builds the file the user is looking at. One session at a time: nothing starts while a
 * task runs or another press is still being served, when a document cannot be saved, or when the user
 * closes the question without answering. `forProject` is for the commands that name the project.
 */
export async function runActive(action: RunAction, forProject = false) {
  if (get().task || useRun.getState().starting) return;
  useRun.setState({ starting: true });
  try {
    await start(action, forProject);
  } catch (error) {
    actions.setStatus("status.task.failed", actions.errorMessage(error));
  } finally {
    useRun.setState({ starting: false });
  }
}

/** F5: continues the debug session that runs, or starts one for the active file. */
export function debugActiveOrContinue(): Promise<void> {
  return get().task?.kind === "debug" ? actions.debugStartOrContinue() : runActive("debug");
}

/**
 * Ctrl+Shift+F5: stops the debug session and, once it has ended, debugs again from the start what the
 * user is looking at.
 */
export async function restartDebugging() {
  const { task } = get();
  if (task?.kind !== "debug" || useRun.getState().starting) return;
  useRun.setState({ starting: true });
  try {
    await api.stopTask(task.id);
    await new Promise<void>((ended) => {
      const leave = useWorkbench.subscribe((state) => {
        if (state.task !== null) return;
        leave();
        ended();
      });
      if (get().task === null) (leave(), ended());
    });
  } catch (error) {
    return actions.setStatus("status.task.failed", actions.errorMessage(error));
  } finally {
    useRun.setState({ starting: false });
  }
  await runActive("debug");
}

/** Asks again how the active file is built, and remembers the new answer. */
export async function changeRunChoice() {
  const { target, targetPath, pick } = useRun.getState();
  if (target?.kind !== "implicit" || targetPath === null || pick) return;
  const answer = await ask(target);
  if (!answer) return;
  try {
    const remembered = await api.rememberRunChoice(targetPath, answer.toolchain, answer.targetProfile);
    if (useRun.getState().targetPath === targetPath) useRun.setState({ target: remembered });
  } catch (error) {
    actions.setStatus("status.task.failed", actions.errorMessage(error));
  }
}

/** Asks the backend what the document would run as, for the label beside the button. */
export async function refreshRunTarget(document: OpenDocument | null) {
  const loose = document && document.projectRoot === null && !document.untitled && isRunnable(document.name);
  if (!loose) return useRun.setState({ target: null, targetPath: null });
  const target = await api.describeRunTarget(document.path).catch(() => null);
  // The answer for a document the user already left is dropped.
  if (activeDocument(get())?.key === document.key) useRun.setState({ target, targetPath: document.path });
}
