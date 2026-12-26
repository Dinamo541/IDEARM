import { beforeEach, describe, expect, it, vi } from "vitest";

import type { DebugEvent } from "../contract/generated/DebugEvent";
import type { RegisterState } from "../contract/generated/RegisterState";
import type { TaskEvent } from "../contract/generated/TaskEvent";

// A backend that answers for a debug session only once it is attached, as the real one does.
const backend = vi.hoisted(() => ({
  attached: false,
  debug: (_message: unknown) => {},
  asked: [] as string[],
}));

vi.mock("../editor/models", () => ({ disposeModel: vi.fn(), documentText: vi.fn(), replaceDocumentText: vi.fn() }));
vi.mock("../contract/api", () => {
  const answer = <T,>(command: string, value: T) => () => {
    backend.asked.push(command);
    return backend.attached ? Promise.resolve(value) : Promise.reject({ code: "task.not-debugging", message: "", arguments: [] });
  };
  const subscribed = () => Promise.resolve(() => {});
  return {
    api: {
      readFile: () => Promise.reject({ code: "file.missing", message: "", arguments: [] }),
      debugCapabilities: answer("capabilities", ["step", "memory"]),
      debugMemoryAddressing: answer("addressing", "flat"),
      debugReadMemory: (_task: number, address: unknown, length: number) =>
        answer("memory", { segment: 0x1000, offset: 0, address: null, bytes: Array.from({ length }, () => 0x90), asked: address })(),
      debugStack: answer("stack", [{ offsetFromSp: 0, segment: 0x1014, offset: 0x100, value: 7 }]),
      debugCallStack: answer("callStack", []),
      debugDisassemble: answer("disassembly", []),
      debugEvaluate: (_task: number, expression: string) => answer(`evaluate ${expression}`, expression === "AX" ? "0x0007" : null)(),
    },
    events: {
      onBuild: subscribed,
      onRun: subscribed,
      onWindowCloseRequested: subscribed,
      onProjectFilesChanged: subscribed,
      onTerminal: subscribed,
      onDebug: (handler: (message: unknown) => void) => {
        backend.debug = handler;
        return subscribed();
      },
    },
  };
});

import { connectBackendEvents } from "./actions";
import { useWorkbench } from "./store";

const registers = { ax: 0, ds: 0x1000, flags: 0x0202, extended: [] } as unknown as RegisterState;
const send = (event: DebugEvent) => backend.debug({ task: 4, event } satisfies TaskEvent<DebugEvent>);
/** Lets the promises of the handlers settle. */
const settled = () => new Promise((resolve) => setTimeout(resolve, 0));

describe("a debug session that gets attached", () => {
  beforeEach(() => {
    backend.attached = false;
    backend.asked = [];
    connectBackendEvents();
    send({ type: "started", projectRoot: "/hello", debugger: "emu8086" });
  });

  it("is asked what it can do then, and fills the views of a stop that came first", async () => {
    // The emulator stops on the first line while it is launched: the backend does not know the session yet.
    send({ type: "paused", file: "src/main.asm", line: 11, registers });
    await settled();
    expect(backend.asked).not.toContain("capabilities");
    expect(useWorkbench.getState().debugViews).toMatchObject({ capabilities: [], memoryAddressing: "segmented", stack: [] });

    backend.attached = true;
    send({ type: "attached" });
    await settled();

    const views = useWorkbench.getState().debugViews;
    expect(views.capabilities).toEqual(["step", "memory"]);
    expect(views.memoryAddressing).toBe("flat");
    expect(views.stack).toHaveLength(1);
    expect(views.attached).toBe(true);
  });

  it("opens the memory view at the data segment on the first stop and reads the same bytes at the next", async () => {
    backend.attached = true;
    send({ type: "attached" });
    send({ type: "paused", file: "src/main.asm", line: 11, registers });
    await settled();

    const first = useWorkbench.getState().debugViews.memory;
    expect(first).toMatchObject({ asked: { kind: "segmented", segment: 0x1000, offset: 0 } });
    expect(first?.bytes).toHaveLength(128);

    // The user reads somewhere else; a step shows that place again, not the data segment.
    useWorkbench.setState((state) => ({ debugViews: { ...state.debugViews, memory: { segment: 0x1014, offset: 0x20, address: null, bytes: [1, 2, 3, 4] } } }));
    send({ type: "paused", file: "src/main.asm", line: 12, registers });
    await settled();

    const second = useWorkbench.getState().debugViews.memory;
    expect(second).toMatchObject({ asked: { kind: "segmented", segment: 0x1014, offset: 0x20 } });
    expect(second?.bytes).toHaveLength(4);
  });

  it("reads the watches at every stop, and says which ones the debugger cannot read", async () => {
    backend.attached = true;
    useWorkbench.setState({ watches: ["AX", "[nowhere]"] });
    send({ type: "attached" });
    send({ type: "paused", file: "src/main.asm", line: 11, registers });
    await settled();

    expect(useWorkbench.getState().debugViews.watchValues).toEqual({ AX: "0x0007", "[nowhere]": null });
    useWorkbench.setState({ watches: [] });
  });

  it("does not read the views of a program that is running", async () => {
    backend.attached = true;
    send({ type: "attached" });
    await settled();

    expect(backend.asked.sort()).toEqual(["addressing", "capabilities"]);
    expect(useWorkbench.getState().debugViews.capabilities).toEqual(["step", "memory"]);
  });
});
