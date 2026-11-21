import type { OutlineItem } from "../contract/generated/OutlineItem";
import { useT } from "../i18n";
import { EmptyState } from "../workbench/EmptyState";

export interface OutlinePanelProps {
  items: OutlineItem[];
  onSelect: (item: OutlineItem) => void;
}

/** Short badge for a symbol kind: `procedure` → `PROC`. */
function badge(kind: string): string {
  return kind.slice(0, kind.toLowerCase().startsWith("proc") ? 4 : 3).toUpperCase();
}

export function OutlinePanel({ items, onSelect }: OutlinePanelProps) {
  const t = useT();
  if (items.length === 0) return <EmptyState title={t("outline.empty")} />;

  const renderItems = (list: OutlineItem[], depth: number) =>
    list.map((item) => (
      <li key={`${item.line}:${item.name}`}>
        <button className="tree-row" style={{ paddingLeft: 12 + depth * 14 }} onClick={() => onSelect(item)}>
          <span className={`badge kind-${item.kind.toLowerCase()}`}>{badge(item.kind)}</span>
          <span className="tree-label mono">{item.name}</span>
          <span className="tree-detail">{t("status.caret", item.line, item.column)}</span>
        </button>
        {item.children.length > 0 && <ul>{renderItems(item.children, depth + 1)}</ul>}
      </li>
    ));

  return <ul className="tree">{renderItems(items, 0)}</ul>;
}
