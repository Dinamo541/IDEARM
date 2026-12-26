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
done. The owner pushed `feature/rust-react-migration` to `origin` on 2026-12-04 (121 commits); draft pull
request #2 into `main` is open since 2026-12-11, and sessions push only on the owner's word. Phase 5 waits only for the old remote branch; ADR-018, ADR-020 and ADR-021 are accepted. Phase 6: P1 to P13, P15 and P17
are built and wait for the owner's hand check. The owner's hand check of 2026-12-04 is recorded and its four
failures are fixed; P14 is settled. The hand check of 2026-12-05 is recorded and its six items are fixed; the 16 items of its recorded run are fixed or decided, and the three of the rerun of 2026-12-06 too. Phase 7: the Rust workflow and the three bundles are written, and
`rustfmt` formats the code. **Next: the Linux check of phase 7 (the hand check's section 11), then phase 8 by
[`docs/dev/release-3.0.0.md`](docs/dev/release-3.0.0.md)**, all of
[`docs/dev/parity-checklist.md`](docs/dev/parity-checklist.md); the work is listed in [`docs/product/roadmap.md`](docs/product/roadmap.md).

### The Linux check in the Ubuntu VM: 23 of 28 steps seen passing — 2026-12-25 (Claude)

- Ubuntu 26.04.1 (Wayland GNOME) in VirtualBox on Lady, packages of run 49508183308 (head 2876048). The window
  was driven from the host with injected keys and mouse and read from screenshots; L23 to L25 ran over SSH.
  Each row of section 11 of `docs/dev/hand-check.md` has its note; the VM keeps the report and the
  screenshots in `~/idearm-check/`.
- Passed: L1 to L7, L9 to L15, L17 to L21, L23 to L25, L28. L25: `2 passed; 0 failed`.
- Not marked: L8 (resizes from all eight and stops at 500 x 360; the pointer's shape was not visible), L16
  (`exit` removes its tab and shows no "The shell ended with exit code 0."; `terminal/sessions.ts` does that
  on purpose, so the step or the app has to change), L22 (stops the program, but the words are "[Ended:
  stopped by the user.]", not the step's), L26 and L27 (not run: the owner's TASM, and the uninstall).
- N35 was not tried: the packages are older than 6143b77.
- Seen and not fixed, written under the table of section 11: Restore Down after a maximized start gives a
  window larger than the screen; New Project on Linux starts with DOS and the "Windows, 64-bit" profile.
- Checks: `node scripts/check-doc-links.cjs`. No code changed.

### Phase 8 is approved to start, and waits for its conditions — 2026-12-25 (Claude)

- The owner approved starting phase 8. Section 0 of `docs/dev/release-3.0.0.md` is not met: phase 7 is open
  (Linux check: only L1 and L28 were seen, in the VM, and none is ticked; N35 is open), `git status` is not
  empty (an uncommitted proposal in the main checkout), and CI has not run on the commits after `2876048`.
- So no tag, no removal of the Java product, no move and no version change were done, and nothing was pushed.
- Done, the one part of step 5 that depends on none of that: the draft `docs/release-notes/v3.0.0.md`, checked
  by a read-only reviewer against the repository; its first comment lists what is still to settle. The
  AppImage's need of AVX is in `docs/dev/verified-facts.md`.
- Checks: `node scripts/check-doc-links.cjs`; only docs changed since the checks of `6143b77`.

### Open Project asks about a folder inside a project — 2026-12-25 (Claude)

- GTK completes a typed project path to its `src`; IDEARM then offered to set `src` up. A chosen folder without `idearm.toml` under a project now asks: Enter opens the project, or only the folder (hand check N35, open).
- Merged into `feature/rust-react-migration` at `6143b77` (fast-forward from `fix/open-project-subfolder`, not pushed). `cargo test --workspace -q` 1305 passed, 0 failed, 20 ignored; `pnpm test` 381; `pnpm build`; fmt and clippy clean. Not seen in the real window.

### The guide of the Linux check — 2026-12-15 (Claude)

- Section 11 of `docs/dev/hand-check.md`, L1 to L28: the AppImage and the `.deb`, the window controls, the
  terminal, build and run, typed input, and `idearm run` with a typed line. Nobody has done it yet.
- It asks for Ubuntu 26.04 Desktop, because CI builds the packages there; older systems were not tried.
- Fixed: the Debug Console's input field ends a line with a carriage return, the Enter key the emulator
  expects, and a Linux program, which reads a pipe, got it as it was and kept waiting for a line feed.
  `HostExecutionSession::send_input` now turns it into one, as a terminal does. L21 checks it by hand, with
  packages built after the fix.
- Checks: the sample program assembles with NASM 3.01 (`-f elf64`); it was not linked or run.
  `cargo test --workspace -q` 1304 passed, 0 failed, 20 ignored (Windows); `cargo fmt --all --check`; clippy without warnings.

### The owner's clean-machine check in Windows Sandbox: M6, M3 and N26 — 2026-12-13 (Claude)

- M1 to M14 are recorded in `docs/dev/hand-check.md` (MSI 3.0.0-alpha.0 from e239f09): all passed but M6 and M3.
- M6, fixed: `toolchain.not-found` says, in the eight languages, to choose Help > Tool Doctor and use Add
  Tools Folder; its row in Problems has an Open Tool Doctor button. Show in Academic Center is offered
  only for the lint codes that name an instruction or a register, not for any first argument.
- M3, passed on 2026-12-14 with no code change: on screen 8.6 and 7.7 s after the start with the virtual GPU off
  (46 s with it on, the likely cause). "Could not find the WebView2 Runtime" was the Sandbox's own image: its
  registry named a runtime folder that is not there. Both are in `docs/dev/verified-facts.md`.
- **Decision (reversible):** New Project and Set up this folder always offer Open Tool Doctor, with a line
  that says only registered toolchains are listed (N26; new step N34). Before, only without a ready one.
- M6, N34 and D24 passed by hand on 2026-12-14.
- Checks: `cargo test --workspace -q` 0 failed; `pnpm test` 377 passed; `pnpm build`.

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
