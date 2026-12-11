# PLAN.md — IDEARM project brief and handoff

> **Read this file first.** It is the entry point for any person or AI agent continuing IDEARM: what it is,
> the rules, the decisions, the architecture and the current status. Then read:
>
> - [`docs/product/vision.md`](docs/product/vision.md): what the product must be;
> - [`docs/product/roadmap.md`](docs/product/roadmap.md): the order of the work and what done means;
> - [`docs/dev/verified-facts.md`](docs/dev/verified-facts.md): facts already proven, not to be re-investigated;
> - [`docs/dev/build.md`](docs/dev/build.md) and [`docs/dev/architecture.md`](docs/dev/architecture.md);
> - [`docs/adr/`](docs/adr/): every decision.
>
> **Last updated:** 2026-11-27. Older status entries, checklists and handoff notes are kept verbatim in
> [`docs/history/plan-history.md`](docs/history/plan-history.md). [`docs/history/`](docs/history/README.md) is an
> archive, not current guidance. User documentation: [`docs/user/user-guide.md`](docs/user/user-guide.md) and
> [`docs/user/troubleshooting.md`](docs/user/troubleshooting.md).

## 1. What IDEARM is

IDEARM is a desktop IDE specialized in **x86 Assembly**, aimed first at university students who write 16-bit DOS
programs (8086) with TASM or MASM and run them in DOSBox. The full statement, with the audience and the four
pillars, is in [`docs/product/vision.md`](docs/product/vision.md).

- **Looks like VS Code:** explorer, tabs, bottom panels (Output, Problems, Debug, Terminal), status bar, command
  palette, themes, shortcuts. VS Code is only a UX reference; nothing is copied from its internals.
- **Works like NetBeans/IntelliJ:** the user creates a *project*, picks a *target profile* (e.g. 16-bit DOS EXE)
  and a *toolchain* (e.g. TASM + TLINK), and the IDE manages assemblers, linkers, DOSBox, debuggers, paths, batch
  files and environment variables.
- **Motto:** *"Create the project, write main, run it, it works, package it."* Assembly is simplified without
  hiding how it works: every command the IDE executes is shown in the Output panel.
- **Safety:** the user's program never runs directly on the host by default; it runs inside an isolated
  environment (DOSBox staging copy, emulator or VM).

**Two products live here until parity (ADR-017):** the Java application in the repository root is the shipped
product (2.x, frozen: bug fixes only) and the behavioural reference; the Rust and React rewrite in
`idearm-next/` becomes the product at 3.0.0.

## 2. Rules every contributor (human or AI) must follow

| # | Rule | Source |
|---|---|---|
| 1 | **English everywhere:** code, identifiers, comments, docs, ADRs, scripts and their messages, sample sources, file names, commit messages. **Only the IDE UI is translated:** English (default and source) and Spanish; the Rust app adds six machine-made languages. Every UI string goes into `en.json` and the other bundles follow its keys. | ADR-006, ADR-027 |
| 2 | **No proprietary tools** (TASM, TLINK, TD, MASM, LINK, CodeView) in the repo, CI or installer, and never download them (especially not from unofficial mirrors). The IDE detects them or lets users register their own copies. | ADR-004 |
| 3 | **N-layer architecture with dependency inversion:** Presentation → Application → Domain ← Infrastructure. No JavaFX below Presentation; no I/O in the Domain; only composition roots know concrete infrastructure classes. | ADR-007 |
| 4 | **No `if assembler == TASM`:** variation goes through providers and adapters (ports implemented in Infrastructure, discovered with `ServiceLoader`). | technical-plan §10 |
| 5 | **Isolation:** the user's program runs in an isolated environment by default; assemblers and linkers may run natively because they do not execute user code. | technical-plan §13 |
| 6 | **Verify before building:** technical hypotheses must be proven and recorded (ADR or spike report) before code depends on them. Never invent facts; mark unknowns explicitly. | technical-plan |
| 7 | **No overengineering:** create a module when its first class exists; external plugins only after ≥3 real implementations of a port. | technical-plan §9, §19 |
| 8 | **Respect the user's machine:** read a file before overwriting it; ask before downloading or installing anything; do not commit or push unless asked; spike output that may contain proprietary tool logs stays in the git-ignored `spikes/out/`; never copy the user's reference projects into the repo. | Session history |
| 9 | **Keep the status current:** at the end of every work session add a dated entry to §7, tick the roadmap boxes whose checks passed, and record new decisions as ADRs. | — |

