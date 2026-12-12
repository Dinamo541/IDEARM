import { useEffect, useMemo } from "react";

import { CodeEditor } from "../editor/CodeEditor";
import { localizeDiagnostic } from "../editor/markers";
import { RunToolbar } from "../run/RunToolbar";
import * as actions from "../state/actions";
import { buildProblemsShown, samePath } from "../state/documents";
import { breakpointLines } from "../state/session";
import { activeDocument, useWorkbench } from "../state/store";
import { Breadcrumbs } from "./Breadcrumbs";
import { EditorTabs } from "./EditorTabs";
import { EditorSkeleton } from "./Skeleton";
import { Welcome } from "./Welcome";

/** Document tabs, the breadcrumbs of the active document and the editor, or the welcome page with nothing open. */
export function EditorArea() {
  const documents = useWorkbench((state) => state.documents);
  const active = useWorkbench(activeDocument);
  const theme = useWorkbench((state) => state.theme);
  const locale = useWorkbench((state) => state.locale);
  const wordWrap = useWorkbench((state) => state.layout.wordWrap);
  const minimap = useWorkbench((state) => state.layout.minimap);
  const lint = useWorkbench((state) => (active ? state.lintDiagnostics[active.key] : undefined));
  const buildDiagnostics = useWorkbench((state) => state.buildDiagnostics);
  const allBreakpoints = useWorkbench((state) => state.breakpoints);
  const debugLocation = useWorkbench((state) => state.debugLocation);
  const outline = useWorkbench((state) => state.outline);
  const cursorLine = useWorkbench((state) => state.cursor.line);
  const starting = useWorkbench((state) => state.starting);

  const activePath = active?.path;
  // The markers of the editor speak the language of the UI.
  const diagnostics = useMemo(
    () =>
      [
        ...(lint ?? []),
        // The linter's warnings about this document are the live ones above.
        ...buildProblemsShown(buildDiagnostics, active ? [active] : []).filter(
          (diagnostic) => activePath && diagnostic.location && samePath(diagnostic.location.path, activePath),
        ),
      ].map((diagnostic) => localizeDiagnostic(locale, diagnostic)),
    [lint, buildDiagnostics, active, activePath, locale],
  );
  const breakpoints = useMemo(() => (activePath ? breakpointLines(allBreakpoints, activePath) : []), [allBreakpoints, activePath]);
  const disabledBreakpoints = useMemo(
    () => (activePath ? breakpointLines(allBreakpoints, activePath, false) : []),
    [allBreakpoints, activePath],
  );
  const executionLine = debugLocation && activePath && samePath(debugLocation.file, activePath) ? debugLocation.line : null;

  useEffect(() => {
    actions.analyzeSoon(active);
    // Only a switch of document asks again; edits schedule their own analysis.
  }, [active?.key]);

  if (!active) {
    return (
      <main className="editor-area">
        {/* The same strip as with a document open, so Run is there, disabled, and says why. */}
        <div className="editor-header">
          <div className="editor-actions">
            <RunToolbar />
          </div>
        </div>
        {/* While the last session comes back, the files it had open are on their way: no welcome page yet. */}
        {starting ? <EditorSkeleton /> : <Welcome />}
      </main>
    );
  }

  return (
    <main className="editor-area">
      <div className="editor-header">
        <EditorTabs
          documents={documents}
          activeKey={active.key}
          onSelect={(activeKey) => useWorkbench.setState({ activeKey })}
          onClose={actions.requestClose}
        />
        {/* Run, Debug and Build of the active file, at the right end of the strip. */}
        <div className="editor-actions">
          <RunToolbar />
        </div>
      </div>
      <Breadcrumbs
        document={active}
        outline={outline}
        line={cursorLine}
        onJump={(symbol) => {
          actions.openLocation({ path: active.path, line: symbol.line, column: symbol.column, length: null });
          requestAnimationFrame(() => actions.editorHandle.current?.focus());
        }}
      />
      <div className="editor-host">
        <CodeEditor
          ref={(handle) => {
            actions.editorHandle.current = handle;
          }}
          document={{ projectRoot: active.projectRoot, path: active.path, untitled: active.untitled, text: active.savedText }}
          theme={theme}
          diagnostics={diagnostics}
          breakpoints={breakpoints}
          disabledBreakpoints={disabledBreakpoints}
          executionLine={executionLine}
          wordWrap={wordWrap}
          minimap={minimap}
          onChange={(text) => actions.documentChanged(active, text)}
          onCursorChange={(cursor) => actions.caretMoved(active.key, cursor)}
          onToggleBreakpoint={(line) => actions.toggleBreakpointAt(active, line)}
        />
      </div>
    </main>
  );
}
