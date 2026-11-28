// One-click Run of the active file: save, then build, then run. A document of the open project runs the
// project; a file opened on its own runs as an implicit project, which the backend works out (ADR-019).
import { create } from "zustand";

import { api } from "../contract/api";
import type { RunCandidate } from "../contract/generated/RunCandidate";
import type { RunTarget } from "../contract/generated/RunTarget";
import * as actions from "../state/actions";
import type { OpenDocument } from "../state/documents";
import { activeDocument, useWorkbench, type BottomTab } from "../state/store";
import { isRunnable, resolveRunTarget, type ImplicitTarget, type RunAction } from "./runState";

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

const TASK: Record<RunAction, { kind: "run" | "debug" | "build"; tab: BottomTab; file: (path: string, configuration: string) => Promise<number> }> = {
  run: { kind: "run", tab: "console", file: api.runFile },
  debug: { kind: "debug", tab: "debug", file: api.debugFile },
  build: { kind: "build", tab: "output", file: api.buildFile },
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

function projectTask(action: RunAction) {
  if (action === "build") return actions.buildProject();
  if (action === "run") return actions.runProject();
  return actions.debugStartOrContinue();
}

/**
 * Runs, debugs or builds the file the user is looking at. Nothing starts while a session runs, when a
 * document cannot be saved, or when the user closes the question without answering.
 */
export async function runActive(action: RunAction) {
  const state = get();
  if (state.task || useRun.getState().starting) return;
  const active = activeDocument(state);
  if (!active || !isRunnable(active.name)) {
    // The keyboard still works on the open project from any of its documents.
    if (state.project) return projectTask(action);
    return actions.setStatus(active ? "run.button.notRunnable" : "run.button.noFile");
  }
  useRun.setState({ starting: true });
  try {
    if (!(await actions.saveBeforeTask())) return;
    // Saving a new document reopens it under the name it was given.
    const document = activeDocument(get());
    if (!document || document.untitled || !isRunnable(document.name)) return;
    if (document.projectRoot !== null) return await projectTask(action);
    const target = await resolveRunTarget(document.path, {
      describe: api.describeRunTarget,
      remember: api.rememberRunChoice,
      ask,
    });
    if (!target) return;
    useRun.setState({ target, targetPath: document.path });
    actions.showBottomTab(TASK[action].tab);
    actions.taskStarted(TASK[action].kind, await TASK[action].file(document.path, IMPLICIT_CONFIGURATION));
  } catch (error) {
    actions.setStatus("status.task.failed", actions.errorMessage(error));
  } finally {
    useRun.setState({ starting: false });
  }
}

/** F5: continues the debug session that runs, or starts one for the active file. */
export function debugActiveOrContinue() {
  if (get().task?.kind === "debug") actions.debugStartOrContinue();
  else void runActive("debug");
}

/** Asks the backend what the document would run as, for the label beside the button. */
export async function refreshRunTarget(document: OpenDocument | null) {
  const loose = document && document.projectRoot === null && !document.untitled && isRunnable(document.name);
  if (!loose) return useRun.setState({ target: null, targetPath: null });
  const target = await api.describeRunTarget(document.path).catch(() => null);
  // The answer for a document the user already left is dropped.
  if (activeDocument(get())?.key === document.key) useRun.setState({ target, targetPath: document.path });
}