"technical-plan" is [`docs/history/technical-plan.md`](docs/history/technical-plan.md), the original design.
`docs/academic-assistant/` and `docs/prompts/` are in Spanish on purpose; do not translate them.

## 3. Key decisions

| Topic | Decision | Record |
|---|---|---|
| Rewrite | **Accepted, in progress:** Tauri 2 shell, React and TypeScript frontend with Monaco, logic in Rust, in `idearm-next/`. A VS Code fork was rejected. Supersedes ADR-001 and ADR-005 once the rewrite reaches parity; until then the rows below describe the shipped product. | ADR-017 |
| Stack (Java) | Java 25 LTS + JavaFX 25, multi-module Maven + JPMS, AtlantaFX theme | ADR-001 |
| Architecture | N-layer (Presentation, Application, Domain, Infrastructure) with dependency inversion; tool families are vertical slices inside Infrastructure. Carries over to the Rust crates. | ADR-007, ADR-017 |
| DOS environment | **Accepted:** one DOSBox provider with dialects. **Amended 2026-09-21:** automatic order DOSBox 0.74-3 → DOSBox-X → Staging for Build, Run and Debug; builds without a window (SDL dummy drivers for 0.74-3, `-silent` for DOSBox-X); `config -securemode` after the IDE's mounts; DOSBox-X for long file names | ADR-002 |
| Project file | `idearm.toml` (logical configuration only) + `.idearm/` local state + global `%APPDATA%\IDEARM\` (tools, settings) | ADR-003 |
| Licensing | Public GitHub distribution; proprietary tools never bundled or downloaded | ADR-004 |
| Editor (Java) | **Accepted:** RichTextFX 0.11.7+ behind `EditorComponent`, per-paragraph highlighting; JavaFX incubator `CodeArea` as fallback | ADR-005 |
| Language | English artifacts; UI English (default) / Spanish; in the Rust app also pt-BR, it, de, ja, ru and fr, UI strings only | ADR-006, ADR-027 |
| First toolchain | v0.1: TASM + TLINK inside DOSBox · v0.2: MASM 6.11 (ML native on the host + LINK inside DOSBox) | technical-plan §0 |
| First target profile | `dos-exe-16`: x86 · 8086 baseline · 16-bit code · DOS · MZ executable · OMF objects | technical-plan §7 |
| Debugging path | v0.4 external (TD/CodeView inside DOSBox) → v0.5 own 8086 emulator with integrated panels → GDB-RSP for 32/64-bit | technical-plan §14 |

ADR-008 to ADR-016 record the later decisions (first 32/64-bit target, window chrome, debugger backend, live
validation, visual system, knowledge model, compatibility, native window management, Academic Center).

## 4. Architecture at a glance

Both products follow the same layers. The Java modules are listed here; each one except `idearm-app` has a
Rust crate of the same name in `idearm-next/crates/`, and the React frontend with its Tauri shell takes the
place of `idearm-app`. The crates and the contract are described in
[`docs/dev/architecture.md`](docs/dev/architecture.md).

```
L1  PRESENTATION    idearm-app (JavaFX, MVVM, EN/ES localization) · idearm-cli
        │ calls use cases, observes application events
L2  APPLICATION     idearm-application: CreateProject, BuildProject, RunProject, DebugProject, CleanProject, StopTask...
        │ uses model, rules and ports
L3  DOMAIN          idearm-domain: Project, TargetProfile, ToolchainSelection, BuildPlan, Diagnostic, rules, PORTS
                    idearm-language: Assembly lexer, parser, symbol index, instruction knowledge base model
        ▲ implements the ports (dependency inversion)
L4  INFRASTRUCTURE  idearm-infrastructure (TOML, files, processes, settings) · idearm-toolchain-dos (DOSBox family,
                    TASM/TLINK/TD, MASM/LINK/CV, parsers) · idearm-toolchain-nasm · idearm-emu8086 (8086 emulator
                    + debug backend)
