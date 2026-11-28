import { ChevronDown, ChevronRight, FileCodeCorner, FileText, RotateCcw } from "lucide-react";
import { useCallback, useEffect, useState } from "react";

import type { FileEntry } from "../contract/generated/FileEntry";
import type { ProjectSummary } from "../contract/generated/ProjectSummary";
import { ASM_EXTENSIONS } from "../editor/asmLanguage";
import { useT } from "../i18n";
import { EmptyState } from "../workbench/EmptyState";
import { SideSection } from "../workbench/SideSection";

export interface ExplorerPanelProps {
  project: ProjectSummary | null;
  /** Project-relative path of the document being edited. */
  activePath: string | null;
  /** Lists a project-relative directory; `""` is the project root. */
  loadDirectory: (path: string) => Promise<FileEntry[]>;
  onOpenFile: (path: string) => void;
  onOpenProject: () => void;
}

const ROOT = "";

/** The files of the project as a tree, in a section named after the project that folds. */
export function ExplorerPanel({ project, activePath, loadDirectory, onOpenFile, onOpenProject }: ExplorerPanelProps) {
  const t = useT();
  const [children, setChildren] = useState<Record<string, FileEntry[]>>({});
  const [expanded, setExpanded] = useState<ReadonlySet<string>>(new Set());
  const [open, setOpen] = useState(true);

  const load = useCallback(
    (path: string) =>
      loadDirectory(path).then(
        (entries) => setChildren((known) => ({ ...known, [path]: entries })),
        () => setChildren((known) => ({ ...known, [path]: [] })),
      ),
    [loadDirectory],
  );

  const reload = useCallback(() => {
    setChildren({});
    void load(ROOT);
    expanded.forEach((path) => void load(path));
  }, [expanded, load]);

  const root = project?.root;
  useEffect(() => {
    setChildren({});
    setExpanded(new Set());
    if (root) void load(ROOT);
  }, [root, load]);

  // Reveal the document being edited: open the folders above it.
  useEffect(() => {
    if (!activePath) return;
    const folders = activePath.split("/").slice(0, -1);
    const ancestors = folders.map((_, index) => folders.slice(0, index + 1).join("/"));
    setExpanded((unfolded) => new Set([...unfolded, ...ancestors]));
    ancestors.forEach((path) => void load(path));
  }, [activePath, load]);

  if (!project) {
    return (
      <EmptyState title={t("explorer.empty")}>
        <button className="button accent" onClick={onOpenProject}>
          {t("explorer.openFolder")}
        </button>
      </EmptyState>
    );
  }

  const toggle = (path: string) => {
    const next = new Set(expanded);
    if (next.delete(path)) return setExpanded(next);
    setExpanded(next.add(path));
    if (!children[path]) void load(path);
  };

  const renderEntries = (path: string, depth: number) =>
    (children[path] ?? []).map((entry) => {
      const unfolded = expanded.has(entry.path);
      const assembly = ASM_EXTENSIONS.some((extension) => entry.name.toLowerCase().endsWith(extension));
      return (
        <li key={entry.path} role="treeitem" aria-expanded={entry.directory ? unfolded : undefined}>
          <button
            className={`tree-row${entry.path === activePath ? " selected" : ""}`}
            style={{ paddingLeft: 12 + depth * 8 }}
            onClick={() => (entry.directory ? toggle(entry.path) : onOpenFile(entry.path))}
          >
            {entry.directory ? (
              unfolded ? (
                <ChevronDown size={16} />
              ) : (
                <ChevronRight size={16} />
              )
            ) : assembly ? (
              <FileCodeCorner size={16} className="icon-assembly" />
            ) : (
              <FileText size={16} />
            )}
            <span className="tree-label">{entry.name}</span>
          </button>
          {entry.directory && unfolded && <ul role="group">{renderEntries(entry.path, depth + 1)}</ul>}
        </li>
      );
    });

  return (
    <SideSection
      title={project.name}
      open={open}
      onToggle={() => setOpen(!open)}
      grow
      actions={
        <button className="icon-button" title={t("explorer.refresh")} aria-label={t("explorer.refresh")} onClick={reload}>
          <RotateCcw size={14} />
        </button>
      }
    >
      <ul className="tree" role="tree">
        {renderEntries(ROOT, 0)}
      </ul>
    </SideSection>
  );
}
