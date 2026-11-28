// The activity bar, the side bar it switches and the debug side bar on the right.
import { ArrowDownToLine, ArrowUpFromLine, BookOpen, Bug, CornerDownRight, FolderTree, ListTree, Pause, Play, Square } from "lucide-react";
import { useCallback, type ReactNode } from "react";

import { api } from "../contract/api";
import { useT, type MessageKey } from "../i18n";
import { AcademicPanel } from "../panels/AcademicPanel";
import { DisassemblyView, MemoryView, RegistersView, StackView } from "../panels/DebugViews";
import { ExplorerPanel } from "../panels/ExplorerPanel";
import { OutlinePanel } from "../panels/OutlinePanel";
import * as actions from "../state/actions";
import { activeDocument, useWorkbench, type DebugTab, type SideView } from "../state/store";
import { runCommand } from "../commands/workbenchCommands";
import { Tabs } from "./Tabs";

const VIEWS: Array<{ view: SideView; label: MessageKey; title: MessageKey; icon: ReactNode }> = [
  { view: "explorer", label: "activity.explorer", title: "explorer.title", icon: <FolderTree size={20} /> },
  { view: "outline", label: "activity.outline", title: "outline.title", icon: <ListTree size={20} /> },
  { view: "academic", label: "activity.academic", title: "academic.title", icon: <BookOpen size={20} /> },
];

export function ActivityBar() {
  const t = useT();
  const layout = useWorkbench((state) => state.layout);
  return (
    <nav className="activity-bar">
      {VIEWS.map(({ view, label, icon }) => (
        <button
          key={view}
          className={`activity-item${layout.sideBarVisible && layout.sideView === view ? " active" : ""}`}
          title={t(label)}
          aria-label={t(label)}
          onClick={() => actions.toggleSideView(view)}
        >
          {icon}
        </button>
      ))}
      <button
        className={`activity-item${layout.debugBarVisible ? " active" : ""}`}
        title={t("panel.debug.title")}
        aria-label={t("panel.debug.title")}
        onClick={() => runCommand("view.toggleDebugBar")}
      >
        <Bug size={20} />
      </button>
    </nav>
  );
}

const SEARCH_LIMIT = 30;

export function SideBar() {
  const t = useT();
  const view = useWorkbench((state) => state.layout.sideView);
  const project = useWorkbench((state) => state.project);
  const outline = useWorkbench((state) => state.outline);
  const knowledgeEntry = useWorkbench((state) => state.knowledgeEntry);
  const active = useWorkbench(activeDocument);

  const root = project?.root;
  const loadDirectory = useCallback((path: string) => (root ? api.listDirectory(root, path) : Promise.resolve([])), [root]);
  const locale = useWorkbench((state) => state.locale);
  const search = useCallback((query: string) => api.searchKnowledge(query, SEARCH_LIMIT, locale), [locale]);

  return (
    <aside className="side-bar">
      <div className="side-title">{t(VIEWS.find((candidate) => candidate.view === view)!.title)}</div>
      <div className="side-body">
        {view === "explorer" && (
          <ExplorerPanel
            project={project}
            activePath={active && active.projectRoot === root ? active.path : null}
            loadDirectory={loadDirectory}
            onOpenFile={(path) => void actions.openFile(root ?? null, path)}
            onOpenProject={() => runCommand("file.openProject")}
          />
        )}
        {view === "outline" && (
          <OutlinePanel
            items={outline}
            onSelect={(item) => active && actions.openLocation({ path: active.path, line: item.line, column: item.column, length: null })}
          />
        )}
        {view === "academic" && (
          <AcademicPanel
            search={search}
            entry={knowledgeEntry}
            onOpen={(id) => void actions.openKnowledgeEntry(id)}
            onBack={() => useWorkbench.setState({ knowledgeEntry: null })}
          />
        )}
      </div>
    </aside>
  );
}

const DEBUG_TABS: Array<{ id: DebugTab; label: MessageKey }> = [
  { id: "registers", label: "debug.tab.registers" },
  { id: "memory", label: "debug.tab.memory" },
  { id: "stack", label: "debug.tab.stack" },
  { id: "disassembly", label: "debug.tab.disassembly" },
];

function DebugControls() {
  const t = useT();
  const phase = useWorkbench((state) => state.debugPhase);
  const paused = phase === "paused";
  const control = (command: string, label: MessageKey, icon: ReactNode, enabled: boolean, className = "") => (
    <button className={`icon-button ${className}`} title={t(label)} aria-label={t(label)} disabled={!enabled} onClick={() => runCommand(command)}>
      {icon}
    </button>
  );
  return (
    <div className="debug-controls">
      {control("run.debug", phase === "idle" ? "menu.run.debug" : "menu.run.resume", <Play size={15} />, phase !== "running", "run-action")}
      {control("run.pause", "menu.run.pause", <Pause size={15} />, phase === "running")}
      {control("run.stepOver", "menu.run.stepOver", <CornerDownRight size={15} />, paused)}
      {control("run.stepInto", "menu.run.stepInto", <ArrowDownToLine size={15} />, paused)}
      {control("run.stepOut", "menu.run.stepOut", <ArrowUpFromLine size={15} />, paused)}
      {control("run.stop", "menu.run.stop", <Square size={13} />, phase !== "idle", "stop-action")}
    </div>
  );
}

/** Registers, memory, stack and disassembly of the paused program. */
export function DebugBar() {
  const tab = useWorkbench((state) => state.layout.debugTab);
  const setLayout = useWorkbench((state) => state.setLayout);
  const registers = useWorkbench((state) => state.registers);
  const registerChanges = useWorkbench((state) => state.registerChanges);
  const views = useWorkbench((state) => state.debugViews);
  const paused = useWorkbench((state) => state.debugPhase === "paused");

  return (
    <aside className="debug-bar">
      <div className="pane-header">
        <Tabs tabs={DEBUG_TABS} active={tab} onSelect={(debugTab) => setLayout({ debugTab })} />
      </div>
      <DebugControls />
      <div className="side-body">
        {tab === "registers" && <RegistersView registers={registers} changes={registerChanges} />}
        {tab === "memory" && (
          <MemoryView memory={views.memory} segmented={views.memoryAddressing === "segmented"} canRead={paused} onRead={(address, length) => void actions.readMemory(address, length)} />
        )}
        {tab === "stack" && <StackView frames={views.stack} />}
        {tab === "disassembly" && <DisassemblyView lines={views.disassembly} />}
      </div>
    </aside>
  );
}
