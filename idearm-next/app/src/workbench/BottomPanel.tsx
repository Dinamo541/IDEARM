import { Bug, Hammer, SquareChevronRight, SquareTerminal, TriangleAlert, X } from "lucide-react";
import { useEffect, useMemo, type ReactNode } from "react";

import { api } from "../contract/api";
import type { Diagnostic } from "../contract/generated/Diagnostic";
import { useT, type MessageKey } from "../i18n";
import { DebugPanel } from "../panels/DebugPanel";
import { ConsolePanel, OutputPanel } from "../panels/OutputPanel";
import { ProblemsPanel } from "../panels/ProblemsPanel";
import { TerminalPanel } from "../panels/TerminalPanel";
import { useRunNote } from "../run/RunToolbar";
import * as actions from "../state/actions";
import { useWorkbench, type BottomTab, type WorkbenchState } from "../state/store";
import { Tabs } from "./Tabs";

/** Live-validation diagnostics of every open document, then what the last build reported. */
export function useAllDiagnostics(): Diagnostic[] {
  const lint = useWorkbench((state: WorkbenchState) => state.lintDiagnostics);
  const build = useWorkbench((state: WorkbenchState) => state.buildDiagnostics);
  return useMemo(() => [...Object.values(lint).flat(), ...build], [lint, build]);
}

const TABS: Array<{ id: BottomTab; label: MessageKey; icon: ReactNode }> = [
  { id: "problems", label: "panel.problems.title", icon: <TriangleAlert size={14} /> },
  { id: "output", label: "panel.build.title", icon: <Hammer size={14} /> },
  { id: "console", label: "panel.console.title", icon: <SquareTerminal size={14} /> },
  { id: "terminal", label: "panel.terminal.title", icon: <SquareChevronRight size={14} /> },
  { id: "debug", label: "panel.debug.title", icon: <Bug size={14} /> },
];

export function BottomPanel() {
  const t = useT();
  const tab = useWorkbench((state) => state.layout.bottomTab);
  const setLayout = useWorkbench((state) => state.setLayout);
  const buildLog = useWorkbench((state) => state.buildLog);
  const buildOutcome = useWorkbench((state) => state.buildOutcome);
  const programOutput = useWorkbench((state) => state.programOutput);
  const task = useWorkbench((state) => state.task);
  const waitingForInput = useWorkbench((state) => state.waitingForInput);
  const breakpoints = useWorkbench((state) => state.breakpoints);
  const callStack = useWorkbench((state) => state.debugViews.callStack);
  const projectRoot = useWorkbench((state) => state.project?.root);
  const terminal = useWorkbench((state) => state.terminal);
  const diagnostics = useAllDiagnostics();
  const runNote = useRunNote();
  const tabs = TABS.map((entry) => (entry.id === "problems" ? { ...entry, count: diagnostics.length } : entry));
  const programTask = task && task.kind !== "build" ? task : null;

  // The shell starts the first time its tab is shown.
  const terminalWanted = tab === "terminal" && terminal.id === null;
  useEffect(() => {
    if (terminalWanted) void actions.startTerminal();
  }, [terminalWanted]);

  return (
    <section className="bottom-panel">
      <div className="pane-header">
        <Tabs tabs={tabs} active={tab} onSelect={(bottomTab) => setLayout({ bottomTab })} />
        <button className="icon-button" title={t("dialog.close")} aria-label={t("dialog.close")} onClick={() => setLayout({ bottomVisible: false })}>
          <X size={14} />
        </button>
      </div>
      <div className="pane-body">
        {tab === "problems" && (
          <ProblemsPanel
            diagnostics={diagnostics}
            onOpen={actions.openLocation}
            onShowInAcademicCenter={(reference) => void actions.openKnowledgeEntry(reference)}
          />
        )}
        {tab === "output" && (
          <OutputPanel text={buildLog} icon={<Hammer size={22} />} building={task?.kind === "build"} outcome={buildOutcome} />
        )}
        {tab === "console" && (
          <ConsolePanel
            text={programOutput}
            note={runNote}
            icon={<SquareTerminal size={22} />}
            acceptsInput={programTask !== null}
            waitingForInput={waitingForInput}
            onSend={(text) => programTask && void api.sendProgramInput(programTask.id, text).catch(() => undefined)}
          />
        )}
        {tab === "terminal" && (
          <TerminalPanel
            text={terminal.output}
            running={terminal.running}
            onWrite={actions.writeTerminal}
            onResize={actions.resizeTerminal}
            onRestart={() => void actions.startTerminal()}
            onClear={actions.clearTerminal}
          />
        )}
        {tab === "debug" && (
          <DebugPanel
            breakpoints={breakpoints}
            callStack={callStack}
            onOpen={actions.openLocation}
            onRemoveBreakpoint={(breakpoint) =>
              actions.toggleBreakpointAt({ projectRoot: projectRoot ?? null, path: breakpoint.path }, breakpoint.line)
            }
          />
        )}
      </div>
    </section>
  );
}
