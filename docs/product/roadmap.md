# IDEARM roadmap to 3.0

Status: agreed with the project owner on 2026-11-27, restructured on 2026-11-28 after phase 3. Read
[`vision.md`](vision.md) first. It says what each phase must achieve; this file says in which order, and
what done means. Tick a box only when its check has passed.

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
- **Antigravity CLI.** Proposed on 2026-12-25, not yet used for a work package: `agy` in print mode can be a
  code-writing subagent that edits and runs only allowed commands, while the orchestrator makes the worktree
  and the commit. See [`docs/dev/agy-subagent.md`](../dev/agy-subagent.md).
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
- **Leave a trail.** Long runs end when the orchestrator's context runs out. Right after each merge, write
  its `PLAN.md` §7 entry and tick its boxes, so a new session can take over from `git log`, this file and
  §7 alone. On 2026-11-28 a run stopped after merging four packages without writing any of that.

## Where we are (2026-11-28)

Phases 0 to 4 are done; phase 5 starts with the owner's check. Phase 3 built the four pillars: every package is merged, B since
phase 4. What none of them has had yet is the owner's hand check. The full text and ticks of phases 0 to 3
are in [`docs/history/roadmap-to-phase-3.md`](../history/roadmap-to-phase-3.md).

| Package | Code | Proof so far | Waiting for |
|---|---|---|---|
| 3.0 Commands | Merged (`34344f8`) | Tests; review before the merge | Nothing |
| A. Academic Center | Merged (`f9853a8`) | Tests | Audit of its boxes, owner's check |
| B. Terminal | Merged (`07355ec`) | ADR-018 spike, automatic (Accepted 2026-12-03); review before the merge | Owner's check |
| C. One-click Run | Merged (`6e203f5`), ADR-019 accepted | Tests | Owner's six checks |
| D. VS Code-like editor | Merged (`9a23a5e`) | ADR-020 (Accepted 2026-12-04) and ADR-021 (Accepted 2026-12-03), automatic part | IDEARM screenshots, owner's check and approval |
| E. Debugger parity | Merged (`5f05593`) | Tests, the DX test included | Owner's check of the registers |

Checks on `feature/rust-react-migration` at the end of phase 4, 2026-11-28: Rust 1181 passed, 0 failed, 17
ignored (local tools; they pass with `--include-ignored`); `pnpm build` passed; `pnpm test` 208 passed;
`mvn -q compile` passed.

## Phases 0 to 3: done

See the archive linked above. Two items of phase 1 wait for the owner and move to phase 5: the push with a
draft pull request, and deleting `origin/feature/midnight-dark-theme` after it.

## Phase 4: catch-up

Bring the branch to a state anyone can pick up: everything merged, everything recorded, and the owner's
check ready to run. No new features.

- [x] Package B: a read-only review of its branch against its brief, `vision.md` pillar 2 and `CLAUDE.md`.
      Fix what it finds, merge, run every check, then remove the worktree `agent-abe46736a46927aa3` and its
      branch.
