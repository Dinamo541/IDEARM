import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

vi.mock("../editor/models", () => ({
  disposeModel: vi.fn(),
  renameModel: vi.fn(),
  documentText: vi.fn(() => "build/\nmov ax, ax\n"),
}));

import { api } from "../contract/api";
import { analyzeSoon } from "./actions";
import type { OpenDocument } from "./documents";
import { useWorkbench } from "./store";

const opened = (path: string): OpenDocument => ({
  projectRoot: "C:/work/hello",
  path,
  key: `C:/work/hello|${path}`,
  name: path.split("/").pop() ?? path,
  encoding: "UTF-8",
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
