import { Bug, Contrast, Hammer, Play, Search, Square } from "lucide-react";
import { Fragment, useEffect, useRef, useState, type ReactNode } from "react";

import logo from "../assets/idearm.svg";
import type { Command, MenuId } from "../commands/registry";
import { commands, runCommand } from "../commands/workbenchCommands";
import { useT, type MessageKey } from "../i18n";
import { useWorkbench } from "../state/store";

const MENUS: Array<[MenuId, MessageKey]> = [
  ["file", "menu.file"],
  ["edit", "menu.edit"],
  ["view", "menu.view"],
  ["project", "menu.project"],
  ["run", "menu.run"],
  ["help", "menu.help"],
];

const shortcutOf = (id: string) => commands.find((command) => command.id === id)?.keys?.[0];

function MenuBar() {
  const t = useT();
  const [open, setOpen] = useState<MenuId | null>(null);
  const bar = useRef<HTMLElement>(null);

  useEffect(() => {
    if (!open) return;
    const close = (event: Event) => {
      if (event instanceof KeyboardEvent ? event.key === "Escape" : !bar.current?.contains(event.target as Node)) {
        setOpen(null);
      }
    };
    window.addEventListener("pointerdown", close);
    window.addEventListener("keydown", close);
    return () => {
      window.removeEventListener("pointerdown", close);
      window.removeEventListener("keydown", close);
    };
  }, [open]);

  const run = (command: Command) => {
    setOpen(null);
    command.run();
  };

  return (
    <nav className="menu-bar" ref={bar}>
      {MENUS.map(([menu, title]) => {
        const items = commands.filter((command) => command.menu === menu);
        return (
          <div key={menu} className="menu">
            <button
              className={`menu-title${open === menu ? " open" : ""}`}
              aria-haspopup="menu"
              aria-expanded={open === menu}
              onClick={() => setOpen(open === menu ? null : menu)}
              onPointerEnter={() => open && setOpen(menu)}
            >
              {t(title)}
            </button>
            {open === menu && (
              <div className="menu-popup" role="menu">
                {items.map((command, index) => (
                  <Fragment key={command.id}>
                    {index > 0 && items[index - 1].group !== command.group && <hr />}
                    <button role="menuitem" onClick={() => run(command)}>
                      <span>{t(command.title)}</span>
                      <kbd>{command.keys?.[0]}</kbd>
                    </button>
                  </Fragment>
                ))}
              </div>
            )}
          </div>
        );
      })}
    </nav>
  );
}

interface ActionProps {
  command: string;
  className?: string;
  disabled?: boolean;
  children: ReactNode;
}

/** A toolbar button for a command; its tooltip names the command and its shortcut. */
function Action({ command, className = "", disabled, children }: ActionProps) {
  const t = useT();
  const title = t(commands.find((candidate) => candidate.id === command)!.title);
  const shortcut = shortcutOf(command);
  return (
    <button
      className={`icon-button ${className}`}
      title={shortcut ? `${title} (${shortcut})` : title}
      aria-label={title}
      disabled={disabled}
      onClick={() => runCommand(command)}
    >
      {children}
    </button>
  );
}

/** The header: brand mark, menus, command centre and the actions used all the time. */
export function TitleBar() {
  const t = useT();
  const locale = useWorkbench((state) => state.locale);
  const busy = useWorkbench((state) => state.task !== null);
  return (
    <header className="title-bar">
      <img className="brand-mark" src={logo} alt="IDEARM" />
      <MenuBar />
      <button className="command-center" onClick={() => runCommand("view.commandPalette")}>
        <Search size={14} />
        <span>{t("workbench.commandCenter")}</span>
        <kbd>{shortcutOf("view.commandPalette")}</kbd>
      </button>
      <div className="title-actions">
        <Action command="run.run" className="run-action" disabled={busy}>
          <Play size={16} />
        </Action>
        <Action command="run.debug" className="debug-action">
          <Bug size={16} />
        </Action>
        <Action command="project.build" disabled={busy}>
          <Hammer size={16} />
        </Action>
        <Action command="run.stop" className="stop-action" disabled={!busy}>
          <Square size={14} />
        </Action>
        <span className="title-separator" />
        <Action command="view.toggleTheme">
          <Contrast size={16} />
        </Action>
        <Action command="view.switchLanguage" className="locale-button">
          {locale.toUpperCase()}
        </Action>
      </div>
    </header>
  );
}
