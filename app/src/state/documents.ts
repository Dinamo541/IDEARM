// Open documents as pure state transitions. The live text lives in the editor's models; this tracks which
// documents are open, which one is active and whether each differs from what is on disk.
import type { DocumentRef } from "../contract/generated/DocumentRef";
import type { SessionState } from "../contract/generated/SessionState";
import type { TextPosition } from "../contract/generated/TextPosition";

/** What identifies a document: its project root (null outside a project) and its path. */
export interface DocumentId {
  projectRoot: string | null;
  path: string;
  /** A new document that has no file yet; its `path` is only the name it shows. */
  untitled?: boolean;
}

export interface OpenDocument extends DocumentId {
  key: string;
  name: string;
  encoding: string;
  /** How the lines of the file end: `LF`, `CRLF` or `CR`. Saving keeps it. */
  lineEnding: string;
  /** A new document that has no file yet; saving it asks where. */
  untitled: boolean;
  /** The text last read from or written to disk. */
  savedText: string;
  dirty: boolean;
  /** The file was deleted behind the editor. The tab says so until the text is saved or the file is back. */
  deleted?: boolean;
}

export interface DocumentsState {
  documents: OpenDocument[];
  activeKey: string | null;
}

export function documentKey(id: DocumentId): string {
  return `${id.projectRoot ?? ""}|${id.path}`;
}

export function fileName(path: string): string {
  return path.split(/[\\/]/).pop() ?? path;
}

/** The backend's view of a document: the unsaved buffer plus where it lives. An untitled one has no path. */
export function documentRef(id: DocumentId, text: string): DocumentRef {
  return { projectRoot: id.projectRoot, path: id.untitled ? null : id.path, name: fileName(id.path), text };
}

/** Slash-insensitive, case-insensitive comparison: tools report Windows paths in either spelling. */
export function samePath(left: string, right: string): boolean {
  const normalize = (path: string) => path.replace(/\\/g, "/").toLowerCase();
  return normalize(left) === normalize(right);
}

/** Whether `path` is the file or folder `entry` itself, or lies below that folder. */
export function isWithin(path: string, entry: string): boolean {
  return samePath(path, entry) || samePath(path.slice(0, entry.length + 1), `${entry}/`);
}

/**
 * The document a path from the backend names: the open one with that path, or else a file of the project.
 * A tool may name a file of the project in full, under either slash and any letter case (TASM does): it is
 * the same document as the one opened by its path in the project.
 */
export function documentAt(documents: readonly DocumentId[], projectRoot: string | null, path: string): DocumentId {
  const inProject = (root: string | null) => (root === null ? null : relativeTo(root, path));
  const open = documents.find((document) => {
    const relative = inProject(document.projectRoot);
    return samePath(document.path, path) || (relative !== null && samePath(document.path, relative));
  });
  return open ?? { projectRoot, path: inProject(projectRoot) ?? path };
}

/**
 * An absolute path as seen from the folder `root`, with forward slashes; null when it is not inside it.
 */
export function relativeTo(root: string, path: string): string | null {
  const base = root.replace(/[\\/]+$/, "");
  if (!samePath(path.slice(0, base.length), base) || !/^[\\/]/.test(path.slice(base.length))) return null;
  return path.slice(base.length + 1).replace(/\\/g, "/");
}

/** Where a path is after `from` was renamed to `to`: the entry itself and what lies below it move. */
export function pathAfterRename(path: string, from: string, to: string): string {
  return isWithin(path, from) ? to + path.slice(from.length) : path;
}

/**
 * Makes the documents of a project follow a file or a folder renamed in the explorer. Each one keeps its
 * place among the tabs and its unsaved changes. In a plain folder `projectRoot` is null and the paths absolute.
 */
export function renameDocuments(state: DocumentsState, projectRoot: string | null, from: string, to: string): DocumentsState {
  const documents = state.documents.map((document) => {
    if (document.projectRoot !== projectRoot || document.untitled || !isWithin(document.path, from)) return document;
    const path = pathAfterRename(document.path, from, to);
    return { ...document, path, key: documentKey({ projectRoot, path }), name: fileName(path) };
  });
  const active = state.documents.findIndex((document) => document.key === state.activeKey);
  return { documents, activeKey: documents[active]?.key ?? null };
}

/** Opens a document, or activates it when it is already open. */
/**
 * What a build reported, without the linter's warnings about the documents that are open: the editor checks
 * those as they are typed and reports them itself, so they would show twice, or show what was already fixed.
 */
export function buildProblemsShown<T extends { tool: string; location: { path: string } | null }>(build: T[], documents: DocumentId[]): T[] {
  const open = (path: string) => documents.some((document) => document.projectRoot !== null && samePath(document.path, path));
  return build.filter((diagnostic) => diagnostic.tool !== "idearm-linter" || !diagnostic.location || !open(diagnostic.location.path));
}

/** What Open Recent lists: every item, or the ones of a kind, whose name or path holds what was typed. */
export function recentItemsShown<T extends { kind: string; name: string; path: string }>(
  items: T[],
  kind: "all" | "project" | "file",
  query: string,
): T[] {
  const wanted = query.trim().toLowerCase();
  return items.filter((item) => (kind === "all" || item.kind === kind) && `${item.name} ${item.path}`.toLowerCase().includes(wanted));
}

