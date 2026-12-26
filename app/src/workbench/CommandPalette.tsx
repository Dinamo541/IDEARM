import { useMemo, useState } from "react";

import { filterCommands } from "../commands/registry";
import { commands } from "../commands/workbenchCommands";
import { useT } from "../i18n";
import { useWorkbench } from "../state/store";

/** Ctrl+Shift+P: every command by name, with its shortcut. */
export function CommandPalette() {
  const t = useT();
  const [query, setQuery] = useState("");
  const [selected, setSelected] = useState(0);
  const entries = useMemo(() => commands.map((command) => ({ command, label: t(command.title).replace(/(\.\.\.|…)$/, "") })), [t]);
  const matches = filterCommands(entries, query);
  const close = () => useWorkbench.setState({ paletteOpen: false });
  const run = (index: number) => {
    close();
    matches[index]?.command.run();
  };

  return (
    <div className="overlay" onPointerDown={close}>
      <div className="palette" role="dialog" aria-label={t("workbench.commandCenter")} onPointerDown={(event) => event.stopPropagation()}>
        <input
          autoFocus
          value={query}
          placeholder={t("workbench.commandCenter")}
          aria-label={t("workbench.commandCenter")}
          onChange={(event) => {
            setQuery(event.target.value);
            setSelected(0);
          }}
          onKeyDown={(event) => {
            if (event.key === "Escape") close();
            else if (event.key === "Enter") run(selected);
            else if (event.key === "ArrowDown") setSelected(Math.min(selected + 1, matches.length - 1));
            else if (event.key === "ArrowUp") setSelected(Math.max(selected - 1, 0));
            else return;
            event.preventDefault();
          }}
        />
        <ul role="listbox">
          {matches.map(({ command, label }, index) => (
            <li
              key={command.id}
              role="option"
              aria-selected={index === selected}
              className={index === selected ? "selected" : ""}
              ref={index === selected ? (row) => void row?.scrollIntoView({ block: "nearest" }) : undefined}
              onPointerEnter={() => setSelected(index)}
              onClick={() => run(index)}
            >
              <span>{label}</span>
              <kbd>{command.keys?.[0]}</kbd>
            </li>
          ))}
          {matches.length === 0 && <li className="empty">{t("editor.noMatches")}</li>}
        </ul>
      </div>
    </div>
  );
}
