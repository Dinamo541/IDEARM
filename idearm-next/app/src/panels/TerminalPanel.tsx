import "@xterm/xterm/css/xterm.css";
import "../terminal/terminal.css";

import { Plus, SquareChevronRight, Trash2 } from "lucide-react";
import { useEffect, useRef } from "react";

import { useT } from "../i18n";
import { createXtermScreen } from "../terminal/screen";
import {
  closeTerminal,
  mountTerminal,
  openTerminal,
  selectTerminal,
  setScreenFactory,
  useTerminals,
} from "../terminal/sessions";

setScreenFactory(createXtermScreen);

/**
 * The integrated terminal: the screen of the terminal in front, and beside it the list of the terminals
 * that are open. Each one is a shell in a pseudo-terminal, started in the project folder.
 */
export function TerminalPanel() {
  const t = useT();
  const tabs = useTerminals((state) => state.tabs);
  const activeKey = useTerminals((state) => state.activeKey);
  const host = useRef<HTMLDivElement>(null);
  const active = tabs.find((tab) => tab.key === activeKey);

  // The first terminal opens the first time the panel is shown. It does not take the keyboard by itself: the
  // panel may be showing because it was in front when the application last closed.
  useEffect(() => {
    if (useTerminals.getState().tabs.length === 0) openTerminal(false);
  }, []);

  useEffect(() => {
    if (activeKey !== null && host.current) return mountTerminal(activeKey, host.current);
  }, [activeKey]);

  return (
    <div className="terminal-panel">
      <div className="terminal-view">
        <div ref={host} className="terminal-host" />
        {tabs.length === 0 && <p className="terminal-note">{t("terminal.empty")}</p>}
        {active?.phase === "exited" && <p className="terminal-note ended">{t("terminal.exited", active.exitCode ?? "")}</p>}
      </div>
      <div className="terminal-list">
        <button className="terminal-new" onClick={() => openTerminal()}>
          <Plus size={14} />
          {t("terminal.new")}
        </button>
        <div role="tablist" aria-orientation="vertical" aria-label={t("panel.terminal.title")}>
          {tabs.map((tab) => (
            <div key={tab.key} className={`terminal-tab${tab.key === activeKey ? " active" : ""}`}>
              <button role="tab" aria-selected={tab.key === activeKey} onClick={() => selectTerminal(tab.key)}>
                <SquareChevronRight size={14} />
                <span className="terminal-tab-name">{tab.shell || t("terminal.starting")}</span>
                <span className="terminal-tab-number">{tab.key}</span>
              </button>
              <button className="icon-button" title={t("terminal.kill")} aria-label={t("terminal.kill")} onClick={() => closeTerminal(tab.key)}>
                <Trash2 size={13} />
              </button>
            </div>
          ))}
        </div>
      </div>
    </div>
  );
}
