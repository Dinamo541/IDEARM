import { useEffect } from "react";

import { createKeyDispatcher, runFromKeyboard, strokeOf } from "../commands/registry";
import { commands } from "../commands/workbenchCommands";
import { api } from "../contract/api";
import * as actions from "../state/actions";
import { useWorkbench } from "../state/store";
import { terminalKeepsKey } from "../terminal/keys";
import { BottomPanel } from "./BottomPanel";
import { CommandPalette } from "./CommandPalette";
import { DialogHost } from "./Dialogs";
import { EditorArea } from "./EditorArea";
import { NothingShown } from "./NothingShown";
import { ActivityBar, DebugBar, SideBar } from "./SideBars";
import { Splitter } from "./Splitter";
import { StatusBar } from "./StatusBar";
import { TitleBar } from "./TitleBar";
import { Tooltips } from "./Tooltips";
import { BOTTOM_MIN, DEBUG_BAR_MIN, SIDE_BAR_MIN, centerKeepsKey, dragSideBar, escapeIsFree, fitLayout, keepsNativeMenu } from "./chrome";
import { insideEdge, useViewportSize, useWindowEdge, useWindowFocused, windowCovered } from "./windowState";

/** Routes every key press through the command registry before the editor or the WebView sees it. */
function useKeyBindings() {
  useEffect(() => {
    const dispatch = createKeyDispatcher(commands);
    const onKeyDown = (event: KeyboardEvent) => {
      const stroke = strokeOf(event);
      const from = event.target instanceof Element ? event.target : null;
      if (!stroke || terminalKeepsKey(event.target, stroke) || centerKeepsKey(from, stroke)) return;
      const match = dispatch(stroke);
      if (match.kind === "none") {
        const { dialog, paletteOpen } = useWorkbench.getState();
        const target = event.target instanceof Element ? event.target : null;
        if (stroke === "Escape" && escapeIsFree(target, windowCovered() || dialog !== null || paletteOpen)) {
          // Esc leaves full screen unless something used it on its way: the editor closing its find box,
          // a suggestion list or a peek view marks the key as handled.
          setTimeout(() => !event.defaultPrevented && actions.leaveFullScreen());
        }
        return;
      }
      event.preventDefault();
      event.stopPropagation();
      if (match.kind === "command") runFromKeyboard(match.command);
    };
    window.addEventListener("keydown", onKeyDown, true);
    return () => window.removeEventListener("keydown", onKeyDown, true);
  }, []);
}

/** Leaves the WebView's own context menu to the editor, the terminal and the text boxes. */
function useOwnContextMenus() {
  useEffect(() => {
    const onContextMenu = (event: MouseEvent) => {
      if (!keepsNativeMenu(event.target instanceof Element ? event.target : null)) event.preventDefault();
    };
    window.addEventListener("contextmenu", onContextMenu);
    return () => window.removeEventListener("contextmenu", onContextMenu);
  }, []);
}

/**
 * The frame of the IDE, laid out as VS Code's: the title bar, then the activity bar with the side bar, the
 * editor over the bottom panel and the debug side bar as cards a sash apart, then the status bar.
 */
export function Workbench() {
  const theme = useWorkbench((state) => state.theme);
  const locale = useWorkbench((state) => state.locale);
  const layout = useWorkbench((state) => state.layout);
  const setLayout = useWorkbench((state) => state.setLayout);
  const dialog = useWorkbench((state) => state.dialog);
  // An open editor always shows; the area can only be hidden while it holds the welcome page.
  const editorShown = useWorkbench((state) => state.layout.editorAreaVisible || state.documents.length > 0);
  const paletteOpen = useWorkbench((state) => state.paletteOpen);
  const focused = useWindowFocused();
  // What the panes get in this window: less than they ask for, or nothing, so the editor keeps its room.
  const viewport = insideEdge(useViewportSize(), useWindowEdge());
  const fitted = fitLayout(layout, viewport);

  useKeyBindings();
  useOwnContextMenus();
  useEffect(() => {
    void actions.loadAppInfo();
    void actions.loadRecentItems().then(actions.restoreSession);
    return actions.connectBackendEvents();
  }, []);
  useEffect(() => {
    document.documentElement.dataset.theme = theme;
    document.documentElement.lang = locale;
  }, [theme, locale]);
  useEffect(() => {
    // The window itself takes the colour behind the page, so neither a resize nor the next start shows another.
    const shell = getComputedStyle(document.documentElement).getPropertyValue("--shell").trim();
    if (shell) void api.setWindowBackground(shell).catch(() => undefined);
  }, [theme]);

  return (
    <div className={`workbench${focused ? "" : " unfocused"}`}>
      <Tooltips />
      <TitleBar />
      <div className="workbench-body">
        {(layout.activityBarVisible || fitted.sideBarWidth !== null) && (
          <div className="card side-card">
            {layout.activityBarVisible && <ActivityBar />}
            {fitted.sideBarWidth !== null && (
              <div className="pane" style={{ width: fitted.sideBarWidth }}>
                <SideBar />
              </div>
            )}
          </div>
        )}
        {fitted.sideBarWidth !== null ? (
          <Splitter orientation="vertical" size={fitted.sideBarWidth} min={SIDE_BAR_MIN} max={520} direction={1} onResize={(width) => setLayout(dragSideBar(layout, viewport.width, width))} />
        ) : (
          layout.activityBarVisible && <div className="gap" />
        )}
        <div className="workbench-center">
          {editorShown && (
            <div className="card editor-card">
              <EditorArea />
            </div>
          )}
          {editorShown && fitted.bottomHeight !== null && (
            <Splitter orientation="horizontal" size={fitted.bottomHeight} min={BOTTOM_MIN} max={600} direction={-1} onResize={(bottomHeight) => setLayout({ bottomHeight })} />
          )}
          {fitted.bottomHeight !== null && (
            // Without the editor area the panel takes the whole centre.
            <div className="card pane" style={editorShown ? { height: fitted.bottomHeight } : { flex: 1 }}>
              <BottomPanel />
            </div>
          )}
          {!editorShown && fitted.bottomHeight === null && <NothingShown />}
        </div>
        {fitted.debugBarWidth !== null && (
          <>
            <Splitter orientation="vertical" size={fitted.debugBarWidth} min={DEBUG_BAR_MIN} max={640} direction={-1} onResize={(debugBarWidth) => setLayout({ debugBarWidth })} />
            <div className="card pane" style={{ width: fitted.debugBarWidth }}>
              <DebugBar />
            </div>
          </>
        )}
      </div>
      {layout.statusBarVisible && <StatusBar />}
      {paletteOpen && <CommandPalette />}
      {dialog && <DialogHost dialog={dialog} />}
    </div>
  );
}
