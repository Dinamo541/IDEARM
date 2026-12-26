// The ways into the Academic Center from outside it: the link under a hover, Shift+F1 and About → Sources.
// Monaco needs a browser, so its API is replaced by one that keeps what the app registers; the backend is the
// mock one.
import { isValidElement, type ReactElement, type ReactNode } from "react";
import { renderToStaticMarkup } from "react-dom/server";
import { beforeEach, describe, expect, it, vi } from "vitest";

import type { DocumentRef } from "../contract/generated/DocumentRef";
import type { CodeEditorHandle } from "../editor/CodeEditor";

type HoverProvider = {
  provideHover(model: unknown, position: { lineNumber: number; column: number }): Promise<{ contents: Markdown[] } | null>;
};
type Markdown = { value: string; isTrusted?: { enabledCommands: string[] } };

const registered = vi.hoisted(() => ({
  commands: new Map<string, (accessor: unknown, ...args: unknown[]) => void>(),
  hover: null as unknown,
}));

vi.mock("monaco-editor/editor/editor.api", () => {
  const names = () => new Proxy({}, { get: (_target, name) => name });
  return {
    Range: class {},
    editor: {
      registerCommand: (id: string, handler: (accessor: unknown, ...args: unknown[]) => void) => registered.commands.set(id, handler),
      registerEditorOpener: () => undefined,
    },
    languages: {
      CompletionItemKind: names(),
      SymbolKind: names(),
      registerDefinitionProvider: () => undefined,
      registerReferenceProvider: () => undefined,
      registerCompletionItemProvider: () => undefined,
      registerDocumentSymbolProvider: () => undefined,
      registerHoverProvider: (_language: string, provider: unknown) => (registered.hover = provider),
    },
  };
});

// A model is its document here.
vi.mock("../editor/models", () => ({
  disposeModel: vi.fn(),
  documentText: vi.fn(() => null),
  documentRefOf: (model: DocumentRef) => model,
}));

const { registerAsmProviders } = await import("../editor/providers");
const { createKeyDispatcher, runFromKeyboard } = await import("../commands/registry");
const { commands } = await import("../commands/workbenchCommands");
const actions = await import("../state/actions");
const { useWorkbench } = await import("../state/store");
const { DialogHost } = await import("../workbench/Dialogs");
const { initialCenter } = await import("./center");
const { useAcademic } = await import("./store");

registerAsmProviders();

const SOURCE: DocumentRef = { projectRoot: null, path: "hello.asm", name: "hello.asm", text: "mov ax, 4C00h" };

/** The links of a hover whose commands the editor is allowed to run, as `[command, arguments]`. */
async function hoverLinks(column: number): Promise<Array<[string, unknown[]]>> {
  const hover = await (registered.hover as HoverProvider).provideHover(SOURCE, { lineNumber: 1, column });
  return (hover?.contents ?? []).flatMap((content) =>
    [...content.value.matchAll(/\]\(command:([^?)]+)\?([^)]*)\)/g)]
      .filter(([, command]) => content.isTrusted?.enabledCommands.includes(command))
      .map(([, command, query]): [string, unknown[]] => {
        // Monaco reads the query of a command link as JSON and passes it on, as one argument unless it is a list.
        const argument: unknown = JSON.parse(decodeURIComponent(query));
        return [command, Array.isArray(argument) ? argument : [argument]];
      }),
  );
}

/** Runs a command the way the editor does when its link is activated. */
function activate([command, args]: [string, unknown[]]) {
  registered.commands.get(command)!(null, ...args);
}

/** An editor with the caret on a word, or between words. */
function caretOn(word: string | null) {
  actions.editorHandle.current = { wordAtCursor: () => word } as CodeEditorHandle;
}

function pressShiftF1() {
  const match = createKeyDispatcher(commands)("Shift+F1");
  if (match.kind !== "command") throw new Error("Shift+F1 reaches no command");
  runFromKeyboard(match.command);
}

const academicShown = () => {
  const { layout } = useWorkbench.getState();
  return layout.sideBarVisible && layout.sideView === "academic";
};

const opened = () => {
  const { page, entry } = useAcademic.getState();
  return page === "entry" ? (entry?.id ?? null) : null;
};

type Props = Record<string, unknown> & { children?: ReactNode };

/** Every element of a tree, components unfolded. */
function elements(node: ReactNode): ReactElement<Props>[] {
  if (Array.isArray(node)) return node.flatMap(elements);
  if (!isValidElement<Props>(node)) return [];
  if (typeof node.type === "function") return elements((node.type as (props: Props) => ReactNode)(node.props));
  return [node, ...elements(node.props.children)];
}

