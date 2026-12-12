# IDEARM roadmap to 3.0, as it stood when phase 3 was merged (archive)

Copied on 2026-11-28, when roadmap phases 0 to 3 were done or merged, before `docs/product/roadmap.md` was
restructured. It shows every item of those phases as it was written and ticked then. It is history, not
current guidance.

Status: agreed with the project owner on 2026-11-27. Read [`vision.md`](../product/vision.md) first. It says what each
phase must achieve; this file says in which order, and what done means. Tick a box only when its check has
passed.

## How to run this plan

One orchestrator session runs the plan and hands the work to subagents. The orchestrator plans the work,
writes the briefs, merges the results and runs the checks. It writes little code itself.

- **Order.** Phases run in order. Inside a phase, work packages marked **parallel** run at the same time.
  Everything else runs one package after another.
- **Briefs.** Every subagent gets a brief with:
  - its work package and the files it owns;
  - the files it must not touch;
  - the documents to read (this file, `vision.md`, the ADRs it needs);
  - the smallest check that proves its work;
  - what to report back.

  A subagent does not need the whole conversation, only its brief.
- **Code-writing subagents.** A subagent that writes code works in its own git worktree, on its own branch,
  and commits there. Two subagents never own the same file. Two things to know about these worktrees:
  - They start from `main`, which has no `idearm-next/`. Every brief must tell the subagent to run
    `git merge --ff-only feature/rust-react-migration` first.
  - Starting several of them in one batch can fail one of them with a git race. If that happens, launch it
    again.
- **Root `Cargo.toml`.** No subagent edits it. Its members are a glob, so a new crate needs no change there.
- **Shared files.** Some files are touched by several packages: `app/src-tauri/src/lib.rs`, the
  `idearm-contract` crate and the TypeScript it generates, `app/src/i18n/en.json` and `es.json`,
  `app/src-tauri/Cargo.toml` and `app/package.json`. Subagents may add to them. The orchestrator merges their
  branches one at a time and resolves any conflict in those files.
- **Read-only subagents.** Research, such as finding how the Java product behaves, goes to read-only
  subagents. They need no worktree.
- **After each merge.** When a branch is merged into `feature/rust-react-migration`, the orchestrator runs
  the checks below. Then it removes that branch and its worktree. The worktrees left over from waves 1 and 2
  are what phase 1 cleans up; do not leave new ones behind.
- **Checks.** Use the smallest one that covers the change while working, and all of them before a phase is
  closed:
  - Rust, from `idearm-next/`: `cargo test --workspace -q`
  - Frontend, from `idearm-next/app/`: `pnpm build` and `pnpm test`
  - Java, while it still exists: `mvn -q compile`
- **End of a phase.**
  1. Tick the boxes whose checks passed.
  2. Add a dated entry to `PLAN.md` §7: what was done, which checks ran and their results, and what
     differs from this plan.
  3. Make sure every work package landed as its own commit or merge, with a clear message. Another
     session reviews each phase from `git log` and the diff.
  4. Go on to the next phase, unless it needs the owner first.
- **Stop and ask the owner:**
  - before anything that leaves the machine or cannot be undone: a push, a pull request, deleting a remote
    branch, deleting a worktree or branch the orchestrator did not create, installing a tool, or creating
    GitHub issues;
  - when an open decision blocks the work;
  - when a spike fails;
  - when a fix would change this plan.
- **History.** Never rewrite history: no rebase of shared branches, no amend of published commits, no force
  push.
- **Recording decisions.** New decisions become ADRs in `docs/adr/`. Behavior the plan did not foresee goes
  to `PLAN.md` §7.

## Phase 0: prerequisites

- [x] The two items left from wave 2, done on 2026-11-27:
  - `DosDistPackager` is ported, and `packages_hello_world_project_successfully` passes with the local
    tools.
  - `idearm-emu8086` was compared with the Java `debug` package. The differences that remain go to
    phase 3, package E.
