// What happens around the open folder: leaving it for another one, files that change on disk behind the
// editor, the way back from the Tool Doctor and the recent items, against the in-memory backend.
import { renderToStaticMarkup } from "react-dom/server";
import { beforeEach, describe, expect, it, vi } from "vitest";

// The editor's models load Monaco, which needs a browser.
const models = vi.hoisted(() => ({
  disposeModel: vi.fn(),
  documentText: vi.fn((): string | null => null),
  renameModel: vi.fn(),
  replaceDocumentText: vi.fn(),
}));
vi.mock("../editor/models", () => models);

const { api } = await import("../contract/api");
const { commands } = await import("../commands/workbenchCommands");
const { DialogHost } = await import("../workbench/Dialogs");
const actions = await import("./actions");
const { useWorkbench } = await import("./store");
const { startingSession } = await import("./session");
const { documentEncoded } = await import("./documents");

vi.stubGlobal("window", { setTimeout, clearTimeout });
vi.stubGlobal("requestAnimationFrame", (run: () => void) => run());

const get = useWorkbench.getState;
const FIRST = "C:/course/first";
const SECOND = "C:/course/second";
const roots = () => get().documents.map((document) => document.projectRoot);
const mainOf = (root: string) => get().documents.find((document) => document.projectRoot === root && document.path === "src/main.asm")!;

beforeEach(async () => {
  vi.restoreAllMocks();
  models.documentText.mockReturnValue(null);
  models.replaceDocumentText.mockClear();
  get().documents.forEach((document) => actions.discardDocument(document.key));
  useWorkbench.setState({ project: null, folder: null, dialog: null, locale: "en" });
  await actions.openProject(FIRST);
});

describe("leaving the open project for another one", () => {
  it("closes the tabs of the project that is left", async () => {
    await api.writeFile(null, "C:/elsewhere/loose.asm", "; on its own", "utf-8");
    await actions.openFile(null, "C:/elsewhere/loose.asm");
    expect(roots()).toEqual([FIRST, null]);

    await actions.openProject(SECOND);

    expect(get().project?.root).toBe(SECOND);
    expect(roots()).toEqual([SECOND]);
  });

  it("forgets what the last build and the last program left, unless a program still runs", async () => {
    const left = {
      buildLog: "tasm main.asm",
      programOutput: "Hello",
      programSession: { ...startingSession("debug"), state: "exited" as const },
      buildDiagnostics: [{ severity: "error" as const, message: "Undefined symbol", file: "src/main.asm", line: 3, column: 1 }],
    };
    useWorkbench.setState({ ...left, task: { kind: "run", id: 4 } } as never);
    await actions.openProject(SECOND);
    expect(get()).toMatchObject({ buildLog: "tasm main.asm", programOutput: "Hello" });

    useWorkbench.setState({ task: null });
    await actions.openProject(FIRST);

    expect(get()).toMatchObject({ buildLog: "", programOutput: "", programSession: null, buildDiagnostics: [], buildOutcome: null });
  });

  it("asks about unsaved changes first, with the question of closing the window, and waits for the answer", async () => {
    actions.documentChanged(mainOf(FIRST), "; changed\n");
    expect(mainOf(FIRST).dirty).toBe(true);

    await actions.openProject(SECOND);

    const { dialog } = get();
    if (dialog?.kind !== "confirmQuit" || !dialog.then) throw new Error(`No question was asked: ${dialog?.kind}`);
    expect(get().project?.root).toBe(FIRST);
    const markup = renderToStaticMarkup(<DialogHost dialog={dialog} />);
    expect(markup).toContain("Save your changes before closing these files?");
    for (const answer of ["Cancel", "Don&#x27;t Save", "Save All"]) expect(markup).toContain(`>${answer}<`);

    // Don't Save: the other project opens and the changed tab goes with the rest.
    useWorkbench.setState({ dialog: null });
    dialog.then();
    await vi.waitFor(() => expect(get().project?.root).toBe(SECOND));
    await vi.waitFor(() => expect(roots()).toEqual([SECOND]));
  });

  it("asks nothing when the same project is opened again, and keeps its tabs", async () => {
    actions.documentChanged(mainOf(FIRST), "; changed\n");

    await actions.openProject(FIRST);

    expect(get().dialog).toBeNull();
    expect(mainOf(FIRST).dirty).toBe(true);
  });

  it("asks before New Project too", async () => {
    actions.documentChanged(mainOf(FIRST), "; changed\n");

    await actions.showNewProject();
    expect(get().dialog?.kind).toBe("confirmQuit");

    actions.discardDocument(mainOf(FIRST).key);
    await actions.showNewProject();
    expect(get().dialog?.kind).toBe("newProject");
  });
});

