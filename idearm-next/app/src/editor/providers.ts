// Completion, hover, outline, definition and references for `asm`, answered by the backend. Each provider returns nothing when the
// command rejects, so the editor keeps working while a command is not implemented yet.
import * as monaco from "monaco-editor/editor/editor.api";

import { api } from "../contract/api";
import type { CompletionKind } from "../contract/generated/CompletionKind";
import type { HoverInfo } from "../contract/generated/HoverInfo";
import type { Location } from "../contract/generated/Location";
import type { OutlineItem } from "../contract/generated/OutlineItem";
import { translate } from "../i18n";
import { openFile, openKnowledgeEntry } from "../state/actions";
import { documentAt } from "../state/documents";
import { useWorkbench } from "../state/store";
import { ASM_LANGUAGE_ID } from "./asmLanguage";
import { documentOfUri, documentRefOf, openModelUri, previewModelUri } from "./models";

const COMPLETION_KIND: Record<CompletionKind, monaco.languages.CompletionItemKind> = {
  instruction: monaco.languages.CompletionItemKind.Keyword,
  register: monaco.languages.CompletionItemKind.Variable,
  directive: monaco.languages.CompletionItemKind.Property,
  procedure: monaco.languages.CompletionItemKind.Function,
  label: monaco.languages.CompletionItemKind.Reference,
  variable: monaco.languages.CompletionItemKind.Field,
  constant: monaco.languages.CompletionItemKind.Constant,
};

function fenced(code: string): string {
  return "```asm\n" + code + "\n```";
}

const SHOW_IN_ACADEMIC_CENTER = "idearm.showInAcademicCenter";

/** A link under a hover that opens its Academic Center entry. */
function knowledgeLink(id: string): monaco.IMarkdownString {
  const label = translate(useWorkbench.getState().locale, "editor.context.showInAcademicCenter");
  const argument = encodeURIComponent(JSON.stringify(id));
  return { value: `[${label}](command:${SHOW_IN_ACADEMIC_CENTER}?${argument})`, isTrusted: { enabledCommands: [SHOW_IN_ACADEMIC_CENTER] } };
}

