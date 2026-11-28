import { BookOpen, ChevronRight, FileCodeCorner, FileText, FolderOpen, History, Search, X } from "lucide-react";
import { useEffect, useMemo, type ReactNode } from "react";

import logo from "../assets/idearm.svg";
import { commands, runCommand } from "../commands/workbenchCommands";
import { ASM_EXTENSIONS } from "../editor/asmLanguage";
import { CodeEditor } from "../editor/CodeEditor";
import { useT, type MessageKey } from "../i18n";
import { RunToolbar } from "../run/RunToolbar";
import * as actions from "../state/actions";
import { samePath } from "../state/documents";
import { breakpointLines } from "../state/session";
import { activeDocument, useWorkbench } from "../state/store";

function Welcome() {
  const t = useT();
  const card = (command: string, title: MessageKey, description: MessageKey, icon: ReactNode) => (
    <button className="welcome-card" onClick={() => runCommand(command)}>
      <span className="welcome-icon">{icon}</span>
      <span className="welcome-text">
        <strong>{t(title)}</strong>
        <span>{t(description)}</span>
      </span>
      <kbd>{commands.find((candidate) => candidate.id === command)?.keys?.[0]}</kbd>
    </button>
  );
  return (
    <div className="welcome">
      <img src={logo} alt="" width={72} height={72} />
      <h1>IDEARM</h1>
      <p className="welcome-subtitle">{t("welcome.subtitle")}</p>
      <div className="welcome-groups">
        <section>
          <h2>{t("welcome.start")}</h2>
          {card("file.openProject", "welcome.openProject", "welcome.openProject.description", <FolderOpen size={18} />)}
          {card("file.openFile", "welcome.openFile", "welcome.openFile.description", <FileText size={18} />)}
          {card("file.openRecent", "welcome.recent", "welcome.recent.description", <History size={18} />)}
        </section>
        <section>
          <h2>{t("welcome.discover")}</h2>
          {card("view.commandPalette", "welcome.commands", "welcome.commands.description", <Search size={18} />)}
          {card("view.academic", "welcome.dictionary", "welcome.dictionary.description", <BookOpen size={18} />)}
        </section>
      </div>
      <p className="welcome-footer">{t("welcome.footer")}</p>
    </div>
  );
}

/** Document tabs, the path of the active document and the editor, or the welcome screen with nothing open. */
export function EditorArea() {
  const t = useT();
  const documents = useWorkbench((state) => state.documents);
  const active = useWorkbench(activeDocument);
  const theme = useWorkbench((state) => state.theme);
  const wordWrap = useWorkbench((state) => state.layout.wordWrap);
  const minimap = useWorkbench((state) => state.layout.minimap);
  const lint = useWorkbench((state) => (active ? state.lintDiagnostics[active.key] : undefined));
  const buildDiagnostics = useWorkbench((state) => state.buildDiagnostics);
  const allBreakpoints = useWorkbench((state) => state.breakpoints);
  const debugLocation = useWorkbench((state) => state.debugLocation);

  const activePath = active?.path;
  const diagnostics = useMemo(
    () => [
      ...(lint ?? []),
      ...buildDiagnostics.filter((diagnostic) => activePath && diagnostic.location && samePath(diagnostic.location.path, activePath)),
    ],
    [lint, buildDiagnostics, activePath],
  );
  const breakpoints = useMemo(() => (activePath ? breakpointLines(allBreakpoints, activePath) : []), [allBreakpoints, activePath]);
  const executionLine = debugLocation && activePath && samePath(debugLocation.file, activePath) ? debugLocation.line : null;

  useEffect(() => {
    actions.analyzeSoon(active);
    // Only a switch of document asks again; edits schedule their own analysis.
  }, [active?.key]);

  if (!active) {
    return (
      <main className="editor-area">
        <Welcome />
      </main>
    );
  }

  return (
    <main className="editor-area">
      <div className="editor-tabs" role="tablist">
        {documents.map((document) => {
          const assembly = ASM_EXTENSIONS.some((extension) => document.name.toLowerCase().endsWith(extension));
          return (
            <div
              key={document.key}
              role="tab"
              aria-selected={document.key === active.key}
              className={`editor-tab${document.key === active.key ? " active" : ""}`}
              title={document.path}
              onClick={() => useWorkbench.setState({ activeKey: document.key })}
              onAuxClick={(event) => event.button === 1 && actions.requestClose(document.key)}
            >
              {assembly ? <FileCodeCorner size={15} className="icon-assembly" /> : <FileText size={15} />}
              <span>{document.name}</span>
              <button
                className={`tab-close${document.dirty ? " dirty" : ""}`}
                title={t("menu.file.close")}
                aria-label={t("menu.file.close")}
                onClick={(event) => {
                  event.stopPropagation();
                  actions.requestClose(document.key);
                }}
              >
                <X size={14} />
              </button>
            </div>
          );
        })}
        <RunToolbar />
      </div>
      <div className="breadcrumbs">
        {active.path.split(/[\\/]/).map((segment, index, segments) => (
          <span key={index}>
            {segment}
            {index < segments.length - 1 && <ChevronRight size={12} />}
          </span>
        ))}
      </div>
      <div className="editor-host">
        <CodeEditor
          ref={(handle) => {
            actions.editorHandle.current = handle;
          }}
          document={{ projectRoot: active.projectRoot, path: active.path, untitled: active.untitled, text: active.savedText }}
          theme={theme}
          diagnostics={diagnostics}
          breakpoints={breakpoints}
          executionLine={executionLine}
          wordWrap={wordWrap}
          minimap={minimap}
          onChange={(text) => actions.documentChanged(active, text)}
          onCursorChange={(cursor) => useWorkbench.setState({ cursor })}
          onToggleBreakpoint={(line) => actions.toggleBreakpointAt(active, line)}
        />
      </div>
    </main>
  );
}
