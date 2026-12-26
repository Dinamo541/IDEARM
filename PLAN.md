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

**One product lives here (ADR-017):** the Rust, React and Tauri application, IDEARM 3. The Java and JavaFX
application it replaced, IDEARM 2.x, left the repository on 2026-12-26; the tag `v2-java-final` keeps it,
and it stays the behavioural reference of [`docs/dev/parity-checklist.md`](docs/dev/parity-checklist.md).

## 2. Rules every contributor (human or AI) must follow

| # | Rule | Source |
|---|---|---|
| 1 | **English everywhere:** code, identifiers, comments, docs, ADRs, scripts and their messages, sample sources, file names, commit messages. **Only the IDE UI is translated:** English (default and source), Spanish and six machine-made languages. Every UI string goes into `en.json` and the other bundles follow its keys. | ADR-006, ADR-027 |
| 2 | **No proprietary tools** (TASM, TLINK, TD, MASM, LINK, CodeView) in the repo, CI or installer, and never download them (especially not from unofficial mirrors). The IDE detects them or lets users register their own copies. | ADR-004 |
| 3 | **N-layer architecture with dependency inversion:** Presentation → Application → Domain ← Infrastructure. No Tauri or React below Presentation; no I/O in the Domain; only composition roots know concrete infrastructure types. | ADR-007 |
| 4 | **No `if assembler == TASM`:** variation goes through providers and adapters (ports of the Domain, implemented in Infrastructure). | technical-plan §10 |
| 5 | **Isolation:** the user's program runs in an isolated environment by default; assemblers and linkers may run natively because they do not execute user code. | technical-plan §13 |
| 6 | **Verify before building:** technical hypotheses must be proven and recorded (ADR or spike report) before code depends on them. Never invent facts; mark unknowns explicitly. | technical-plan |
| 7 | **No overengineering:** create a crate when its first type exists; external plugins only after ≥3 real implementations of a port. | technical-plan §9, §19 |
| 8 | **Respect the user's machine:** read a file before overwriting it; ask before downloading or installing anything; do not commit or push unless asked; spike output that may contain proprietary tool logs stays in the git-ignored `spikes/out/`; never copy the user's reference projects into the repo. | Session history |
| 9 | **Keep the status current:** at the end of every work session add a dated entry to §7, tick the roadmap boxes whose checks passed, and record new decisions as ADRs. | — |

"technical-plan" is [`docs/history/technical-plan.md`](docs/history/technical-plan.md), the original design.
`docs/academic-assistant/` and `docs/prompts/` are in Spanish on purpose; do not translate them.

## 3. Key decisions

| Topic | Decision | Record |
|---|---|---|
| Stack | **Done (3.0.0):** Tauri 2 shell, React and TypeScript frontend with Monaco, logic in Rust crates. A VS Code fork was rejected. Supersedes ADR-001 (Java 25, JavaFX, Maven) and ADR-005 (RichTextFX). | ADR-017 |
| Packages | An MSI for Windows with a purely numeric version, an AppImage and a `.deb` for Linux, built by CI | ADR-024, ADR-028 |
| Architecture | N-layer (Presentation, Application, Domain, Infrastructure) with dependency inversion; tool families are vertical slices inside Infrastructure | ADR-007, ADR-017 |
| DOS environment | **Accepted:** one DOSBox provider with dialects. **Amended 2026-09-21:** automatic order DOSBox 0.74-3 → DOSBox-X → Staging for Build, Run and Debug; builds without a window (SDL dummy drivers for 0.74-3, `-silent` for DOSBox-X); `config -securemode` after the IDE's mounts; DOSBox-X for long file names | ADR-002 |
| Project file | `idearm.toml` (logical configuration only) + `.idearm/` local state + global `%APPDATA%\IDEARM\` (tools, settings) | ADR-003 |
| Licensing | Public GitHub distribution; proprietary tools never bundled or downloaded | ADR-004 |
| Language | English artifacts; UI English (default), Spanish, pt-BR, it, de, ja, ru and fr, UI strings only | ADR-006, ADR-027 |
| First toolchain | v0.1: TASM + TLINK inside DOSBox · v0.2: MASM 6.11 (ML native on the host + LINK inside DOSBox) | technical-plan §0 |
| First target profile | `dos-exe-16`: x86 · 8086 baseline · 16-bit code · DOS · MZ executable · OMF objects | technical-plan §7 |
| Debugging path | v0.4 external (TD/CodeView inside DOSBox) → v0.5 own 8086 emulator with integrated panels → GDB-RSP for 32/64-bit | technical-plan §14 |

ADR-008 to ADR-016 record the later decisions (first 32/64-bit target, window chrome, debugger backend, live
validation, visual system, knowledge model, compatibility, native window management, Academic Center).

## 4. Architecture at a glance

Each layer is one or more crates in `crates/`; the React frontend with its Tauri shell, in `app/`, is the
presentation. `idearm-contract` holds the commands and types the frontend and the shell share, and
generates their TypeScript. The crates and the contract are described in
[`docs/dev/architecture.md`](docs/dev/architecture.md).

```
L1  PRESENTATION    app/ (React and TypeScript, Tauri shell, eight UI languages) · idearm-cli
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