```

Key ports (Domain) and what they separate:

| Port | Answers the question |
|---|---|
| `ToolchainProvider`, `AssemblerAdapter`, `LinkerAdapter` | Which tools build this target, and with which command lines? |
| `ToolRunner` | **Where do the tools run?** On the host (ML 6.11) or inside DOSBox (TASM, LINK)? |
| `ExecutionEnvironmentProvider`, `ExecutionSession` | **Where does the user's program run**, with which isolation? |
| `DebugEnvironmentProvider`, `DebugSession`, `BreakpointStore` | How is it debugged (external, emulator, GDB-RSP), with which capabilities? |
| `DiagnosticParser` | How is raw tool output turned into `file:line` problems? |
| `ProjectRepository`, `ToolRegistry`, `DistPackager` | Persistence of projects and tools, and packaging of `dist/` |

Logical vs physical: the project stores *what* is built, *with what* and *where it runs*; concrete tool paths and
versions on a machine are never stored in the project (technical-plan §7).

## 5. Repository map (2026-11-27)

```
IDEARM/
├── PLAN.md                      ← this file
├── CLAUDE.md                    commands and rules for Claude Code sessions
├── README.md, CONTRIBUTING.md, LICENSE, THIRD-PARTY-NOTICES.txt
├── .github/workflows/           ci.yml (tests on Windows and Linux) · release.yml (tag-triggered packages)
├── pom.xml                      parent pom of the Java product (io.github.dinamo541:idearm-parent)
├── docs/
│   ├── user/                    user-guide.md, troubleshooting.md, workbench-shortcuts.md, images/
│   ├── product/                 vision.md, roadmap.md
│   ├── dev/                     architecture.md, build.md, verified-facts.md, branding.md
│   ├── adr/                     ADR-001 … ADR-028
│   ├── release-notes/           v1.0.0.md, v2.0.0.md
│   ├── academic-assistant/, prompts/   Academic Center research and prompts (Spanish on purpose)
│   └── history/                 archive: old plans, reviews and the former PLAN.md status (see its README)
├── idearm-domain/               L3 · Project model, profiles, planner, breakpoints, register state, memory view, ports
├── idearm-language/             L3 · Assembly lexer, parser, AST, multi-file symbol index, instruction catalog, linter
├── idearm-application/          L2 · Build, run, debug, lint, breakpoints, package, clean and editor query use cases
├── idearm-infrastructure/       L4 · TOML repository, breakpoint store, processes (Job Objects), tool detection and registry, GDB/MI
├── idearm-toolchain-dos/        L4 · TASM/TLINK and MASM/LINK, DOSBox run/debug environments, DOS dist packager, parsers
├── idearm-toolchain-nasm/       L4 · NASM assembler, GNU ld linker, their diagnostic parsers
├── idearm-emu8086/              L4 · In-process 8086 emulator, loaders, DOS/BIOS handler, LST source map, debug session
├── idearm-cli/                  L1 · Headless CLI (build, run, dist, clean, import, doctor, tools add, --json), ArchUnit tests
├── idearm-app/                  L1 · JavaFX workbench (editor, debugger panel, Academic Center, EN/ES localization)
├── idearm-next/                 the Rust and React rewrite (ADR-017)
│   ├── Cargo.toml               workspace; every folder under crates/ joins automatically
│   ├── crates/                  idearm-contract plus one crate per Java module except idearm-app
│   └── app/                     React and TypeScript frontend (src/) and Tauri shell (src-tauri/)
├── examples/                    Sample projects: hello, hello-input, hello64-nasm, debug-parity
├── scripts/                     CLI launchers, package-native.ps1 (jpackage), icon exporters, check-doc-links.cjs
├── fixtures/                    Real TASM/TLINK/ML/LINK output (diagnostics, listings, maps) for parser tests
└── spikes/                      Throwaway experiments outside the product build; REPORT.md has the Phase 0 results
```

## 6. Development machine facts (Windows 11 Pro)

| Item | Location / version |
|---|---|
| JDK / build | Temurin 25.0.3 · Maven 3.9.16 · jpackage 25.0.3 · WiX Toolset **not installed** |
| Rust (ADR-017 evidence, 2026-11-20) | `stable-x86_64-pc-windows-gnu` 1.100.0 with MSYS2 UCRT64 gcc 16.1; `rustfmt` installed on 2026-12-04 |
| DOSBox-X 2026.08.31 portable (SHA-256 verified) | `%LOCALAPPDATA%\IDEARM\tools\dosbox-x-2026.08.31\bin\x64\Release\dosbox-x.exe` |
| DOSBox 0.74-3 | `C:\Program Files (x86)\DOSBox-0.74-3\dosbox.exe` |
| DOSBox Staging 0.82.2 | `C:\Codigo\Asembly\Turtoria\tools\dosbox\dosbox-staging-v0.82.2\dosbox.exe` |
| TASM 4.1 + TLINK 7.1 + TD (DPMI) | `C:\Codigo\Asembly\Turtoria\tools\tasm\bin` |
| TASM 3.2 + TLINK 3.01 + TD | `C:\Codigo\Asembly\Architecture_Project_2-main\ASSAM` |
| MASM 6.11 (ML, LINK 5.31, CodeView) | `C:\masm\MASM611\BIN` |
| MSYS2 UCRT64: NASM 3.01, GNU ld 2.46, GDB 17.2, gcc 16.1.0 | `C:\msys64\ucrt64\bin` (NASM installed 2026-09-16 with the user's approval) |
| Registered tools (`%APPDATA%\IDEARM\tools.toml`) | TASM 4.1 / TLINK 7.1 / TD from Turtoria, registered with `idearm tools add` (2026-09-17). The detector no longer contains any path of this machine. |
| User's reference projects (local tests only) | `C:\Codigo\Asembly\Mastermind` (MASM 6.11), `C:\Codigo\Asembly\Turtoria` (TASM 4.1), `C:\Codigo\Asembly\Architecture_Project_2-main` (TASM 3.2, runtime resources, `loadmap.asm` 104 KB) |

## 7. Status

Latest entries only, newest first. Add each new entry at the top. Everything older, from the phase 0
checklist of the Java product to its release 2.0.0 and the rewrite's phase 0, waves 1 and 2 and vertical
slice and leftovers and phases 3 to 5 (2026-11-20 to 2026-12-01), is in [`docs/history/plan-history.md`](docs/history/plan-history.md).

**In short:** the Java product is frozen at 2.x. In the rewrite, every Java module except `idearm-app` has
its crate, and the Tauri shell opens, builds, runs and debugs `examples/hello`. Roadmap phases 0 to 4 are
done. The owner pushed `feature/rust-react-migration` to `origin` on 2026-12-04 (121 commits); the draft
pull request is opened by the owner when phase 6 closes, and sessions still do not push. Phase 5 waits only
for `Ctrl+Shift+Z` of W10; ADR-018, ADR-020 and ADR-021 are accepted. Phase 6: P1 to P13, P15 and P17
are built and wait for the owner's hand check. The owner's hand check of 2026-12-04 is recorded and its four
failures are fixed; P14 is settled. The hand check of 2026-12-05 is recorded and its six items are fixed; the 16 items of its recorded run are fixed or decided, and the three of the rerun of 2026-12-06 too. Phase 7: the Rust workflow and the three bundles are written, and
`rustfmt` formats the code. **Next: the open hand-check steps (W14, N26), the owner's approval of the parity checklist, the first run of the Rust workflow on
GitHub, the clean-machine check in Windows Sandbox (M1 to M14), then phase 8 by
[`docs/dev/release-3.0.0.md`](docs/dev/release-3.0.0.md)**, all of
[`docs/dev/parity-checklist.md`](docs/dev/parity-checklist.md); the work is listed in [`docs/product/roadmap.md`](docs/product/roadmap.md).

### Every automatic check, the Academic Center's test gaps and the roadmap reconciled — 2026-12-11 (Claude)

- Run on `7c735aa` before any change: `cargo test --workspace -q` 1286 passed, 0 failed, 19 ignored, and
  the 19 pass with `-- --ignored` (local tools); `cargo fmt --all --check`; `pnpm build`; `pnpm test` 352
  passed; `mvn -q compile`; `mvn test` 1059 run, 0 failed, 2 skipped; `node scripts/check-doc-links.cjs`
  0 missing; `pnpm tauri build --bundles msi` wrote an MSI of 7.66 MiB, not installed.
- Phase 4, box A is ticked. Two subagents added tests only, no product code: `3d25284` (Rust: every
  entity shows a source, each kind lands on its own layer, 16, 32 and 64 bits) and `82ca949`, `d357cfb`
  (Vitest: the hover link, `Shift+F1` on a word, the way to the Sources page, the store's bitness and
  layer). Left to the hand check: Monaco drawing and dispatching the link, and `getWordAtPosition`.
- The roadmap follows `docs/dev/hand-check.md` again: the ADR box of phase 5 and the limits and shortcuts
  boxes of phase 6 are ticked. Unmarked steps: W14 (`Alt+Z`), N26 and M1 to M14. W10 keeps its box open
  for `Ctrl+Shift+Z`, which another application takes on the owner's PC.
- After the merges: `cargo test --workspace -q` 1289 passed, 0 failed, 19 ignored; `pnpm test` 364
  passed; `pnpm build`; `cargo fmt --all --check`; `mvn -q compile`.
- Differs from the plan: the work is on the session's branch `worktree-bridge-cse_018iAAUCbNtEN9axfKo94CJB`,
  ahead of `feature/rust-react-migration` by fast-forward, because the main checkout holds that branch.

### The tester's rerun of 2026-12-06: three items — 2026-12-06 (Claude)

- The tester's marks are in `docs/dev/hand-check.md`: C9, C20, C22, C23, D16, D18, D19, D20, D22, E25, W26
  and B16 pass, and W31 passes (owner).
- N33: a button filled with the accent has the colour of the focus border, so the focus did not show on a
  primary button, in any theme. It now stands 2 px off the button, as on the chosen one of a row of choices.
- C24, new: what the last build, run or debug session left (Problems, Output, the Debug Console and the
  badge) is forgotten when another project or folder becomes the open one, unless a task still runs.
- D23, new: the debug side bar stops at 640 px because that is its set maximum, not a bug; no code changed.
- Not seen in the real window: N33 and D23 were read in a headless browser, C24 has a test of the store.
- Checks: `cargo test --workspace -q` 0 failed; `pnpm test` 352 passed; `pnpm build`.

### The 16 items of the hand-check run of 2026-12-05, and the window's edge — 2026-12-05 (Claude)

- Each item has its commit and, where one is possible, a test; the rows of `docs/dev/hand-check.md` say what
  was fixed and which of them the owner checks again.
- Fixed: the console's note of a running program (C22); the log's path and the "Closed early" badge (C23);
  variables of the listing in the emulator's watches (D16); 32 and 64-bit registers (D19); a GDB that went
  away (D22); the second tab of a file TASM names in full (E25); the focus of dialogs (N18, N33); the tab of
  a deleted file (W26); the terminal after opening another project (B16, new); the status bar after a failed
  build (C9); CRLF in `run.bat` (C20); the edge of the side bar beside the debug side bar (D18).
- D20: Turbo Debugger needs `RTM.EXE` and `DPMI16BI.OVL` beside `TD.EXE`; the session now stages them. A
  debug session that ended by itself is no longer "stopped by the user".
- Decided without code: Open Recent lists a folder that was opened without setting it up (N32); Properties
  does not repeat the line the "cannot be read" dialog names (N30); there is no File, Close Folder, so row
  W31 was rewritten.
- W31: a maximized window keeps one pixel out of its client area for a taskbar that hides itself, and it
  was white; the window paints it ([`docs/dev/verified-facts.md`](docs/dev/verified-facts.md)). That
  painting cost the restored window its DWM frame (a light-blue line), and asking for the frame back on
  restore did not hold. 2026-12-06: nothing is painted outside the client area; a strip, a window of its
  own that lets the pointer through, covers the pixel. Measured with the pixel kept by force, because this
  PC did not keep it that day.
- A margin between the window's edge and its content was tried twice at the owner's request and dropped
  by the owner the same day: both commits are reverted and the layout is the one from before (W33).
- Not checked by hand: 150 % for W31 (measured in the three themes at 100 %, in Midnight also at 125 %),
  and every other fix in the real window: D18 was seen in a headless browser and D20 in DOSBox by hand.
- Checks: `cargo test --workspace -q --no-fail-fast` 1286 passed, 0 failed, 19 ignored; `pnpm test`
  351 passed; `pnpm build`; `cargo fmt --all --check`. 2026-12-06, after the margin went and the strip came:
  `pnpm test` 350 passed, `cargo fmt --all --check`.

## 8. Verified facts

Moved to [`docs/dev/verified-facts.md`](docs/dev/verified-facts.md). Do not re-investigate what is there; add
new facts to that file. Details and numbers of the Phase 0 spikes: [`spikes/REPORT.md`](spikes/REPORT.md).

## 9. Next steps

The work follows [`docs/product/roadmap.md`](docs/product/roadmap.md): its phases hold every open item and
its last section holds the decisions that wait for the owner. Do not keep a second list here. The handoff
notes of the Java product (window chrome, icons, visual system, Academic Center, release packaging) are in
[`docs/history/plan-history.md`](docs/history/plan-history.md); read them before changing that Java code.

## 10. How to build and run

Moved to [`docs/dev/build.md`](docs/dev/build.md), which covers both products. `CLAUDE.md` lists the commands
used most often.
