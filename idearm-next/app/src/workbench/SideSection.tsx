import { ChevronDown, ChevronRight } from "lucide-react";
import type { ReactNode } from "react";

interface SideSectionProps {
  title: string;
  open: boolean;
  onToggle: () => void;
  /** Buttons at the right end of the header, shown while the pointer or the focus is in the section. */
  actions?: ReactNode;
  /** Takes the room the other sections leave. */
  grow?: boolean;
  children: ReactNode;
}

/** A collapsible section of the side bar: its header folds and unfolds the body, as in VS Code's Explorer. */
export function SideSection({ title, open, onToggle, actions, grow = false, children }: SideSectionProps) {
  return (
    <section className={`side-section${open ? " open" : ""}${grow ? " grow" : ""}`}>
      <div className="side-section-header">
        <button className="side-section-toggle" aria-expanded={open} onClick={onToggle}>
          {open ? <ChevronDown size={16} /> : <ChevronRight size={16} />}
          <span>{title}</span>
        </button>
        {actions && <div className="side-section-actions">{actions}</div>}
      </div>
      {open && <div className="side-section-body">{children}</div>}
    </section>
  );
}