- [x] **Owner:** open `examples/hello` in the app (`pnpm tauri dev` in `idearm-next/app/`) and click through
      open, build (F7), run (Ctrl+F5) and debug (F5). Done on 2026-11-27; the five failures are in
      `PLAN.md` §7 and are marked "hand check" in phase 3.

## Phase 1: repository housekeeping

Ask the owner open decisions 1 and 2 when this phase starts. For decision 1, show the commit; for decision 2,
show the diff.

- [x] Commit the project `CLAUDE.md` (2026-11-27).
- [x] Worktrees in `.claude/worktrees/` (2026-11-27): none is left.
  - The ten `agent-*` worktrees and their `worktree-agent-*` branches are removed; every branch was merged.
    So is an eleventh merged branch that had no worktree, `worktree-agent-a8c511312ac99ae9a`.
  - `mystifying-germain-a72528` held an uncommitted cold-start fix of the Java visual smoke. It was
    committed on its branch as `0959dcb` and is kept under the tag `archive/java-visual-smoke-fixture`,
    which is on `origin`. The worktree and its branch are removed.
  - `infallible-booth-26d097` and its branch `claude/infallible-booth-26d097` are removed.
- [ ] Remote branches:
  - [x] `Develop` is deleted, locally and on `origin` (2026-11-27). Its one unmerged commit, `d53989d`,
    "Give the editing view VS Code's 2026 look with deep blacks", is kept under the tag
    `archive/develop-vscode-2026-look`, which is on `origin`. Phase 3, package D uses it as a reference.
  - [ ] `origin/feature/midnight-dark-theme` is still there. Its four commits are in
    `feature/rust-react-migration` but not in `origin/main`, so the remote branch is their only copy on
    GitHub. Delete it, with the yes the owner already gave, right after the push below. The local branch
    is deleted.
  - From now on the branch model is `main` plus short-lived feature branches.
- [ ] Push `feature/rust-react-migration` and open a draft pull request into `main`, with the owner's yes.
      The owner must run `gh auth login` first. On 2026-11-27 GitHub was not ready: the owner had not run
      it yet and will say when it is done. Nothing else in phases 1 and 2 needs it.

Done when `git worktree list` shows only what the owner kept.

## Phase 2: documentation reorganization

Move files with `git mv`, so their history follows them. Do not translate `docs/academic-assistant/` or
`docs/prompts/`. This phase is one work package: the moves and the link fixes depend on each other.

Target layout:

```
docs/
├── user/          user-guide.md, troubleshooting.md, workbench-shortcuts.md, images/
├── product/       vision.md, roadmap.md
├── dev/           architecture.md, build.md, verified-facts.md, branding.md
├── adr/           unchanged
├── release-notes/ unchanged
├── academic-assistant/, prompts/   unchanged (Spanish on purpose)
└── history/       the project's archive, not meant to be read as current guidance
```

- [x] `docs/history/` receives these files unchanged:
  - `action-plan.md`, `technical-plan.md` and `assembly-ide-parity-plan.md`;
  - `editor-parity-spike.md`, `debug-lifecycle-review.md`, `idearm-debugger-visual-review.md` and
    `window-management-review.md`;
  - `team-integration-status.md` and `8086-debug-parity-results.md`.

  It also gets two new files:
  - `plan-history.md`: every dated entry of `PLAN.md` §7, plus the handoff notes of §9, copied verbatim;
  - `README.md`: a short index saying what each file is and when it was written, and that the folder is an
    archive.
- [x] `docs/dev/` receives:
  - `verified-facts.md`, which is `PLAN.md` §8 verbatim;
  - `build.md`, with the build and run commands of both products, from `PLAN.md` §10 and
    `idearm-next/README.md`;
  - `architecture.md`, which describes the Rust crates and the contract, from `idearm-next/README.md` and
    ADR-017;
  - `branding.md`, moved here.
