// The Tool Doctor's operations, against the in-memory backend: what each one lists and says.
import { beforeEach, describe, expect, it, vi } from "vitest";

// The editor's models load Monaco, which needs a browser.
vi.mock("../editor/models", () => ({ disposeModel: vi.fn(), documentText: vi.fn(() => null), renameModel: vi.fn() }));

const { api } = await import("../contract/api");
const actions = await import("./actions");
const { commands } = await import("../commands/workbenchCommands");
const { useWorkbench } = await import("./store");

const get = useWorkbench.getState;
/** The open Tool Doctor: the roles it lists, or null while it scans, and what it says. */
const doctor = () => {
  const { dialog } = get();
  if (dialog?.kind !== "toolDoctor") throw new Error(`The Tool Doctor is not open: ${dialog?.kind}`);
  return { roles: dialog.tools?.map((tool) => tool.role) ?? null, feedback: dialog.feedback };
};

describe("tool doctor", () => {
  beforeEach(() => {
    vi.restoreAllMocks();
    useWorkbench.setState({ dialog: null, locale: "en" });
  });

  it("opens from its command, scanning until the tools arrive", async () => {
    const command = commands.find((candidate) => candidate.id === "help.doctor");
    expect(command).toMatchObject({ menu: "help", title: "menu.help.doctor" });

    command?.run();
    expect(doctor()).toEqual({ roles: null, feedback: undefined });

    await vi.waitFor(() => expect(doctor().roles).toEqual(["dosbox", "nasm", "tlink"]));
  });

  it("rescans and says so", async () => {
    await actions.showToolDoctor();
    const rescan = vi.spyOn(api, "rescanTools");

    await actions.rescanTools();

    expect(rescan).toHaveBeenCalledOnce();
    expect(doctor()).toEqual({ roles: ["dosbox", "nasm", "tlink"], feedback: "Tool scan completed." });
  });

  it("registers the tools of a picked folder, lists them and names them", async () => {
    await actions.showToolDoctor();
    const pick = vi.spyOn(api, "pickFolder").mockResolvedValue("C:/TASM");

    await actions.chooseToolsFolder();

    expect(pick).toHaveBeenCalledWith("Select the folder that contains your tools");
    expect(doctor()).toEqual({ roles: ["dosbox", "nasm", "tasm", "tlink"], feedback: "Registered 1 tool(s) from C:/TASM: tasm." });
  });

  it("names each registered tool with its version", async () => {
    await actions.showToolDoctor();
    const tool = { role: "tasm", toolId: "tasm", version: "4.1", hostKind: "DOS_REAL", path: "C:/T/TASM.EXE", ready: true };
    vi.spyOn(api, "addToolsFolder").mockResolvedValue([tool, { ...tool, role: "tlink", toolId: "tlink", version: "unknown" }]);

    await actions.addToolsFolder("C:/T");

    expect(doctor().feedback).toBe("Registered 2 tool(s) from C:/T: tasm 4.1, tlink.");
  });

  it("says that a folder held no known tool, in the language of the UI", async () => {
    useWorkbench.setState({ locale: "es" });
    await actions.showToolDoctor();

    await actions.addToolsFolder("C:/Photos");

    expect(doctor()).toEqual({ roles: ["dosbox", "nasm", "tasm", "tlink"], feedback: "No se encontraron herramientas conocidas en C:/Photos." });
  });

  it("says why a folder could not be registered and keeps the list", async () => {
    await actions.showToolDoctor();

    await actions.addToolsFolder("C:/missing");

    expect(doctor()).toEqual({ roles: ["dosbox", "nasm", "tasm", "tlink"], feedback: "Folder not found: C:/missing" });
  });

  it("does nothing when the picker is cancelled, and asks for the path as text where there is no picker", async () => {
    await actions.showToolDoctor();
    const add = vi.spyOn(api, "addToolsFolder");
    vi.spyOn(api, "pickFolder").mockResolvedValueOnce(null);

    await actions.chooseToolsFolder();
    expect(doctor()).toEqual({ roles: ["dosbox", "nasm", "tasm", "tlink"], feedback: undefined });

    // The in-memory backend has no native picker.
    await actions.chooseToolsFolder();
    expect(get().dialog).toEqual({ kind: "addToolsFolder" });
    expect(add).not.toHaveBeenCalled();
  });

  it("reports a list that could not be read, and does not reopen a Tool Doctor that was closed", async () => {
    vi.spyOn(api, "listTools").mockRejectedValueOnce("no backend");
    await actions.showToolDoctor();
    expect(doctor()).toEqual({ roles: [], feedback: "no backend" });

    const rescanned = actions.rescanTools();
    useWorkbench.setState({ dialog: null });
    await rescanned;
    expect(get().dialog).toBeNull();
  });
});
