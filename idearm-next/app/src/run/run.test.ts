import { describe, expect, it } from "vitest";

import type { RunCandidate } from "../contract/generated/RunCandidate";
import type { RunTarget } from "../contract/generated/RunTarget";
import { mockApi } from "../contract/mock";
import { applyBuildEvent, applyRunEvent, initialSession, type SessionState } from "../state/session";
import {
  canChangeChoice,
  candidateLabel,
  isRunnable,
  reasonText,
  resolveRunTarget,
  runButton,
  consoleNote,
  sessionNote,
  sessionPill,
  targetLabel,
  targetReasons,
  type ImplicitTarget,
  type TargetQuestions,
} from "./runState";

const TASM: RunCandidate = { toolchain: "borland-tasm", targetProfile: "dos-exe-16", cpu: "8086", bits: 16, installed: true };
const implicit = (change: Partial<ImplicitTarget>): ImplicitTarget => ({
  kind: "implicit",
  folder: "C:/tareas",
  entry: "HELLO.ASM",
  chosen: TASM,
  remembered: false,
  candidates: [TASM],
  reasons: [{ code: "directives", arguments: ["borland-tasm", "IDEAL"] }, { code: "modules", arguments: ["screen.asm"] }],
  starts: true,
  modules: ["screen.asm"],
  separatePrograms: [],
  ...change,
});

describe("the Run button", () => {
  it("is enabled for an .asm file, whatever the case of its extension", () => {
    expect(runButton("hello.asm", false)).toEqual({ enabled: true, running: false, hint: "run.button.run" });
    expect(runButton("HELLO.ASM", false).enabled).toBe(true);
    expect(runButton("HELLO.ASM", false, implicit({})).enabled).toBe(true);
  });

  it("is disabled for an include file and says why", () => {
    expect(runButton("macros.inc", false)).toEqual({ enabled: false, running: false, hint: "run.button.notRunnable" });
    expect(runButton("notes.txt", false).enabled).toBe(false);
    expect(isRunnable("asm")).toBe(false);
  });

  it("is disabled with no file open", () => {
    expect(runButton(null, false)).toEqual({ enabled: false, running: false, hint: "run.button.noFile" });
  });

  it("is disabled for a module, which does not say where a program starts", () => {
    const module = implicit({ entry: "SHARED.ASM", starts: false });
    expect(runButton("SHARED.ASM", false, module)).toEqual({ enabled: false, running: false, hint: "run.button.noStart" });
  });

  it("stops the session while one runs, whatever is in the editor", () => {
    for (const name of ["hello.asm", "macros.inc", null]) {
      expect(runButton(name, true)).toEqual({ enabled: true, running: true, hint: "run.button.stop" });
    }
  });
});

/** The mock backend, counting how often the user is asked. */
function questions(answer: (target: ImplicitTarget) => RunCandidate | null) {
  const asked: ImplicitTarget[] = [];
  const all: TargetQuestions = {
    describe: mockApi.describeRunTarget,
    remember: mockApi.rememberRunChoice,
    ask: (target) => {
      asked.push(target);
      return Promise.resolve(answer(target));
    },
  };
  return { asked, all };
}