- [x] `PLAN.md` §9 has nothing left that this roadmap lacks. Phases 3 and 4 already hold its wave-3 list.
      Move anything new written there since 2026-11-27 into this roadmap.
- [x] `PLAN.md` shrinks to an entry point of at most 250 lines. It keeps:
  - what IDEARM is, linking `vision.md`;
  - the rules (§2);
  - the key decisions, ADR-017 included;
  - the current architecture and repository map;
  - the machine facts;
  - the current status, with the latest entries only;
  - links to this roadmap, the verified facts and the build doc.
- [x] Every link to a moved file is updated: README, CONTRIBUTING, the ADRs, `idearm-next/README.md`,
      `docs/academic-assistant/` and the "Project docs" section of `CLAUDE.md`. Write a small check that lists
      Markdown links pointing at missing files. It must report none.
- [x] `spikes/` stays until phase 5, because it holds code with its own poms.

Done when the link check is clean and `mvn -q compile` still passes.

## Phase 3: wave 3, the four pillars

Before phase 3 starts, the owner's hand check from phase 0 is in `PLAN.md` §7. Its failures become items of
package 3.0 or of the pillar they belong to.

### 3.0 Commands and slice shortcuts (one agent, before the others)

Every item here touches `app/src-tauri/src/lib.rs`, so a single agent does them all:

- [x] Register the remaining Tauri commands: the editor queries, `clean_project`, knowledge, recent items and
      terminal. Use the contract fields `DocumentRef.path` (optional), `DocumentRef.name` and
      `HoverInfo.knowledge_id`.
- [x] A run or debug session that never starts gets its own event in the contract. Today the shell logs the
      diagnostics and ends with exit code 1 or `Stopped`.
- [x] A finished task is no longer forgotten at once. Today `debug_registers` after the program exits fails
      with `task.unknown`.
- [x] `debug_start` honours its configuration.
- [x] `read_file` and `write_file` go through a port, with a check that the path is inside the project. Today
      they call `std::fs` in the shell.
- [x] The build timeout is configurable. Today it is fixed at 60 s.
- [x] `RegisterState.extended` keeps the register order on the wire. Today it is a `BTreeMap`.
- [x] `hover`, `complete` and `search_knowledge` take a locale.
- [x] Hand check 2, F7. Today it opens something like a console and does not say what it did.
  - Find out whether TASM, TLINK, DOSBox or any other build process starts with a visible console window.
    On Windows a build process must be created with `CREATE_NO_WINDOW`.
  - F7 focuses the Build Log, which shows every command and its output and ends with a clear success or
    failure line. The diagnostics appear in Problems.
- [x] Hand check 5, first half. Cause confirmed on 2026-11-27: the status bar reads "Command
      terminal_start not found", because the contract and the frontend declare `terminal_start` and the
      shell registers no such command. The terminal command is registered, so the bottom Terminal no longer shows
      "Stopped" and accepts input. Package B then replaces it with a real terminal.

### Packages A to E (parallel, after 3.0)

Each package owns different files. The shared files follow the merge rule in **How to run this plan**.

### A. Academic Center (vision pillar 1)

- [ ] `KnowledgeEntry` follows the views of the Java Academic Center: instructions, registers, interrupt
      services, exceptions, syntax per dialect, concepts and learning paths.
- [ ] `AcademicPanel.tsx` reaches the Java `AcademicCenterView`: search, contextual filters with smart
      retention (ADR-016), deep links from hover and `Shift+F1`, in both languages.
- [ ] Every entry shows its `sources`. An About → Sources page lists the reference works from the corpus and
      from `docs/academic-assistant/annex-g-sources.md`. Edition and page data come only from those files.
      Do not invent them.
- [ ] The scenarios of the Java `AcademicCenterViewTest` and `KnowledgeViewModelTest` have Rust or
      TypeScript equivalents that pass.

### B. Integrated terminal (vision pillar 2)

Hand check 5: the owner found the Terminal showing "Stopped" and taking no input. It must look and behave
like VS Code's terminal, part of the panel, not a log with a text box.

