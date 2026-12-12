// The explorer's file operations, against the in-memory backend: what each one does to the tabs, the
// breakpoints, the project and the status bar.
import { beforeEach, describe, expect, it, vi } from "vitest";

import type { FileEntry } from "../contract/generated/FileEntry";

// The editor's models load Monaco, which needs a browser.
const models = vi.hoisted(() => ({ disposeModel: vi.fn(), documentText: vi.fn(() => null), renameModel: vi.fn(), replaceDocumentText: vi.fn() }));
vi.mock("../editor/models", () => models);

const { api } = await import("../contract/api");
const { parentOf, stemLength, targetFolder } = await import("../panels/ExplorerPanel");
const actions = await import("./actions");
const { documentEdited, isWithin, pathAfterRename } = await import("./documents");
const { useWorkbench } = await import("./store");

const ROOT = "C:\\course\\hello";
const get = useWorkbench.getState;
const entry = (path: string, directory = false): FileEntry => ({ name: path.split("/").pop() ?? path, path, directory });
const names = async (folder: string) => (await api.listDirectory(ROOT, folder)).map((listed) => listed.name);
const openPaths = () => get().documents.map((document) => document.path);

describe("explorer operations", () => {
  beforeEach(async () => {
    vi.clearAllMocks();
    get().documents.forEach((document) => actions.discardDocument(document.key));
    useWorkbench.setState({ project: await api.openProject(ROOT), dialog: null, breakpoints: [] });
  });

  it("checks a name while it is typed, and reports a check that could not be made as an error", async () => {
    expect(await actions.checkEntryName("src", "video.asm", "file", null)).toBeNull();
    expect(await actions.checkEntryName("src", "MACROS.inc", "file", null)).toMatchObject({ severity: "error", code: "explorer.name.exists" });
    expect(await actions.checkEntryName("src", "MACROS.inc", "file", "src/macros.inc")).toBeNull();

    vi.spyOn(api, "checkEntryName").mockRejectedValueOnce({ code: "explorer.path.outside", message: "Not inside", arguments: ["x"] });
    const failed = await actions.checkEntryName("..", "video.asm", "file", null);
    expect(failed).toEqual({ severity: "error", code: "explorer.error", arguments: ["This location is outside the project: x"] });
  });

  it("creates a file, opens it and makes the explorer read its folders again", async () => {
    const revision = get().explorerRevision;

    const created = await actions.createEntry("src", "video.asm", "file");

    expect(created).toEqual(entry("src/video.asm"));
    expect(await names("src")).toContain("video.asm");
    expect(get().activeKey).toBe(`${ROOT}|src/video.asm`);
    expect(get().explorerRevision).toBeGreaterThan(revision);
    expect(get().status).toEqual({ key: "status.explorer.created", args: ["src/video.asm"] });
  });

  it("creates a folder without opening anything, and says why a name was refused", async () => {
    expect(await actions.createEntry("", "assets", "folder")).toEqual(entry("assets", true));
    expect(await names("")).toContain("assets");
    expect(get().documents).toHaveLength(0);

    expect(await actions.createEntry("", "assets", "folder")).toBeNull();
    const refused = "A file or folder assets already exists at this location. Please choose a different name.";
    expect(get().status).toEqual({ key: "explorer.error", args: [refused] });
  });

  it("keeps a renamed file open under its new name, with its unsaved changes", async () => {
    await actions.openFile(ROOT, "src/macros.inc");
    await actions.openFile(ROOT, "idearm.toml");
    const before = get().documents[0];
    useWorkbench.setState((state) => documentEdited(state, before.key, "; changed"));

    const renamed = await actions.renameEntry("src/macros.inc", "tools.inc");

    expect(renamed).toEqual(entry("src/tools.inc"));
    expect(openPaths()).toEqual(["src/tools.inc", "idearm.toml"]);
    const after = get().documents[0];
    expect(after).toMatchObject({ key: `${ROOT}|src/tools.inc`, name: "tools.inc", dirty: true, savedText: before.savedText });
    expect(models.renameModel).toHaveBeenCalledWith({ ...before, dirty: true }, after);
    expect(get().activeKey).toBe(`${ROOT}|idearm.toml`);
    expect(get().status).toEqual({ key: "status.explorer.renamed", args: ["tools.inc"] });
  });

  it("follows a renamed folder with the tabs, the breakpoints and the entry source of the project", async () => {
    await actions.openFile(ROOT, "src/main.asm");
    await api.toggleBreakpoint(ROOT, "src/main.asm", 11);

    await actions.renameEntry("src", "code");
    await Promise.resolve();

    expect(openPaths()).toEqual(["code/main.asm"]);
    expect(get().activeKey).toBe(`${ROOT}|code/main.asm`);
    expect(get().project?.entry).toBe("code/main.asm");
    expect(get().breakpoints).toEqual([{ path: "code/main.asm", line: 11, enabled: true }]);
    expect(get().status).toEqual({ key: "status.project.updated", args: ["code"] });

    await actions.renameEntry("code", "src");
    await api.toggleBreakpoint(ROOT, "src/main.asm", 11);
  });

  it("asks before deleting, and says so when the entry will not go to the recycle bin", async () => {
    await actions.requestDelete(entry("src/macros.inc"));
    expect(get().dialog).toEqual({ kind: "confirmDelete", entry: entry("src/macros.inc"), trash: true });

    vi.spyOn(api, "trashAvailable").mockResolvedValueOnce(false);
    await actions.requestDelete(entry("src/macros.inc"));
    expect(get().dialog).toMatchObject({ kind: "confirmDelete", trash: false });
  });

  it("closes the tabs of what was deleted, except the ones with unsaved changes", async () => {
    await actions.createEntry("lib", "io.asm", "file");
    await actions.createEntry("lib", "disk.asm", "file");
    useWorkbench.setState((state) => documentEdited(state, `${ROOT}|lib/disk.asm`, "; typed"));

    await actions.deleteEntry(entry("lib", true), false);

    expect(await names("")).not.toContain("lib");
    expect(openPaths()).toEqual(["lib/disk.asm"]);
    expect(get().status).toEqual({ key: "status.explorer.trashed", args: ["lib"] });
  });

  it("asks again, to delete for good, when the recycle bin did not take the entry", async () => {
    await actions.createEntry("", "big.bin", "file");
    const remove = vi.spyOn(api, "deleteEntry");
    remove.mockRejectedValueOnce({ code: "explorer.trash.failed", message: "no", arguments: ["big.bin", "too large"] });

    await actions.deleteEntry(entry("big.bin"), false);

    expect(get().dialog).toEqual({ kind: "confirmDelete", entry: entry("big.bin"), trash: false, trashFailed: true });
    expect(await names("")).toContain("big.bin");

    await actions.deleteEntry(entry("big.bin"), true);
    expect(remove).toHaveBeenLastCalledWith(ROOT, "big.bin", true);
    expect(await names("")).not.toContain("big.bin");
    expect(get().status).toEqual({ key: "status.explorer.deleted", args: ["big.bin"] });
  });

  it("warns when the entry source of the project was deleted", async () => {
    await actions.createEntry("", "start.asm", "file");
    useWorkbench.setState((state) => ({ project: state.project && { ...state.project, entry: "start.asm" } }));

    await actions.deleteEntry(entry("start.asm"), false);

    expect(get().status).toEqual({ key: "status.project.entryDeleted", args: ["start.asm"] });
  });
});