describe("the quick pick", () => {
  it("is never shown for a source the backend could classify", async () => {
    const { asked, all } = questions(() => null);
    const resolved = await resolveRunTarget("loose/hello.asm", all);
    expect(resolved?.target).toMatchObject({ kind: "implicit", chosen: { toolchain: "borland-tasm" }, remembered: false });
    expect(resolved?.choice).toBeNull();
    expect(asked).toHaveLength(0);
  });

  it("starts nothing when the user closes it, and asks again the next time", async () => {
    const { asked, all } = questions(() => null);
    expect(await resolveRunTarget("loose/unsure.asm", all)).toBeNull();
    expect(await resolveRunTarget("loose/unsure.asm", all)).toBeNull();
    expect(asked).toHaveLength(2);
    await expect(mockApi.runFile("loose/unsure.asm", "debug", null)).rejects.toMatchObject({ code: "run.implicit.undecided" });
  });

  it("is shown once for an ambiguous source, and the answer is remembered for that file", async () => {
    const { asked, all } = questions((target) => target.candidates[1]);

    const first = await resolveRunTarget("loose/unsure.asm", all);
    expect(asked).toHaveLength(1);
    expect(asked[0].candidates.map((candidate) => candidate.targetProfile)).toEqual(["win-pe64-console", "win-pe32-console"]);
    expect(first?.target).toMatchObject({ kind: "implicit", chosen: { targetProfile: "win-pe32-console" }, remembered: true });

    const second = await resolveRunTarget("loose/unsure.asm", all);
    expect(asked).toHaveLength(1);
    expect(second).toEqual(first);
    expect(canChangeChoice(second!.target)).toBe(true);
  });

  it("still runs the program with the answer when the answer cannot be remembered", async () => {
    const { all } = questions((target) => target.candidates[0]);
    const unreadable = { code: "run.choice.unreadable", message: "", arguments: ["damaged"] };
    const undecided = () => Promise.resolve(implicit({ chosen: null, candidates: [TASM, { ...TASM, toolchain: "microsoft-masm" }] }));

    const resolved = await resolveRunTarget("C:/tareas/HELLO.ASM", { ...all, describe: undecided, remember: () => Promise.reject(unreadable) });

    expect(resolved?.choice).toEqual({ toolchain: "borland-tasm", targetProfile: "dos-exe-16" });
    expect(resolved?.problem).toBe(unreadable);
    expect(resolved?.target).toMatchObject({ chosen: TASM, remembered: false });
  });

  it("can be reopened only where the answer is the user's to give", () => {
    expect(canChangeChoice(implicit({}))).toBe(false);
    expect(canChangeChoice(implicit({ remembered: true }))).toBe(true);
    expect(canChangeChoice(implicit({ chosen: null }))).toBe(true);
    expect(canChangeChoice(implicit({ chosen: null, candidates: [] }))).toBe(false);
    expect(canChangeChoice(null)).toBe(false);
  });
});

describe("what IDEARM chose", () => {
  it("names the assembler and the target in the language of the UI", () => {
    expect(candidateLabel("en", TASM)).toBe("TASM · DOS, 16-bit");
    expect(candidateLabel("es", { toolchain: "nasm", targetProfile: "win-pe64-console" })).toBe("NASM · Windows, 64 bits");
    expect(candidateLabel("en", { toolchain: "gas", targetProfile: "elf-arm" })).toBe("gas · elf-arm");
  });

  it("says when the choice is the user's, still open or impossible", () => {
    expect(targetLabel("en", implicit({}))).toBe("TASM · DOS, 16-bit");
    expect(targetLabel("en", implicit({ remembered: true }))).toBe("TASM · DOS, 16-bit (your choice for this file)");
    expect(targetLabel("en", implicit({ chosen: null }))).toBe("IDEARM will ask how to build it");
    expect(targetLabel("es", implicit({ chosen: null, candidates: [] }))).toBe("Ninguna herramienta compila este tipo de programa");
    const project: RunTarget = { kind: "project", root: "C:/hello", name: "HELLO", toolchain: "borland-tasm", targetProfile: "dos-exe-16", entry: "src/main.asm" };
    expect(targetLabel("en", project)).toBe("Project HELLO: TASM · DOS, 16-bit");
  });

  it("gives its reasons one per line, naming toolchains and targets as the UI does", () => {
    expect(targetReasons("en", implicit({}))).toBe("It uses IDEAL, which only TASM has.\nBuilt together with screen.asm.");
    expect(reasonText("es", { code: "common-syntax", arguments: ["borland-tasm, microsoft-masm"] })).toBe(
      "Su sintaxis la aceptan TASM, MASM; lo compila el primero que esté instalado.",
    );
    expect(reasonText("en", { code: "only-installed", arguments: ["nasm", "win-pe64-console"] })).toBe(
      "On this machine NASM only builds Windows, 64-bit.",
    );
    // An id the UI has no name for, and a reason it does not know, are shown as they come.
    expect(reasonText("en", { code: "not-installed", arguments: ["flat-assembler"] })).toBe("The tools of flat-assembler are not on this machine.");
    expect(targetReasons("en", implicit({ reasons: [{ code: "future-reason", arguments: [] }] }))).toBe("future-reason");
  });
});

