// The activity bar, the side bar it switches and the debug side bar on the right.
import { ArrowDownToLine, ArrowUpFromLine, BookOpen, Bug, CornerDownRight, Files, Languages, Pause, Play, RotateCcw, Square, SunMoon } from "lucide-react";
import { useCallback, useEffect, useState, type ReactNode } from "react";

import { api } from "../contract/api";
import { useT, type MessageKey } from "../i18n";
import { AcademicPanel } from "../panels/AcademicPanel";
import { DisassemblyView, MemoryView, RegistersView, StackView } from "../panels/DebugViews";
import { drivenElsewhere, sessionCan } from "../panels/debugFormat";
import { ExplorerPanel } from "../panels/ExplorerPanel";
import { OutlinePanel } from "../panels/OutlinePanel";
import * as actions from "../state/actions";
import { activeDocument, useWorkbench, type DebugTab, type SideView } from "../state/store";
import { runCommand, withShortcut } from "../commands/workbenchCommands";
import { activityTarget, toggleOutlineSection } from "./chrome";
import { SideSection } from "./SideSection";
import { ExplorerSkeleton } from "./Skeleton";
import { Tabs } from "./Tabs";

/** The outline is a section of the Explorer, as in VS Code, so the two share one place in the bar. */
const VIEWS: Array<{ view: SideView; shows: SideView[]; label: MessageKey; icon: ReactNode }> = [
  { view: "explorer", shows: ["explorer", "outline"], label: "activity.explorer", icon: <Files size={22} strokeWidth={1.5} /> },
  { view: "academic", shows: ["academic"], label: "activity.academic", icon: <BookOpen size={22} strokeWidth={1.5} /> },
];

export function ActivityBar() {
  const t = useT();
  const layout = useWorkbench((state) => state.layout);
  const action = (command: string, label: MessageKey, icon: ReactNode, active = false) => (
    <button
      className={`activity-item${active ? " active" : ""}`}
      title={withShortcut(t(label), command)}
      aria-label={t(label)}
      onClick={() => runCommand(command)}
    >
      {icon}
    </button>
  );
  return (
    <nav className="activity-bar">
      {VIEWS.map(({ view, shows, label, icon }) => (
        <button
          key={view}
          className={`activity-item${layout.sideBarVisible && shows.includes(layout.sideView) ? " active" : ""}`}
          title={withShortcut(t(label), `view.${view}`)}
          aria-label={t(label)}
          onClick={() => actions.toggleSideView(activityTarget(shows, layout.sideView, view))}
        >
          {icon}
        </button>
      ))}
      {action("view.toggleDebugBar", "panel.debug.title", <Bug size={22} strokeWidth={1.5} />, layout.debugBarVisible)}
      <span className="activity-spacer" />
      {action("view.toggleTheme", "action.toggleTheme", <SunMoon size={20} strokeWidth={1.5} />)}
      {action("view.switchLanguage", "action.switchLanguage", <Languages size={20} strokeWidth={1.5} />)}
    </nav>
  );
}