## 5. Repository map (2026-12-26)

```
IDEARM/
├── PLAN.md                      ← this file
├── CLAUDE.md                    commands and rules for Claude Code sessions
├── README.md, CONTRIBUTING.md, LICENSE, THIRD-PARTY-NOTICES.txt (generated)
├── .github/workflows/           ci.yml (tests and packages on Windows and Linux) · release.yml (tag-triggered release)
├── Cargo.toml, Cargo.lock       workspace; every folder under crates/ joins automatically
├── crates/
│   ├── idearm-domain/           L3 · Project model, profiles, planner, breakpoints, register state, memory view, ports
│   ├── idearm-language/         L3 · Assembly lexer, parser, symbol index, instruction catalog, linter, knowledge corpus
│   ├── idearm-application/      L2 · Build, run, debug, lint, breakpoints, package, clean and editor query use cases
│   ├── idearm-infrastructure/   L4 · TOML repository, stores, processes, tool detection and registry
│   ├── idearm-toolchain-dos/    L4 · TASM/TLINK and MASM/LINK, DOSBox run and debug environments, DOS dist packager, parsers
│   ├── idearm-toolchain-nasm/   L4 · NASM assembler, GNU ld linker, their diagnostic parsers
│   ├── idearm-emu8086/          L4 · In-process 8086 emulator, loaders, DOS/BIOS handler, debug session
│   ├── idearm-cli/              L1 · Headless command line, the binary `idearm`
│   └── idearm-contract/         the commands and types shared with the frontend
├── app/                         L1 · React and TypeScript frontend (src/) and Tauri shell (src-tauri/)
├── docs/
│   ├── user/                    user-guide.md, troubleshooting.md, workbench-shortcuts.md, images/
│   ├── product/                 vision.md, roadmap.md
│   ├── dev/                     architecture.md, build.md, verified-facts.md, hand-check.md, release-3.0.0.md, ...
│   ├── adr/                     ADR-001 … ADR-028
│   ├── release-notes/           v1.0.0.md, v2.0.0.md, v3.0.0.md
│   ├── academic-assistant/, prompts/   Academic Center research and prompts (Spanish on purpose)
│   └── history/                 archive: old plans, reviews and the former PLAN.md status (see its README)
├── examples/                    Sample projects: hello, hello-input, hello64-nasm, debug-parity, one-click
├── scripts/                     Command-line launchers, third-party-notices.cjs, icon exporters, check-doc-links.cjs
└── fixtures/                    Real TASM/TLINK/ML/LINK output (diagnostics, listings, maps) for parser tests
```

## 6. Development machine facts (Windows 11 Pro)

| Item | Location / version |
|---|---|
| JDK / build, for the tag `v2-java-final` only | Temurin 25.0.3 · Maven 3.9.16 · jpackage 25.0.3 |
| Rust | `stable-x86_64-pc-windows-gnu` 1.100.0 with MSYS2 UCRT64 gcc 16.1; `rustfmt` installed on 2026-12-04 |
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

**In short:** the repository holds one product, the Rust, React and Tauri application, at version 3.0.0.
Roadmap phases 0 to 7 are done. Phase 8: steps 0 and 3 to 7 of
[`docs/dev/release-3.0.0.md`](docs/dev/release-3.0.0.md) are done in local commits on
`feature/rust-react-migration`, pushed to `origin` with CI green; pull request #2 into `main` is ready for
review. **Next: the owner merges pull request #2; then, each with the owner's yes, the release (step 9) and
GitHub (step 10). `v2.0.0` is not published.** The work is listed in
[`docs/product/roadmap.md`](docs/product/roadmap.md).

### Phase 8, steps 0 and 3 to 7: the repository holds only the Rust product — 2026-12-26 (Claude)

- The owner approved step 0 and then steps 3 to 7 of `docs/dev/release-3.0.0.md` in one go. **Not approved
  and not done: steps 1, 2, 8, 9 and 10.** No tag, no push, no merge, no release. Every commit is local.
- Step 0: clean tree, all checks green, `backup/pre-3.0.0` at `5cb7325`. `f19f705` is right for `v2.0.0`.
- **The tag `v2-java-final` goes on `5cb7325113f77055fb1b4611c8df62cc563d97e2`**, the last commit that
  holds the Java product.
