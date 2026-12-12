import type { ReactNode } from "react";

interface EmptyStateProps {
  icon?: ReactNode;
  title: string;
  hint?: string;
  children?: ReactNode;
}

/** What a panel shows while it has nothing: what would appear there, and how to get it. */
export function EmptyState({ icon, title, hint, children }: EmptyStateProps) {
  return (
    <div className="empty-state">
      {icon}
      <p>{title}</p>
      {hint && <p className="hint">{hint}</p>}
      {children}
    </div>
  );
}
