// Creating a project, setting up a folder and changing a project (ADR-023): what the three dialogs offer,
// and what their actions do to the workbench, against the in-memory backend.
import { renderToStaticMarkup } from "react-dom/server";
import { beforeEach, describe, expect, it, vi } from "vitest";

import type { FolderSurvey } from "../contract/generated/FolderSurvey";
import type { ProjectOptions } from "../contract/generated/ProjectOptions";
import type { ProjectProperties } from "../contract/generated/ProjectProperties";
import type { TargetOption } from "../contract/generated/TargetOption";

// The editor's models load Monaco, which needs a browser.
const models = vi.hoisted(() => ({ disposeModel: vi.fn(), documentText: vi.fn((): string | null => null), renameModel: vi.fn(), replaceDocumentText: vi.fn() }));
vi.mock("../editor/models", () => models);

const { api } = await import("../contract/api");
const { translate } = await import("../i18n");
const { commands } = await import("../commands/workbenchCommands");
const { DialogHost } = await import("../workbench/Dialogs");
const actions = await import("./actions");
const setup = await import("./projectSetup");
const { useWorkbench } = await import("./store");

// The analysis of the editor waits on a timer of the window, and a reveal on its next frame. The store is
// created before the window exists, so it keeps nothing in it.
vi.stubGlobal("window", { setTimeout, clearTimeout });
vi.stubGlobal("requestAnimationFrame", (run: () => void) => run());

const get = useWorkbench.getState;

const emulator = { id: "emu8086", name: null, installed: true };
const dos: TargetOption = {
  profile: "dos-exe-16",
  family: "dos",
  platform: "DOS",
  bits: 16,
  defaultCpu: "8086",
  cpus: ["8086", "80286"],
  toolchains: [
    { id: "borland-tasm", installed: true, debuggers: [emulator, { id: "external", name: "Turbo Debugger", installed: false }] },
    { id: "microsoft-masm", installed: false, debuggers: [emulator, { id: "external", name: "CodeView", installed: true }] },
  ],
  defaultToolchain: "borland-tasm",
  defaultDebugger: "emu8086",
  runEnvironments: ["dosbox", "dosbox-x"],
};
const native = (profile: string, installed: boolean): TargetOption => ({
  profile,
  family: "native",
  platform: "Windows",
  bits: 64,
  defaultCpu: "x86-64",
  cpus: ["x86-64"],
  toolchains: [{ id: "nasm", installed, debuggers: [{ id: "gdb", name: null, installed }] }],
  defaultToolchain: "nasm",
  defaultDebugger: "gdb",
  runEnvironments: ["host"],
});
const OPTIONS: ProjectOptions = { targets: [dos, native("win-pe32-console", true), native("win-pe64-console", true)], defaultTarget: "dos-exe-16" };
/** A machine without NASM. */
const WITHOUT_NASM: ProjectOptions = { ...OPTIONS, targets: [dos, native("win-pe64-console", false)] };

const survey = (changes: Partial<FolderSurvey> = {}): FolderSurvey => ({
  hasDescription: false,
  hasGitignore: false,
  name: "tareas",
  sources: ["hola.asm", "lib/util.asm"],
  mainFile: "hola.asm",
  targetProfile: "win-pe64-console",
  toolchain: "nasm",
  enclosingProject: null,
  ...changes,
});

const PROPERTIES: ProjectProperties = {
  targetProfile: "dos-exe-16",
  cpu: "",
  toolchain: "microsoft-masm",
  runEnvironment: "dosbox",
  debugger: "external",
  entry: "src/main.asm",
  include: ["inc"],
};

/** The texts of the options a rendered dialog marks as selected. */
const selected = (markup: string) => [...markup.matchAll(/<li[^>]*role="option"[^>]*aria-selected="true"[^>]*>([^<]*)</g)].map((match) => match[1]);
const optionTexts = (markup: string) => [...markup.matchAll(/<li[^>]*role="option"[^>]*>([^<]*)</g)].map((match) => match[1]);
const disabledButtons = (markup: string) => [...markup.matchAll(/<button[^>]*disabled=""[^>]*>([^<]*)</g)].map((match) => match[1]);

