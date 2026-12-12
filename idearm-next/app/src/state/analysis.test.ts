import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

vi.mock("../editor/models", () => ({
  disposeModel: vi.fn(),
  renameModel: vi.fn(),
  documentText: vi.fn(() => "build/\nmov ax, ax\n"),
}));

import { api } from "../contract/api";
import { analyzeSoon, saveWithEncoding } from "./actions";
import type { OpenDocument } from "./documents";
import { useWorkbench } from "./store";

const opened = (path: string): OpenDocument => ({
  projectRoot: "C:/work/hello",
  path,
  key: `C:/work/hello|${path}`,
  name: path.split("/").pop() ?? path,
  encoding: "UTF-8",
  lineEnding: "LF",
  untitled: false,
  savedText: "",
  dirty: false,
});

describe("analysis of an open document", () => {
  beforeEach(() => {
    vi.useFakeTimers();
    vi.stubGlobal("window", globalThis);
  });
  afterEach(() => {
    vi.useRealTimers();
    vi.unstubAllGlobals();
    vi.restoreAllMocks();
  });

  it("asks the backend about an Assembly file", async () => {
    const lint = vi.spyOn(api, "lintDocument").mockResolvedValue([]);
    vi.spyOn(api, "outline").mockResolvedValue([]);
    analyzeSoon(opened("C:/work/hello/src/main.asm"));
    await vi.runAllTimersAsync();
    expect(lint).toHaveBeenCalledOnce();
  });

  it("tells the linter the encoding the file is saved in", async () => {
    const lint = vi.spyOn(api, "lintDocument").mockResolvedValue([]);
    vi.spyOn(api, "outline").mockResolvedValue([]);
    analyzeSoon({ ...opened("C:/work/hello/src/main.asm"), encoding: "CP437" });
    await vi.runAllTimersAsync();
    expect(lint.mock.calls[0][1]).toBe("CP437");
  });

  it("keeps the encoding of a document only when saving in it worked", async () => {
    const document = opened("src/main.asm");
    useWorkbench.setState({ documents: [document], activeKey: document.key });
    const write = vi.spyOn(api, "writeFile").mockRejectedValue({ code: "file.write.unmappable", message: "", arguments: [] });
    await saveWithEncoding("CP437");
    expect(write.mock.calls[0][3]).toBe("CP437");
    expect(useWorkbench.getState().documents[0].encoding).toBe("UTF-8");

    write.mockResolvedValue(undefined);
    await saveWithEncoding("CP437");
    expect(useWorkbench.getState().documents[0]).toMatchObject({ encoding: "CP437", dirty: false });
    useWorkbench.setState({ documents: [], activeKey: null });
  });

  it("gives a file that is not Assembly no diagnostics", async () => {
    const lint = vi.spyOn(api, "lintDocument").mockResolvedValue([]);
    const document = opened("C:/work/hello/.gitignore");
    useWorkbench.setState({ lintDiagnostics: { [document.key]: [] } });
    analyzeSoon(document);
    await vi.runAllTimersAsync();
    expect(lint).not.toHaveBeenCalled();
    expect(useWorkbench.getState().lintDiagnostics[document.key]).toEqual([]);
  });
});
