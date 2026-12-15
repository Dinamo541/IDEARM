import type { ReactNode } from "react";

import { withShortcut } from "../commands/workbenchCommands";
import { useT, type MessageKey } from "../i18n";

interface TabsProps<Id extends string> {
  /** `hint` says what the tab holds, in its tooltip; `command` is the one that shows it, for its shortcut. */
  tabs: ReadonlyArray<{ id: Id; label: MessageKey; hint?: MessageKey; command?: string; icon?: ReactNode; count?: number }>;
  active: Id;
  onSelect: (id: Id) => void;
}

/** The tabs that switch the views of a panel: text on the strip, the active one opening into the panel. */
export function Tabs<Id extends string>({ tabs, active, onSelect }: TabsProps<Id>) {
  const t = useT();
  return (
    <div className="panel-tabs" role="tablist">
      {tabs.map(({ id, label, hint, command, icon, count }) => (
        <button
          key={id}
          role="tab"
          aria-selected={id === active}
          className={id === active ? "active" : ""}
          title={hint && (command ? withShortcut(t(hint), command) : t(hint))}
          onClick={() => onSelect(id)}
        >
          {icon}
          {t(label)}
          {count ? <span className="count">{count}</span> : null}
        </button>
      ))}
    </div>
  );
}
