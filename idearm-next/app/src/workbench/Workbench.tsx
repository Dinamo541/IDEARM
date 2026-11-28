import { useEffect } from "react";

import { createKeyDispatcher, runFromKeyboard, strokeOf } from "../commands/registry";
import { commands } from "../commands/workbenchCommands";
import * as actions from "../state/actions";
import { useWorkbench } from "../state/store";
import { terminalKeepsKey } from "../terminal/keys";
import { BottomPanel } from "./BottomPanel";
import { CommandPalette } from "./CommandPalette";
import { DialogHost } from "./Dialogs";
import { EditorArea } from "./EditorArea";
import { ActivityBar, DebugBar, SideBar } from "./SideBars";
import { Splitter } from "./Splitter";
import { StatusBar } from "./StatusBar";
import { TitleBar } from "./TitleBar";
import { BOTTOM_MIN, DEBUG_BAR_MIN, SIDE_BAR_MIN, fitLayout } from "./chrome";
import { useViewportSize, useWindowFocused } from "./windowState";

/** Routes every key press through the command registry before the editor or the WebView sees it. */
function useKeyBindings() {
  useEffect(() => {
    const dispatch = createKeyDispatcher(commands);
    const onKeyDown = (event: KeyboardEvent) => {
      const stroke = strokeOf(event);
      if (!stroke || terminalKeepsKey(event.target, stroke)) return;
      const match = dispatch(stroke);
      if (match.kind === "none") return;
      event.preventDefault();
      event.stopPropagation();
      if (match.kind === "command") runFromKeyboard(match.command);
    };
    window.addEventListener("keydown", onKeyDown, true);
    return () => window.removeEventListener("keydown", onKeyDown, true);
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
  const paletteOpen = useWorkbench((state) => state.paletteOpen);
  const focused = useWindowFocused();
  // What the panes get in this window: less than they ask for, or nothing, so the editor keeps its room.
  const fitted = fitLayout(layout, useViewportSize());

  useKeyBindings();
  useEffect(() => {
    void actions.loadAppInfo();
    void actions.loadRecentItems();
    return actions.connectBackendEvents();
  }, []);
  useEffect(() => {
    document.documentElement.dataset.theme = theme;
    document.documentElement.lang = locale;
  }, [theme, locale]);

  return (
    <div className={`workbench${focused ? "" : " unfocused"}`}>
      <TitleBar />
      <div className="workbench-body">
        <div className="card side-card">
          <ActivityBar />
          {fitted.sideBarWidth !== null && (
            <div className="pane" style={{ width: fitted.sideBarWidth }}>
              <SideBar />
            </div>
          )}
        </div>
        {fitted.sideBarWidth !== null ? (
          <Splitter orientation="vertical" size={fitted.sideBarWidth} min={SIDE_BAR_MIN} max={520} direction={1} onResize={(sideBarWidth) => setLayout({ sideBarWidth })} />
        ) : (
          <div className="gap" />
        )}
        <div className="workbench-center">
          <div className="card editor-card">
            <EditorArea />
          </div>
          {fitted.bottomHeight !== null && (
            <>
              <Splitter orientation="horizontal" size={fitted.bottomHeight} min={BOTTOM_MIN} max={600} direction={-1} onResize={(bottomHeight) => setLayout({ bottomHeight })} />
              <div className="card pane" style={{ height: fitted.bottomHeight }}>
                <BottomPanel />
              </div>
            </>
          )}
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
      <StatusBar />
      {paletteOpen && <CommandPalette />}
      {dialog && <DialogHost dialog={dialog} />}
    </div>
  );
}