describe("new project dialog", () => {
  const render = (options: ProjectOptions, error?: string) => renderToStaticMarkup(<DialogHost dialog={{ kind: "newProject", options, error }} />);

  it("offers the two families, one per line, and inside one only what this machine has", () => {
    const markup = render(OPTIONS);
    expect(markup).toContain("DOS 16-bit (TASM/MASM)");
    expect(markup).toContain("Windows/Linux (NASM)");
    // DOS has one profile, so there is none to choose; MASM is not installed, nor is Turbo Debugger.
    expect(optionTexts(markup)).toEqual(["TASM", "Built-in emulator"]);
    expect(disabledButtons(markup)).toEqual(["Create"]);
  });

  it("chooses the family by the profile, then a profile of it with its own toolchain and debugger", () => {
    const first = setup.initialChoice(OPTIONS);
    expect(first).toEqual({ profile: "dos-exe-16", toolchain: "borland-tasm", debugger: "emu8086" });
    expect(setup.targetView(OPTIONS, first)).toMatchObject({ families: ["dos", "native"], family: "dos" });

    const moved = setup.chooseFamily(OPTIONS, "native");
    expect(moved).toEqual({ profile: "win-pe32-console", toolchain: "nasm", debugger: "gdb" });
    expect(setup.targetView(OPTIONS, moved).profiles.map((target) => target.profile)).toEqual(["win-pe32-console", "win-pe64-console"]);
    expect(setup.projectChoices(setup.chooseProfile(OPTIONS, "win-pe64-console"))).toEqual({
      targetProfile: "win-pe64-console",
      cpu: null,
      toolchain: "nasm",
      debugger: "gdb",
    });
  });

  it("starts on the profile the machine says, and goes back to it inside its family", () => {
    // What a Linux machine sends: its own profile as the one to start with.
    const linux: ProjectOptions = { targets: [...OPTIONS.targets, native("linux-elf64", true)], defaultTarget: "linux-elf64" };
    const first = setup.initialChoice(linux);
    expect(first).toEqual({ profile: "linux-elf64", toolchain: "nasm", debugger: "gdb" });
    expect(setup.targetView(linux, first).family).toBe("native");
    expect(setup.chooseFamily(linux, "native").profile).toBe("linux-elf64");
    expect(setup.chooseFamily(linux, "dos").profile).toBe("dos-exe-16");
    expect(selected(render(linux))).toContain("Linux, 64-bit");
  });

  it("does not create a project while no toolchain of the target is ready, and offers the Tool Doctor", () => {
    const choice = setup.chooseFamily(WITHOUT_NASM, "native");
    expect(choice).toEqual({ profile: "win-pe64-console", toolchain: null, debugger: null });
    expect(setup.targetView(WITHOUT_NASM, choice)).toMatchObject({ toolchains: [], debuggers: [], ready: false });

    const onlyNative = renderToStaticMarkup(<DialogHost dialog={{ kind: "newProject", options: { ...WITHOUT_NASM, targets: [WITHOUT_NASM.targets[1]], defaultTarget: "win-pe64-console" } }} />);
    expect(optionTexts(onlyNative)).toEqual([]);
    expect(onlyNative).toContain("No toolchain for this target is ready on this computer");
    expect(onlyNative).toContain("Open Tool Doctor");
    expect(disabledButtons(onlyNative)).toEqual(["Create"]);

    // Set up this folder waits for a toolchain too, unless idearm.toml is not asked for.
    const found = survey();
    const form = setup.initialFolderSetup(WITHOUT_NASM, found);
    expect(form.choice.toolchain).toBeNull();
    expect(setup.folderSetupView(WITHOUT_NASM, form, found)).toMatchObject({ canConfirm: false, hint: null });
    expect(setup.folderSetupView(WITHOUT_NASM, { ...form, description: false }, found).canConfirm).toBe(true);
    expect(setup.folderSetupView(OPTIONS, setup.initialFolderSetup(OPTIONS, found), found).canConfirm).toBe(true);
  });

  it("opens from its command with what the backend offers", async () => {
    const command = commands.find((candidate) => candidate.id === "file.newProject");
    expect(command).toMatchObject({ menu: "file", title: "menu.file.newProject", keys: ["Ctrl+Shift+N"] });

    command?.run();
    await vi.waitFor(() => expect(get().dialog?.kind).toBe("newProject"));
    const { dialog } = get();
    expect(dialog?.kind === "newProject" && dialog.options.targets.map((target) => target.family)).toEqual(["dos", "native", "native", "native"]);
  });

  it("shows why a project could not be created and stays open", async () => {
    await actions.showNewProject();

    await actions.createProject("C:/course", "my project", setup.initialChoice(OPTIONS));

    expect(get().dialog).toMatchObject({ kind: "newProject", error: "The project name has characters that are not allowed: my project" });
    expect(render(OPTIONS, "The project name has characters that are not allowed: my project")).toContain('role="alert"');
    expect(get().project).toBeNull();
  });

  it("creates the project, opens it and shows its starter source", async () => {
    await actions.showNewProject();
    const create = vi.spyOn(api, "createProject");

    await actions.createProject(" C:/course ", " SUMA ", setup.chooseFamily(OPTIONS, "native"));

    expect(create).toHaveBeenCalledWith("C:/course", "SUMA", { targetProfile: "win-pe32-console", cpu: null, toolchain: "nasm", debugger: "gdb" });
    expect(get().dialog).toBeNull();
    expect(get().project).toMatchObject({ root: "C:/course/SUMA", name: "SUMA", targetProfile: "win-pe32-console", toolchain: "nasm" });
    expect(get().activeKey).toBe("C:/course/SUMA|src/main.asm");
  });
});

