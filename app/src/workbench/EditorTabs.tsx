import { FileCodeCorner, FileText, X } from "lucide-react";

import { ASM_EXTENSIONS } from "../editor/asmLanguage";
import { useT } from "../i18n";
import type { OpenDocument } from "../state/documents";

export interface EditorTabsProps {
  documents: OpenDocument[];
  activeKey: string | null;
  onSelect: (key: string) => void;
  onClose: (key: string) => void;
}

/** Where a document is on disk: the path of a project's file starts at the project's folder. */
export function fullPath(document: Pick<OpenDocument, "projectRoot" | "path" | "untitled">): string {
  if (document.untitled || document.projectRoot === null) return document.path;
  const separator = document.projectRoot.includes("\\") ? "\\" : "/";
  return `${document.projectRoot.replace(/[\\/]+$/, "")}${separator}${document.path.replace(/[\\/]/g, separator)}`;
}

/**
 * The open documents as a flat strip. The active one carries an accent line; a document with unsaved
 * changes shows a dot where its close button is, and says so in its tooltip under its full path.
 */
export function EditorTabs({ documents, activeKey, onSelect, onClose }: EditorTabsProps) {
  const t = useT();
  return (
    <div className="editor-tabs" role="tablist" aria-label={t("editor.tabs.label")}>
      {documents.map((document) => {
        const assembly = ASM_EXTENSIONS.some((extension) => document.name.toLowerCase().endsWith(extension));
        const path = fullPath(document);
        return (
          <div
            key={document.key}
            role="tab"
            aria-selected={document.key === activeKey}
            className={`editor-tab${document.key === activeKey ? " active" : ""}${document.deleted ? " deleted" : ""}`}
            title={document.deleted ? t("editor.tab.deleted", path) : document.dirty ? t("editor.tab.unsaved", path) : path}
            onClick={() => onSelect(document.key)}
            onAuxClick={(event) => event.button === 1 && onClose(document.key)}
          >
            {assembly ? <FileCodeCorner size={16} className="icon-assembly" /> : <FileText size={16} />}
            <span>{document.name}</span>
            <button
              className={`tab-close${document.dirty ? " dirty" : ""}`}
              title={t("menu.file.close")}
              aria-label={t("menu.file.close")}
              onClick={(event) => {
                event.stopPropagation();
                onClose(document.key);
              }}
            >
              <X size={16} />
            </button>
          </div>
        );
      })}
    </div>
  );
}