describe("explorer paths", () => {
  it("tells what lies under an entry, whatever the letter case", () => {
    expect(isWithin("src/lib/io.asm", "src/lib")).toBe(true);
    expect(isWithin("SRC/Main.asm", "src/main.asm")).toBe(true);
    expect(isWithin("src/library.asm", "src/lib")).toBe(false);
    expect(pathAfterRename("src/lib/io.asm", "src/lib", "src/disk")).toBe("src/disk/io.asm");
    expect(pathAfterRename("src/main.asm", "src/lib", "src/disk")).toBe("src/main.asm");
  });

  it("puts a new entry in the selected folder, beside the selected file, or in the project", () => {
    expect(targetFolder(entry("src/lib", true))).toBe("src/lib");
    expect(targetFolder(entry("src/lib/io.asm"))).toBe("src/lib");
    expect(targetFolder(entry("idearm.toml"))).toBe("");
    expect(targetFolder(null)).toBe("");
    expect(parentOf("src/main.asm")).toBe("src");
  });

  it("selects the name without its extension when a rename starts", () => {
    expect(stemLength("main.asm")).toBe(4);
    expect(stemLength("Makefile")).toBe(8);
    expect(stemLength(".gitignore")).toBe(10);
  });

  it("spells the absolute path of an entry with the separator of the project's root", () => {
    expect(actions.absolutePath("C:\\course\\hello", "src/main.asm")).toBe("C:\\course\\hello\\src\\main.asm");
    expect(actions.absolutePath("/home/ana/hello/", "src/main.asm")).toBe("/home/ana/hello/src/main.asm");
  });
});