describe("set up this folder dialog", () => {
  const render = (found: FolderSurvey, options = OPTIONS) =>
    renderToStaticMarkup(<DialogHost dialog={{ kind: "folderSetup", folder: "C:/tareas", survey: found, options }} />);

  it("asks calmly, in both languages, without calling the folder a project to create", () => {
    const markup = render(survey());
    expect(markup).toContain("Set up this folder");
    expect(markup).toContain("To build and run code in this folder, IDEARM needs a few configuration files. Your files are not modified.");
    expect(markup).toContain("Create files");
    expect(markup).toContain("Not now");
    expect(markup.toLowerCase()).not.toContain("create a project");
  });

  it("offers the Tool Doctor also when a toolchain is ready, to register one that is not listed", () => {
    for (const markup of [render(survey()), renderToStaticMarkup(<DialogHost dialog={{ kind: "newProject", options: OPTIONS }} />)]) {
      expect(markup).toContain("Only the toolchains whose tools are registered on this computer are listed.");
      expect(markup).toContain("Open Tool Doctor");
      expect(markup).not.toContain("No toolchain for this target is ready");
    }
  });

  it("preselects what the folder looks written for, and its main file", () => {
    const form = setup.initialFolderSetup(OPTIONS, survey());
    expect(form).toEqual({
      description: true,
      gitignore: true,
      starter: false,
      entry: "hola.asm",
      choice: { profile: "win-pe64-console", toolchain: "nasm", debugger: "gdb" },
    });
    expect(selected(render(survey()))).toEqual(["Windows, 64-bit", "NASM", "GDB", "hola.asm"]);
    // A proposal this machine has no toolchain for still selects the profile, and nothing not installed.
    expect(setup.initialFolderSetup(WITHOUT_NASM, survey()).choice).toEqual({ profile: "win-pe64-console", toolchain: null, debugger: null });
    expect(setup.initialFolderSetup(OPTIONS, survey({ targetProfile: null, toolchain: null })).choice.profile).toBe("dos-exe-16");
  });

  it("hides the check box of a file the folder has, and the starter where there are sources", () => {
    const withSources = render(survey({ hasGitignore: true }));
    expect(withSources).toContain("idearm.toml");
    expect(withSources).not.toContain(".gitignore");
    expect(withSources).not.toContain("A small program that works");
    expect(setup.folderSetupView(OPTIONS, setup.initialFolderSetup(OPTIONS, survey({ hasGitignore: true })), survey({ hasGitignore: true }))).toMatchObject({
      offersGitignore: false,
      offersStarter: false,
    });

    const empty = survey({ sources: [], mainFile: null, targetProfile: null, toolchain: null });
    expect(render(empty)).toContain(".gitignore");
    expect(render(empty)).toContain("A small program that works");
  });

  it("needs a main file while idearm.toml is ticked: one of the sources, or the starter", () => {
    const several = survey({ mainFile: null });
    const undecided = setup.initialFolderSetup(OPTIONS, several);
    expect(setup.folderSetupView(OPTIONS, undecided, several)).toMatchObject({ canConfirm: false, hint: "dialog.setup.needsMainFile" });
    expect(disabledButtons(render(several))).toEqual(["Create files"]);
    expect(render(several)).toContain("Choose the main file of the program.");
    expect(setup.folderSetupView(OPTIONS, { ...undecided, entry: "lib/util.asm" }, several)).toMatchObject({ canConfirm: true, hint: null, mainFile: "lib/util.asm" });

    const empty = survey({ sources: [], mainFile: null });
    const bare = setup.initialFolderSetup(OPTIONS, empty);
    expect(bare.starter).toBe(false);
    expect(setup.folderSetupView(OPTIONS, bare, empty)).toMatchObject({ canConfirm: false, hint: "dialog.setup.needsStarter", mainFile: null });
    expect(setup.folderSetupView(OPTIONS, { ...bare, starter: true }, empty)).toMatchObject({ canConfirm: true, hint: null, mainFile: "src/main.asm" });
    // Without idearm.toml nothing needs a main file, but something must be left to create.
    expect(setup.folderSetupView(OPTIONS, { ...bare, description: false }, empty)).toMatchObject({ canConfirm: true, hint: null });
    expect(setup.folderSetupView(OPTIONS, { ...bare, description: false, gitignore: false }, empty).canConfirm).toBe(false);
  });

  it("asks only for what the folder lacks", () => {
    const found = survey({ hasGitignore: true });
    const form = { ...setup.initialFolderSetup(OPTIONS, found), gitignore: true, starter: true };
    expect(setup.folderSetupRequest(form, found)).toEqual({
      setup: { description: true, gitignore: false, starter: false, entry: "hola.asm" },
      choices: { targetProfile: "win-pe64-console", cpu: null, toolchain: "nasm", debugger: "gdb" },
    });
    const empty = survey({ sources: [], mainFile: null });
    expect(setup.folderSetupRequest({ ...setup.initialFolderSetup(OPTIONS, empty), starter: true }, empty).setup).toEqual({
      description: true,
      gitignore: true,
      starter: true,
      entry: null,
    });
  });
});