- Step 3 (`f01b243`): `pom.xml`, the nine Maven modules, `spikes/` and `scripts/package-native.ps1` are
  removed. The two `.java` files left, in `docs/academic-assistant/tools/`, are research tools of those
  docs. Links to the removed files became plain text.
- Step 4 (`75dff43`): `Cargo.toml`, `Cargo.lock`, `.cargo/`, `rustfmt.toml`, `crates/` and `app/` are at
  the root, and the generated `THIRD-PARTY-NOTICES.txt` replaced the Java one. Thirteen paths out of the
  crates lost one `..`. `app/node_modules` was installed again with `pnpm install --frozen-lockfile`.
- **Not done in step 4:** the owner's deny rule on `target/` stopped moving Maven's `target/` to
  `scratch/` and Cargo's `idearm-next/target` to the root. Both are where they were, and the checks ran
  with `CARGO_TARGET_DIR` set to `idearm-next/target`. The Java modules' own `target/` folders stay too.
- Step 5, three subagents in worktrees, merged one at a time (`bba212d`, `9be86aa`, `6b16c57`) and their
  worktrees removed: `ci.yml` is the Rust workflow and `rust.yml` is gone; `release.yml` builds the MSI,
  the AppImage and the `.deb` from a `v*.*.*` tag and publishes them with `SHA256SUMS.txt`; the launchers
  start the Rust command line (P16, run by hand on Windows); the README, the developer docs, the user
  guide and the troubleshooting guide describe one product. **The workflows were read, not run.**
- Step 6 (`1ec358b`): version `3.0.0`; `bundle.windows.wix.version` is removed. Step 7: ADR-017 is done,
  ADR-001 and ADR-005 are superseded, ADR-006 has its note, and the roadmap's boxes are ticked.
- Left for the owner: the README's three screenshots are of IDEARM 2; `docs/dev/branding.md` and the two
  icon exporters in `scripts/` still describe the Java assets; the user guide keeps statements its
  rewrite could not confirm in the code (4.2 "Build only this file", the Academic Center's numbers,
  troubleshooting's "Library Folders"); the installed 3.0.0 was tried by the owner, not row by row.
- **Pushed on the owner's word, 2026-12-26:** the branch, twice, up to `a26e564`. The new `ci.yml` is
  green on it: run 52011114207 (push) passed both test jobs; run 52011119145 (pull request) passed both
  test jobs and both package jobs, with the artifacts `idearm-windows-msi` (7.2 MiB) and
  `idearm-linux-packages` (94.7 MiB). Runs 52002931373 and 52002937884, on `7f67c06`, were green too.
  Pull request #2 has the title and the notes of 3.0.0 and is no longer a draft. The owner merges.
- **The tag `v2-java-final` is on `5cb7325` and pushed.** As read beforehand, it started Release run
  52011094626: the Java tests passed, "Check that the tag matches the project version" failed the
  package job, and nothing was published. The releases are still `v1.0.0` and `v2.0.0-rc.1`.
  `release.yml` of the Rust product has not run: it needs a `v3.0.0` tag. This entry's commit is local.
- **The owner tried the MSI of 3.0.0 on his own Windows, 2026-12-26:** install, start, Tool Doctor, build
  and run `hello`, and the two window changes of `3887986`, all passed (hand check, end of section 10).
  IDEARM 3 next to an installed IDEARM 2 is not confirmed. **`v2.0.0` is not tagged or published**, by
  his decision. The release notes lost their draft comment: the emulator takes a whole line, as the
  code does, and user guide 6.9 and the troubleshooting guide were corrected. For 3.0.1: a checkbox in
  the Windows installer for the desktop shortcut.
- Checks at the end: `cargo test --workspace -q` 1307 passed, 0 failed, 20 ignored; `cargo clippy --workspace
  --all-targets` without warnings; `cargo fmt --all --check` (after formatting two lines the move shortened);
  `pnpm test` 382 passed; `pnpm build`; `pnpm tauri build --bundles msi` wrote `IDEARM_3.0.0_x64_en-US.msi`
  (7.68 MiB), not installed; `node scripts/check-doc-links.cjs` 263 links, 0 missing.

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

## 8. Verified facts

Moved to [`docs/dev/verified-facts.md`](docs/dev/verified-facts.md). Do not re-investigate what is there; add
new facts to that file. Details and numbers of the Phase 0 spikes: `spikes/REPORT.md`.

## 9. Next steps

The work follows [`docs/product/roadmap.md`](docs/product/roadmap.md): its phases hold every open item and
its last section holds the decisions that wait for the owner. Do not keep a second list here. The handoff
notes of the Java product (window chrome, icons, visual system, Academic Center, release packaging) are in
[`docs/history/plan-history.md`](docs/history/plan-history.md), as history.

## 10. How to build and run

Moved to [`docs/dev/build.md`](docs/dev/build.md). `CLAUDE.md` lists the commands
used most often.
