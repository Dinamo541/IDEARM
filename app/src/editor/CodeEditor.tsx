// The only component that touches Monaco. Everything else drives the editor through these props and the
// handle, so the workbench never depends on Monaco types.
import { useEffect, useImperativeHandle, useRef, useState, type Ref } from "react";

import { strokeOf } from "../commands/registry";
import type { Diagnostic } from "../contract/generated/Diagnostic";
import type { TextPosition } from "../contract/generated/TextPosition";
import { ghostBreakpointLine } from "./breakpointMargin";
import { diagnosticToMarker } from "./markers";
import { documentKey, type DocumentId } from "../state/documents";
import { caretOf, modelFor } from "./models";
import { monaco } from "./monacoSetup";
import { TEXT_OPTIONS } from "./textOptions";
import { MONACO_THEME, type ThemeName } from "./themes";
import "./editor.css";

const MARKER_OWNER = "idearm";

export interface EditorDocument extends DocumentId {
  /** Text the document opens with. Later edits live in the editor; read them with `getText`. */
  text: string;
}

export interface CodeEditorHandle {
  getText(): string;
  setText(text: string): void;
  revealLine(line: number, column?: number): void;
  focus(): void;
  /** The word the cursor is on, or null between words. */
  wordAtCursor(): string | null;
  /** Runs a built-in editor action, such as `actions.find` or `editor.action.gotoLine`. */
  runAction(actionId: string): void;
}

export interface CodeEditorProps {
  ref?: Ref<CodeEditorHandle>;
  /** The document shown. Changing it switches documents and keeps each one's undo history and scroll. */
  document: EditorDocument;
  theme: ThemeName;
  diagnostics: Diagnostic[];
  /** 1-based lines with a breakpoint in this document. */
  breakpoints: number[];
  /** 1-based lines whose breakpoint is disabled: it keeps its line and does not stop the program. */
  disabledBreakpoints?: number[];
  /** 1-based line the debugger is stopped on in this document, if any. */
  executionLine: number | null;
  wordWrap: boolean;
  minimap: boolean;
  onChange?: (text: string) => void;
  onCursorChange?: (position: TextPosition) => void;
  /** The user clicked the gutter of a line. */
  onToggleBreakpoint?: (line: number) => void;
}