describe("the session of a program", () => {
  const started = applyRunEvent(initialSession, { task: 4, event: { type: "started", projectRoot: "C:/tareas", environment: "dosbox" } });
  const exit = (exitCode: number, wasStopped = false) =>
    applyRunEvent(started, { task: 4, event: { type: "exited", exitInfo: { exitCode, durationMs: 2340, wasStopped, interrupted: false, message: "" } } });

  it("is shown as running from the moment the program starts", () => {
    expect(started.task).toEqual({ kind: "run", id: 4 });
    expect(started.programSession).toMatchObject({ kind: "run", state: "running", environment: "dosbox" });
    expect(sessionPill("en", started.programSession!)).toBe("Running in dosbox");
    expect(sessionNote("en", started.programSession)).toEqual({
      text: "The program is running in dosbox. A program with a window of its own prints there.",
      tone: "running",
    });
  });

  it("ends with the exit code of the program", () => {
    const ended = exit(0);
    expect(ended.task).toBeNull();
    expect(ended.programSession).toMatchObject({ state: "exited", exitCode: 0, durationMs: 2340 });
    expect(sessionPill("en", ended.programSession!)).toBe("Exit code 0");
    expect(sessionNote("en", ended.programSession)).toEqual({ text: "The program ended with exit code 0 after 2.3 s.", tone: "succeeded" });
    expect(sessionNote("es", exit(3).programSession)).toEqual({
      text: "El programa terminó con código de salida 3 después de 2.3 s.",
      tone: "failed",
    });
  });

  // Hand check C22: a second line followed the one in brackets that says how the run ended.
  it("adds its own line to the Console only while the program is alive", () => {
    expect(consoleNote("en", started.programSession)?.tone).toBe("running");
    expect(consoleNote("en", exit(0).programSession)).toBeNull();
    expect(consoleNote("en", exit(-1, true).programSession)).toBeNull();
  });

  // Hand check C23: the program had started and printed its text.
  it("is not shown as never started when its emulator was closed early", () => {
    const closed = applyRunEvent(started, {
      task: 4,
      event: { type: "exited", exitInfo: { exitCode: 0, durationMs: 900, wasStopped: false, interrupted: true, message: "" } },
    });
    expect(closed.programSession?.state).toBe("interrupted");
    expect(sessionPill("en", closed.programSession!)).toBe("Closed early");
    expect(sessionPill("es", closed.programSession!)).toBe("Cerrado antes de terminar");
    expect(consoleNote("en", closed.programSession)).toBeNull();
  });

  it("says when it was stopped, and when the program never started", () => {
    expect(sessionPill("en", exit(-1, true).programSession!)).toBe("Stopped");
    const failed = applyRunEvent(initialSession, { task: 5, event: { type: "failed", diagnostics: [], message: "The build failed." } });
    expect(failed.programSession).toMatchObject({ kind: "run", state: "failed", environment: "" });
    expect(sessionNote("en", failed.programSession)?.text).toBe("The program did not start: The build failed.");
    expect(failed.lastEndedTask).toBe(5);
  });

  it("does not show the exit code of the session before it when the next run fails to start", () => {
    const failed = applyRunEvent(exit(3), { task: 6, event: { type: "failed", diagnostics: [], message: "The build failed." } });
    expect(failed.programSession).toEqual({ kind: "run", environment: "", state: "failed", exitCode: null, durationMs: null, message: "The build failed." });
  });

  it("remembers the newest task that ended, so a late answer cannot bring it back", () => {
    const built: SessionState = applyBuildEvent(exit(0), {
      task: 3,
      event: { type: "finished", result: { status: "succeeded", configuration: "debug", diagnostics: [], artifacts: [], output: "" } },
    });
    expect(built.lastEndedTask).toBe(4);
  });
});
