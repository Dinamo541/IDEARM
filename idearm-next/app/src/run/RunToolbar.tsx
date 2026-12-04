import { Bug, ChevronDown, Hammer, Pencil, Play, Square } from "lucide-react";
import { useEffect, useRef, useState, type ReactNode } from "react";

import type { RunCandidate } from "../contract/generated/RunCandidate";
import { translate, useT, type Locale, type Translate } from "../i18n";
import * as actions from "../state/actions";
import { activeDocument, useWorkbench } from "../state/store";
import { coversWindow } from "../workbench/windowState";
import "./run.css";
import { changeRunChoice, debugActiveOrContinue, refreshRunTarget, runActive, useRun } from "./runActions";
import { candidateLabel, reasonText, sessionNote, toolbarView, type ImplicitTarget, type SessionNote, type ToolbarView } from "./runState";

/** The line the Console shows while a program runs in a window of its own, and after it ended. */
export function useRunNote(): SessionNote | undefined {
  const locale = useWorkbench((state) => state.locale);
  const session = useWorkbench((state) => state.programSession);
  return sessionNote(locale, session) ?? undefined;
}

interface RunPickProps {
  target: ImplicitTarget;
  onAnswer: (candidate: RunCandidate | null) => void;
}

/** The one question of one-click Run: how to build a source IDEARM could not classify. */
function RunPick({ target, onAnswer }: RunPickProps) {
  const t = useT();
  const locale = useWorkbench((state) => state.locale);
  const title = t("run.pick.title", target.entry);
  return (
    <div ref={coversWindow} className="overlay" onPointerDown={() => onAnswer(null)} onKeyDown={(event) => event.key === "Escape" && onAnswer(null)}>
      <div className="dialog run-pick" role="dialog" aria-label={title} onPointerDown={(event) => event.stopPropagation()}>
        <h2>{title}</h2>
        <ul className="run-pick-list">
          {target.candidates.map((candidate, index) => (
            <li key={`${candidate.toolchain}|${candidate.targetProfile}`}>
              <button autoFocus={index === 0} onClick={() => onAnswer(candidate)}>
                <span>{candidateLabel(locale, candidate)}</span>
                {!candidate.installed && <span className="run-pick-missing">{t("run.pick.notInstalled")}</span>}
              </button>
            </li>
          ))}
        </ul>
        <p className="hint">{target.reasons.map((reason) => reasonText(locale, reason)).join(" ")}</p>
        <p className="hint">{t("run.pick.hint")}</p>
      </div>
    </div>
  );
}

export interface RunToolbarViewProps {
  locale: Locale;
  view: ToolbarView;
}

/**
 * What the toolbar shows, from what it was given: the label of what IDEARM chose, the state of the
 * session, and Run with its menu, or Stop while a session runs.
 */
export function RunToolbarView({ locale, view }: RunToolbarViewProps) {
  const t: Translate = (key, ...args) => translate(locale, key, ...args);
  const { button, chosen, changeable, session } = view;
  const [menu, setMenu] = useState<{ top: number; right: number } | null>(null);
  const toolbar = useRef<HTMLDivElement>(null);

  const openMenu = () => {
    // The tab row clips what overflows it, so the menu is placed on the window instead.
    const box = toolbar.current?.getBoundingClientRect();
    if (box) setMenu({ top: box.bottom + 4, right: window.innerWidth - box.right });
  };
  const item = (label: string, keys: string, icon: ReactNode, run: () => void) => (
    <button
      role="menuitem"
      onClick={() => {
        setMenu(null);
        run();
      }}
    >
      <span>
        {icon}
        {label}
      </span>
      <kbd>{keys}</kbd>
    </button>
  );

  return (
    <div className="run-toolbar" role="toolbar" aria-label={t("run.toolbar")} ref={toolbar}>
      {chosen && (
        <span className="run-target" title={chosen.reasons}>
          {chosen.label}
        </span>
      )}
      {changeable && (
        <button className="icon-button run-change" title={t("run.target.change")} aria-label={t("run.target.change")} onClick={() => void changeRunChoice()}>
          <Pencil size={13} />
        </button>
      )}
      {session && (
        <span className={`run-session ${session.state}`} title={session.note}>
          {session.pill}
        </span>
      )}
      {button.running ? (
        <button className="icon-button run-stop" title={t(button.hint)} aria-label={t(button.hint)} onClick={actions.stopTask}>
          <Square size={14} />
        </button>
      ) : (
        <>
          <button
            className="icon-button run-action"
            title={t(button.hint)}
            aria-label={t(button.hint)}
            disabled={!button.enabled}
            onClick={() => void runActive("run")}
          >
            <Play size={15} />
          </button>
          <button
            className="icon-button run-more"
            title={t("run.button.more")}
            aria-label={t("run.button.more")}
            aria-haspopup="menu"
            disabled={!button.enabled}
            onClick={openMenu}
          >
            <ChevronDown size={14} />
          </button>
        </>
      )}
      {menu && (
        <>
          <div ref={coversWindow} className="run-menu-backdrop" onPointerDown={() => setMenu(null)} />
          <div className="run-menu" role="menu" style={menu}>
            {item(t("run.action.run"), "Ctrl+F5", <Play size={14} />, () => void runActive("run"))}
            {item(t("run.action.debug"), "F5", <Bug size={14} />, () => void debugActiveOrContinue())}
            {item(t("run.action.build"), "F7", <Hammer size={14} />, () => void runActive("build"))}
          </div>
        </>
      )}
    </div>
  );
}

/**
 * Run, Debug and Build for the file in the editor, at the top right of the editor: what IDEARM would run
 * it as, whether a session runs and how the last one ended. While a session runs the button stops it.
 * With no document open it shows Run disabled, so it can be mounted where nothing is open too.
 */
export function RunToolbar() {
  const locale = useWorkbench((state) => state.locale);
  const active = useWorkbench(activeDocument);
  const task = useWorkbench((state) => state.task);
  const project = useWorkbench((state) => state.project);
  const session = useWorkbench((state) => state.programSession);
  const { target, targetPath, starting, pick } = useRun();

  // Asked again after a save: the directives of the source may have changed.
  useEffect(() => {
    void refreshRunTarget(active);
  }, [active?.key, active?.dirty]);

  const busy = task !== null || starting;
  const view = toolbarView(locale, { document: active, project, busy, target, targetPath, session });
  return (
    <>
      <RunToolbarView locale={locale} view={view} />
      {pick && <RunPick target={pick.target} onAnswer={pick.answer} />}
    </>
  );
}