/**
 * What the next start needs to show the same tabs: the documents that have a file, the caret of each and
 * the one that is showing.
 */
export function sessionOf(
  state: DocumentsState,
  folder: string | null,
  caretOf: (key: string) => TextPosition | undefined,
): SessionState {
  const kept = state.documents.filter((document) => !document.untitled);
  const active = kept.findIndex((document) => document.key === state.activeKey);
  return {
    folder,
    documents: kept.map((document) => ({
      projectRoot: document.projectRoot,
      path: document.path,
      caret: caretOf(document.key) ?? { line: 1, column: 1 },
    })),
    active: active < 0 ? null : active,
  };
}

export function openDocument(
  state: DocumentsState,
  file: DocumentId & { text: string; encoding: string; lineEnding?: string },
): DocumentsState {
  const key = documentKey(file);
  if (state.documents.some((document) => document.key === key)) return { ...state, activeKey: key };
  const opened: OpenDocument = {
    key,
    projectRoot: file.projectRoot,
    path: file.path,
    name: fileName(file.path),
    encoding: file.encoding,
    // A file that is new has the line ending new files are written with.
    lineEnding: file.lineEnding ?? "LF",
    untitled: false,
    savedText: file.text,
    dirty: false,
  };
  return { documents: [...state.documents, opened], activeKey: key };
}

/** Opens an empty Assembly document named `untitled-N.asm`, with the first N that is free. */
export function openUntitled(state: DocumentsState): DocumentsState {
  const taken = new Set(state.documents.map((document) => document.path));
  let number = 1;
  while (taken.has(`untitled-${number}.asm`)) number++;
  const opened = openDocument(state, { projectRoot: null, path: `untitled-${number}.asm`, text: "", encoding: "utf-8" });
  return {
    ...opened,
    documents: opened.documents.map((document) => (document.key === opened.activeKey ? { ...document, untitled: true } : document)),
  };
}

/** Closes a document. Closing the active one activates its right neighbour, or the left one at the end. */
export function closeDocument(state: DocumentsState, key: string): DocumentsState {
  const index = state.documents.findIndex((document) => document.key === key);
  if (index < 0) return state;
  const documents = state.documents.filter((document) => document.key !== key);
  const activeKey =
    state.activeKey === key ? (documents[Math.min(index, documents.length - 1)]?.key ?? null) : state.activeKey;
  return { documents, activeKey };
}

/** Records the editor's current text; the document is dirty while it differs from the saved text. */
export function documentEdited(state: DocumentsState, key: string, text: string): DocumentsState {
  const current = state.documents.find((document) => document.key === key);
  if (!current || current.dirty === (text !== current.savedText)) return state;
  return replaceDocument(state, { ...current, dirty: !current.dirty });
}

/** The file now holds `text`. The editor may hold newer text, typed while the file was written, which stays unsaved. */
export function documentSaved(state: DocumentsState, key: string, text: string, live = text): DocumentsState {
  const current = state.documents.find((document) => document.key === key);
  return current ? replaceDocument(state, { ...current, savedText: text, dirty: live !== text, deleted: false }) : state;
}

/** Marks the document whose file is gone from the disk, or takes the mark away once the file is back. */
export function documentDeleted(state: DocumentsState, key: string, deleted: boolean): DocumentsState {
  const current = state.documents.find((document) => document.key === key);
  return current && Boolean(current.deleted) !== deleted ? replaceDocument(state, { ...current, deleted }) : state;
}

/** The encodings a file can be reopened or saved in, by the names the backend gives them (`Charset::COMMON`). */
export const ENCODINGS = ["UTF-8", "Windows-1252", "CP437", "CP850"] as const;

export function sameEncoding(left: string, right: string): boolean {
  return left.trim().toLowerCase() === right.trim().toLowerCase();
}

/** The document as its file reads in another encoding: the text is the file's, so nothing is unsaved. */
export function documentReopened(state: DocumentsState, key: string, file: { text: string; encoding: string; lineEnding: string }): DocumentsState {
  const current = state.documents.find((document) => document.key === key);
  if (!current) return state;
  return replaceDocument(state, { ...current, savedText: file.text, encoding: file.encoding, lineEnding: file.lineEnding, dirty: false, deleted: false });
}

/** Names the encoding the document is saved in from now on. */
export function documentEncoded(state: DocumentsState, key: string, encoding: string): DocumentsState {
  const current = state.documents.find((document) => document.key === key);
  return current ? replaceDocument(state, { ...current, encoding }) : state;
}

/** Activates the next (`1`) or previous (`-1`) tab, wrapping around. */
export function cycleDocument(state: DocumentsState, step: 1 | -1): DocumentsState {
  const count = state.documents.length;
  if (count < 2) return state;
  const index = state.documents.findIndex((document) => document.key === state.activeKey);
  return { ...state, activeKey: state.documents[(index + step + count) % count].key };
}

function replaceDocument(state: DocumentsState, changed: OpenDocument): DocumentsState {
  return {
    ...state,
    documents: state.documents.map((document) => (document.key === changed.key ? changed : document)),
  };
}
