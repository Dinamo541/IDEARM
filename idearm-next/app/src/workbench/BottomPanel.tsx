import { Hammer, SquareTerminal, X } from "lucide-react";
import { useMemo } from "react";

import { api } from "../contract/api";
import type { Diagnostic } from "../contract/generated/Diagnostic";
import { useT, type MessageKey } from "../i18n";
import { DebugPanel } from "../panels/DebugPanel";
import { ConsolePanel, OutputPanel } from "../panels/OutputPanel";
import { ProblemsPanel } from "../panels/ProblemsPanel";
import { TerminalPanel } from "../panels/TerminalPanel";
import { useRunNote } from "../run/RunToolbar";
import * as actions from "../state/actions";
import { programEnding } from "../panels/buildSummary";
import { buildProblemsShown } from "../state/documents";
import { useWorkbench, type BottomTab, type WorkbenchState } from "../state/store";
import { Tabs } from "./Tabs";

/** Live-validation diagnostics of every open document, then what the last build reported. */
export function useAllDiagnostics(): Diagnostic[] {
  const lint = useWorkbench((state: WorkbenchState) => state.lintDiagnostics);
  const build = useWorkbench((state: WorkbenchState) => state.buildDiagnostics);
  const documents = useWorkbench((state: WorkbenchState) => state.documents);
  return useMemo(() => [...Object.values(lint).flat(), ...buildProblemsShown(build, documents)], [lint, build, documents]);
}

/** Problems, Build Log, Debug Console and Terminal, as text tabs. */
export const TABS: Array<{ id: BottomTab; label: MessageKey; hint: MessageKey; command: string }> = [
  { id: "problems", label: "panel.problems.title", hint: "panel.problems.hint", command: "view.problems" },
  { id: "output", label: "panel.build.title", hint: "panel.build.hint", command: "view.output" },
  { id: "console", label: "panel.console.title", hint: "panel.console.hint", command: "view.console" },
  { id: "terminal", label: "panel.terminal.title", hint: "panel.terminal.hint", command: "view.terminal" },
  { id: "debug", label: "panel.debug.title", hint: "panel.debug.hint", command: "view.debugger" },
];

/**
 * The tabs to show. The Debugger tab, with the breakpoints and the call stack, joins the four while a debug
 * session is live or while it is the one selected.
 */
export function visibleTabs(active: BottomTab, debugging: boolean) {
  return TABS.filter((tab) => tab.id !== "debug" || debugging || active === "debug");
}

/** What the program printed, then the line that says how it ended, on a line of its own. */
export function consoleText(output: string, ending: string | null): string {
  if (!ending) return output;
  const separator = output === "" || output.endsWith("\n") ? "" : "\n";
  return `${output}${separator}${ending}\n`;
}

export function BottomPanel() {
  const t = useT();
  const tab = useWorkbench((state) => state.layout.bottomTab);
  const setLayout = useWorkbench((state) => state.setLayout);
  const buildLog = useWorkbench((state) => state.buildLog);
  const buildOutcome = useWorkbench((state) => state.buildOutcome);
  const programOutput = useWorkbench((state) => state.programOutput);
  const programSession = useWorkbench((state) => state.programSession);
  const locale = useWorkbench((state) => state.locale);
  const task = useWorkbench((state) => state.task);
  const waitingForInput = useWorkbench((state) => state.waitingForInput);
  const breakpoints = useWorkbench((state) => state.breakpoints);
  const callStack = useWorkbench((state) => state.debugViews.callStack);
  const watches = useWorkbench((state) => state.watches);
  const watchValues = useWorkbench((state) => state.debugViews.watchValues);
  const paused = useWorkbench((state) => state.debugPhase === "paused");
  const projectRoot = useWorkbench((state) => state.project?.root);
  const diagnostics = useAllDiagnostics();
  const runNote = useRunNote();
  const debugging = useWorkbench((state) => state.debugPhase !== "idle");
  const tabs = visibleTabs(tab, debugging).map((entry) => (entry.id === "problems" ? { ...entry, count: diagnostics.length } : entry));
  const programTask = task && task.kind !== "build" ? task : null;

  return (
    <section className="bottom-panel" aria-label={t("panel.label")}>
      <div className="pane-header">
        <Tabs tabs={tabs} active={tab} onSelect={(bottomTab) => setLayout({ bottomTab })} />
        <div className="pane-actions">
          <button className="icon-button" title={t("dialog.close")} aria-label={t("dialog.close")} onClick={() => setLayout({ bottomVisible: false })}>
            <X size={16} />
          </button>
        </div>
      </div>
      <div className="pane-body">
        {tab === "problems" && (
          <ProblemsPanel
            diagnostics={diagnostics}
            onOpen={actions.openLocation}
            onShowInAcademicCenter={(reference) => void actions.openKnowledgeEntry(reference)}
            onOpenToolDoctor={() => void actions.showToolDoctor()}
          />
        )}
        {tab === "output" && (
          <OutputPanel text={buildLog} icon={<Hammer size={22} />} building={task?.kind === "build"} outcome={buildOutcome} />
        )}
        {tab === "console" && (
          <ConsolePanel
            text={consoleText(programOutput, programEnding(locale, programSession))}
            note={runNote}
            icon={<SquareTerminal size={22} />}
            acceptsInput={programTask !== null}
            waitingForInput={waitingForInput}
            onSend={(text) => programTask && void api.sendProgramInput(programTask.id, text).catch(() => undefined)}
          />
        )}
        {tab === "terminal" && <TerminalPanel />}
        {tab === "debug" && (
          <DebugPanel
            breakpoints={breakpoints}
            callStack={callStack}
            watches={watches}
            watchValues={paused ? watchValues : {}}
            onOpen={actions.openLocation}
            onEnableBreakpoint={actions.setBreakpointEnabled}
            onClearBreakpoints={actions.clearBreakpoints}
            onAddWatch={actions.addWatch}
            onRemoveWatch={actions.removeWatch}
            onRemoveBreakpoint={(breakpoint) =>
              actions.toggleBreakpointAt({ projectRoot: projectRoot ?? null, path: breakpoint.path }, breakpoint.line)
            }
          />
        )}
      </div>
    </section>
  );
}