- [x] Audit what phase 3 left unticked. For each item, name the commit and the test that prove it, or say
      that only the owner's check can. Tick here what is proven. The result is in
      [`docs/dev/phase-3-audit.md`](../dev/phase-3-audit.md). A box ticked here is proven by tests, apart
      from what its note leaves to the owner's check:
  - [x] A (ticked on 2026-12-11, when the tests that were missing were written: `3d25284`, `82ca949`,
    `d357cfb`; owner: Monaco drawing the hover link and taking the word under the caret): entries for every kind of corpus entity; the
    panel's search, filters with smart retention, deep links from hover and `Shift+F1`; sources on every entry and the Sources page; the Java
    `AcademicCenterViewTest` and `KnowledgeViewModelTest` scenarios ported.
  - [x] C (owner: Stop on a running session, and what DOSBox shows): the Run, Debug and Build group
    (enabled, disabled, save then build then run, one session, Stop);
    the classifier (NASM, bitness, target, modules, reasons and confidence); implicit projects that write
    nothing into the student's folder; a run shows its session and exit code.
  - [x] D (owner: the welcome page seen in a short window, Monaco's editing keys): the welcome page
    scrolls in a short window; every shortcut in `docs/user/workbench-shortcuts.md`
    works or is marked as not done; EN/ES texts and editor markers; recent items.
  - [x] E (owner: the highlight seen on screen; values show in the hover, there is no variables view):
    variable values, `Resumed`, the 64-line match, the empty `dist` folder, the addressing mode, the
    DX test and the highlighted registers.
- [x] `PLAN.md` §7 gets one entry for phase 3, packages A to E: what each merge brought, the checks and their
      results, and what differs from the plan. Known differences: ADR-021 lays the areas out as cards, and
      the owner gave decision 3 in advance. `PLAN.md` stays within 250 lines.
- [x] Capture IDEARM as `.reference/vscode/README.md` says: `examples/hello`, `main.asm`, the Explorer and
      the Terminal open, 1280x800, scale 1, in the light and dark themes and Midnight. Save the images in
      `.reference/idearm/`, which git also ignores, next to the VS Code ones.
- [x] Write `docs/dev/hand-check.md`: the owner's check for phase 5, one numbered step per line, each with
      what to do and what must be seen. It covers:
  - the title bar on Windows 11: drag, double click, Snap Layouts, edges, `Alt+Space`, dimming, 100 % and
    150 % scaling, two monitors, the faint "x" and the stray lines seen on 2026-11-27;
  - the terminal checks of package B;
  - F7, Ctrl+F5 and the six checks of package C;
  - F5 with the DX check and the highlighted registers;
  - the Academic Center: search, filters, `Shift+F1`, sources;
  - the hover link, the pickers and full screen, which wave 2 only compiled.
- [x] The rest that package 3.0 left open:
  - the `local_tools` tests race on `examples/hello`: each test gets its own copy, so they pass without
    `--test-threads=1`;
  - the `lint.*` codes get EN and ES texts. Package D had already done it (`ae0f0de`): 13 codes, with a
    test that reads them from the Rust sources.
- [x] `idearm-next/README.md` describes the app as it is now, and links `docs/dev/build.md` and
      `docs/dev/architecture.md` instead of repeating them.

Done when `git worktree list` shows only the main checkout, every check passes, and `docs/dev/hand-check.md`
and the IDEARM screenshots are ready.

## Phase 5: the owner's check and its fixes

- [x] **Owner:** run `docs/dev/hand-check.md` in the app (`pnpm tauri dev` in `idearm-next/app/`) and mark
      each step. Compare the IDEARM screenshots with the VS Code ones. Done 2026-11-30; S4: the owner
      keeps the cards, rounded 4 px, as in VS Code.
- [x] Every failed step becomes an item here, is fixed by a subagent with a test where one is possible, and
      is checked again by the owner. The items of the 2026-11-30 check, ticked when fixed and tested. The
      owner's second look (2026-12-01) passed C16, C17, W16, W17 and B12; the box stays open for the short
      list at the end:
  - [x] T11: a click outside an open title-bar menu only closes the menu. A backdrop covers the window
        under the menu, as under a dialog, so a click on the maximize button's place no longer resizes.
  - [x] C9: the log of a build that Run starts ends with `BUILD FAILED [...]` or `BUILD SUCCEEDED [...]`.
        The run reports its build's result in a `built` event.
  - [x] C14: the label's tooltip names the other program that uses the same module as left out.
  - [x] C14: no `lint.undefined-target` warning for a name the file declares `EXTRN` or `EXTERN`.
        2026-12-03: `EXTERNDEF` too, which the lexer did not know; a test lints the two sample programs.
  - [x] T11, 2026-12-03: the Explorer's context menu, the Run arrow's menu and the question of one-click
        Run also take the maximize button away while they are shown. Every backdrop reports itself
        (`coversWindow`), so a new one cannot be forgotten.
  - [x] B12: the terminal that `` Ctrl+` `` shows again takes the keyboard. Checked in `pnpm tauri dev`,
        where React mounts the panel twice and the second mount lost the keyboard. The owner passed it in
        the production build (`target/release/idearm-app.exe`), repeated several times.
  - [x] `` Ctrl+` `` on a Spanish keyboard: the binding is the physical key, labelled `º` there, and it
        works. `Ctrl+Ñ` is added as a second binding, which is where VS Code puts the terminal on that
        layout.
  - [x] DOSBox, cleared screen: the run batch clears the screen before the program starts, so what the
        program prints is at the top, without the emulator's banner and mount messages.
  - [x] DOSBox 0.74-3 shows its status console beside its window during Run and Debug; builds stay
        without one ([ADR-002, amendment 2](../adr/ADR-002-dos-environment.md)).
  - [x] DOSBox, "Hello from IDEARM!" missing at the "Press any key" prompt: resolved. It was not
        reproduced in six runs of the code as it was, and after the fixes above the owner sees the text at
        the top, the wait for a key and the status console beside the window, in Run and in Debug, for a
        single file and for a project (hand check C16 and C17).
  - [x] W10: `Ctrl+Shift+Z` did not redo for the owner. Not reproduced: sent to the editor of the running
        app, the same keys redid the cut. 2026-12-03: the editor takes the stroke itself, by the physical
        key, and redoes, so it no longer depends on Monaco's second binding. 2026-12-04: the owner closed
        the step in the hand check: another application on the owner's PC takes `Ctrl+Shift+Z`, so it
        cannot be tried on that machine; `Ctrl+Y` redoes, and `registry.test.ts` covers the binding.
  - Recorded without a fix: W14 (`Alt+Z` belongs to the NVIDIA overlay on this machine, see
    troubleshooting); T7 (the script's expectation was wrong, now corrected); C11, C12 and C14 (DOSBox
    exit `0xC0000005` on a first launch, not reproduced in nine retries); `pnpm tauri dev` (it reached
    `localhost:1420` twice on 2026-11-30, so the documented command stands).
  - Reconciled with `docs/dev/hand-check.md` on 2026-12-11: T4, T5, T6, C11 and C14 passed the owner's
    looks of 2026-12-04 and 2026-12-05. W10 passed on 2026-12-04 except `Ctrl+Shift+Z`, which another
    application on the owner's PC captures, so it cannot be tried on that machine; `Ctrl+Y` redoes. The
    owner wrote "Step closed" there, so its box above is ticked too. The only steps of the hand check still unmarked are W14
    (`Alt+Z`, taken by the NVIDIA overlay), N26 (registering a toolchain from the two dialogs) and M1 to
    M14 (phase 7).
- [x] Two decisions the owner made on 2026-11-30, done after the fixes above; the owner passed both on
      2026-12-01:
  - [x] Every area can be hidden, as in VS Code: the activity bar, the side bar, the debug side bar, the
        bottom panel, the status bar, and the editor area while no editor is open. The title bar stays.
        Each one has a command in the View menu and the palette; the side bar, the panel and the debug
        side bar also keep their buttons in the title bar. The choice is saved with the layout. With the
        editor area and the bottom panel both hidden, the centre shows one quiet line that names the keys
        and the menu that bring an area back (hand check W16).
  - [x] One logo: Tauri's default icons are replaced by the official logo, with a drawing for each range
        of sizes and a script that generates the icons
        ([ADR-022](../adr/ADR-022-one-logo-with-size-specific-drawings.md), hand check W17). The owner
        saw the hexagon in the taskbar too.
- [x] ADR-018, ADR-020 and ADR-021 become accepted once their steps pass and the owner approves the
      screenshots. Each needs the owner's explicit yes; none is changed without it. On 2026-12-03 the
      owner accepted ADR-018, and ADR-021 with its known differences. On 2026-12-04 the owner accepted
      ADR-020; the steps T4 to T13 that had no result at 150 % passed the owner's check of 2026-12-05
      (portable exe), so sections T, B and S of the hand check have no open step.
- [ ] **Owner:** run `gh auth login`. Then, with the owner's yes: push `feature/rust-react-migration`, open a
      draft pull request into `main`, and delete `origin/feature/midnight-dark-theme`, whose four commits
      the push carries. On 2026-12-04 the owner pushed the branch to `origin` (121 commits). Decided
      on 2026-12-04: the draft pull request is opened when phase 6 closes, by the owner. On 2026-12-11,
      on the owner's word, a session pushed the branch up to `45d3d3b` and opened draft pull request #2
      into `main`; it stays a draft and is not merged. Sessions push only when the owner says so. The
      box stays open for `origin/feature/midnight-dark-theme`, which is not deleted: the owner has not
      said yes to that.

Done when every step of the check passes and the three ADRs are accepted.

## Phase 6: parity with the Java product

- [x] `docs/dev/parity-checklist.md` lists every Java feature, with its Rust status and the test that
      proves it. Sources: `docs/user/user-guide.md`, the views in `idearm-app/.../view/` and the CLI
      commands. Read-only subagents, one per area, can build it. The owner decides which features may be
      dropped. First version written on 2026-12-01:
      [`docs/dev/parity-checklist.md`](../dev/parity-checklist.md), six areas. On 2026-12-03 the owner
      accepted the recommendations of P1 to P18 as written, with the order P4, P3, P1. Built and tested,
      waiting for the owner's hand check: P4, P3, P1, then P2 and P6
      ([ADR-023](../adr/ADR-023-project-setup-from-the-app.md), hand check section 8), then P8 (hand check
      D13 to D17), then P10, P15, P17 and the `Esc` of P13 (hand check W18 to W20 and E23), then P12 (W21, W22), then P5 (W23, W24), then P7 and P11 (C20, A10, A11), then P9 (D18 to D20), then the rest of P13 (W25, W26, C21). After the owner's check of 2026-12-04: T14, N33, W27 to W29, C22, D21, D22. The box stays open
      until the rows marked Unknown are settled and the rows without a test get one or a hand-check step.
      Reviewed on 2026-12-04: no row is Unknown, P14 is settled (user guide, section 10) and P16 moved to
      phase 8. Every row now names a test or a hand-check step, except `run` forwarding the terminal's
      lines, which only a Linux program uses (the Linux check of phase 7). **Still waiting for a hand-check
      pass** (reconciled with `docs/dev/hand-check.md` on 2026-12-11, after the runs of 2026-12-05 and
      2026-12-06): W14 and N26, and D24, added on 2026-12-11 for the ghost breakpoint. Every other step of
      sections T to E is marked there. W14 and N26 passed on 2026-12-13, D24 and the new N34 on 2026-12-14.
- [x] The checklist also settles, as fixed, kept or dropped, the known limits of the Java product listed in
      `docs/history/plan-history.md`:
  - under GDB on Linux the program's input is empty;
  - the explorer shows every file, including `.idearm/`;
  - on Linux the window controls are unverified on a real desktop;
  - macOS is untested.

  Settled by P15 on 2026-12-04: the GDB limit is kept and the user guide tells it; `.idearm/` is hidden in
  the explorer (hand check E23); the Linux window controls wait for the check of phase 7; macOS stays
  unsupported. E23 passed in the tester's run of 2026-12-05 (computer use, release exe).
- [x] What the shortcuts page marks as not done: F12 and Shift+F12 (the backend already answers definition
      and references), Esc to leave full screen, and Ctrl+Shift+N with a new project wizard. Done on
      2026-12-03: Ctrl+Shift+N and the New Project dialog (P2, ADR-023). Done on 2026-12-04: F12 and
      Shift+F12 with Monaco's peek view (P10) and Esc. W18 passed the owner's check on 2026-12-04; W19 and W20 passed in the tester's run of 2026-12-05
      (computer use, release exe).
- [x] Two gaps of package 3.0: the build timeout is only the environment variable
      `IDEARM_BUILD_TIMEOUT_SECONDS`, so decide whether it becomes a project or app setting; the symbol index
      is not refreshed when files change outside the editor. Decided on 2026-12-04 (P18): the timeout stays
      an environment variable, with no setting in the UI. The index follows the open project's files since
      2026-12-04 (P13; `backend.rs::a_symbol_written_by_another_program_is_found_once_the_watch_reports_it`;
      hand check W26 looks at it in the window).
- [x] Domain gaps:
  - ports for the staging root and for tool detection;
  - public names for `HostKind`, `BuildStatus`, `SessionState` and `Severity`, which are copied three times
    today.

  Done on 2026-12-04. `ToolDetector` and `StagingLocation` are ports in `idearm-domain/src/port.rs`, with
  `SystemToolDetector` and `SystemStagingLocation` in infrastructure
  (`registry.rs::the_registry_asks_its_detector_and_searches_nothing_itself`,
  `composition.rs::the_staging_folder_is_the_one_the_location_names`). Each of the four enums has one
  `name()`, and the four copies are gone
  (`model.rs::the_names_scripts_and_files_read_are_spelled_once_and_stay_as_they_are`). The contract keeps
  its own wire enums, and the GDB provider still calls the detector directly when the registry gave no GDB.
- [x] Decisions on two open design points, each recorded in an ADR:
  - whether adapters may fail: `assemble` and `link` return no `Result`, so the Java adapter-level
    rejections are gone;
  - where `compatibility_context` lives: in Java it is in language, in Rust it is in application.

  Accepted by the owner on 2026-12-04:
  [ADR-025](../adr/ADR-025-adapters-that-cannot-fail.md) (keep the ports infallible, refuse earlier; an
  unexpected failure leaves a line in the Debug Console or the Build Log and in `logs/session.log`) and
  [ADR-026](../adr/ADR-026-where-the-compatibility-context-is-built.md) (leave it in application).
- [x] Every gap the checklist finds is closed or dropped by the owner. On 2026-12-11 the last three
      Partial rows were settled: the ghost breakpoint is ported (`7f2a982`), the 32-bit and Linux starters
      have tests of their content (`8fbacd8`), and Import from the app is Dropped, as P2 decided. No row
      is Partial or Unknown; the one Missing row, the launchers (P16), is a step of phase 8.

Done when the owner approves the checklist. **The owner approved it on 2026-12-11.** Its last
hand-check steps, W14, N26 and D24, passed by 2026-12-14.

## Phase 7: CI, packaging and Linux

- [x] CI runs `cargo test --workspace`, `pnpm build` and `pnpm test` on Windows and Linux, next to the Java
      jobs. The `cfg(unix)` code compiles on Linux for the first time.
      Written on 2026-12-04 ([ADR-028](../adr/ADR-028-packages-and-ci-for-3.0.0.md)):
      `.github/workflows/rust.yml` tests on `windows-latest` and `ubuntu-latest` and then builds the MSI,
      the AppImage and the `.deb` as artifacts (the packages only for `main`, pull requests and on request).
      It first ran green on 2026-12-05, after the owner's pushes. The last full run is 47905593073 of
      2026-12-07 on `7c735aa`, started by hand: both test jobs and both package jobs passed, with the
      artifacts `idearm-windows-msi` and `idearm-linux-packages` (read with `gh run view` on 2026-12-11).
      The commits after `7c735aa` have not been pushed yet.
- [x] Tauri bundles an MSI or NSIS installer and a Linux package. Ask the owner first: the bundlers are
      downloaded tools. `THIRD-PARTY-NOTICES.txt` covers the fonts, Lucide, Monaco, xterm.js and every Rust
      crate whose license requires a notice.
  - Found on 2026-12-01: `pnpm tauri build` compiles the `.exe`, but the MSI bundle fails because the
    version `3.0.0-alpha.0` is not valid for MSI ("pre-release identifier must be numeric-only"). The
    owner decides here between a version MSI accepts and the NSIS bundler.
  - Decided on 2026-12-04 ([ADR-024](../adr/ADR-024-msi-installer-with-a-numeric-version.md)): MSI, not
    NSIS, and the official installer has a purely numeric version. For development builds
    `bundle.windows.wix.version` is `3.0.0`; with it `pnpm tauri build --bundles msi` wrote an MSI of
    7.37 MiB. It was not installed. On 2026-12-04 the targets became `msi`, `appimage` and `deb` (ADR-028); the MSI
    built here is 7.59 MiB (7,954,432 bytes), and the Linux bundles are built by CI only. The user guide
    tells how to install and remove each. `idearm-next/THIRD-PARTY-NOTICES.txt` is generated by
    `node scripts/third-party-notices.cjs` (366 crates, 14 npm packages and the font) and the three
    packages carry it; with it the MSI is 7.65 MiB. Whether the file is really inside each package is
    looked at in the clean-machine check and in the CI artifacts. Looked at on 2026-12-11 without
    installing: the MSI built here (`msiexec /a`) holds `idearm-app.exe`, `WebView2Loader.dll`, `LICENSE`
    and `THIRD-PARTY-NOTICES.txt`; the `.deb` of run 47905593073 holds `usr/bin/idearm-app` and, in
    `usr/lib/IDEARM/`, `LICENSE` and `THIRD-PARTY-NOTICES.txt`. The AppImage was not opened: the box waits
    for that and for the installs of the clean-machine and Linux checks. Closed on 2026-12-26: the MSI
    was installed in the clean-machine check (2026-12-14), the AppImage holds both files (hand check L2)
    and the `.deb` installs, is removed and installs again (L3, L27).
- [x] `rustfmt` is installed, with the owner's yes, and the code is formatted. The owner said yes on
      2026-12-04, with two conditions: only after phase 6 closes, and in a commit that only formats.
      Done on 2026-12-04: `rustup component add rustfmt`, then `cargo fmt --all` as a commit of its own;
      the Rust workflow runs `cargo fmt --all --check`.
- [x] The installed app passes the owner's check of phase 5 again on a clean Windows machine, and the
      terminal, build and run checks on Linux. The Windows part is the hand check's section 10, M1 to
      M14, done in Windows Sandbox: all pass (2026-12-14; M3 after a repair of the Sandbox's own WebView2
      registry value). The Linux part is the hand check's section 11, L1 to L28: all pass in an Ubuntu
      26.04 VM (2026-12-25 and 2026-12-26), the last three, L8, L26 and L27, with the `.deb` of run
      51901144295 (`cb58266`).

**Phase 7 is closed (2026-12-26).** The two changes of `3887986` to the size the window starts with were
accepted by Mariano without a look, and he saw them pass the same day on his own Windows with the MSI of
3.0.0 (hand check, the note at the end of section 10).

## Phase 8: Rust becomes the product (3.0.0)

The ordered steps, with their commands, checks and undo, are in
[`docs/dev/release-3.0.0.md`](../dev/release-3.0.0.md), written on 2026-12-04. Its steps 0 and 3 to 7 were done on 2026-12-26, in local commits. Still to do, each
with the owner's yes: the tag `v2-java-final` (step 2; `v2.0.0`, step 1, is not tagged, see open decision 7),
the push and the pull request
(step 8), the release (step 9) and GitHub (step 10).

- [x] Tag the last Java commit, with the name from open decision 4. Then remove the Maven modules, `pom.xml`
      and `spikes/` from `main`. The tag keeps them. The removal is done on the branch (2026-12-26). The
      tag `v2-java-final` is on `5cb7325` and pushed (2026-12-26).
- [x] Move `idearm-next/` to the repository root: `Cargo.toml`, `Cargo.lock`, `crates/` and `app/`.
      Done on 2026-12-26.
- [x] Rewrite these for the Rust product (2026-12-26; `ci.yml` ran green on GitHub in runs 52002931373 and 52002937884, `release.yml` was only read):
  - the README, with badges, install steps and screenshots;
  - the commands in `CLAUDE.md`;
  - `PLAN.md` §3 to §5 and §10;
  - `docs/dev/build.md`;
  - `ci.yml` and `release.yml`.
- [x] Set ADR-017 to done, superseding ADR-001 and ADR-005. Release `v3.0.0` with the owner's yes.
      The ADRs are set and the version is `3.0.0` (2026-12-26). Released on 2026-12-26: tag `v3.0.0` on
      `38df67c`, Release run `52018716007`.
- [x] On GitHub, with the owner's yes (done on 2026-12-26; issues #3 to #8):
  - a `v3.0` milestone;
  - area labels: editor, debugger, toolchain-dos, toolchain-nasm, academic-center and terminal;
  - issues for what remains;
  - the repository description and topics.

## Open decisions (owner)

Settled: 1, `Develop`'s commit is kept under the tag `archive/develop-vscode-2026-look` and the branch is
deleted; 2, the worktree's fix is kept under the tag `archive/java-visual-smoke-fixture`; 3, an implicit
project keeps its choices in IDEARM's app data, keyed by the folder path (ADR-019).

Settled by the owner on 2026-12-04:

| # | Question | Decision |
|---|---|---|
| 4 | Name of the tag that keeps the Java product | `v2-java-final` |
| 5 | The final product name | It stays IDEARM in 3.0.0 |
| 6 | Whether native programs link more than `kernel32` | Only `kernel32` in 3.0.0; `user32` and `msvcrt` come after |
| 7 | Whether the Java product still gets its `v2.0.0` tag | No, decided on 2026-12-26: `v2.0.0-rc.1` stays the last release of the Java product. Before that day the answer was yes |
| 9 | A DOS `.COM` target profile | Not before 3.0.0. The Academic Center example stays `dos-exe-16` on the built-in emulator, which closes point 9 of P11 |
| 10 | The Linux packages | AppImage and `.deb` ([ADR-028](../adr/ADR-028-packages-and-ci-for-3.0.0.md)) |
| 11 | CI for the Rust product | GitHub Actions on Windows and Linux (ADR-028) |
| 12 | Where the clean-machine check of phase 7 is done | By the owner, in Windows Sandbox (hand check section 10) |

Still open:

| # | Question | Recommendation |
|---|---|---|
| 8 | When a class tries the product: a class builds, runs and debugs the examples following the user guide, and every confusing step becomes a guide fix or an issue | After phase 7, with the installer |