export function SideBar() {
  const t = useT();
  const view = useWorkbench((state) => state.layout.sideView);
  const project = useWorkbench((state) => state.project);
  const folder = useWorkbench((state) => state.folder);
  const outline = useWorkbench((state) => state.outline);
  const active = useWorkbench(activeDocument);
  const explorerRevision = useWorkbench((state) => state.explorerRevision);
  // Until the last session is back, the folder it had open is on its way.
  const starting = useWorkbench((state) => state.starting);
  const [outlineOpen, setOutlineOpen] = useState(false);

  const root = (project ?? folder)?.root;
  const loadDirectory = useCallback((path: string) => (root ? api.listDirectory(root, path) : Promise.resolve([])), [root]);

  const toggleOutline = () => {
    const next = toggleOutlineSection(outlineOpen, view);
    setOutlineOpen(next.open);
    if (next.sideView !== view) useWorkbench.getState().setLayout({ sideView: next.sideView });
  };

  // "Show Outline" opens the Explorer with its outline section unfolded.
  useEffect(() => {
    if (view === "outline") setOutlineOpen(true);
  }, [view]);

  return (
    <aside className="side-bar">
      <div className="side-title">{t(view === "academic" ? "activity.academic" : "activity.explorer")}</div>
      <div className="side-body">
        {view !== "academic" && starting && !root && <ExplorerSkeleton />}
        {view !== "academic" && !(starting && !root) && (
          <>
            <ExplorerPanel
              folder={project ?? folder}
              plain={folder !== null}
              activePath={actions.entryPath(active)}
              revision={explorerRevision}
              loadDirectory={loadDirectory}
              onOpenFile={(path) => void actions.openEntry(path)}
              onOpenProject={() => runCommand("file.openProject")}
              onSetUp={() => folder && void actions.showFolderSetup(folder.root)}
              onProperties={() => runCommand("project.properties")}
            />
            <SideSection title={t("activity.outline")} open={outlineOpen} onToggle={toggleOutline}>
              <OutlinePanel
                items={outline}
                onSelect={(item) => active && actions.openLocation({ path: active.path, line: item.line, column: item.column, length: null })}
              />
            </SideSection>
          </>
        )}
        {view === "academic" && <AcademicPanel />}
      </div>
    </aside>
  );
}

const DEBUG_TABS: Array<{ id: DebugTab; label: MessageKey; hint: MessageKey }> = [
  { id: "registers", label: "debug.tab.registers", hint: "debug.tab.registers.hint" },
  { id: "memory", label: "debug.tab.memory", hint: "debug.tab.memory.hint" },
  { id: "stack", label: "debug.tab.stack", hint: "debug.tab.stack.hint" },
  { id: "disassembly", label: "debug.tab.disassembly", hint: "debug.tab.disassembly.hint" },
];

function DebugControls() {
  const t = useT();
  const phase = useWorkbench((state) => state.debugPhase);
  const views = useWorkbench((state) => state.debugViews);
  // The buttons follow what the session can do, once it has said so.
  const paused = phase === "paused";
  const steps = paused && sessionCan(views, "step");
  const control = (command: string, label: MessageKey, icon: ReactNode, enabled: boolean, className = "") => (
    <button className={`icon-button ${className}`} title={withShortcut(t(label), command)} aria-label={t(label)} disabled={!enabled} onClick={() => runCommand(command)}>
      {icon}
    </button>
  );
  return (
    <div className="debug-controls">
      {control("run.debug", phase === "idle" ? "menu.run.debug" : "menu.run.resume", <Play size={16} />, phase !== "running", "run-action")}
      {control("run.pause", "menu.run.pause", <Pause size={16} />, phase === "running" && sessionCan(views, "pause"))}
      {control("run.stepOver", "menu.run.stepOver", <CornerDownRight size={16} />, steps)}
      {control("run.stepInto", "menu.run.stepInto", <ArrowDownToLine size={16} />, steps)}
      {control("run.stepOut", "menu.run.stepOut", <ArrowUpFromLine size={16} />, steps)}
      {control("run.restart", "menu.run.restart", <RotateCcw size={15} />, phase !== "idle")}
      {control("run.stop", "menu.run.stop", <Square size={14} />, phase !== "idle", "stop-action")}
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
  const t = useT();

  return (
    <aside className="debug-bar">
      <div className="pane-header">
        <Tabs tabs={DEBUG_TABS} active={tab} onSelect={(debugTab) => setLayout({ debugTab })} />
      </div>
      <DebugControls />
      {drivenElsewhere(views) && <p className="hint debug-notice">{t("debugger.external.notice")}</p>}
      <div className="side-body">
        {tab === "registers" && <RegistersView registers={registers} changes={registerChanges} />}
        {tab === "memory" && (
          <MemoryView memory={views.memory} segmented={views.memoryAddressing === "segmented"} registers={registers} canRead={paused && sessionCan(views, "memory")} onRead={(address, length) => void actions.readMemory(address, length)} />
        )}
        {tab === "stack" && <StackView frames={views.stack} />}
        {tab === "disassembly" && <DisassemblyView lines={views.disassembly} />}
      </div>
    </aside>
  );
}