function hoverContents(info: HoverInfo): monaco.IMarkdownString[] {
  const contents: monaco.IMarkdownString[] = [{ value: `**${info.title}**` }];
  if (info.syntax) contents.push({ value: fenced(info.syntax) });
  if (info.description) contents.push({ value: info.description });
  if (info.number) contents.push({ value: `\`${info.number}\`` });
  if (info.flagsTable) contents.push({ value: info.flagsTable });
  if (info.example) contents.push({ value: fenced(info.example) });
  if (info.symbol) {
    const { kind, file, line, liveValue } = info.symbol;
    contents.push({ value: `${kind} · ${file}:${line}${liveValue ? ` · \`${liveValue}\`` : ""}` });
  }
  if (info.knowledgeId) contents.push(knowledgeLink(info.knowledgeId));
  return info.secondary ? [...contents, ...hoverContents(info.secondary)] : contents;
}

const SYMBOL_KIND: Record<string, monaco.languages.SymbolKind> = {
  procedure: monaco.languages.SymbolKind.Function,
  proc: monaco.languages.SymbolKind.Function,
  segment: monaco.languages.SymbolKind.Namespace,
  macro: monaco.languages.SymbolKind.Method,
  variable: monaco.languages.SymbolKind.Variable,
  constant: monaco.languages.SymbolKind.Constant,
  struct: monaco.languages.SymbolKind.Struct,
};

function toSymbol(item: OutlineItem): monaco.languages.DocumentSymbol {
  const range = new monaco.Range(item.line, item.column, item.line, item.column + item.name.length);
  return {
    name: item.name,
    detail: item.kind,
    kind: SYMBOL_KIND[item.kind.toLowerCase()] ?? monaco.languages.SymbolKind.Key,
    tags: [],
    range,
    selectionRange: range,
    children: item.children.map(toSymbol),
  };
}

/**
 * A place the backend names, as Monaco wants it: on a model. A file without a tab is read from disk into a
 * model of its own, because the peek view cannot show anything else. Null when the file cannot be read.
 */
async function toMonacoLocation(location: Location): Promise<monaco.languages.Location | null> {
  const { documents, project } = useWorkbench.getState();
  const id = documentAt(documents, project?.root ?? null, location.path);
  let uri = openModelUri(id);
  if (!uri) {
    const file = await api.readFile(id.projectRoot, id.path).catch(() => null);
    if (!file) return null;
    uri = previewModelUri(id, file.text);
  }
  const line = location.line ?? 1;
  const column = location.column ?? 1;
  return { uri, range: new monaco.Range(line, column, line, column + (location.length ?? 0)) };
}

async function toMonacoLocations(locations: Location[]): Promise<monaco.languages.Location[]> {
  return (await Promise.all(locations.map(toMonacoLocation))).filter((location) => location !== null);
}

export function registerAsmProviders(): void {
  monaco.editor.registerCommand(SHOW_IN_ACADEMIC_CENTER, (_accessor, id: string) => void openKnowledgeEntry(id));

  // F12 and Shift+F12 are Monaco's own keys and its own peek view; the backend says where the symbol is.
  monaco.languages.registerDefinitionProvider(ASM_LANGUAGE_ID, {
    async provideDefinition(model, position) {
      const document = documentRefOf(model);
      if (!document) return null;
      const found = await api.definition(document, { line: position.lineNumber, column: position.column }).catch(() => null);
      return found && toMonacoLocation(found);
    },
  });

  monaco.languages.registerReferenceProvider(ASM_LANGUAGE_ID, {
    async provideReferences(model, position) {
      const document = documentRefOf(model);
      if (!document) return [];
      const found = await api.references(document, { line: position.lineNumber, column: position.column }).catch(() => []);
      return toMonacoLocations(found);
    },
  });

  // An editor shows one document; a place in another file opens that file as a tab, as a click on a problem does.
  monaco.editor.registerEditorOpener({
    openCodeEditor(_source, resource, place) {
      const id = documentOfUri(resource);
      if (!id) return false;
      const position = place && ("startLineNumber" in place ? { line: place.startLineNumber, column: place.startColumn } : { line: place.lineNumber, column: place.column });
      void openFile(id.projectRoot, id.path, position);
      return true;
    },
  });

  monaco.languages.registerCompletionItemProvider(ASM_LANGUAGE_ID, {
    async provideCompletionItems(model, position) {
      const document = documentRefOf(model);
      if (!document) return { suggestions: [] };
      const word = model.getWordUntilPosition(position);
      const range = new monaco.Range(position.lineNumber, word.startColumn, position.lineNumber, word.endColumn);
      const items = await api
        .complete(document, { line: position.lineNumber, column: position.column }, useWorkbench.getState().locale)
        .catch(() => []);
      return {
        suggestions: items.map((item) => ({
          label: item.minCpu ? { label: item.label, description: item.minCpu } : item.label,
          kind: COMPLETION_KIND[item.kind],
          insertText: item.insertText,
          detail: item.detail ?? undefined,
          documentation: item.documentation ?? undefined,
          range,
        })),
      };
    },
  });

  monaco.languages.registerHoverProvider(ASM_LANGUAGE_ID, {
    async provideHover(model, position) {
      const document = documentRefOf(model);
      if (!document) return null;
      const info = await api
        .hover(document, { line: position.lineNumber, column: position.column }, useWorkbench.getState().locale)
        .catch(() => null);
      return info ? { contents: hoverContents(info) } : null;
    },
  });

  monaco.languages.registerDocumentSymbolProvider(ASM_LANGUAGE_ID, {
    async provideDocumentSymbols(model) {
      const document = documentRefOf(model);
      if (!document) return [];
      const items = await api.outline(document).catch(() => []);
      return items.map(toSymbol);
    },
  });
}