/** The elements of a tree whose components read the store: they are unfolded inside a render, where hooks work. */
function rendered(tree: ReactNode): ReactElement<Props>[] {
  let found: ReactElement<Props>[] = [];
  const Probe = () => {
    found = elements(tree);
    return null;
  };
  renderToStaticMarkup(<Probe />);
  return found;
}

beforeEach(() => {
  useAcademic.setState(initialCenter(), true);
  useWorkbench.setState({ dialog: null, status: undefined, locale: "en", project: null });
  useWorkbench.getState().setLayout({ sideBarVisible: false, sideView: "explorer" });
  actions.editorHandle.current = null;
});

describe("the link under a hover", () => {
  it("opens the entry of the instruction it is shown for", async () => {
    const links = await hoverLinks(2);
    expect(links).toEqual([["idearm.showInAcademicCenter", ["x86.instr.mov"]]]);

    activate(links[0]);

    await vi.waitFor(() => expect(opened()).toBe("x86.instr.mov"));
    expect(academicShown()).toBe(true);
    expect(useAcademic.getState().history).toEqual(["x86.instr.mov"]);
  });

  it("opens the entry of a register", async () => {
    const [link] = await hoverLinks(5);
    activate(link);
    await vi.waitFor(() => expect(opened()).toBe("x86.reg.ax"));
    expect(useAcademic.getState().entry?.title).toBe("AX");
  });

  it("is named in the language of the UI", async () => {
    const label = async () => (await (registered.hover as HoverProvider).provideHover(SOURCE, { lineNumber: 1, column: 2 }))!.contents.at(-1)!.value;
    expect(await label()).toMatch(/^\[Show in Academic Center\]\(command:/);
    useWorkbench.setState({ locale: "es" });
    expect(await label()).toMatch(/^\[Mostrar en el Centro Académico\]\(command:/);
  });

  it("is left out of a hover that has no entry", async () => {
    expect(await hoverLinks(10)).toEqual([]);
  });
});

describe("Shift+F1", () => {
  it("opens the entry of the instruction under the caret", async () => {
    caretOn("mov");
    pressShiftF1();
    await vi.waitFor(() => expect(opened()).toBe("x86.instr.mov"));
    expect(academicShown()).toBe(true);
  });

  it("opens the entry of the register under the caret", async () => {
    caretOn("ax");
    pressShiftF1();
    await vi.waitFor(() => expect(opened()).toBe("x86.reg.ax"));
  });

  it("searches for a word that nothing documents, and says so", async () => {
    caretOn("banana");
    pressShiftF1();
    await vi.waitFor(() => expect(useAcademic.getState().results).toEqual([]));
    expect(academicShown()).toBe(true);
    expect(opened()).toBeNull();
    expect(useAcademic.getState().filter.query).toBe("banana");
    expect(useWorkbench.getState().status).toEqual({ key: "academic.notFound", args: ["banana"] });
  });

  it("shows the Academic Center as it was when the caret is on no word, or no editor is open", () => {
    for (const editor of [() => caretOn(null), () => (actions.editorHandle.current = null)]) {
      useWorkbench.getState().setLayout({ sideBarVisible: false, sideView: "explorer" });
      editor();
      pressShiftF1();
      expect(academicShown()).toBe(true);
      expect(useAcademic.getState()).toMatchObject({ page: "browse", entry: null, history: [], notFound: null });
      expect(useAcademic.getState().filter.query).toBe("");
    }
  });
});

describe("the way to the Sources page", () => {
  const sourcesShown = async () => {
    await vi.waitFor(() => expect(useAcademic.getState().sources?.map((work) => work.key)).toContain("src.irvine.5e-es"));
    expect(useAcademic.getState().page).toBe("sources");
    expect(academicShown()).toBe(true);
  };

  it("goes from Help → About through the button Sources of the dialog, which it closes", async () => {
    commands.find((command) => command.id === "help.about")!.run();
    const { dialog } = useWorkbench.getState();
    expect(dialog).toEqual({ kind: "about" });

    const buttons = rendered(<DialogHost dialog={dialog!} />).filter((element) => element.type === "button");
    const sources = buttons.filter((button) => button.props.children === "Sources...");
    expect(sources).toHaveLength(1);
    (sources[0].props.onClick as () => void)();

    expect(useWorkbench.getState().dialog).toBeNull();
    await sourcesShown();
  });

  it("is also in the Help menu", async () => {
    const command = commands.find((candidate) => candidate.id === "help.sources")!;
    expect(command.menu).toBe("help");
    command.run();
    await sourcesShown();
  });
});