describe("opening a folder without idearm.toml", () => {
  const PLAIN = "C:/tareas/plain";
  /** The form of the dialog on screen, as it opens. */
  const form = () => {
    const { dialog } = get();
    if (dialog?.kind !== "folderSetup") throw new Error(`The set-up dialog is not open: ${dialog?.kind}`);
    return setup.initialFolderSetup(dialog.options, dialog.survey);
  };

  beforeEach(() => {
    vi.restoreAllMocks();
    get().documents.forEach((document) => actions.discardDocument(document.key));
    useWorkbench.setState({ project: null, folder: null, dialog: null, locale: "en" });
  });

  it("opens a folder that has one as a project, as before", async () => {
    await actions.openProject("C:/course/hello");

    expect(get().dialog).toBeNull();
    expect(get().project).toMatchObject({ root: "C:/course/hello", name: "HELLO" });
    expect(get().activeKey).toBe("C:/course/hello|src/main.asm");
  });

  it("asks instead of failing, and opens nothing until the user answers", async () => {
    await actions.openProject(PLAIN);

    expect(get().dialog).toMatchObject({ kind: "folderSetup", folder: PLAIN, survey: { hasDescription: false, mainFile: "src/main.asm" } });
    expect(get().project).toBeNull();
    expect(get().folder).toBeNull();
    expect(get().status.key).not.toBe("status.openFailed");
  });

  it("opens the folder as a plain one on Not now: its files open on their own and nothing of a project runs", async () => {
    const setUp = vi.spyOn(api, "setUpFolder");
    await actions.openProject(PLAIN);

    await actions.openFolderAsIs();

    expect(setUp).not.toHaveBeenCalled();
    expect(get().dialog).toBeNull();
    expect(get().project).toBeNull();
    expect(get().folder).toEqual({ root: PLAIN, name: "plain" });
    expect(get().recentItems[0]).toMatchObject({ kind: "project", path: PLAIN });
    expect((await api.listDirectory(PLAIN, "")).map((entry) => entry.name)).not.toContain("idearm.toml");

    await actions.openEntry("loose/hello.asm");
    const [opened] = get().documents;
    expect(opened).toMatchObject({ projectRoot: null, path: `${PLAIN}/loose/hello.asm`, name: "hello.asm" });
    expect(actions.entryPath(opened)).toBe("loose/hello.asm");

    await actions.buildProject();
    expect(get().status).toEqual({ key: "status.needsProject", args: [] });
    await actions.showProjectProperties();
    expect(get().dialog).toBeNull();
  });

  it("keeps the explorer's operations working in a plain folder, on files that are open on their own", async () => {
    await actions.openProject(PLAIN);
    await actions.openFolderAsIs();

    const created = await actions.createEntry("", "notes.asm", "file");
    expect(created).toMatchObject({ path: "notes.asm" });
    expect(get().activeKey).toBe(`|${PLAIN}/notes.asm`);

    await actions.renameEntry("notes.asm", "apuntes.asm");
    expect(get().documents.map((document) => document.path)).toEqual([`${PLAIN}/apuntes.asm`]);

    await actions.deleteEntry({ name: "apuntes.asm", path: "apuntes.asm", directory: false }, true);
    expect(get().documents).toEqual([]);
  });

  // The system's folder picker may complete a typed path to a subfolder, as GTK does with `hello/src`.
  describe("a chosen folder that lies inside a project", () => {
    const PROJECT = "C:/course/hello";
    const INSIDE = `${PROJECT}/plain-src`;
    const choose = async (folder: string) => {
      vi.spyOn(api, "pickFolder").mockResolvedValue(folder);
      await actions.chooseProject();
    };

    beforeEach(async () => {
      // The mock knows the folders it was asked about.
      await api.surveyFolder(PROJECT);
    });

    it("asks which of the two is meant, and does not offer to set the subfolder up", async () => {
      await choose(INSIDE);

      expect(get().dialog).toMatchObject({ kind: "insideProject", folder: INSIDE, project: PROJECT });
      expect(get().project).toBeNull();
      expect(get().folder).toBeNull();
    });

    it("opens the project on the answer Enter gives", async () => {
      await choose(INSIDE);
      const markup = renderToStaticMarkup(<DialogHost dialog={get().dialog!} />);
      expect(markup).toMatch(/<button autofocus=""[^>]*>Open the project<\/button>/);
      expect(markup).toContain("Open only this folder");

      await actions.openEnclosingProject();

      expect(get().dialog).toBeNull();
      expect(get().project).toMatchObject({ root: PROJECT });
      expect(get().folder).toBeNull();
    });

    it("still opens the subfolder when that is what the user wants", async () => {
      await choose(INSIDE);

      await actions.openChosenFolder();

      expect(get().dialog).toMatchObject({ kind: "folderSetup", folder: INSIDE });
      await actions.openFolderAsIs();
      expect(get().folder).toEqual({ root: INSIDE, name: "plain-src" });
    });

    it("does not ask for a project, for a folder outside every project, or for a recent item", async () => {
      await choose(PROJECT);
      expect(get().dialog).toBeNull();
      expect(get().project).toMatchObject({ root: PROJECT });

      await choose(PLAIN);
      expect(get().dialog).toMatchObject({ kind: "folderSetup", folder: PLAIN });

      // A subfolder that was opened on purpose opens again from the recent items without the question.
      useWorkbench.setState({ dialog: null });
      await actions.openProject(INSIDE);
      expect(get().dialog).toMatchObject({ kind: "folderSetup", folder: INSIDE });
    });
  });

  it("stays a plain folder when idearm.toml is unticked, and writes only what was asked", async () => {
    const setUp = vi.spyOn(api, "setUpFolder");
    await actions.openProject("C:/tareas/plain-2");

    await actions.setUpFolder({ ...form(), description: false });

    expect(setUp).toHaveBeenCalledWith("C:/tareas/plain-2", null, expect.objectContaining({ description: false, gitignore: true, starter: false }), expect.anything());
    expect(get().dialog).toBeNull();
    expect(get().project).toBeNull();
    expect(get().folder).toEqual({ root: "C:/tareas/plain-2", name: "plain-2" });
  });

  it("opens the starter of an empty folder that got no idearm.toml as a file on its own", async () => {
    const EMPTY = "C:/tareas/empty";
    await actions.openProject(EMPTY);
    expect(form()).toMatchObject({ entry: null, starter: false });

    await actions.setUpFolder({ ...form(), description: false, starter: true });

    expect(get().folder?.root).toBe(EMPTY);
    expect(get().activeKey).toBe(`|${EMPTY}/src/main.asm`);
  });

  it("creates the files, opens the folder as a project and adopts the files that were open on their own", async () => {
    await actions.openProject("C:/tareas/plain-3");
    await actions.openFolderAsIs();
    await actions.openEntry("src/main.asm");
    expect(get().activeKey).toBe("|C:/tareas/plain-3/src/main.asm");

    // The notice of the explorer asks again.
    await actions.showFolderSetup("C:/tareas/plain-3");
    await actions.setUpFolder(form());

    expect(get().dialog).toBeNull();
    expect(get().folder).toBeNull();
    expect(get().project).toMatchObject({ root: "C:/tareas/plain-3", name: "plain-3", entry: "src/main.asm", toolchain: "borland-tasm" });
    expect(get().documents.map((document) => document.key)).toEqual(["C:/tareas/plain-3|src/main.asm"]);
    expect(get().activeKey).toBe("C:/tareas/plain-3|src/main.asm");
    expect((await api.surveyFolder("C:/tareas/plain-3")).hasDescription).toBe(true);
  });

  it("shows why the files could not be created and stays open", async () => {
    await actions.openProject("C:/tareas/plain-4");
    vi.spyOn(api, "setUpFolder").mockRejectedValueOnce({ code: "project.entry.missing", message: "x", arguments: ["hola.asm"] });

    await actions.setUpFolder(form());

    expect(get().dialog).toMatchObject({ kind: "folderSetup", error: "The main file is not in the folder: hola.asm" });
    expect(get().folder).toBeNull();
  });

  it("reports a folder that does not exist in the status bar", async () => {
    await actions.openProject("C:/missing");

    expect(get().dialog).toBeNull();
    expect(get().status).toEqual({ key: "status.openFailed", args: ["The folder does not exist: C:/missing"] });
  });
});

