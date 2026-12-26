import { ChevronDown, ChevronRight, CopyMinus, Cpu, FileCodeCorner, FilePlus, FileText, FolderPlus, RotateCcw, Settings, SlidersHorizontal } from "lucide-react";
import { useCallback, useEffect, useRef, useState, type KeyboardEvent, type MouseEvent, type ReactNode } from "react";

import type { EntryKind } from "../contract/generated/EntryKind";
import type { FileEntry } from "../contract/generated/FileEntry";
import type { NameCheck } from "../contract/generated/NameCheck";
import { ASM_EXTENSIONS } from "../editor/asmLanguage";
import { isMessageKey, useT, type MessageKey } from "../i18n";
import * as actions from "../state/actions";
import { fileName, pathAfterRename } from "../state/documents";
import { EmptyState } from "../workbench/EmptyState";
import { SideSection } from "../workbench/SideSection";
import { MenuBackdrop } from "../workbench/TitleBar";

export interface ExplorerPanelProps {
  /** The open project, or the plain folder: where it is and the name its section shows. */
  folder: { root: string; name: string } | null;
  /** The folder is not a project: it says so and offers to set it up, and it has no properties. */
  plain: boolean;
  /** Path of the document being edited, relative to the folder. */
  activePath: string | null;
  /** Grows when the files of the project changed: the folders shown are read again. */
  revision: number;
  /** Lists a directory relative to the folder; `""` is the folder itself. */
  loadDirectory: (path: string) => Promise<FileEntry[]>;
  onOpenFile: (path: string) => void;
  onOpenProject: () => void;
  onSetUp: () => void;
  onProperties: () => void;
}

const ROOT = "";

/** The icon of a file by what it is: a source, a description of the project, a program, or anything else. */
export function fileIcon(name: string): ReactNode {
  const lower = name.toLowerCase();
  const has = (...extensions: string[]) => extensions.some((extension) => lower.endsWith(extension));
  if (has(".toml")) return <Settings size={16} />;
  if (has(".exe", ".com")) return <Cpu size={16} />;
  if (has(...ASM_EXTENSIONS)) return <FileCodeCorner size={16} className="icon-assembly" />;
  return <FileText size={16} />;
}

/** The name being typed in the tree: of a new entry of `parent`, or of the entry being renamed. */
type Editing = { parent: string; kind: EntryKind; renamed: FileEntry | null };

/** The folder that holds an entry; `""` for one directly in the project. */
export function parentOf(path: string): string {
  return path.split("/").slice(0, -1).join("/");
}

/** Where a new entry goes: into the selected folder, beside the selected file, or into the project. */
export function targetFolder(selected: FileEntry | null): string {
  return selected ? (selected.directory ? selected.path : parentOf(selected.path)) : ROOT;
}

/** How much of a name a rename selects: all of it but the extension, as VS Code does. */
export function stemLength(name: string): number {
  const dot = name.lastIndexOf(".");
  return dot > 0 ? dot : name.length;
}

interface NameFieldProps {
  initial: string;
  label: string;
  indent: number;
  icon: ReactNode;
  check: (name: string) => Promise<NameCheck | null>;
  onCommit: (name: string) => void;
  onCancel: () => void;
}

/**
 * The field a name is typed in, inside the tree. The name is checked while it is typed; Enter takes it
 * unless the check found an error, Escape leaves, and so does clicking elsewhere, which keeps a valid name.
 */
function NameField({ initial, label, indent, icon, check, onCommit, onCancel }: NameFieldProps) {
  const t = useT();
  const [name, setName] = useState(initial);
  const [feedback, setFeedback] = useState<NameCheck | null>(null);
  const done = useRef(false);

  useEffect(() => {
    let current = true;
    if (name === initial) return setFeedback(null);
    void check(name).then((found) => current && setFeedback(found));
    return () => {
      current = false;
    };
    // The check belongs to the edit, which does not change while the field is shown.
  }, [name]);

  const finish = async (leaving: boolean) => {
    if (done.current) return;
    if (!name.trim() || name === initial) {
      done.current = true;
      return onCancel();
    }
    const found = await check(name);
    if (done.current) return;
    if (found?.severity !== "error") {
      done.current = true;
      onCommit(name);
    } else if (leaving) {
      done.current = true;
      onCancel();
    } else {
      setFeedback(found);
    }
  };

  const onKeyDown = (event: KeyboardEvent) => {
    // The keys of the tree and of the workbench are not meant for a name being typed.
    event.stopPropagation();
    if (event.key === "Enter") void finish(false);
    if (event.key === "Escape") {
      done.current = true;
      onCancel();
    }
  };

  return (
    <div className="tree-edit" style={{ paddingLeft: indent }}>
      {icon}
      <input
        autoFocus
        className={`tree-input${feedback ? ` ${feedback.severity}` : ""}`}
        aria-label={label}
        aria-invalid={feedback?.severity === "error"}
        spellCheck={false}
        value={name}
        onChange={(event) => setName(event.target.value)}
        onFocus={(event) => event.target.setSelectionRange(0, stemLength(initial))}
        onKeyDown={onKeyDown}
        onBlur={() => void finish(true)}
      />
      {feedback && (
        <div className={`name-feedback ${feedback.severity}`} role="alert">
          {isMessageKey(feedback.code) ? t(feedback.code, ...feedback.arguments) : feedback.code}
        </div>
      )}
    </div>
  );
}

