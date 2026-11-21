import type { ReactNode } from "react";

import { useT, type MessageKey } from "../i18n";

interface TabsProps<Id extends string> {
  tabs: ReadonlyArray<{ id: Id; label: MessageKey; icon?: ReactNode; count?: number }>;
  active: Id;
  onSelect: (id: Id) => void;
}

/** The segmented pills that switch the views of a panel. */
export function Tabs<Id extends string>({ tabs, active, onSelect }: TabsProps<Id>) {
  const t = useT();
  return (
    <div className="pill-tabs" role="tablist">
      {tabs.map(({ id, label, icon, count }) => (
        <button key={id} role="tab" aria-selected={id === active} className={id === active ? "active" : ""} onClick={() => onSelect(id)}>
          {icon}
          {t(label)}
          {count ? <span className="count">{count}</span> : null}
        </button>
      ))}
    </div>
  );
}