- [ ] **Spike first, then an ADR.** Prove two things:
  - `portable-pty` (ConPTY) builds and links on `stable-x86_64-pc-windows-gnu` and spawns PowerShell. This
    toolchain has link gotchas (ADR-017).
  - `@xterm/xterm` with `@xterm/addon-fit` renders inside the Tauri WebView under the current CSP.

  Record the result in ADR-018. If either fails, stop and report the alternatives to the owner.
- [ ] `HostTerminalSession` in `idearm-infrastructure/src/process/terminal.rs` moves from piped stdin and
      stdout to a pseudo-terminal, behind the existing `TerminalRunner` port. The domain gains the terminal
      size at start, resize and the shell name. Resizing reaches the PTY.
- [ ] `TerminalPanel.tsx` uses xterm.js. Terminals open in tabs and start in the project folder.
      `` Ctrl+` `` toggles the panel.
- [ ] Check by hand:
  - arrow-key history and tab completion in PowerShell;
  - colors;
  - `Ctrl+C` stops `ping -t localhost`;
  - `cls` works;
  - an interactive program works;
  - resizing the panel reflows the text.

### C. One-click Run of the active file (vision pillar 3)

- [ ] Hand check 3, Ctrl+F5. Today DOSBox opens and the IDE shows nothing.
  - The IDE shows that a session is running and when it ended, with its exit code.
  - The program's output stays visible in DOSBox ("Press any key to continue") according to the project's
    pause setting.
  - Prove with `examples/hello` that the message is really printed.
- [ ] A Run/Debug/Build button group sits at the top right of the editor:
  - enabled for a runnable `.asm` file, disabled for an `.inc` file or no file;
  - pressing it saves, then builds, then runs;
  - a failed save or build never launches anything;
  - one session at a time, with Stop.
- [ ] A source classifier in `idearm-application` grows from `import.rs::infer_toolchain`, which today tells
      TASM from MASM only:
  - it adds NASM, bitness and the target profile;
  - it suggests modules from `EXTRN` and `INCLUDE`, leaving out separate programs as the ADR-003 addendum
    does;
  - it returns its reasons and a confidence.
- [ ] A loose file, or a folder without `idearm.toml`, runs as an implicit project:
  - when the classifier is not sure, the user gets one quick pick;
  - the answer is remembered where open decision 3 says;
  - no file is written into the student's folder.

  Record the design in ADR-019.
- [ ] Check by hand, with original sample sources only, never the owner's course projects:
  - a TASM `HELLO.ASM` alone in a folder runs in DOSBox and keeps its last output on screen;
  - a MASM file runs;
  - a NASM 64-bit Windows file runs;
  - in a folder with two programs, the selected one runs;
  - an `.inc` file disables the button;
  - an ambiguous file asks once.

### D. VS Code-like editor (vision pillar 4)

- [ ] Hand check 1, title bar. Today the native Windows title bar shows above the app's own.
  - **Spike first, then ADR-020.** Read ADR-015 first: the Java product met the same problem. With
    `decorations: false` in Tauri, prove dragging the window, Windows 11 Snap Layouts and resizing by the
    edges. If the spike fails, stop and report the alternatives to the owner.
  - Then one integrated bar, as VS Code's custom title bar (`window.titleBarStyle: custom`). Left to right:
    the logo, the menus, a centered Command Center search box that opens the command palette, and the
    app's own minimize, maximize and close buttons.
  - It must behave as a native bar:
    - dragging moves the window;
    - a double click maximizes it and restores it;
    - hovering maximize shows the Windows 11 Snap Layouts;
    - the edges resize the window;
    - `Alt+Space` opens the system menu;
    - the bar dims when the window loses focus.
  - Check by hand on Windows 11, at 100 % and 150 % scaling, and on two monitors.
  - Seen by the owner on two monitors on 2026-11-27, to settle in the spike: a faint second "x" next to
    the close button, and stray lines at the right edge of the window.
- [ ] **VS Code look (vision pillar 4).** The workbench looks very close to VS Code's Dark Modern and Light
      Modern themes, and to Google's Antigravity IDE, while it keeps IDEARM's logo, accent color and
      Midnight theme.
  - Layout:
    - activity bar on the left;
    - side bar with collapsible sections;
    - editor tabs with breadcrumbs under them;
    - a bottom panel whose tabs are Problems, Build Log, Debug Console and Terminal;
    - status bar.
  - Sizes, measured from VS Code at 100 % scaling and written down in the ADR or in the theme file:
    tabs, tree rows, status bar, panel header, title bar, the UI font (Segoe UI on Windows, the system font
    elsewhere) and 16 px line icons.
  - Surfaces:
    - flat, with 1 px borders;
    - a visible focus border;
    - hover and selected states as in VS Code;
    - resizable sashes between the areas;
    - the status bar changes color while debugging.
  - Every color is a theme token, in light, dark and Midnight. The palette of
    `archive/develop-vscode-2026-look` is a starting point.
  - Check: screenshots of IDEARM and VS Code side by side, same window size, same folder open, both
    themes. The owner approves them. Record the visual decisions in an ADR.
  - Nothing is copied from VS Code's or Antigravity's code. Icon or font assets are used only if their
    license allows it, and they are added to `THIRD-PARTY-NOTICES.txt`.
  - The owner's reference screenshots of VS Code are in `.reference/vscode/` at the repository root, a
    folder git ignores on the owner's machine: Dark Modern and Light Modern at 1280x800 and scale 1, with
    `examples/hello`, `main.asm`, the Explorer and the Terminal open. Its `README.md` gives the
    conditions and `capture.ps1` captures a window by its title. Measure the sizes there, and capture
    IDEARM under the same conditions.
- [ ] The welcome page fits a short window: today its logo is cut off at the top when the window is wide
      and low. It adapts or scrolls.
- [ ] Every binding in `docs/user/workbench-shortcuts.md` works in the Rust app, or is marked as not done
      yet.
- [ ] Hand check of what wave 2 only compiled: the hover link, the pickers, full screen and the terminal
      panel.
- [ ] EN/ES text for `debug.executable.unreadable`, and translated editor markers.
- [ ] Recent items remember every opened file, as Java does.

Reference for the tabs and the breadcrumbs: the tag `archive/develop-vscode-2026-look` (`d53989d`), a Java
commit that was never merged. Its tabs are a flat strip with an accent line on the active file, a dot for
unsaved changes and the full path in the tooltip. Its breadcrumbs read folder > file > segment > procedure,
follow the caret and jump to the symbol on a click (`EditorBreadcrumbs.java`, and `OutlineItem.endLine` so a
procedure ends at its `ENDP`). Take the behavior from it, not the JavaFX code.

### E. Debugger parity

These are the differences with the Java `debug` package that the 2026-11-27 comparison left open:

- [ ] `evaluate_variable` returns values. The Rust source map gains the data offsets that Java keeps with
      `addDataMapping` and `findDataOffset`; `DebugViewModel` uses them to show variable values.
- [ ] `Resumed` is emitted as in Java: not for Step Into, and not for a Step Over that is one instruction.
- [ ] Source lines are matched to the listing at most 64 lines ahead, as in Java.
- [ ] Decide whether an empty `dist` folder without the marker is accepted, as Java does, or keep the refusal
      and record why.
- [ ] `DebugSession` carries the memory addressing mode.
- [ ] Hand check 4, registers. After `MOV DX, OFFSET msg` in `examples/hello` the owner could not tell
      whether DX changed.
  - A test proves DX holds the right value after that instruction.
  - The registers that change on each step are highlighted, as in Java.

## Phase 4: parity, domain gaps, packaging and Linux

- [ ] `docs/dev/parity-checklist.md` lists every Java feature, with its Rust status and the test that
      proves it. Sources: `docs/user/user-guide.md`, the views in `idearm-app/.../view/` and the CLI
      commands. The owner decides which features may be dropped.
- [ ] The checklist also settles, as fixed, kept or dropped, the known limits of the Java product that
      `PLAN.md` §9 listed before it was shortened (`docs/history/plan-history.md`) and that no other item
      here covers:
  - under GDB on Linux the program's input is empty;
  - the explorer shows every file, including `.idearm/`;
  - on Linux the window controls are unverified on a real desktop;
  - macOS is untested.
- [ ] Domain gaps:
  - ports for the staging root and for tool detection;
  - public names for `HostKind`, `BuildStatus`, `SessionState` and `Severity`, which are copied three times
    today.
- [ ] Decisions on two open design points, each recorded in an ADR:
  - whether adapters may fail: `assemble` and `link` return no `Result`, so the Java adapter-level
    rejections are gone;
  - where `compatibility_context` lives: in Java it is in language, in Rust it is in application.
- [ ] CI runs `cargo test --workspace`, `pnpm build` and `pnpm test` on Windows and Linux, next to the Java
      jobs. The `cfg(unix)` code compiles on Linux for the first time.
- [ ] Tauri bundles an MSI or NSIS installer and a Linux package. `THIRD-PARTY-NOTICES.txt` covers the fonts,
      Lucide, Monaco, xterm.js and every Rust crate whose license requires a notice.
- [ ] `rustfmt` is installed, with the owner's yes, and the code is formatted.

## Phase 5: Rust becomes the product (3.0.0)

- [ ] The owner approves the parity checklist.
- [ ] Tag the last Java commit, with the name from open decision 4. Then remove the Maven modules, `pom.xml`
      and `spikes/` from `main`. The tag keeps them.
- [ ] Move `idearm-next/` to the repository root: `Cargo.toml`, `Cargo.lock`, `crates/` and `app/`.
- [ ] Rewrite these for the Rust product:
  - the README, with badges, install steps and screenshots;
  - the commands in `CLAUDE.md`;
  - `PLAN.md` §3 to §5 and §10;
  - `docs/dev/build.md`;
  - `ci.yml` and `release.yml`.
- [ ] Set ADR-017 to done, superseding ADR-001 and ADR-005. Release `v3.0.0` with the owner's yes.
- [ ] On GitHub, with the owner's yes:
  - a `v3.0` milestone;
  - area labels: editor, debugger, toolchain-dos, toolchain-nasm, academic-center and terminal;
  - issues for what remains;
  - the repository description and topics.

## Open decisions (owner)

| # | Question | Recommendation |
|---|---|---|
| 1 | What to do with `d53989d`, the one commit only `Develop` has | Review it. Cherry-pick it into Java 2.x only if it is wanted, then delete `Develop` |
| 2 | What to do with the uncommitted changes in the worktree `mystifying-germain-a72528` | Look at the diff before deciding |
| 3 | Where an implicit project remembers its choices | In IDEARM's app data, keyed by the folder path, so the student's folder stays clean |
| 4 | Name of the tag that keeps the Java product | `v2-java-final` |
| 5 | The final product name ("IDEARM" may suggest ARM) | Decide before 3.0.0 |
| 6 | Whether native programs link more than `kernel32` (`user32` and `msvcrt` calls fail today) | Not before 3.0.0 |
| 7 | Whether the Java product still gets its `v2.0.0` tag. The old `PLAN.md` §9 planned `v2.0.0-rc.1`, then `v2.0.0`, then `2.1.0-SNAPSHOT` on `main`; on 2026-11-27 the local repository has the tag `v2.0.0-rc.1` and no `v2.0.0` | None yet. Decide before phase 5 tags the last Java commit |
| 8 | When a class tries the product. The old `PLAN.md` §9 asked for student feedback: a class builds, runs and debugs the examples following the user guide, and every confusing step becomes a guide fix or an issue | None yet |