describe("project properties dialog", () => {
  const ROOT = "C:/course/props";
  const VALID = '[project]\nname = "HELLO"\n';

  beforeEach(async () => {
    vi.restoreAllMocks();
    models.documentText.mockReturnValue(null);
    get().documents.forEach((document) => actions.discardDocument(document.key));
    await api.writeFile(ROOT, "idearm.toml", VALID, "utf-8");
    useWorkbench.setState({ project: await api.openProject(ROOT), folder: null, dialog: null, locale: "en" });
  });

  it("offers the installed toolchains and debuggers plus the ones the project has", () => {
    const view = setup.propertiesView(OPTIONS, ["src/main.asm", "src/util.asm"], PROPERTIES, PROPERTIES);
    expect(view).toMatchObject({
      profiles: ["dos-exe-16", "win-pe32-console", "win-pe64-console"],
      cpus: ["8086", "80286"],
      toolchains: ["borland-tasm", "microsoft-masm"],
      environments: ["dosbox", "dosbox-x"],
      entries: ["src/main.asm", "src/util.asm"],
    });
    expect(view.debuggers.map((debug) => debug.id)).toEqual(["emu8086", "external"]);
    // A project of TASM is not offered MASM, which is not installed.
    const tasm = { ...PROPERTIES, toolchain: "borland-tasm", debugger: "emu8086" };
    expect(setup.propertiesView(OPTIONS, [], tasm, tasm)).toMatchObject({ toolchains: ["borland-tasm"], entries: ["src/main.asm"] });
    expect(setup.propertiesView(OPTIONS, [], tasm, tasm).debuggers.map((debug) => debug.id)).toEqual(["emu8086"]);
  });

  it("shows the values of the project, a blank CPU as the one of the profile, and what is not installed as such", () => {
    const dialog = { kind: "projectProperties" as const, root: ROOT, options: OPTIONS, sources: ["src/main.asm"], loaded: { properties: PROPERTIES, recovered: false } };
    const markup = renderToStaticMarkup(<DialogHost dialog={dialog} />);
    expect(selected(markup)).toEqual(["DOS, 16-bit", "8086", "MASM (not installed)", "DOSBox (any installed)", "CodeView", "src/main.asm"]);
    expect(markup).toContain("inc");
    expect(markup).not.toContain("could not be read");

    const recovered = renderToStaticMarkup(<DialogHost dialog={{ ...dialog, loaded: { properties: PROPERTIES, recovered: true }, error: "The main file is not in the project: x.asm" }} />);
    expect(recovered).toContain("idearm.toml could not be read. These are the last values IDEARM read from it; saving replaces the file with them and keeps the unreadable one as idearm.toml.bak.");
    expect(recovered).toContain("The main file is not in the project: x.asm");
  });

  it("takes the defaults of another profile for what the new one does not offer", () => {
    const moved = setup.withProfile(OPTIONS, PROPERTIES, PROPERTIES, "win-pe64-console");
    expect(moved).toEqual({ ...PROPERTIES, targetProfile: "win-pe64-console", cpu: "x86-64", toolchain: "nasm", runEnvironment: "host", debugger: "gdb" });
    expect(setup.withToolchain(OPTIONS, PROPERTIES, "borland-tasm")).toMatchObject({ toolchain: "borland-tasm", debugger: "emu8086" });
  });

  it("names an include folder relative to the project, once", () => {
    expect(setup.addInclude("C:\\course\\props", ["inc"], "C:\\course\\props\\lib\\macros\\")).toEqual(["inc", "lib/macros"]);
    expect(setup.addInclude(ROOT, ["inc"], " inc/ ")).toEqual(["inc"]);
    expect(setup.addInclude(ROOT, ["inc"], "  ")).toEqual(["inc"]);
    expect(setup.addInclude(ROOT, [], "D:/shared")).toEqual(["D:/shared"]);
  });

  it("opens from the Project menu with the properties, the options and the sources of the project", async () => {
    const command = commands.find((candidate) => candidate.id === "project.properties");
    expect(command).toMatchObject({ menu: "project", title: "menu.project.properties" });

    command?.run();
    await vi.waitFor(() => expect(get().dialog?.kind).toBe("projectProperties"));

    expect(get().dialog).toMatchObject({
      root: ROOT,
      sources: ["loose/hello.asm", "loose/unsure.asm", "src/main.asm"],
      loaded: { properties: { targetProfile: "dos-exe-16", toolchain: "borland-tasm", entry: "src/main.asm" }, recovered: false },
    });
  });

  it("shows the check that failed inside the dialog, and changes nothing", async () => {
    await actions.showProjectProperties();
    const before = get().project;
    const { dialog } = get();
    const loaded = dialog?.kind === "projectProperties" ? dialog.loaded.properties : PROPERTIES;

    await actions.saveProjectProperties({ ...loaded, entry: "src/nowhere.asm" });
    expect(get().dialog).toMatchObject({ kind: "projectProperties", error: "The main file is not in the project: src/nowhere.asm" });

    await actions.saveProjectProperties({ ...loaded, toolchain: "nasm" });
    expect(get().dialog).toMatchObject({ error: "The nasm toolchain does not build dos-exe-16 programs." });
    expect(get().project).toBe(before);
  });

  it("saves, replaces the project of the workbench and makes the explorer read again", async () => {
    await actions.showProjectProperties();
    const { dialog } = get();
    const loaded = dialog?.kind === "projectProperties" ? dialog.loaded.properties : PROPERTIES;
    const revision = get().explorerRevision;

    await actions.saveProjectProperties({ ...loaded, cpu: "80286", entry: "loose/hello.asm" });

    expect(get().dialog).toBeNull();
    expect(get().project).toMatchObject({ root: ROOT, cpu: "80286", entry: "loose/hello.asm" });
    expect(get().explorerRevision).toBeGreaterThan(revision);
    expect(get().status).toEqual({ key: "status.project.saved", args: ["HELLO"] });
  });

  describe("with an idearm.toml broken by hand", () => {
    const BROKEN = '[project]\nname = "HELLO"\nthis is not TOML\n';

    it("offers the file at the line that is wrong, and Properties when the last values are remembered", async () => {
      await api.writeFile(ROOT, "idearm.toml", BROKEN, "utf-8");
      useWorkbench.setState({ project: null });

      await actions.openProject(ROOT);

      expect(get().project).toBeNull();
      expect(get().dialog).toEqual({
        kind: "brokenDescription",
        root: ROOT,
        reason: "expected a table, a key or a comment",
        file: `${ROOT}/idearm.toml`,
        line: 3,
        recoverable: true,
      });
      const markup = renderToStaticMarkup(<DialogHost dialog={get().dialog!} />);
      expect(markup).toContain("Line 3 is not written correctly.");
      expect(markup).toContain("Technical detail: expected a table, a key or a comment");
      // The sentence follows the language of the UI; what the reader of the file said stays as it came.
      expect(translate("es", "dialog.broken.atLine", 3)).toBe("La línea 3 no está bien escrita.");
      expect(translate("es", "dialog.broken.detail", "expected a table")).toBe("Detalle técnico: expected a table");
      expect(markup).toContain("Open idearm.toml");
      expect(markup).toContain(">Properties<");

      actions.openBrokenDescription();
      await vi.waitFor(() => expect(get().documents.map((document) => document.path)).toEqual([`${ROOT}/idearm.toml`]));
      expect(get().dialog).toBeNull();
    });

    it("offers only the file for a project that was never read in this session", async () => {
      await api.writeFile(ROOT, "idearm.toml", BROKEN, "utf-8");

      await actions.openProject("C:/course/never-read");

      expect(get().dialog).toMatchObject({ kind: "brokenDescription", root: "C:/course/never-read", recoverable: false });
      const markup = renderToStaticMarkup(<DialogHost dialog={get().dialog!} />);
      expect(markup).toContain("Open idearm.toml");
      expect(markup).not.toContain(">Properties<");
    });

    it("reads the project again when its idearm.toml is saved in the editor", async () => {
      await actions.openFile(ROOT, "idearm.toml");
      const [description] = get().documents;
      const reread = vi.spyOn(api, "openProject");

      models.documentText.mockReturnValue(BROKEN);
      expect(await actions.saveDocument(description)).toBe(true);
      expect(reread).toHaveBeenCalledWith(ROOT);
      expect(get().dialog).toMatchObject({ kind: "brokenDescription", line: 3, recoverable: true });

      // Properties shows the values read last, and saving them writes a file that reads again.
      await actions.showProjectProperties(ROOT);
      const { dialog } = get();
      if (dialog?.kind !== "projectProperties") throw new Error(`Properties is not open: ${dialog?.kind}`);
      expect(dialog.loaded.recovered).toBe(true);
      await actions.saveProjectProperties(dialog.loaded.properties);
      expect(get().dialog).toBeNull();
      expect((await api.getProjectProperties(ROOT)).recovered).toBe(false);

      models.documentText.mockReturnValue(VALID);
      useWorkbench.setState({ dialog: null });
      expect(await actions.saveDocument(get().documents.find((document) => document.path === "idearm.toml"))).toBe(true);
      expect(get().dialog).toBeNull();
    });
  });
});