describe("a file that changes on disk behind the editor", () => {
  it("is read again into a tab without unsaved changes", async () => {
    const before = mainOf(FIRST);
    models.documentText.mockReturnValue(before.savedText);
    await api.writeFile(FIRST, "src/main.asm", "; written by another program\n", before.encoding);

    await actions.reloadChangedDocuments(FIRST);

    expect(mainOf(FIRST)).toMatchObject({ savedText: "; written by another program\n", dirty: false });
    expect(models.replaceDocumentText).toHaveBeenCalledWith(expect.objectContaining({ path: "src/main.asm" }), "; written by another program\n");
  });

  it("leaves a tab with unsaved changes alone and says so once in the status bar", async () => {
    actions.documentChanged(mainOf(FIRST), "; mine\n");
    models.documentText.mockReturnValue("; mine\n");
    await api.writeFile(FIRST, "src/main.asm", "; theirs\n", "utf-8");

    await actions.reloadChangedDocuments(FIRST);

    expect(mainOf(FIRST).dirty).toBe(true);
    expect(models.replaceDocumentText).not.toHaveBeenCalled();
    expect(get().status).toEqual({ key: "status.changedOnDisk", args: ["main.asm"] });

    actions.setStatus("status.ready");
    await actions.reloadChangedDocuments(FIRST);
    expect(get().status.key).toBe("status.ready");
  });

  it("does not touch a tab whose file is as the tab last saw it", async () => {
    await actions.reloadChangedDocuments(FIRST);
    expect(models.replaceDocumentText).not.toHaveBeenCalled();
  });

  it("is read again in the encoding of its tab, not guessed again", async () => {
    useWorkbench.setState((state) => documentEncoded(state, mainOf(FIRST).key, "CP437"));
    const read = vi.spyOn(api, "readFile");

    await actions.reloadChangedDocuments(FIRST);

    expect(read).toHaveBeenCalledWith(FIRST, "src/main.asm", "CP437");
  });
});

describe("saving", () => {
  it("leaves the tab unsaved when the user typed while the file was written", async () => {
    models.documentText.mockReturnValueOnce("; saved\n").mockReturnValue("; saved\n; typed meanwhile\n");

    expect(await actions.saveDocument(mainOf(FIRST))).toBe(true);

    expect(mainOf(FIRST)).toMatchObject({ savedText: "; saved\n", dirty: true });
  });

  const otherOf = () => get().documents.find((document) => document.path === "src/other.asm")!;
  const openOther = async () => {
    await api.writeFile(FIRST, "src/other.asm", "; other\n", "utf-8");
    await actions.openFile(FIRST, "src/other.asm");
  };

  it("under the name of another open tab, gives that tab the text just saved", async () => {
    await openOther();
    // The text of the tab saved, then the text of the tab whose file it replaces.
    models.documentText.mockReturnValueOnce("; from main\n").mockReturnValueOnce("; other\n");

    await actions.saveDocumentAs(mainOf(FIRST).key, `${FIRST}/src/other.asm`);

    expect(get().documents.map((document) => document.path)).toEqual(["src/other.asm"]);
    expect(get().activeKey).toBe(otherOf().key);
    expect(otherOf()).toMatchObject({ savedText: "; from main\n", dirty: false });
    expect(models.replaceDocumentText).toHaveBeenCalledWith(expect.objectContaining({ path: "src/other.asm" }), "; from main\n");
  });

  it("under the name of another open tab with unsaved changes, keeps them and says so", async () => {
    await openOther();
    actions.documentChanged(otherOf(), "; mine\n");
    models.documentText.mockReturnValueOnce("; from main\n").mockReturnValueOnce("; mine\n");

    await actions.saveDocumentAs(mainOf(FIRST).key, `${FIRST}/src/other.asm`);

    expect(otherOf()).toMatchObject({ savedText: "; from main\n", dirty: true });
    expect(models.replaceDocumentText).not.toHaveBeenCalled();
    expect(get().status).toEqual({ key: "status.changedOnDisk", args: ["other.asm"] });
  });
});

describe("the dialogs of a project", () => {
  it("drop the reason of the last failure once the user changes something", async () => {
    const options = await api.projectOptions();
    useWorkbench.setState({ dialog: { kind: "newProject", options, error: "The name is taken." } });

    actions.clearDialogError();

    expect(get().dialog).toEqual({ kind: "newProject", options, error: undefined });
  });

  it("come back from the Tool Doctor with what was typed and the toolchains read again", async () => {
    const options = await api.projectOptions();
    const profile = options.defaultTarget;
    const without = { ...options, targets: options.targets.map((target) => ({ ...target, toolchains: [] })) };
    const draft = { name: "tarea1", parent: "C:/course", choice: { profile, toolchain: null, debugger: null } };

    await actions.showToolDoctor({ kind: "newProject", options: without, draft });
    expect(get().dialog).toMatchObject({ kind: "toolDoctor", resume: { kind: "newProject" } });
    await actions.closeToolDoctor();

    const { dialog } = get();
    if (dialog?.kind !== "newProject") throw new Error(`New Project did not come back: ${dialog?.kind}`);
    expect(dialog.options).toEqual(options);
    expect(dialog.draft).toMatchObject({ name: "tarea1", parent: "C:/course", choice: { profile } });
    expect(dialog.draft?.choice.toolchain).not.toBeNull();
    const markup = renderToStaticMarkup(<DialogHost dialog={dialog} />);
    expect(markup).toContain('value="tarea1"');
    expect(markup).toContain('value="C:/course"');

    // Opened from the Help menu it only closes.
    await actions.showToolDoctor();
    await actions.closeToolDoctor();
    expect(get().dialog).toBeNull();
  });
});

describe("open recent", () => {
  it("reads the list again when it opens, so what is gone from the disk is not offered", async () => {
    useWorkbench.setState({ recentItems: [{ kind: "file", name: "gone.asm", path: "C:/gone.asm" }] });
    const list = vi.spyOn(api, "listRecentItems").mockResolvedValue([]);

    commands.find((command) => command.id === "file.openRecent")?.run();

    await vi.waitFor(() => expect(get().dialog).toEqual({ kind: "openRecent" }));
    expect(list).toHaveBeenCalledTimes(1);
    expect(get().recentItems).toEqual([]);
  });
});
