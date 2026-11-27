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
| 1 | **English everywhere:** code, identifiers, comments, docs, ADRs, scripts and their messages, sample sources, file names, commit messages. **Only the IDE UI is bilingual:** English (default) and Spanish, switchable at runtime; every UI string goes into both resource bundles. | ADR-006 |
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
| Language | English artifacts; UI English (default) / Spanish | ADR-006 |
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
│   ├── adr/                     ADR-001 … ADR-017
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
| Rust (ADR-017 evidence, 2026-11-20) | `stable-x86_64-pc-windows-gnu` 1.100.0 with MSYS2 UCRT64 gcc 16.1; `rustfmt` is not installed (roadmap phase 4) |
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
checklist of the Java product to its release 2.0.0 and the first steps of the rewrite (phase 0 and wave 1,
2026-11-20), is in [`docs/history/plan-history.md`](docs/history/plan-history.md).

**In short:** the Java product is frozen at 2.x. In the rewrite, every Java module except `idearm-app` has
its crate, and the Tauri shell opens, builds, runs and debugs `examples/hello`. Of roadmap phases 0 and 1,
the owner's hand check of the app and the items that wait for the push are still open.

### Roadmap phase 2, documentation reorganization — 2026-11-27 (Claude)

- Docs live in `docs/user/`, `docs/dev/`, `docs/product/` and `docs/history/`; the 16 moves are pure renames.
  `PLAN.md` went from 1,509 lines to an entry point; its older entries, §9 and §11 are verbatim in
  `docs/history/plan-history.md`, and §8 is `docs/dev/verified-facts.md`.
- From the old §9 the roadmap gained a phase 4 item (four known limits of the Java product) and open
  decisions 7 and 8.
- Checks, all passing: `node scripts/check-doc-links.cjs` (205 local links, 0 missing), `mvn -q compile`,
  `cargo test --workspace -q`, `pnpm build`, `pnpm test` (53 tests).
- Differs from the roadmap: the link check reads only files git tracks, because the ignored `scratch/`
  folder holds old copies of `PLAN.md`. Plain-text mentions of moved files inside
  `docs/academic-assistant/` were left as written; only link targets changed there.
- Open: `idearm-next/README.md` still says the DOS packager is missing and that only `app_info` answers.

### Roadmap phase 1, repository housekeeping — 2026-11-27 (Claude)

Shortened; the full entry is in the history file.

- Worktrees: `.claude/worktrees/` is empty and `git worktree list` shows only the repository. The
  worktrees of waves 1 and 2 and their merged branches are gone.
- Decision 1: `Develop` is deleted locally and on `origin`. Its only unmerged commit, `d53989d` (the VS Code
  2026 look of the Java editing view), is kept under the tag `archive/develop-vscode-2026-look` and serves
  as a reference for phase 3, package D.
- Decision 2: the uncommitted cold-start fix of the Java visual smoke was committed (`0959dcb`) and tagged
  `archive/java-visual-smoke-fixture`. It is not merged. Both tags are on `origin`, signed and annotated.
- Differs from the roadmap: `feature/midnight-dark-theme` is merged into `feature/rust-react-migration` but
  not into `origin/main`, so its remote branch was kept until the feature branch is pushed; the local one is
  deleted. The push and the draft pull request wait for the owner's `gh auth login`.
- Checks: none of the code changed in this phase, so no test ran.

### Rust and React rewrite, wave 2 leftovers — 2026-11-27 (Claude)

Shortened from the former §9. `DosDistPackager` is ported
(`idearm-infrastructure/src/workspace/dos_dist_packager.rs`) and wired into the CLI;
`packages_hello_world_project_successfully` passes with the local tools. `idearm-emu8086` was compared with
the Java `debug` package: only the entry module's listing maps source lines now, and an address more than 16
bytes past a mapped instruction has no line. The differences that remain are roadmap phase 3, package E.

### Rust and React rewrite, vertical slice — 2026-11-24 (Claude)

Shortened. `app/src-tauri` now serves opening a project, listing, reading and writing files, building, running,
stopping, debugging (every `debug_*` command) and breakpoints, over a copy of the CLI's composition root
(`composition.rs`, `project.rs`, `tasks.rs`, `wire.rs`). Proven on `examples/hello` by invoking the real
commands inside the running executable through the WebView2 DevTools protocol: TASM build succeeds with
four artifacts; the emulator session pauses at line 11, steps, reads registers, memory, stack and
disassembly, stops at a breakpoint set during the pause, prints `Hello from IDEARM!` and exits with 0; a
DOSBox run starts and `stop_task` ends it. Not done: nobody clicked through the React UI (pickers, F7/F5,
panels).

### Rust and React rewrite, wave 2 — 2026-11-24 (Claude)

Shortened. Six agents. `idearm-application` is complete. New crates: `idearm-infrastructure` (every domain
port, GDB/MI session included), `idearm-toolchain-dos`, `idearm-toolchain-nasm` and `idearm-cli` (binary
`idearm`, same commands and exit codes as Java; `src/composition.rs` is the composition root).
`idearm-emu8086` implements the domain `DebugSession` port. The contract and the workbench gained native
pickers, `debug_step_out`, `knowledge_entry`, `debug_memory_addressing`, unsaved documents, recent items,
full screen, the terminal commands and code translation. Verified after merging: `cargo test --workspace`
977 passed, 9 ignored (local tools), `pnpm build` green, `pnpm test` 53 passed.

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