export function CodeEditor(props: CodeEditorProps) {
  const { ref, document: shown, theme, diagnostics, breakpoints, disabledBreakpoints, executionLine, wordWrap, minimap } = props;
  const container = useRef<HTMLDivElement>(null);
  const editorRef = useRef<monaco.editor.IStandaloneCodeEditor | null>(null);
  const decorations = useRef<monaco.editor.IEditorDecorationsCollection | null>(null);
  const viewStates = useRef(new Map<string, monaco.editor.ICodeEditorViewState | null>());
  /** The line of the breakpoint margin under the pointer, or null while the pointer is elsewhere. */
  const [marginLine, setMarginLine] = useState<number | null>(null);
  const latest = useRef(props);
  useEffect(() => {
    latest.current = props;
  });

  useEffect(() => {
    const editor = monaco.editor.create(container.current!, {
      model: null,
      automaticLayout: true,
      fontFamily: "'JetBrains Mono', Consolas, monospace",
      fontSize: 14,
      lineHeight: 19,
      glyphMargin: true,
      renderLineHighlight: "all",
      scrollBeyondLastLine: false,
      smoothScrolling: true,
      fixedOverflowWidgets: true,
      ...TEXT_OPTIONS,
    });
    editorRef.current = editor;
    decorations.current = editor.createDecorationsCollection();
    // Every editor made after this one is the inside of a peek view. It is for reading: what is typed there
    // would reach no tab, and a file without a tab would lose it. The option is set once the inner editor is
    // built: while it is being built it still takes its options from this one.
    const peekViews = monaco.editor.onDidCreateEditor((inner) => queueMicrotask(() => inner.updateOptions({ readOnly: true })));

    editor.onDidChangeModelContent(() => latest.current.onChange?.(editor.getValue()));
    editor.onDidChangeCursorPosition((event) =>
      latest.current.onCursorChange?.({ line: event.position.lineNumber, column: event.position.column }),
    );
    editor.onMouseDown((event) => {
      const line = event.target.position?.lineNumber;
      if (line && event.target.type === monaco.editor.MouseTargetType.GUTTER_GLYPH_MARGIN) {
        latest.current.onToggleBreakpoint?.(line);
      }
    });
    editor.onMouseMove((event) => {
      const overMargin = event.target.type === monaco.editor.MouseTargetType.GUTTER_GLYPH_MARGIN;
      setMarginLine((overMargin && event.target.position?.lineNumber) || null);
    });
    editor.onMouseLeave(() => setMarginLine(null));
    // Ctrl+Shift+Z redoes, as Ctrl+Y does. It is taken here, before Monaco resolves its own bindings: on the
    // owner's machine Monaco's second binding of redo did not run while Ctrl+Y did (hand check W10).
    const node = container.current!;
    const redo = (event: KeyboardEvent) => {
      if (strokeOf(event) !== "Ctrl+Shift+Z" || !editor.hasTextFocus()) return;
      event.preventDefault();
      event.stopPropagation();
      editor.trigger("keyboard", "redo", null);
    };
    node.addEventListener("keydown", redo, true);
    // Monaco measures glyph widths when it starts; the bundled face may still be loading then.
    void document.fonts.ready.then(() => monaco.editor.remeasureFonts());

    return () => {
      node.removeEventListener("keydown", redo, true);
      peekViews.dispose();
      editor.dispose();
      editorRef.current = null;
    };
  }, []);

  const key = documentKey(shown);
  useEffect(() => {
    const editor = editorRef.current;
    if (!editor) return;
    const states = viewStates.current;
    // A document restored from the last session was never shown here: it has a caret and no view state.
    // Read before the model changes, because the change itself reports a caret.
    const restored = states.get(key) ? undefined : caretOf(key);
    editor.setModel(modelFor(shown, shown.text));
    editor.restoreViewState(states.get(key) ?? null);
    if (restored) {
      editor.setPosition({ lineNumber: restored.line, column: restored.column });
      editor.revealLineInCenter(restored.line);
    }
    const position = editor.getPosition();
    if (position) latest.current.onCursorChange?.({ line: position.lineNumber, column: position.column });
    return () => {
      states.set(key, editor.saveViewState());
    };
    // The text only seeds a new model, so a change of text alone must not reopen the document.
  }, [key]);

  useEffect(() => {
    monaco.editor.setTheme(MONACO_THEME[theme]);
  }, [theme]);

  useEffect(() => {
    editorRef.current?.updateOptions({ wordWrap: wordWrap ? "on" : "off", minimap: { enabled: minimap } });
  }, [wordWrap, minimap]);

  useEffect(() => {
    const model = editorRef.current?.getModel();
    if (!model) return;
    const markers = diagnostics.map((diagnostic) =>
      diagnosticToMarker(diagnostic, model.getLineCount(), (line) => model.getLineMaxColumn(line)),
    );
    monaco.editor.setModelMarkers(model, MARKER_OWNER, markers);
  }, [diagnostics, key]);

  useEffect(() => {
    const lineCount = editorRef.current?.getModel()?.getLineCount() ?? 0;
    const glyphs = (lines: number[], className: string): monaco.editor.IModelDeltaDecoration[] =>
      lines
        .filter((line) => line <= lineCount)
        .map((line) => ({ range: new monaco.Range(line, 1, line, 1), options: { glyphMarginClassName: className, stickiness: 1 } }));
    const marks = [
      ...glyphs(breakpoints, "idearm-breakpoint-glyph"),
      ...glyphs(disabledBreakpoints ?? [], "idearm-breakpoint-glyph disabled"),
    ];
    const ghost = ghostBreakpointLine(marginLine, lineCount, breakpoints, disabledBreakpoints ?? []);
    if (ghost !== null) marks.push(...glyphs([ghost], "idearm-breakpoint-glyph ghost"));
    if (executionLine !== null && executionLine <= lineCount) {
      marks.push({
        range: new monaco.Range(executionLine, 1, executionLine, 1),
        options: {
          isWholeLine: true,
          className: "idearm-execution-line",
          glyphMarginClassName: "idearm-execution-glyph",
        },
      });
    }
    decorations.current?.set(marks);
  }, [breakpoints, disabledBreakpoints, executionLine, marginLine, key]);

  useImperativeHandle(ref, () => ({
    getText: () => editorRef.current?.getValue() ?? "",
    setText: (text) => editorRef.current?.setValue(text),
    revealLine: (line, column = 1) => {
      editorRef.current?.revealLineInCenterIfOutsideViewport(line);
      editorRef.current?.setPosition({ lineNumber: line, column });
    },
    focus: () => editorRef.current?.focus(),
    wordAtCursor: () => {
      const position = editorRef.current?.getPosition();
      const model = editorRef.current?.getModel();
      return (position && model?.getWordAtPosition(position)?.word) || null;
    },
    runAction: (actionId) => {
      editorRef.current?.focus();
      editorRef.current?.trigger("workbench", actionId, null);
    },
  }));

  return <div ref={container} className="code-editor" />;
}
