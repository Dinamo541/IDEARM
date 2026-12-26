import { Box, ChevronRight, FileCodeCorner, FileText, Layers, Tag } from "lucide-react";
import { Fragment, type ReactNode } from "react";

import type { OutlineItem } from "../contract/generated/OutlineItem";
import { ASM_EXTENSIONS } from "../editor/asmLanguage";
import { useT } from "../i18n";
import type { OpenDocument } from "../state/documents";

/**
 * The segment and the procedure that contain a line, outermost first. A simplified segment such as `.CODE`
 * runs until the next segment starts; a classical one ends at its `ENDS` and a procedure at its `ENDP`.
 * `items` is the outline of the document, ordered by line.
 */
export function symbolsAt(items: readonly OutlineItem[], line: number): OutlineItem[] {
  let segment: OutlineItem | null = null;
  let procedure: OutlineItem | null = null;
  for (const [index, item] of items.entries()) {
    if (item.line > line) break;
    if (item.kind === "segment") {
      const next = items.slice(index + 1).find((later) => later.kind === "segment");
      const end = item.endLine > item.line ? item.endLine : (next ? next.line : Infinity) - 1;
      segment = line <= end ? item : null;
    } else if (item.kind === "procedure" && line <= item.endLine) {
      procedure = item;
    }
  }
  return [segment, procedure].filter((symbol) => symbol !== null);
}

/** The folders above a document and its name: from the project's folder down, or the parent folder alone. */
export function pathCrumbs(document: Pick<OpenDocument, "projectRoot" | "path">): string[] {
  const segments = document.path.split(/[\\/]/).filter(Boolean);
  return document.projectRoot === null ? segments.slice(-2) : segments;
}

const SYMBOL_ICON: Record<string, ReactNode> = {
  segment: <Layers size={14} />,
  procedure: <Box size={14} />,
};

export interface BreadcrumbsProps {
  document: Pick<OpenDocument, "projectRoot" | "path" | "name">;
  /** The outline of the document, ordered by line. */
  outline: readonly OutlineItem[];
  /** The line the caret is on. */
  line: number;
  /** A symbol was clicked: the caret goes to where it is declared. */
  onJump: (symbol: OutlineItem) => void;
}

/** The path above the code, as in VS Code: folder, file, then the segment and the procedure the caret is in. */
export function Breadcrumbs({ document, outline, line, onJump }: BreadcrumbsProps) {
  const t = useT();
  const path = pathCrumbs(document);
  const assembly = ASM_EXTENSIONS.some((extension) => document.name.toLowerCase().endsWith(extension));
  const separator = <ChevronRight size={16} className="breadcrumb-separator" />;
  return (
    <nav className="breadcrumbs" aria-label={t("breadcrumbs.label")}>
      {path.map((segment, index) => (
        <Fragment key={index}>
          {index > 0 && separator}
          <span className={`breadcrumb ${index === path.length - 1 ? "file" : "folder"}`}>
            {index === path.length - 1 && (assembly ? <FileCodeCorner size={14} className="icon-assembly" /> : <FileText size={14} />)}
            {segment}
          </span>
        </Fragment>
      ))}
      {symbolsAt(outline, line).map((symbol) => (
        <Fragment key={`${symbol.kind}:${symbol.line}`}>
          {separator}
          <button className={`breadcrumb symbol ${symbol.kind}`} title={t("breadcrumbs.goTo", symbol.name)} onClick={() => onJump(symbol)}>
            {SYMBOL_ICON[symbol.kind] ?? <Tag size={14} />}
            {symbol.name}
          </button>
        </Fragment>
      ))}
    </nav>
  );
}
