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
> **Last updated:** 2026-12-26. Older status entries, checklists and handoff notes are kept verbatim in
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
`rustfmt` formats the code. Phase 7 is closed since 2026-12-26. **Next: phase 8 by
[`docs/dev/release-3.0.0.md`](docs/dev/release-3.0.0.md), one owner's yes per step**, all of
[`docs/dev/parity-checklist.md`](docs/dev/parity-checklist.md); the work is listed in [`docs/product/roadmap.md`](docs/product/roadmap.md).

### Phase 8, steps 3 to 7: the repository holds only the Rust product — 2026-12-26 (Claude)

- The owner approved steps 3 to 7 of `docs/dev/release-3.0.0.md` in one go. Steps 1, 2, 8, 9 and 10 are
  not approved: no tag, no push, no merge, no release. `backup/pre-3.0.0` is at `5cb7325`.
- **The tag `v2-java-final` goes on `5cb7325113f77055fb1b4611c8df62cc563d97e2`**, the last commit that
  holds the Java product. It is not created yet.
- Step 3: `pom.xml`, the nine Maven modules, `spikes/` and `scripts/package-native.ps1` are removed.
  The two `.java` files left, in `docs/academic-assistant/tools/`, are research tools of those docs.

### Phase 7 is closed: L8, L26 and L27 pass on Linux — 2026-12-26 (Claude)

- Codex ran L8, L26 and L27 of `docs/dev/hand-check.md` in the Ubuntu VM with the `.deb` of run
  51901144295 (`cb58266`). Claude read its report and its 38 screenshots and ticked the three; the
  `.deb` in the shared folder has the SHA-256 the report gives. Section 11 has no open step.
- L8: the screenshots draw the pointer, a resize arrow on each edge and corner. L26: the owner's TASM 3.2
  and TLINK with DOSBox 0.74-3 from apt build and run `hello-dos`, exit code 0. L27: `apt remove` takes
  the launcher and leaves the settings, with the same SHA-256; the same `.deb` installs and opens again.
- **Mariano accepted the two changes of `3887986` for the window on Windows:** one that covers all of
  the work area without being maximized opens at four fifths of each side, and on a screen less than
  800 px high the first start is cut to the height that is free. **Neither was seen in a window on
  Windows:** they have tests, and were seen on Linux only.
- Seen in L26, not fixed: the Tool Doctor reads "tlink 7.1" and the Build Log "Turbo Link Version 3.01".
  It is one `TLINK.EXE`. Read from the code: the detector found no version text in it and gave 7.1, the
  version of its product line (`tools/detector.rs`). Only the Tool Doctor and `idearm doctor` show that
  number; the build does not use it. It does not block the merge; it is an issue for phase 8's step 10.
- **Roadmap phase 7 is closed:** its last two boxes are ticked. The commits after `cb58266` change only
  docs and are not pushed. Phase 8 is not started.
- Checks: `node scripts/check-doc-links.cjs`. No code changed.

### The fixes and N35 seen in the Ubuntu VM with new packages — 2026-12-25 (Claude)

- The owner had the branch pushed (six commits, to `cb58266`). CI on it passed: runs 51901138814 and
  51901143960 (CI), 51901138827 and 51901144295 (Rust); the packages are artifacts of 51901144295.
- Its `.deb`, installed in the VM over the earlier one, showed in the window: a start maximized on the
  1280 x 800 screen is restored to 1024 x 640, inside the screen; New Project opens on "Windows/Linux
  (NASM)" with "Linux, 64-bit", and the project it creates builds and runs; N35 passes and is ticked.
- C7 of the hand check asked for "The session was stopped." in the Debug Console, which shows
  "[Ended: stopped by the user.]" there. Only its text was corrected; it was not run again.
- Still open in section 11: L8 (the pointer's shape), L26 and L27, for the owner.
- Checks: `node scripts/check-doc-links.cjs`. No code changed.

### The proposal to use Antigravity CLI as a subagent is saved — 2026-12-25 (Claude)

- The owner approved saving it. It is still a **proposal**: `agy` has had no work package, and there are
  no rules for `pnpm`. [`docs/dev/agy-subagent.md`](docs/dev/agy-subagent.md) says what was tried with
  `agy` 1.6.1 on Windows and how it would fit the orchestrator's flow; `scripts/agy-settings.json` holds
  the allow and deny rules; the roadmap's "How to run this plan" has one bullet that points to them.
- The worktree `.claude/worktrees/agy-smoke` of the trial is kept.
- Checks: `node scripts/check-doc-links.cjs`; the settings file parses as JSON. No code changed.

### The findings of the Linux check: two fixes and the two steps of the guide — 2026-12-25 (Claude)

- L16 and L22 of `docs/dev/hand-check.md` now ask for what the app shows: `exit` closes its tab, and a
  stopped run reads "[Ended: stopped by the user.]". Both are ticked from the run of 2026-12-25, which
  saw exactly that. The app did not change for them.
- Fixed: restoring a window that started maximized on a 1280 x 800 screen gave one larger than the screen.
  Cause: the size the window starts with (1280 x 800 by default, or the saved one) was never compared with
  its screen. `WindowPlacement::fitted_to` cuts it to the screen's free area, and a window that would
  cover all of it gets four fifths of each side. A window that fits is not touched.
- Fixed: New Project on Linux opened on DOS, then on "Windows, 64-bit". Cause: the profile the dialogs
  start with was `dos-exe-16` on every system. `dialog_target_profile` gives `linux-elf64` on Linux only.
- **Not seen in a window on Linux:** both fixes have tests only. They need packages built after this.
- Checks: `cargo test --workspace -q` 1307 passed, 0 failed, 20 ignored (Windows); `cargo fmt --all --check`;
  clippy without warnings; `pnpm test` 382 passed; `pnpm build`; `mvn -q compile`; the link check.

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
