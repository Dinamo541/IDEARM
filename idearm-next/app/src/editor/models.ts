// One Monaco text model per open document, so undo history survives switching tabs. The models hold the live
// text; the store only tracks which documents are open and whether they are dirty.
import * as monaco from "monaco-editor/editor/editor.api";

import type { DocumentRef } from "../contract/generated/DocumentRef";
import type { TextPosition } from "../contract/generated/TextPosition";
import { documentKey, documentRef, type DocumentId } from "../state/documents";
import { ASM_LANGUAGE_ID, isAssemblyPath } from "./asmLanguage";
import { indentationFor } from "./textOptions";

export function languageForPath(path: string): string {
  return isAssemblyPath(path) ? ASM_LANGUAGE_ID : "plaintext";
}

const documents = new Map<string, DocumentId>();
/** Models of files that are not open, made so a peek view can show them. */
const previews = new Set<string>();

/** Where the caret of each document is, by document key: what the next start puts back. */
const carets = new Map<string, TextPosition>();

export function caretOf(key: string): TextPosition | undefined {
  return carets.get(key);
}

export function setCaret(key: string, position: TextPosition): void {
  carets.set(key, position);
}

/** The path is the file's own, because the peek view titles itself with its last part; the project tells two such files apart. */
function uriFor(id: DocumentId): monaco.Uri {
  return monaco.Uri.from({ scheme: "idearm", path: `/${id.path.replace(/\\/g, "/").replace(/^\/+/, "")}`, query: id.projectRoot ?? "" });
}

export function modelFor(id: DocumentId, initialText: string): monaco.editor.ITextModel {
  const uri = uriFor(id);
  const existing = monaco.editor.getModel(uri);
  if (existing) {
    // A peek view made this model from an earlier reading of the file; the tab opens with the current one.
    if (previews.delete(uri.toString())) existing.setValue(initialText);
    return existing;
  }
  documents.set(uri.toString(), id);
  const model = monaco.editor.createModel(initialText, languageForPath(id.path), uri);
  const indentation = indentationFor(id.path);
  if (indentation) model.updateOptions(indentation);
  return model;
}

/** The address of the model of an open document, or null when the document has no tab. */
export function openModelUri(id: DocumentId): monaco.Uri | null {
  const uri = uriFor(id);
  return monaco.editor.getModel(uri) && !previews.has(uri.toString()) ? uri : null;
}

/**
 * The address of a model that shows a file without a tab in a peek view, which can only show models. Each
 * call brings it up to date with `text`, the file as it is on disk.
 */
export function previewModelUri(id: DocumentId, text: string): monaco.Uri {
  const uri = uriFor(id);
  const existing = monaco.editor.getModel(uri);
  if (existing) {
    if (existing.getValue() !== text) existing.setValue(text);
    return uri;
  }
  documents.set(uri.toString(), id);
  previews.add(uri.toString());
  monaco.editor.createModel(text, languageForPath(id.path), uri);
  return uri;
}

/** The document a model's address stands for, or null when the address is not one of ours. */
export function documentOfUri(uri: monaco.Uri): DocumentId | null {
  return documents.get(uri.toString()) ?? null;
}

export function disposeModel(id: DocumentId): void {
  const uri = uriFor(id);
  documents.delete(uri.toString());
  previews.delete(uri.toString());
  carets.delete(documentKey(id));
  monaco.editor.getModel(uri)?.dispose();
}

/** The live text of an open document, or null when it has no model. */
export function documentText(id: DocumentId): string | null {
  return monaco.editor.getModel(uriFor(id))?.getValue() ?? null;
}

/** Replaces the live text of an open document with what its file now holds. One without a model has none to replace. */
export function replaceDocumentText(id: DocumentId, text: string): void {
  monaco.editor.getModel(uriFor(id))?.setValue(text);
}

/** Gives the live text of a renamed document to the model of its new name. The undo history stays behind. */
export function renameModel(from: DocumentId, to: DocumentId): void {
  const text = documentText(from);
  disposeModel(from);
  if (text !== null) modelFor(to, text);
}

/** The backend's view of a model: the unsaved buffer plus where it lives. */
export function documentRefOf(model: monaco.editor.ITextModel): DocumentRef | null {
  const id = documents.get(model.uri.toString());
  return id ? documentRef(id, model.getValue()) : null;
}
