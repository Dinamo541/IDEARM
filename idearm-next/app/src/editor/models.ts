// One Monaco text model per open document, so undo history survives switching tabs. The models hold the live
// text; the store only tracks which documents are open and whether they are dirty.
import * as monaco from "monaco-editor/editor/editor.api";

import type { DocumentRef } from "../contract/generated/DocumentRef";
import { documentKey, type DocumentId } from "../state/documents";
import { ASM_EXTENSIONS, ASM_LANGUAGE_ID } from "./asmLanguage";

export function languageForPath(path: string): string {
  const lower = path.toLowerCase();
  return ASM_EXTENSIONS.some((extension) => lower.endsWith(extension)) ? ASM_LANGUAGE_ID : "plaintext";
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

/** The backend's view of a model: the unsaved buffer plus where it lives. */
export function documentRefOf(model: monaco.editor.ITextModel): DocumentRef | null {
  const id = documents.get(model.uri.toString());
  return id ? { projectRoot: id.projectRoot, path: id.path, text: model.getValue() } : null;
}
