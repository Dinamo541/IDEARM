// One Monaco text model per open document, so undo history survives switching tabs. The models hold the live
// text; the store only tracks which documents are open and whether they are dirty.
import * as monaco from "monaco-editor/editor/editor.api";

import type { DocumentRef } from "../contract/generated/DocumentRef";
import { documentKey, documentRef, type DocumentId } from "../state/documents";
import { ASM_LANGUAGE_ID, isAssemblyPath } from "./asmLanguage";

export function languageForPath(path: string): string {
  return isAssemblyPath(path) ? ASM_LANGUAGE_ID : "plaintext";
}

const documents = new Map<string, DocumentId>();

function uriFor(id: DocumentId): monaco.Uri {
  return monaco.Uri.from({ scheme: "idearm", path: `/${encodeURIComponent(documentKey(id))}` });
}

export function modelFor(id: DocumentId, initialText: string): monaco.editor.ITextModel {
  const uri = uriFor(id);
  const existing = monaco.editor.getModel(uri);
  if (existing) return existing;
  documents.set(uri.toString(), id);
  return monaco.editor.createModel(initialText, languageForPath(id.path), uri);
}

export function disposeModel(id: DocumentId): void {
  const uri = uriFor(id);
  documents.delete(uri.toString());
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