/** The files of the project as a tree, in a section named after the project that folds. */
export function ExplorerPanel({ folder, plain, activePath, revision, loadDirectory, onOpenFile, onOpenProject, onSetUp, onProperties }: ExplorerPanelProps) {
  const t = useT();
  const [children, setChildren] = useState<Record<string, FileEntry[]>>({});
  const [expanded, setExpanded] = useState<ReadonlySet<string>>(new Set());
  const [open, setOpen] = useState(true);
  const [selected, setSelected] = useState<FileEntry | null>(null);
  const [editing, setEditing] = useState<Editing | null>(null);
  const [menu, setMenu] = useState<{ x: number; y: number } | null>(null);

  const load = useCallback(
    (path: string) =>
      loadDirectory(path).then(
        (entries) => setChildren((known) => ({ ...known, [path]: entries })),
        () => setChildren((known) => ({ ...known, [path]: [] })),
      ),
    [loadDirectory],
  );

  /** Reads again the folders that show; a folded one is read when it unfolds. */
  const reload = () => {
    setChildren((known) => Object.fromEntries(Object.entries(known).filter(([path]) => path === ROOT || expanded.has(path))));
    void load(ROOT);
    expanded.forEach((path) => void load(path));
  };

  const root = folder?.root;
  useEffect(() => {
    setChildren({});
    setExpanded(new Set());
    setSelected(null);
    setEditing(null);
    if (root) void load(ROOT);
  }, [root, load]);

  useEffect(() => {
    if (root && revision > 0) reload();
    // Only a change of the files asks for it; `reload` is the one of the render that saw the change.
  }, [revision]);

  // An unfolded folder that was not read yet is read: one just unfolded, created or renamed.
  useEffect(() => {
    expanded.forEach((path) => {
      if (!(path in children)) void load(path);
    });
  }, [expanded, children, load]);

  // Reveal the document being edited: select it and open the folders above it.
  useEffect(() => {
    if (!activePath) return;
    const folders = activePath.split("/").slice(0, -1);
    const ancestors = folders.map((_, index) => folders.slice(0, index + 1).join("/"));
    setExpanded((unfolded) => new Set([...unfolded, ...ancestors]));
    setSelected({ name: fileName(activePath), path: activePath, directory: false });
  }, [activePath]);

  if (!folder) {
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
    if (!next.delete(path)) next.add(path);
    setExpanded(next);
  };

  const startCreate = (kind: EntryKind) => {
    const parent = targetFolder(selected);
    setOpen(true);
    if (parent !== ROOT) setExpanded(new Set([...expanded, parent]));
    setEditing({ parent, kind, renamed: null });
  };

  const startRename = () => {
    if (selected) setEditing({ parent: parentOf(selected.path), kind: selected.directory ? "folder" : "file", renamed: selected });
  };

  const commit = async ({ parent, kind, renamed }: Editing, name: string) => {
    setEditing(null);
    if (!renamed) {
      const created = await actions.createEntry(parent, name, kind);
      if (created) setSelected(created);
      return;
    }
    const entry = await actions.renameEntry(renamed.path, name);
    if (!entry) return;
    setSelected(entry);
    // The folders that were unfolded under the old name stay unfolded under the new one.
    setExpanded((unfolded) => new Set([...unfolded].map((path) => pathAfterRename(path, renamed.path, entry.path))));
  };

  const nameField = (edit: Editing, depth: number) => (
    <NameField
      initial={edit.renamed?.name ?? ""}
      label={t(edit.renamed ? "explorer.rename" : edit.kind === "folder" ? "explorer.newFolder" : "explorer.newFile")}
      indent={12 + depth * 8}
      icon={edit.kind === "folder" ? <ChevronRight size={16} /> : <FileText size={16} />}
      check={(name) => actions.checkEntryName(edit.parent, name, edit.kind, edit.renamed?.path ?? null)}
      onCommit={(name) => void commit(edit, name)}
      onCancel={() => setEditing(null)}
    />
  );

  const showMenu = (event: MouseEvent, entry: FileEntry | null) => {
    event.preventDefault();
    event.stopPropagation();
    setSelected(entry);
    // The menu stays inside the window when it opens near its lower or right edge.
    setMenu({ x: Math.min(event.clientX, window.innerWidth - 260), y: Math.min(event.clientY, window.innerHeight - 330) });
  };

  const onTreeKeyDown = (event: KeyboardEvent) => {
    if (!selected || editing) return;
    if (event.key === "F2") startRename();
    else if (event.key === "Delete") void actions.requestDelete(selected);
    else return;
    event.preventDefault();
  };

  const renderEntries = (path: string, depth: number) => (
    <>
      {editing && !editing.renamed && editing.parent === path && <li>{nameField(editing, depth)}</li>}
      {(children[path] ?? []).map((entry) => {
        const unfolded = expanded.has(entry.path);
        return (
          <li key={entry.path} role="treeitem" aria-expanded={entry.directory ? unfolded : undefined}>
            {editing?.renamed?.path === entry.path ? (
              nameField(editing, depth)
            ) : (
              <button
                className={`tree-row${entry.path === selected?.path ? " selected" : ""}`}
                style={{ paddingLeft: 12 + depth * 8 }}
                onClick={() => {
                  setSelected(entry);
                  if (entry.directory) toggle(entry.path);
                  else onOpenFile(entry.path);
                }}
                onContextMenu={(event) => showMenu(event, entry)}
              >
                {entry.directory ? (
                  unfolded ? (
                    <ChevronDown size={16} />
                  ) : (
                    <ChevronRight size={16} />
                  )
                ) : (
                  fileIcon(entry.name)
                )}
                <span className="tree-label">{entry.name}</span>
              </button>
            )}
            {entry.directory && unfolded && <ul role="group">{renderEntries(entry.path, depth + 1)}</ul>}
          </li>
        );
      })}
    </>
  );

  const headerAction = (label: MessageKey, icon: ReactNode, run: () => void) => (
    <button className="icon-button" title={t(label)} aria-label={t(label)} onClick={run}>
      {icon}
    </button>
  );

  const menuItem = (label: MessageKey, run: () => void, enabled = true, keys?: string) => (
    <button
      role="menuitem"
      disabled={!enabled}
      onClick={() => {
        setMenu(null);
        run();
      }}
    >
      {t(label)}
      {keys && <kbd>{keys}</kbd>}
    </button>
  );

  return (
    <SideSection
      title={folder.name}
      open={open}
      onToggle={() => setOpen(!open)}
      onContextMenu={(event) => showMenu(event, null)}
      grow
      actions={
        <>
          {headerAction("explorer.newFile", <FilePlus size={14} />, () => startCreate("file"))}
          {headerAction("explorer.newFolder", <FolderPlus size={14} />, () => startCreate("folder"))}
          {headerAction("explorer.refresh", <RotateCcw size={14} />, reload)}
          {headerAction("explorer.collapseAll", <CopyMinus size={14} />, () => setExpanded(new Set()))}
          {!plain && headerAction("explorer.properties", <SlidersHorizontal size={14} />, onProperties)}
        </>
      }
    >
      {plain && (
        <p className="explorer-notice">
          {t("explorer.plain.notice")}{" "}
          <button className="link-button" onClick={onSetUp}>
            {t("explorer.plain.setUp")}
          </button>
        </p>
      )}
      <div className="tree-area" onContextMenu={(event) => showMenu(event, null)} onKeyDown={onTreeKeyDown}>
        <ul className="tree" role="tree">
          {renderEntries(ROOT, 0)}
        </ul>
      </div>
      {menu && (
        <>
          <MenuBackdrop onClose={() => setMenu(null)} />
          <div className="menu-popup context-menu" role="menu" style={{ left: menu.x, top: menu.y }}>
            {menuItem("explorer.newFile", () => startCreate("file"))}
            {menuItem("explorer.newFolder", () => startCreate("folder"))}
            <hr />
            {menuItem("explorer.open", () => selected && onOpenFile(selected.path), selected !== null && !selected.directory)}
            <hr />
            {menuItem("explorer.copyPath", () => selected && actions.copyText(actions.absolutePath(folder.root, selected.path)), selected !== null)}
            {menuItem("explorer.copyRelativePath", () => selected && actions.copyText(selected.path), selected !== null)}
            <hr />
            {menuItem("explorer.rename", startRename, selected !== null, "F2")}
            {menuItem("explorer.delete", () => selected && void actions.requestDelete(selected), selected !== null, "Del")}
            <hr />
            {menuItem("explorer.refresh", reload)}
            {!plain && (
              <>
                <hr />
                {menuItem("explorer.properties", onProperties)}
              </>
            )}
          </div>
        </>
      )}
    </SideSection>
  );
}
