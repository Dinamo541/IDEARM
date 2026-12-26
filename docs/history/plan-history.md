# PLAN.md history

This file is an archive. It holds sections 7, 9 and 11 of `PLAN.md` as they stood on 2026-11-27, before
`PLAN.md` was shortened to an entry point (roadmap phase 2). The text is copied verbatim; only the targets
of relative links were changed so that they work from this folder. Section numbers such as "§7" or "§8"
inside the text refer to the old `PLAN.md`: §8 is now [`../dev/verified-facts.md`](../dev/verified-facts.md)
and §10 is [`../dev/build.md`](../dev/build.md). Current work follows
[`../product/roadmap.md`](../product/roadmap.md).

## 7. Roadmap and status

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
  no rules for `pnpm`. [`docs/dev/agy-subagent.md`](../dev/agy-subagent.md) says what was tried with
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

### Going on without the owner's reviews: decisions, the last parity gaps and CI — 2026-12-11 (Claude)

The owner asked on 2026-12-11 that the work go on without waiting for reviews. **Decisions taken for the
owner, each one reversible, to be looked at together:**

1. The ghost breakpoint is ported, not dropped (`7f2a982`): P8 recommended porting the debugger's marks,
   VS Code has it, and it is one CSS rule and a pure function. Undo: revert that commit.
2. Import from the app is labelled Dropped in the checklist. P2 and ADR-023 had already decided it; only
   the row's label was stale.
3. The parity checklist was taken as approved for now, so that phases 7 and 8 were not held. No longer
   a decision of the session: **the owner approved the checklist later on 2026-12-11.** Phase 6 keeps
   only its first box open, for W14, N26 and D24.
4. Nothing of phase 8 was started: tags, deletions and the move change `main` or cannot be undone.

Also done:

- Phase 5: W10 and the box of the failed steps are ticked; the owner wrote "Step closed" on 2026-12-04.
- Phase 7: the CI box is ticked. The roadmap said the Rust workflow had never run; `gh run view` shows
  run 47905593073 of 2026-12-07 on `7c735aa` green in its four jobs. The MSI built here and the `.deb`
  of that run hold `THIRD-PARTY-NOTICES.txt` (opened without installing); the AppImage was not opened.
- `8fbacd8`: content tests of the 32-bit Windows and the Linux starters. Hand check D24 is new.
- Checks: `cargo test --workspace -q` 1291 passed, 0 failed, 19 ignored; `pnpm test` 371 passed;
  `pnpm build`; `cargo fmt --all --check`; `mvn -q compile`.

**Only the owner:** W14, N26, D24; M1 to M14 in Windows Sandbox; the Linux check of phase 7; whether the
ghost breakpoint stays and whether `origin/feature/midnight-dark-theme` is deleted; every step of phase 8.
On the owner's word the branch was pushed up to `45d3d3b` and draft pull request #2 into `main` was opened.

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
  was white; the window paints it ([`docs/dev/verified-facts.md`](../dev/verified-facts.md)). That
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

### After the owner's hand check of 2026-12-05 — 2026-12-05 (Claude)

- The owner's results are in `docs/dev/hand-check.md`: W24, W27 to W30 and T14 pass; D21 stays open only
  for `SS:0000`.
- In an Assembly source the Tab key writes a tab character (owner's decision); the Problems tooltip labels
  the English original in every language.
- The project dialogs scroll only their fields, above the buttons, and their lists are the app's own
  (`workbench/Select.tsx`), not the system's.
- A DOSBox closed before the program ended is reported as that, with DOSBox's own exit code, not as exit
  code 0 (`ExitInfo.interrupted`); the log's build line names the error as `file:line: [code] message`.
- The window starts hidden in the colour of the theme and shows when the page's skeleton is laid out; the
  workbench replaces it in place. Measured: shown after about 0.6 s, ready after about 1.2 s
  ([`docs/dev/verified-facts.md`](../dev/verified-facts.md)).
- Hand check added: E26, C23, W31, W32. Checks: `cargo test --workspace -q` 1283 passed, 0 failed,
  19 ignored; `pnpm test` 339 passed; `pnpm build`; `cargo fmt --all --check`.

### After the owner's review of the phase 7 batch — 2026-12-04 (Claude)

- The Rust workflow packages only for `main`, pull requests and on request; the Release workflow starts
  only for tags matching `v[0-9]*`, so `v2-java-final` publishes nothing.
- `node scripts/third-party-notices.cjs` writes `idearm-next/THIRD-PARTY-NOTICES.txt`; the MSI, the
  AppImage and the `.deb` carry it and `LICENSE` (MSI: 7.65 MiB).
- The domain gaps of phase 6 are closed: the ports `ToolDetector` and `StagingLocation`, and one
  `name()` for `HostKind`, `BuildStatus`, `SessionState` and `Severity`.
- Checks: `cargo test --workspace -q` 1278 passed, 0 failed, 19 ignored; `pnpm test` 330 passed;
  `pnpm build`; `cargo fmt --all --check`.

### Phase 6 reviewed, phase 7 written, phase 8 prepared — 2026-12-04 (Claude)

- The owner's decisions of the day are in the roadmap's "Open decisions" and in
  [ADR-028](../adr/ADR-028-packages-and-ci-for-3.0.0.md): tags `v2.0.0` and `v2-java-final`, the name
  IDEARM, only `kernel32`, no `.COM` profile, AppImage and `.deb`, GitHub Actions, Windows Sandbox.
- P14 is settled: the highlighting grammar lacked 109 instructions and 8 directives of the catalog and has
  a test against the corpus; the other differences are kept or dropped (user guide, section 10). P16
  moved to phase 8. The parity rows without proof got a test or a hand-check step (E24, E25, W30).
- `.github/workflows/rust.yml`: format check, tests and frontend build on Windows and Linux, then the
  MSI, the AppImage and the `.deb` as artifacts. **It has never run.** The MSI built here is 7.59 MiB.
- Hand check section 10 (M1 to M14) is the clean-machine check in Windows Sandbox.
- [`docs/dev/release-3.0.0.md`](../dev/release-3.0.0.md) lists the steps of phase 8. None is done.
- `rustfmt` is installed and the code is formatted, in a commit that only formats.
- Checks: `cargo test --workspace -q` 1275 passed, 0 failed, 19 ignored; `pnpm test` 330 passed;
  `pnpm build`.

### After the owner's hand check: fixes, decisions and six more languages — 2026-12-04 (Claude)

- The owner's results are in `docs/dev/hand-check.md`. Fixed: a window closed maximized reopens
  maximized (`WindowPlacement::following`); a memory address may name registers (`SS:0000`); a call
  stack frame takes the procedure or label above its line; the title bar's search box shrinks instead of
  covering a menu.
- The project dialogs' controls were restyled, and one tooltip layer draws every `title` in the theme.
- [ADR-025](../adr/ADR-025-adapters-that-cannot-fail.md) and
  [ADR-026](../adr/ADR-026-where-the-compatibility-context-is-built.md) are accepted. How each build,
  run and debug session ended is written to `logs/session.log` in the settings folder, and the Debug
  Console ends with the same line.
- [ADR-027](../adr/ADR-027-ui-languages-follow-the-english-bundle.md): a language picker and six
  machine-made UI translations (pt-BR, it, de, ja, ru, fr); `en.json` is the source
  ([`docs/dev/translations.md`](../dev/translations.md)).
- **Not done, the owner decides again:** the Academic Center example as `dos-com-16`. Neither product
  has that profile or an `internal-emu` toolchain; the example stays `dos-exe-16` on the built-in
  emulator, and a test records it.
- Hand check added: T14, N33, W27 to W29, C22, D21, D22. Still open from before: W24 (maximized) and D18.
- Checks: `cargo test --workspace -q` 1272 passed, 0 failed, 19 ignored; `pnpm test` 325 passed;
  `pnpm build`.

### Roadmap phase 6, group 9: the rest of P13 — 2026-12-04 (Claude)

- Open Recent: an All, Projects, Files filter and an X per row (`remove_recent_item`).
- Project, Build adds the linter's warnings for every source after its own problems, unless it was
  stopped. Problems and the editor leave out the ones about open documents, which are checked live.
- A change on disk under the open project drops its symbol index, so the next editor query reads the
  sources again. The minimap's debug marks are dropped.
- Hand check: W25, W26 and C21. Seen with `pnpm dev`: the filter and removing an entry.
- Checks: `cargo test --workspace -q` 1265 passed, 0 failed, 19 ignored; `pnpm test` 319 passed;
  `pnpm build`.
- Of the checklist's decision list, P1 to P13, P15, P17 and P18 are built or decided. Open: P14 (the
  differences to confirm, with its guide note and grammar test) and P16 (the scripts, in phase 8).

### Roadmap phase 6, group 8: P9, the debugger's views — 2026-12-04 (Claude)

- Registers: a binary column for the 16-bit ones, hex and decimal for the wide ones, a tooltip per flag.
- Memory opens at `DS:0000`, or at the stack pointer of a 32/64-bit program, and is read again at every
  stop. Pause, the steps and Read follow the session's capabilities; a session driven in DOSBox says so.
- Copying a register in a chosen base is dropped. No change to the contract or to Rust.
- Hand check: D18 to D20. Seen with `pnpm dev`: the four columns, the tooltips and the first memory view.
- Checks: `cargo test --workspace -q` 1262 passed, 0 failed, 19 ignored; `pnpm test` 316 passed;
  `pnpm build`.

### Roadmap phase 6, group 7: P7 and P11, Package and the Academic Center — 2026-12-04 (Claude)

- Contract: `package_project` (answers `PackagedProject`) and `open_example` (answers `CreatedProject`).
- Project, Package (dist/)... saves, makes the distribution and shows what `dist/` holds. It runs to its end.
- Academic Center: Open as Project beside Copy Example, which now reads Copied for two seconds; `Ctrl+K`,
  `Ctrl+F`, `Alt+Left` and `Alt+Right` while the focus is inside. Previous and next instruction: dropped.
- The example project is a DOS program for TASM next to the open project, or in `~/IDEARM_Projects`.
- Hand check: C20, A10 and A11. Seen with `pnpm dev`: the Package dialog, Copied, the example opened as
  a project and the four keys.
- Checks: `cargo test --workspace -q` 1262 passed, 0 failed, 19 ignored; `pnpm test` 310 passed;
  `pnpm build`. The packaging test that needs TASM and DOSBox passed on this machine.

### Roadmap phase 6, group 6: P5, the last session — 2026-12-04 (Claude)

- Contract: `load_session` and `save_session` with `SessionState`. The settings folder gets
  `session.json` (folder, tabs with a file, carets, the tab showing) and `window.json`.
- The workbench restores the session at start and writes it half a second after a change and before the
  window closes. What is gone is left out silently. No per-project `.idearm/workspace.properties`.
- The shell puts the window back and follows it; a place that no screen shows is not used.
- Hand check: W23 and W24. Seen with `pnpm dev`: project, two tabs and both carets back after a reload.
  The window's place was not watched anywhere.
- Checks: `cargo test --workspace -q` 1259 passed, 0 failed, 18 ignored; `pnpm test` 305 passed;
  `pnpm build`.

### Roadmap phase 6, group 5: P12, encodings and line endings — 2026-12-04 (Claude)

- Contract: `read_file` takes an optional `encoding` and answers with the file's `lineEnding`;
  `lint_document` takes the document's encoding. An unknown encoding name is refused when reading.
- File, Reopen with Encoding... and Save with Encoding... open one dialog with both actions and the four
  common encodings; the status bar's badge (`UTF-8 · LF`) opens it too. Reopening is not offered for a
  document with unsaved changes or without a file. A save that fails leaves the encoding as it was.
- The linter now knows the encoding, so `lint.dos-non-ascii-string` is silent for a CP437 file.
- Hand check: W21 and W22. Seen with `pnpm dev`: the dialog, and the badge and status after a reopen.
- Checks: `cargo test --workspace -q` 1252 passed, 0 failed, 18 ignored; `pnpm test` 302 passed;
  `pnpm build`.

### The owner's decisions of 2026-12-04 — 2026-12-04 (Claude)

- ADR-020 is Accepted; steps T4 to T13 stay open in the hand check as follow-ups.
- [ADR-024](../adr/ADR-024-msi-installer-with-a-numeric-version.md): the installer is an MSI with a
  numeric version, never NSIS. `bundle.windows.wix.version` is `3.0.0` for development builds; with it
  `pnpm tauri build --bundles msi` wrote an MSI (7.37 MiB), which was not installed.
- `rustfmt`: yes, after phase 6 closes, in a format-only commit. The draft pull request: opened by the
  owner when phase 6 closes. P18: the build timeout stays an environment variable.
- Proposed, for the owner to approve: [ADR-025](../adr/ADR-025-adapters-that-cannot-fail.md) (keep
  `assemble` and `link` infallible and refuse earlier) and
  [ADR-026](../adr/ADR-026-where-the-compatibility-context-is-built.md) (leave `compatibility_context`
  in application).

### Roadmap phase 6, group 4: the small items of parity, P10, P15, P17 and Esc — 2026-12-04 (Claude)

- The owner pushed the branch to `origin` on 2026-12-04 (121 commits, no pull request yet).
- P10: Monaco definition and reference providers ask the backend. `F12` goes to the definition; in another
  file it opens that file in a tab (`registerEditorOpener`). `Shift+F12` opens Monaco's peek view; a file
  without a tab is read into a model of its own, replaced by the file's text when a tab opens it. The
  inside of the peek view is read-only. Both are in the Edit menu and the palette. No References tab.
- A model's address is now the file's path with the project as its query, so the peek view shows a name.
- P15: the explorer leaves out the `.idearm` folder at the project's root, in `ManageProjectFiles::children`.
  The user guide already told the GDB input limit on Linux (§5.6 and troubleshooting); nothing to add.
- P17: the user guide says `build` defaults to `debug`.
- `Esc` leaves full screen unless a dialog, a menu or the palette is open, the key is pressed in a text box
  or a terminal, or the editor used it (find box, suggestions, peek view).
- The mock backend answers definition and references by searching the sample sources.
- Hand check: W18 to W20 and E23 added; the two "known not done" lines removed.
- Checks: `cargo test --workspace -q` 1250 passed, 0 failed, 18 ignored; `pnpm test` 299 passed;
  `pnpm build`. Seen in a browser with `pnpm dev` (mock backend): `F12` in one file and into another,
  the peek view with a file that had no tab, typing refused inside it, and `Esc` marked as used only
  while the peek view was open. Nothing was watched in the app's window; full screen least of all.

### Roadmap phase 6, group 3: P8, the debugger's missing controls — 2026-12-03 (Claude)

- Contract: `set_breakpoint_enabled`, `clear_breakpoints` and `debug_evaluate`. The first two answer with
  the project's breakpoints and hand them to its running debug sessions, as `toggle_breakpoint` does.
- Debugger tab of the bottom panel: a check box per breakpoint, a Clear All button, and WATCHES between
  the breakpoints and the call stack. A watch is read at every stop with the other views; one the
  debugger cannot read says so. The list of watches lasts as long as the window, as in Java.
- A disabled breakpoint has a hollow mark in the margin. Run menu: Restart Debugging (`Ctrl+Shift+F5`,
  also in the debug side bar), Clear All Breakpoints, and `F6` for Pause.
- Restart stops the session, waits for the backend to say it ended and debugs the active file again.
- Hand check: D13 to D17. Checklist: the five rows are Done; the margin row is Partial (no ghost mark).
- Checks: `cargo test --workspace -q` 1250 passed, 0 failed, 18 ignored; `pnpm test` 296 passed;
  `pnpm build`. Nothing was watched in the running app.

### Roadmap phase 6, group 2b: what the 2026-12-03 hand check found — 2026-12-03 (Claude)

- The hand check another session ran by computer use is recorded in `docs/dev/hand-check.md` (`d29a70b`).
  Its findings, fixed here ([ADR-023](../adr/ADR-023-project-setup-from-the-app.md), amendment 2):
- E8: a file written behind the editor is read again into a tab without unsaved changes (on the watcher's
  event, after a rename and after Properties, one function); a tab with them is left alone and the status
  bar says so.
- N6: a source that names its own start is not put in `modules`; a test sets up the two-programs sample.
- N14: a dialog's failure message leaves when a field changes. N18: the broken description is reported
  in the UI's language with its line, the parser's words as a detail; the buttons of the form dialogs stay
  in view in a short window (sticky footer, less top margin under 640 px).
- E6: the WebView's context menu is off except in the editor, the terminal and text boxes; the header of
  the Explorer opens the app's menu.
- The Tool Doctor returns to New Project or Set up this folder with what was typed and fresh toolchains.
- N2: leaving a project closes its tabs, after the question about unsaved changes. N11: Open Recent
  forgets what is no longer on disk (`list_existing`), read again each time it opens.
- W10 untouched: the owner is checking whether another program takes `Ctrl+Shift+Z`.
- Hand check: N5 and N16 corrected, N19 to N32 and E20 to E22 added, E6 and E8 rewritten.
- Checks: `cargo test --workspace -q` 1249 passed, 0 failed, 18 ignored; `pnpm test` 285 passed;
  `pnpm build`. Nothing was watched in the running app; the CSS of the sticky footer least of all.

### Roadmap phase 6, group 2: the owner's decisions on project setup — 2026-12-03 (Claude)

- [ADR-023](../adr/ADR-023-project-setup-from-the-app.md), amendment 1.
- Properties over an `idearm.toml` that cannot be read: `replace` first copies it to `idearm.toml.bak`
  and writes nothing when the copy fails; the dialog's warning names the copy.
- New Project and Set up this folder keep Create disabled while no toolchain for the chosen target is
  ready, with the note and the Tool Doctor button. Only the dialogs enforce it; the CLI is unchanged.
  Opening the Tool Doctor from there still closes the dialog and what was typed is lost.
- The proposed main file is the only source that names its start (`END label`, `.STARTUP`, a public
  `main` or `_start`), by the classifier's own test; the procedure-name guess is the fallback.
- Checks: `cargo test --workspace -q` 1247 passed, 0 failed, 18 ignored; `pnpm test` 274 passed;
  `pnpm build`. Not watched in the running app. The hand-check steps for it wait: another session is
  editing `docs/dev/hand-check.md`, so the file was not touched; the steps are in this group's report.

### Roadmap phase 6, group 1: the open hand-check failures W10, T11, C14 — 2026-12-03 (Claude)

- T11 and C14 were fixed on 2026-12-01 for the cases then known; the hand-check notes were older. Three
  holes were left and are closed now.
- T11: the native window over the maximize button stayed live under the Explorer's context menu, the Run
  arrow's menu and the question of one-click Run. Every backdrop now reports itself through its `ref`
  (`coversWindow` in `windowState.ts`) and the title bar takes the button away while any is shown. The
  Run menu's backdrop is also `no-drag`, so a click over the bar reaches it.
- C14: the lexer did not know `EXTERNDEF`, so such a name was still reported. A test lints FIRST.ASM and
  SECOND.ASM of the sample.
- W10: never reproduced. `CodeEditor.tsx` now takes `Ctrl+Shift+Z` by the physical key before Monaco and
  triggers redo. The handler has no test (Monaco does not run in the tests); the stroke and the listing do.
- Checks: `cargo test --workspace -q` 1246 passed, 0 failed, 18 ignored; `pnpm test` 274 passed;
  `pnpm build`. Nothing was watched in the running app: the owner repeats W10, T11 and C14.

### Roadmap phase 6, group 0: hand-check steps for what was ported — 2026-12-03 (Claude)

- `docs/dev/hand-check.md`: the steps of section 8 are now N1 to N18, so they are not taken for the
  decisions P1 to P18 of the parity checklist. New section 9 (E1 to E19) covers closing with unsaved
  changes (P4), the Explorer (P3), the Tool Doctor (P1), a `.gitignore` without diagnostics, the icons and
  the narrow status bar. The `Alt+F4` line left "Known not done". T7 expects the system menu at the
  pointer for a right click, as Windows does; no code changed.
- The checklist rows name the new steps. Link check: 270 links, 0 missing. No code, so no test run.

### Roadmap phase 6: P2 and P6, project setup from the app — 2026-12-03 (Claude)

- Why: a person who tried the app from nothing could not create a project or its `idearm.toml`.
- [ADR-023](../adr/ADR-023-project-setup-from-the-app.md), written before the code: six commands
  (`project_options`, `create_project`, `survey_folder`, `set_up_folder`, `get_project_properties`,
  `save_project_properties`) over the existing use cases. `create_in_directory` takes a `FolderSetup`
  and writes only what is asked; it never replaces or moves a file. The CLI behaves as before.
- New Project (`Ctrl+Shift+N`, File, the welcome page) creates and opens the project and its starter.
- Open Project on a folder without `idearm.toml` asks quietly which files to write; "Not now" opens it as
  a plain folder whose files run on their own (ADR-019). Import is not offered in the app.
- Project Properties (Project menu, the explorer) checks before it saves and reloads the project.
- A description broken by hand: the message names the line; Properties is offered when the backend still
  holds the last description it read. Saving it replaces the broken file, with no backup: open for the
  owner. Other limits are in the ADR's "As built".
- Two subagents built it, Rust first, then the frontend. Nothing was watched in the running app; hand
  check section 8 (N1 to N18 since the renaming) is new.
- Checks: `cargo test --workspace -q` 1245 passed, 0 failed, 18 ignored; `pnpm test` 271 passed;
  `pnpm build`; link check 269 links, 0 missing. `cargo fmt --check` still cannot run (rustfmt is not installed).

### Roadmap phase 6: owner's answers, P4, P3 and P1 — 2026-12-03 (Claude)

- The owner accepted ADR-018, and ADR-021 with its known differences. ADR-020 stays Proposed: its yes
  depends on T4 to T13 at 150 %. The second-look lines (W10, T4, T5, T6, C11, C14, T at 150 %) arrived
  without a result, so phase 5 stays open for them.
- The owner accepted the recommendations of P1 to P18 as written; the order is P4, P3, P1.
- P4: closing the window with unsaved changes asks (Save All, Don't Save, Cancel), from the close button,
  `Alt+F4` and the new File, Exit. The capability gained `core:window:allow-destroy`.
- P3 (a subagent): the explorer creates files and folders with the name checked while typed, renames
  (`F2`), deletes to the Recycle Bin after a confirmation, copies paths, collapses all and follows the
  disk through a watcher. A rename moves the open tabs and the breakpoints and rewrites `idearm.toml`
  (entry, modules, include folders), as Java does. Open: a failed save of `idearm.toml` after a rename
  is not reported; renaming `idearm.toml` itself does not reopen the project; a running debug session
  does not get the moved breakpoints; `F2` and `Delete` are not in the command registry.
- P1 (a subagent): Help, Tool Doctor lists each tool with version, host kind, status and path, with
  Rescan and Add Tools Folder. Commands `list_tools`, `rescan_tools`, `add_tools_folder`.
- The five Unknown rows of the checklist were settled from code, not in the running app: the suggestion
  is part of the problem's message; `renderWhitespace: "selection"` is now set; the status bar now hides
  target and toolchain below 700 px; `idearm.toml` follows a rename; the explorer gained icons for
  `.toml` and programs. The owner still looks at the status bar and the icons.
- Nothing of this was watched in the running app; the hand-check steps are in the checklist rows.
- Checks: `cargo test --workspace -q` 1198 passed, 0 failed, 18 ignored; `pnpm test` 241 passed;
  `pnpm build`; link check 267 links, 0 missing. `cargo fmt --check` did not run: rustfmt is not
  installed for the toolchain.

### Roadmap phase 5 second look, phase 6 parity checklist — 2026-12-01 (Claude)

- The owner's second look passed C16 and C17 (DOSBox shows "Hello from IDEARM!" at the top, waits for a
  key and keeps its status console, in Run and Debug, for a file and a project), W16, W17 (the hexagon,
  in the taskbar too), B12 in the production build, and S4 (the cards stay, rounded 4 px). The "Hello
  missing" item is closed as resolved.
- Phase 5 stays open for: W10 (`Ctrl+Shift+Z`), T4, T5, T6 and the C11 and C14 tooltips, which the owner
  has not looked at again; ADR-018, ADR-020 and ADR-021, still Proposed until the owner's explicit yes;
  and the push with its draft pull request, after the owner's `gh auth login`.
- Found: `pnpm tauri build` compiles the `.exe`, but the MSI bundle rejects the version `3.0.0-alpha.0`.
  Recorded in phase 7, where the owner chooses the version or NSIS.
- Phase 6 started: six read-only subagents (shell, editor, projects and build, debugger, Academic Center,
  CLI) built `docs/dev/parity-checklist.md`. The Java application was not touched. The agents read code and
  ran nothing; a few of their claims were spot-checked against the Tauri command list.
- Main finding: the language, the toolchains, the emulator, the corpus and the CLI are at parity. The gaps
  are ways in from the app: many use cases are ported and tested but have no Tauri command or screen (tool
  doctor, new project, explorer file operations, properties, package, watches, "Open example"). Also
  missing: the question about unsaved files when the window closes, and session restore.
- The four known limits of the Java product are the same in Rust today.
- Checks: `cargo test --workspace -q` 1184 passed, 0 failed, 18 ignored; `pnpm test` 214 passed; link check 261 links, 0
  missing.

### Roadmap phase 5, fixes after the hand check — 2026-11-30 (Claude)

- The hand check and its PLAN.md entry are committed as they were (`ddce475`). Its failures are the fix
  items of roadmap phase 5; the changes below are in the working tree, not committed.
- Fixed, each with a test: T11 (a backdrop under an open title-bar menu), C9 (a run reports its build's
  result in a `built` event, so the log ends with `BUILD FAILED [...]` or `BUILD SUCCEEDED [...]`), C14
  (the tooltip names the other program that uses the same module; `EXTRN` and `EXTERN` names are not
  undefined targets), B12 (the terminal shown again takes the keyboard), and `Ctrl+Ñ` as a second
  binding of the terminal.
- DOSBox, by the owner's request: the run batch clears the screen before the program, and 0.74-3 keeps its
  status console during Run and Debug (ADR-002, amendment 2). A new `local_tools` test reads the emulated
  text screen.
- Not reproduced, so not fixed: "Hello from IDEARM!" missing at the "Press any key" prompt (six runs of
  the old code showed it: one through the CLI, five through `Ctrl+F5` in the app, one of them one-click),
  `Ctrl+Shift+Z` (it redid the cut in the running app), and DOSBox exit `0xC0000005`.
- How it was checked: computer use was not available in the session, so the app ran with `pnpm tauri dev`
  and was driven through the WebView2 debugging port, and the DOSBox windows were captured from the
  screen. `pnpm tauri dev` reached `localhost:1420` both times it was started.
- Not checked: B12 in a production build, and anything that needs a real key press or the pointer.
- Two owner decisions of the same day, done after the fixes: every area but the title bar can be hidden
  (three new View commands, saved with the layout, a quiet line when the centre is empty), and one logo
  with a drawing per range of sizes, generated by `app/scripts/make-icons.mjs` (ADR-022). The window takes
  its small and big icons from `icon.ico` in `window_chrome.rs`. Not seen: the taskbar button and a real
  150 % display.
- Final checks: `cargo test --workspace -q` 1184 passed, 0 failed, 18 ignored; `idearm-cli` `local_tools`
  with `--include-ignored` 6 passed; `pnpm build`; `pnpm test` 214 passed; link check 260 links, 0 missing.
- `cargo test -q -p idearm-app -- --include-ignored`: 57 passed twice. In a first run
  `a_broken_edit_never_runs_the_program_that_was_built_before_it` failed once because the first run of
  `tasm-alone/HELLO.ASM` did not end with exit code 0 (the value was not captured); it passed in six
  reruns. It looks like the intermittent DOSBox exit of C11, C12 and C14, and stays open.

### Roadmap phase 5, manual check in progress — 2026-11-30 (Codex)

- Ran the native Rust/Tauri executable on Windows with keyboard and mouse. The
  [hand check](../dev/hand-check.md) records observations across all seven sections. The 8086 debugger
  and the Academic Center passed their scripted paths.
- Follow-up findings include the title-bar menu allowing a window state change in T11, the Run failure
  summary in C9, and intermittent DOSBox 0.74-3 exits in C11, C12 and C14 that succeeded on retry.
- The owner confirmed that `Get-Date` works in the integrated PowerShell terminal. The hand check records
  the observed part of B3 and documents expected behavior for the remaining manual actions, which the
  owner deferred. Phase 5 and the three proposed ADRs remain open.

### Roadmap phase 4, catch-up, closed — 2026-11-28 (Claude)

- Every box of phase 4 is ticked except the audit's box A (see below). `git worktree list` shows only the
  main checkout.
- Merges after package B: `c1105b0`, each `local_tools` test builds its own copy of `examples/hello` (5
  passed twice with default threads); the hand-check script, `docs/dev/hand-check.md` (87 steps in
  sections T, B, C, D, A, W and S); `idearm-next/README.md`, which now links the dev docs.
- Audit: `ced0ad4`, [`docs/dev/phase-3-audit.md`](../dev/phase-3-audit.md). Box A stays open: two Java
  scenarios are ported in part, and three links into the Academic Center have no test.
- Screenshots: `.reference/idearm/idearm-{dark,light,midnight}-1280x800.png`, taken from a copy of
  `examples/hello` with `capture.ps1`, in English, at scale 1, with the debug side bar hidden. The app was
  driven through the WebView2 debugging port (`WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS`), with
  `IDEARM_USER_DATA_DIR` pointing at a scratch folder.
- Differs from the plan: the `lint.*` texts already existed (package D, `ae0f0de`), so nothing changed
  there. The tests of the Tauri shell that need local tools ran for the first time on record:
  `cargo test -q -p idearm-app -- --include-ignored`, 57 passed.
- Final checks at the end of the phase: `cargo test --workspace -q` 1181 passed, 0 failed, 17 ignored;
  `pnpm build`; `pnpm test` 208 passed; `mvn -q compile`; link check 242 links, 0 missing.

### Roadmap phase 4, package B merged — 2026-11-28 (Claude)

- Merged as `07355ec`: the integrated terminal. A pseudo-terminal (`portable-pty`, ConPTY on Windows) behind
  the `TerminalRunner` port, with size at start and resize; xterm.js in tabs, started in the project folder;
  `` Ctrl+` `` now toggles the Terminal instead of the Debug Console. ADR-018 stays Proposed until the
  owner's check.
- A read-only review ran first and found no blocker. Its seven minor findings are fixed in `c3e1ab4`: an
  early `exited` was lost, the event subscription raced with a second terminal, `` Ctrl+` `` did nothing
  with no tab left, choosing the active tab did not focus it, `terminal_start` and `terminal_close` blocked
  the window thread, an unused `Default`, and two crates missing from ADR-018.
- Left as found, both stated in the review: on Unix `kill(-pgid)` does not reach background jobs (the
  `cfg(unix)` code has never been compiled, phase 7), and a start folder that does not exist is ignored
  silently.
- Checks after the merge: `cargo test --workspace -q` 1181 passed, 0 failed, 17 ignored; `pnpm build`;
  `pnpm test` 208 passed; `mvn -q compile`.
- The worktree `agent-abe46736a46927aa3` and its branch are removed. `git worktree remove` failed with
  "Filename too long", so the folder was deleted with a long-path prefix and `git worktree prune`.

### Roadmap phase 3, packages A to E — written 2026-11-28 (Claude)

The four merges of 2026-11-27 got no entry when they landed; this one is written from `git log` and the
audit in [`docs/dev/phase-3-audit.md`](../dev/phase-3-audit.md), which names the commit and the test
behind every item.

- **E, debugger parity (`5f05593`).** Variable values in the hover while paused, `Resumed`, the 64-line
  match of the source map, the empty `dist` folder, the addressing mode of each session, and changed
  registers highlighted. The DX test shows DX is 0000h before and after `MOV DX, OFFSET message` in
  `examples/hello`: that is why hand check 4 saw no change.
- **D, VS Code-like editor (`9a23a5e`).** Frameless window with one integrated title bar (ADR-020) and the
  VS Code look (ADR-021), both Proposed; the welcome page scrolls; shortcuts; translated editor markers
  and the 13 `lint.*` texts; recent items for every opened file.
- **A, Academic Center (`f9853a8`).** Entries for the seven kinds of corpus entity, search, filters with
  smart retention, links from hover and `Shift+F1`, sources on every entry and a Sources page, EN and ES.
- **C, one-click Run (`6e203f5`).** The Run, Debug and Build group, the classifier of loose files, implicit
  projects that write nothing into the student's folder (ADR-019, accepted), one session, exit code.
- Checks at `6e203f5`: `cargo test --workspace -q` 1178 passed, 0 failed, 17 ignored; `pnpm build`;
  `pnpm test` 190 passed. `mvn -q compile` was not run then; it passed on 2026-11-28 after package B.
- Differs from the plan: ADR-021 lays the areas out as cards; the owner gave decision 3 in advance;
  package B was merged in phase 4; there is no variables view, values show in the hover; two Java
  scenarios of the Academic Center are ported in part. The last two are in the audit's gap list.

### Roadmap phase 3, package 3.0 — 2026-11-27 (Claude)

- Merged as `34344f8`. The Tauri shell serves the 40 commands of the contract (`terminal_start` included: its
  absence was why the Terminal showed "Stopped"). `app/src-tauri/src/` is now `commands.rs` plus `backend/`;
  the shell's tests live in `tests/backend.rs` because a test binary of the library cannot load the dialogs.
- Contract: `RunEvent::Failed` and `DebugEvent::Failed`; `RegisterState.extended` is an ordered list;
  `hover`, `complete` and `search_knowledge` take a locale. Documents go through the `DocumentFiles` port,
  which resolves links and letter case; without a project any absolute path is allowed, as Open File needs.
- Hand check 2: no build process opens a window (0 new top-level windows over 416 samples); the "console"
  was the bottom panel showing raw output. The tab is "Build Log" and ends with a result line.
- A read-only review ran before the merge; its three findings and nine minor ones were fixed first.
- Checks after the merge: `cargo test --workspace -q` 1052 passed, 9 ignored; `pnpm build`; `pnpm test` 58;
  `mvn -q compile`; link check 205 links, 0 missing.
- Open: `lint.*` codes have no translation; the build timeout is only the environment variable
  `IDEARM_BUILD_TIMEOUT_SECONDS`; `local_tools` tests race on `examples/hello` unless run with
  `--test-threads=1`; the symbol index is not refreshed when files change outside the editor.

### Owner's hand check of the app (roadmap phase 0) — 2026-11-27

The owner ran `examples/hello` with `pnpm tauri dev`. Working: opening the project, syntax highlighting,
and F5 (the debugger stops on the first line, F10 and F11 step, some registers change). Failing, each one
now an item of roadmap phase 3:

1. Title bar: the native Windows bar shows above the app's own. Package D, after a spike and an ADR.
2. F7 opens something like a console and does not say what it did. Package 3.0.
3. Ctrl+F5 opens DOSBox, but the IDE shows nothing: no running state, no end, no exit code, and it is
   unknown whether the program printed its message. Package C.
4. F5: after `MOV DX, OFFSET msg` it is unclear whether DX changed; changed registers are not
   highlighted. Package E.
5. The bottom Terminal shows "Stopped" and accepts no input, and neither does the console. Package 3.0
   registers the command; package B makes it a real terminal.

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

- Worktrees: `.claude/worktrees/` is empty and `git worktree list` shows only the repository. The ten
  `agent-*` worktrees of waves 1 and 2 and their branches are gone, each one listed by
  `git branch --merged feature/rust-react-migration` first; two of them needed their folders removed by
  hand after `git worktree remove` failed with "Filename too long". Also removed, with the owner's yes:
  `infallible-booth-26d097` with `claude/infallible-booth-26d097`, and the merged branch
  `worktree-agent-a8c511312ac99ae9a`, which had no worktree.
- Decision 1: `Develop` is deleted locally and on `origin`. Its only unmerged commit, `d53989d` (the VS Code
  2026 look of the Java editing view), conflicts with the Midnight theme in six files and Java is frozen, so
  it is kept under the tag `archive/develop-vscode-2026-look` and serves as a reference for phase 3,
  package D.
- Decision 2: the uncommitted cold-start fix of the Java visual smoke in `mystifying-germain-a72528` was
  committed on its branch (`0959dcb`) and tagged `archive/java-visual-smoke-fixture`; the worktree and the
  branch are gone. It is not merged: `SmokeSnapshot.java` on this branch still assumes an open document.
- Both tags are on `origin`. They are signed and annotated, because this machine sets `tag.gpgsign`.
- Differs from the roadmap: `feature/midnight-dark-theme` is merged into `feature/rust-react-migration` but
  not into `origin/main`, so its remote branch was kept until the feature branch is pushed; the local one is
  deleted. The push and the draft pull request wait for the owner's `gh auth login`.
- Checks: none of the code changed in this phase, so no test ran.

### Rust and React rewrite, vertical slice — 2026-11-24 (Claude)

`app/src-tauri` now serves opening a project, listing, reading and writing files, building, running,
stopping, debugging (every `debug_*` command) and breakpoints, over a copy of the CLI's composition root
(`composition.rs`, `project.rs`, `tasks.rs`, `wire.rs`). Proven on `examples/hello` by invoking the real
commands inside the running executable through the WebView2 DevTools protocol: TASM build succeeds with
four artifacts; the emulator session pauses at line 11, steps, reads registers, memory, stack and
disassembly, stops at a breakpoint set during the pause, prints `Hello from IDEARM!` and exits with 0; a
DOSBox run starts and `stop_task` ends it. The workbench starts with a clean console. Not done: nobody
clicked through the React UI (pickers, F7/F5, panels). One integration bug surfaced and was fixed:
`ManageProjectFiles::children` wants an absolute folder, the contract sends a project-relative one.

### Rust and React rewrite, wave 2 — 2026-11-24 (Claude)

Six agents. `idearm-application` is complete (`editor/`, `knowledge/`, `LintProject`, the real parser in
`include_resolver`, `compatibility_context`). New crates: `idearm-infrastructure` (every domain port, GDB/MI
session included), `idearm-toolchain-dos`, `idearm-toolchain-nasm` and `idearm-cli` (binary `idearm`, same
commands and exit codes as Java; `src/composition.rs` is the composition root the Tauri shell should copy).
`idearm-emu8086` now implements the domain `DebugSession` port, and `RegisterState.extended` is an ordered
`Vec`. The contract and the workbench gained native pickers, `debug_step_out`, `knowledge_entry`,
`debug_memory_addressing`, unsaved documents, recent items, full screen, the terminal commands and code
translation (`translateCode`). Verified after merging: `cargo test --workspace` 977 passed, 9 ignored
(local tools), `pnpm build` green, `pnpm test` 53 passed. The CLI agent ran the local-tool tests: 3 of 4
pass; packaging a DOS project fails for lack of a packager. The backend still serves only `app_info`, and
nobody opened the app. Open items are in §9.

### Rust and React rewrite, wave 1 — 2026-11-20 (Claude)

Four parallel agents ported, each with its Java tests: `idearm-domain` (complete), `idearm-language`
(complete, 35 of 37 test classes; the other two tested code that no longer exists), `idearm-application`
(everything that does not need the language crate: the `editor/` and `knowledge/` packages and `LintProject`
are left), and `idearm-emu8086` (CPU, decoder, disassembler, loaders, DOS/BIOS, source map and a synchronous
debugger engine; the adapter to the domain debug ports is left). The React workbench shell is in
`idearm-next/app`: layout, Monaco with an `asm` language and the light and Midnight themes, EN/ES, command
registry and palette, panels typed with the contract, and a browser-only mock backend. Verified after
merging: `cargo test --workspace` 584 passed, `pnpm build` green, `pnpm test` 50 passed. Only `app_info` is
served by the backend, so every other command the workbench calls is rejected for now. Known differences
from Java and open contract requests are listed in §9.

### Rust and React rewrite, phase 0 — 2026-11-20 (Claude)

The user asked to move IDEARM to Rust with a React interface (ADR-017: Tauri 2, React/TypeScript, Monaco;
a VS Code fork was rejected). Branch `feature/rust-react-migration` adds `idearm-next/`: a Cargo workspace,
the `idearm-contract` crate (wire types, command names, event channels; generates the TypeScript in
`app/src/contract/generated/`), the typed frontend API in `app/src/contract/api.ts`, and a Tauri shell with
one working command, `app_info`. Verified: `cargo test -p idearm-contract` green, `pnpm build` green,
`pnpm tauri build --debug --no-bundle` produces an executable that opens the `IDEARM` window. The window
contents were not inspected. The Java modules are unchanged and remain the product. See
`idearm-next/README.md` for layout, commands and rules.

### "Midnight" dark theme for editing — 2026-10-17 (Claude)

The user asked for a Visual Studio-like editing look in a darker, opaque blue-black. The whole dark palette in
`workbench.css` moved down (editor `#0E1219`), syntax uses the VS Code Dark+ hues, the caret line has a hairline
frame, line numbers are quiet grey, menus use a deep-blue focus row, the editor's right-click menu gained Select
All and an empty-clipboard Paste state, and Find/Replace is a floating card over the top-right of the code. The
light theme is unchanged. Recorded as the "Midnight" addendum to ADR-012 and in `docs/branding.md`. The
design smoke now also captures the find card and the context menu (`find-*`, `context-menu-*`). Offline
`mvn install` green; design and visual smokes pass. README captures in `docs/images/` still show the previous
palette.

### Patterns leave other programs out of the build — 2026-10-14 (Claude)

Reported in use: Mastermind (`modules = ["src/*.asm"]`) failed with twelve *CS unreachable from current segment*
errors in `src/menu.inc`, while another IDE built it. The errors came from `src/Extras.asm`, a separate sprite test
with its own `END MAIN` that includes `menu.inc` after `.DATA`; `main.asm` was always fine. `SourceSet` now leaves
out any file a pattern matches that declares its own start (`ProgramStart`: `END label`, `.STARTUP`,
`STARTUPCODE`) when the entry declares one too, and `BuildProject` reports each as `build.module.other-program`
(INFO). DOS targets only; files listed by name are untouched. Recorded as an ADR-003 addendum and in the user guide
and troubleshooting guide. Verified with TASM 3.2 / TLINK 3.01 in DOSBox 0.74-3 on an unmodified copy of
Mastermind: only `main.asm` is assembled, the build succeeds, one note points at `Extras.asm:213`. 182 application
tests green. `MessageBundlesTest` still fails on `debug.close.failed` / `debug.session.failed`, which come from the
uncommitted `DebugProject` work and are written as `new Diagnostic(...)`, a form the test does not scan.

### Assembly IDE comparison and implementation proposal — 2026-10-13

Reviewed the professor's Ensamblador IDE 0.1.0 and the current IDEARM working tree. The supplied and installed
reference archives match. Verified its build-before-run, paused DOSBox output, Turbo Debugger source view and
F7 stepping; launched IDEARM 2.0.0 and verified integrated entry stop, stepping, register changes and keyboard
input through program exit. The reactor packages successfully offline. Of 79 selected tests, 78 passed in the
sandbox; the remaining atomic-save test passed when rerun outside it. This was not a full release verification.

The [comparison and implementation plan](assembly-ide-parity-plan.md) records save-failure propagation,
normal Run overriding pause-on-exit, and console paste as initial fixes, followed by classroom compatibility,
debugger layout improvements and a measured Monaco editor evaluation. The initial planning pass changed no
product behavior; the implementation continuation below records subsequent changes. Existing local changes remain in place.

### Assembly IDE implementation continuation — 2026-10-14

Implemented save-failure propagation before Build/Run/Debug, preservation of the project's pause-on-exit
setting for normal Run, and keyboard-mode console paste. The focused application/presentation suite passed
57 tests, including all 15 WindowChrome tests; offline packaging passed across all ten modules. Desktop QA
of the packaged hello-input example verified F5 entry pause, continuation, pasted `Ana`, `Hello, Ana!`, and
exit code zero. QA also found duplicate debug exit messages, now assigned for a lifecycle fix.

Four Antigravity chats own bounded parallel tasks: rendered debugger layout/tests, 8086 conformance/fixes,
an isolated Monaco/WebView prototype, and terminal-event lifecycle handling. Codex owns integration and
verification. These tasks are in progress, not accepted merely because files or reports exist. Production
still uses RichTextFX. Full reactor verification remains required after integrating their final changes.

### P2-08 CLI Completeness & Target-Derived Defaults — 2026-10-05 (Antigravity)

- **`idearm new` Command Implementation (`idearm-cli`, `idearm-application`):**
  - Added `idearm new <folder> [--name <name>] [--target <profile>] [--cpu <cpu>] [--toolchain <toolchain>] [--toolchain-version <version>] [--debug <backend>] [--json]` to CLI composition root (`Main.java`).
  - Added `createInDirectory` capability to `CreateProject` use case, enabling headless project scaffolding directly into target folders or creating folder structures as specified.
  - Target-derived defaults: `CreateProject` resolves `TargetProfile` upfront and derives default toolchain (`target.isDos() ? "borland-tasm" : "nasm"`) and default CPU (`target.cpuBaseline()`) automatically when not explicitly provided by the caller.
- **Robust JSON Output via Jackson (`idearm-cli`):**
  - Replaced legacy string concatenation and simplistic character escaping in `Main.java` with Jackson `ObjectMapper` / `ObjectNode` / `ArrayNode`.
  - Guarantees strict RFC 8259 conformance across all CLI commands (`build`, `run`, `dist`, `clean`, `import`, `new`), properly escaping tabs, backslashes (Windows file paths), newlines, quotes, and control characters.
- **Unified Build Configuration Defaults:**
  - Aligned CLI `build` default configuration to `"debug"`, matching the IDE Workbench and CLI `run` defaults.
  - Added `--release` flag support to `build` (in addition to `--config <name>` and `--debug`), allowing straightforward release artifact builds.
- **Tests & Verification:**
  - Expanded `CreateProjectTest` with target-derived defaults (verifying `win-pe64-console` -> `nasm`/`x86-64`, `dos-exe-16` -> `borland-tasm`/`8086`) and direct directory creation.
  - Added tests in `MainCliTest` covering `idearm new` with defaults, target flags, custom names, explicit toolchains/CPUs, missing folder errors, collision detection, debug configuration defaults, and valid JSON structure parsed by Jackson.
  - 100% full reactor Maven test suite passing across all 10 modules (0 failures, 0 errors).

### P2-07 Tool Detection Off the UI Thread — 2026-10-04 (Antigravity)

- **Asynchronous Tool Detection & Background Warmup (`idearm-domain`, `idearm-infrastructure`):**
  - Added `refresh()` and `warmUp()` to `ToolRegistry` port in `idearm-domain`.
  - In `DefaultToolRegistry`: automated background warmup (`warmUp()`) on startup daemon thread via `DefaultToolRegistry.system()`, avoiding the 1.2+ second freeze when tool queries occur.
  - Separated `registeredTools` and `detectedTools` collections in `DefaultToolRegistry`.
  - Fallback logic: when a registered tool's executable is deleted or moved (`!Files.isRegularFile(...)`), the registry logs a warning diagnostic (`System.Logger`) and seamlessly falls back to the auto-detected tool for that role.
  - Thread-safe `refresh()` in `DefaultToolRegistry` resets detected caches, reloads registered configuration from `%APPDATA%\IDEARM\tools.toml`, and re-runs detection.
- **Incompatible Tool Filtering for 16-bit MASM (`ToolDetector`):**
  - Ignored PE `LINK.EXE` binaries (`WIN32_CONSOLE` or `WIN64`, e.g. from Visual Studio or Windows SDK) for the 16-bit DOS linker role, ensuring only real-mode / 16-bit DOS linkers (`DOS_REAL`, `DOS_DPMI`) are registered.
  - Ignored 64-bit PE (`WIN64`) and modern Visual Studio `ML.EXE` binaries (major version > 6) for the 16-bit MASM role, ensuring only genuine 16-bit MASM 6.x assemblers are detected.
- **Instant Dialog Openings & UI Polish (`idearm-app`):**
  - Upgraded `DoctorDialog`: loads table rows asynchronously off the JavaFX thread with an interactive scanning placeholder (`dialog.doctor.scanning`). The window opens in 0 ms.
  - Added a dedicated "Rescan" button (`#rescanTools`, `WorkbenchIcons.RESTART`) in `DoctorDialog` executing `toolRegistry.refresh()` asynchronously without freezing the UI.
  - Upgraded `ProjectPropertiesDialog`: `buildRunEnvironmentCombo` populates instantly with current project environment and fetches detected DOSBox dialects asynchronously off the UI thread.
  - Full bilingual i18n parity verified for new keys (`dialog.doctor.rescan`, `dialog.doctor.scanning`, `dialog.doctor.scanned`).
  - Unit tests added: `DoctorDialogTest` (instant open, rescan button, async rows), `ProjectPropertiesDialogTest`, `DefaultToolRegistryTest` (missing executable fallback, refresh reloading config), and `ToolDetectorTest` (ignoring PE linkers and modern ML.EXE).
  - 100% full reactor Maven test suite passing across all 10 modules (0 failures, 0 errors).

### P2-05 More DOS and BIOS Services in the Emulator — 2026-10-04 (Antigravity)

- **Expanded Emulator System Services (`idearm-emu8086`):**
  - **`INT 21h` Extended DOS API:** Implemented function `40h` (write to handles 1 stdout and 2 stderr; reports `emu.dos.unsupported` and returns CF=1, AX=6 for invalid/unsupported handles), `3Fh` (read from handle 0 stdin with echo and CRLF line feed handling), `2Ah` (get system date: CX=year, DH=month, DL=day, AL=weekday), and `2Ch` (get system time: CH=hour, CL=minute, DH=second, DL=centisecond).
  - **`INT 10h` Extended Video BIOS API:** Text cursor position tracked across all 8 video pages (`02h` set cursor position, `03h` get cursor position/shape, `0Eh` teletype tracking cursor row/col), `09h` & `0Ah` (write character repeat CX times without advancing cursor), and `13h` (write string modes 0–3 handling color attribute bytes and cursor update).
  - **`INT 1Ah` System Timer:** Implemented service `00h` returning clock ticks since midnight computed from `LocalTime` at ~18.2065 Hz (CX:DX ticks, AL midnight flag).
  - **`INT 16h` Scan Codes & Arrow Navigation:** Standardized input queue to `KeyStroke` records containing both BIOS scan code (`AH`) and ASCII code (`AL`). Handled Enter (`0x1C`), Escape (`0x01`), Backspace (`0x0E`), Tab (`0x0F`), standard ASCII keys, and arrow keys (Up `0x48`, Down `0x50`, Left `0x4B`, Right `0x4D`) via ANSI escapes (`\033[A`), Unicode arrows (`↑`, `↓`, `←`, `→`), and ASCII-to-scancode mapping.
  - Non-text services (file I/O handles > 2, graphics modes) cleanly emit `emu.dos.unsupported` / `emu.bios.unsupported` diagnostics.
- **Academic Knowledge Base Synchronization (`idearm-language`):**
  - Updated `bios-int10.json` marking `bios.int10.13h` as `AVAILABLE` for `emu8086` without caveats.
  - Verified `InterruptServicesTest` and `CorpusTranslationTest` passing.
- **Documentation & Verification:**
  - Updated User Guide §6.1 ([`docs/user-guide.md`](../user/user-guide.md)) documenting all supported DOS/BIOS interrupts, functions, and key scan codes.
  - 9 dedicated unit tests added in `DosInterruptHandlerTest` covering each new service; all 14 tests in `DosInterruptHandlerTest` and 81 tests in `idearm-emu8086` pass.
  - 100% full reactor Maven test suite passing across all 10 modules (0 failures, 0 errors).

### P2-04 Encoding Choices, DOS Accents and CP437 Linter — 2026-10-04 (Antigravity)

- **Interactive Encoding Management:**
  - Status bar encoding badge in `StatusBarView` is interactive (click and context menu) offering "Reopen with Encoding..." and "Save with Encoding..." options across common encodings (`UTF-8`, `Windows-1252`, `CP437`, `CP850`).
  - Added dedicated submenus in `WorkbenchMenuBar` (File → Reopen with Encoding / Save with Encoding) and integrated them into the Command Palette in `WorkbenchView`.
  - Added `reopenWithEncoding(Charset)` and `saveWithEncoding(Charset)` to `EditorDocumentViewModel` and `WorkbenchViewModel`.
  - Extended `TextDecoding` in `idearm-domain` with `CP437`, `CP850`, `COMMON_ENCODINGS`, explicit decode overloads, and standard `displayName(Charset)`.
- **Educational Non-ASCII DOS Linter Rule (`DosNonAsciiStringRule`):**
  - New educational rule in `idearm-language` detecting non-ASCII characters (`> 127`, such as `ñ`, `á`, `¿`) in string literals within DOS projects when the file is UTF-8 (which renders as mojibake `a├▒o` under DOSBox / 8086 font glyphs).
  - Emits educational diagnostic `lint.dos-non-ascii-string` advising saving with CP437 encoding or using OEM byte constants.
  - Automatically suppresses the warning when the file encoding is already CP437 or CP850.
  - Layer 3 architectural purity preserved: operates purely in memory with `Charset` and `Predicate<String>` without any file I/O.
- **Diagnostics & Troubleshooting:**
  - Added comprehensive troubleshooting entry in `docs/troubleshooting.md` §9 explaining DOS OEM code pages, UTF-8 byte sequences, and editor encoding remedies.
  - Verified 100% bilingual parity in `messages_en.properties` and `messages_es.properties` via `MessageBundlesTest`.
  - 100% full reactor Maven test suite passing across all 10 modules (0 failures, 0 errors).

### Academic Center Unified Filters, Architecture Bitness & Contextual Deep-Linking — 2026-10-04 (Antigravity)

- Unified filter architecture across all Academic Assistant entities (instructions, registers, syntax items, interrupt services) and transversal searches.
- Introduced `ArchitectureBitness` (`ALL`, `BITS_16`, `BITS_32`, `BITS_64`) domain model in `idearm-language`, categorizing instructions, registers (16-bit `AX`, 32-bit `EAX`, 64-bit `RAX`), and syntax items by architecture bitness.
- Extended `CpuBaselineRule` in `idearm-language` to detect 64-bit registers (`RAX`..`R15`, `R8D`..`R15D`, `R8W`..`R15W`, `R8B`..`R15B`, `RIP`) and emit warning diagnostic `lint.cpu-baseline-register64` when the target CPU baseline is below `x86-64`.
- Enhanced `QueryKnowledge` in `idearm-application` with multi-category transversal search supporting bitness and dialect filtering.
- Added reactive properties to `KnowledgeViewModel` (`selectedBitnessProperty()`, `selectedRegisterGroupProperty()`, `selectedSyntaxClassProperty()`) with multi-predicate filtering and entity deep-linking.
- Upgraded `AcademicCenterView` with smart filter retention, target bitness combo, and entity selection methods (`selectEntity`, `selectMnemonic`, `selectRegister`, `selectSyntaxItem`).
- Integrated editor context menu and `Shift+F1` shortcut in `RichTextFxEditorComponent` for instant lookup; added problems table context menu in `BottomPanelView` for direct navigation from diagnostics to the Academic Center.
- Synchronized `WorkbenchView` and `WorkbenchViewModel` to auto-detect active project architecture bitness (`TargetProfileCatalog`) and apply it when opening the Academic Center.
- Full bilingual i18n parity verified in `MessageBundlesTest`; 100% full reactor Maven test suite passing across all 10 modules (0 failures, 0 errors).
- See [ADR-016](../adr/ADR-016-academic-center-architecture-and-contextual-filters.md).

### Native Windows window management — 2026-10-02 (Codex)

- Replaced manual move/resize on supported Windows runtimes with JavaFX 25's native extended frame and
  `HeaderBar`. Windows owns title dragging, snapping, maximize hover layouts, system menus and resize borders.
  Other platforms keep the prior implementation. Maven/tests/packaged launchers enable the JavaFX preview API.
- Kept themed window controls, full-screen behavior, normal-size persistence and unsaved-close cancellation.
  Mouse activation has one owner, preventing duplicate maximize or close actions.
- Minimum size is 500 × 360 logical pixels, with compact menus, command-search icon and reversible automatic
  sidebar/bottom-panel collapse. Status gives priority to caret and encoding in narrow windows.
- Added Windows-native protocol tests for caption/maximize/client hit testing, eight resize directions,
  frame flags, full screen, minimize, native close cancellation and persistence. `IDEARM_WINDOW_SMOKE`
  captures dark EN/light ES at four sizes and checks panel/menu restoration without desktop input injection.
- Verified: full offline Maven reactor, 932 tests (930 passed, 2 skipped); 34 final window/localization tests;
  compact-window scene checks and portable executable startup. Portable ZIP and checksum are in `dist/release`.
- See [ADR-015](../adr/ADR-015-native-windows-window-management.md) and the
  [verification record](window-management-review.md) for results and remaining manual platform checks.

### Release 2.0.0 preparation — 2026-09-27 (Claude)

- **Why 2.0.0.** New DOS projects default to the built-in emulator instead of the `external` debugger (ADR-010),
  and the editor, the Problems panel and the assistant changed in depth. `idearm.toml` is unchanged: a 1.0 project
  keeps the backend it saved. The MSI keeps the same upgrade UUID, so 2.0 replaces 1.0 in place. Notes:
  [`docs/release-notes/v2.0.0.md`](../release-notes/v2.0.0.md).
- **English repository, as the rules require.** `docs/academic-assistant/` and `docs/prompts/` were written in
  Spanish; both were translated and their files renamed (`expansion-plan.md`, `annex-a…g`, `implementation-progress.md`,
  `usability-script-12-cases.md`, `academic-assistant-prompt*.md`). `coverage.md` is generated: `CoverageReportGenerator`
  now writes English, `TreatmentLevel` is `COMPLETE/MINIMAL/OUTLINE/EXCLUDED`, and the percentages use
  `Locale.ROOT` (they read `86,6%` on a Spanish Windows).
- **The English UI showed Spanish.** About 300 corpus texts sit in fields with no language pair (register use and
  write semantics, flag meanings, service inputs/outputs, operand notes, pitfalls, caveats). A gettext-style table,
  `knowledge/text/translations.json`, now gives both languages keyed by the original text, `Corpus.localize` picks
  one, and `AcademicCenterView`, `HoverView`, `QueryHover`, `QueryKnowledge` and the register search use it.
  `CorpusTranslationTest` fails when a new prose text has no entry. ADR-013 addendum. The view's hardcoded
  "Aviso emu8086" and "Compatible" became message keys.
- **Left as is:** code examples in the corpus keep their authors' comments (some in Spanish); `QueryExplain` and
  `QueryHover` still build bilingual text in the application layer (ADR-006 debt, already listed below).
- Verified: `mvn clean verify` green before the changes (924 tests, 2 skipped) and after them, plus
  `mvn install -Plocal-tools` with the real tools.

### Downloaded PNG icon assets — 2026-09-26 (Codex)

- Replaced custom Java path/glyph icons with 61 transparent Lucide 1.48.0 PNGs covering 64 semantic identifiers,
  including eleven instruction categories, six register groups, explorer/actions, editor gutter and consoles.
- Preserved the existing IDEARM brand PNG and switched `BrandLogo` to `ImageView`. All icon resources are local;
  `RasterIcon` tints their alpha masks through CSS so theme and control-state colors remain consistent.
- Added pinned download/export metadata, original ISC/Feather MIT notices and a maintenance script. No Maven
  or runtime dependency changes. See the raster addendum in ADR-012 and `docs/branding.md`.
- Added asset completeness, live color and brand reuse regressions, plus 16/28 px icon galleries and gutter
  state captures to the four-theme/language design smoke.
- Validation: `mvn -o test` passed with **832 tests, 0 failures/errors, 2 skipped**. Design smoke printed
  **PASS**, producing 86 PNGs in `scratch/raster-icons/smoke`. Reviewed both icon galleries, academic lists,
  narrow cards, debugger, terminal, gutter markers and About/header branding in dark/light and EN/ES.

### Visual polish of the Academic Center and workbench — 2026-09-26 (Codex)

- Added eleven instruction-category and six register-group line icons in `WorkbenchIcons`, reused by academic
  lists, category filters and badges; replaced navigation symbols and explorer glyphs with the same 16 px set.
- Separated detail titles, wrapping badges and muted summaries. Academic rows keep identifiers and metadata
  readable while descriptions elide with tooltips. Localized operand class badges in both message bundles.
- Unified dialog/picker spacing, card borders, icon alignment and explicit keyboard focus/hover states through
  `workbench.css`; explorer folder colors now use a theme token. Existing branding and workbench geometry remain.
- Expanded design smoke to all four theme/language combinations, all academic layers, search, narrow register
  cards and the real About dialog. No business logic, corpus, view model or dependency changes.
- Validation: offline `mvn -o test` passed, **829 tests, 0 failures/errors, 2 skipped**, including presentation
  architecture and bundle consistency. Design smoke printed **PASS** and produced 78 PNGs in
  `scratch/visual-polish-smoke`; reviewed both themes/languages, narrow filters, list ellipses, family focus,
  dialog spacing and the existing 25/48 px brand marks. Desktop DPI/platform differences remain release checks.

### Academic Assistant Expansion (Phases AA-P0 to AA-P7) — 2026-09-26

- **Comprehensive Knowledge Corpus (ADR-013, ADR-014):**
  - Expanded instruction catalog from 100 to 298 instructions across 18 distinct families (`F-01` through `F-18`) with zero "etc." omissions. Documented in [`docs/academic-assistant/coverage.md`](../academic-assistant/coverage.md).
  - High-performance, pure JDK JSON reader (`Json.java`, `CorpusLoader.java` in `idearm-language`) ensuring strict adherence to ADR-007 (zero external dependencies in Layer 3). Measured in-memory corpus access latency is ~0.001 ms (< 50 ms budget) and lookup latency is ~0.47 µs.
  - Dedicated knowledge schemas: `services.json` (DOS/BIOS interrupts with detailed INT 21h 09h/0Ah buffer specifications and emulator caveats), `registers.json` (register hierarchy and subregister slicing views), `concepts.json` (comparative pairs `MOV`/`LEA`, `CMP`/`TEST`, `MUL`/`IMUL`, `DIV`/`IDIV`; calling conventions; stack frames; segmentation myth refutation; binary fundamentals; OS environments Win32/Linux psABI and explicit Irvine32 third-party marking), `paths.json` (9 guided learning paths `R-1` to `R-9`), and `syntax.json` (MASM, TASM, NASM, emu8086 dialect directives and syntax).
- **Position-Aware Contextual Intelligence & Analysis:**
  - `OperandParser` parses complex addressing modes and operand structures across 16-bit, 32-bit, and 64-bit syntaxes.
  - `AddressingModeRule` detects and warns on invalid real-mode 16-bit combinations (e.g. `[bx+bp]`, `[ax]`).
  - `QueryExplain` deconstructs instructions into effective address calculations and clarifies conceptual notations (`DS:DX` vs label definitions).
  - `QueryHover` prioritizes user symbols/macros over mnemonic documentation while attaching secondary cards.
- **Independent Semantic Oracle & Usability Validation:**
  - Independent oracle semantics tested against Intel SDM 093 without runtime emulator dependencies (flags CF/OF, INC/DEC CF preservation, shift flag behaviors).
  - Accessible theme-independent educational ASCII diagrams (`PedagogicalDiagrams.java`).
  - Usability guide with all 12 acceptance scenarios fully documented with automated test coverage in [`docs/academic-assistant/usability-script-12-cases.md`](../academic-assistant/usability-script-12-cases.md).
- **Verification:** All 48 backlog packages across `AA-P0` through `AA-P7` implemented and verified with 100% pass rate.

### Consistent workbench visual system — 2026-09-24 (Codex)

- Applied a VS Code-inspired neutral dark/light palette, consistent controls and focus states, compact tabs,
  activity indicators, syntax colors, table density and shared dialog headings/footers. Preserved prior work
  in the working tree and existing application operations.
- Added an actionable, scrollable welcome screen and guided empty tool panels. Debugger controls and flags
  adapt to available space, with a taller panel and horizontal scrolling for narrow windows.
- `WorkbenchTheme` shares the current theme with dialogs, alerts, menus and editor popups; an open dictionary
  follows theme changes. New visible copy is localized in both English and Spanish. See
  [ADR-012](../adr/ADR-012-workbench-visual-system.md).
- Validation: full offline `mvn verify` passed, **673 tests, 0 failures/errors, 2 skipped**. A targeted
  `CompletionPopupTest` run passed after the final popup theme adjustment. Final packaging compiled successfully.
  Inspected the design gallery (28 captures, no CSS/runtime errors), including 800 × 600 layouts and live
  dictionary theming; artifacts are under ignored `scratch/vscode-refresh/`. Updated README screenshots.

### GitHub documentation refresh — 2026-09-22 (Codex)

- Rebuilt the README around installation, first use, real dark/light workbench screenshots, capabilities,
  target-specific requirements, CLI examples, documentation, development and support. Kept English artifacts
  and the distinction between DOSBox isolation and native execution permissions.
- Added `CONTRIBUTING.md`, bug/feature issue forms and a pull request template. Added copies of the existing
  sample-project screenshots in `docs/images/`; original captures remain in ignored scratch space.
- GitHub's releases API returned no published releases during this session. Source installation remains the
  primary path; release download instructions are conditional. Packaging instructions follow the current script.
- Validation: 38 local links/anchors passed; both issue forms and their chooser configuration parsed as YAML;
  screenshots matched their original captures; the rendered README loaded all eight images. Documentation-only
  changes did not require running the Java test suite.

### The editor marks a mistyped mnemonic while you type — 2026-09-23 (Claude)

- **The defect.** A student typing `MUV AX, 1` got no feedback until a build. The pipeline could not have told
  them either: `AssemblyLexer` typed a word as `INSTRUCTION` only from a private hardcoded set, `AssemblyParser`
  built a node only when the first token was already `INSTRUCTION`, so the line was **dropped without a trace**,
  and every rule iterates `ast.instructions()`. `LintSource`, written for exactly this, had no caller.
- **Done: P2-06** of [`docs/action-plan.md`](action-plan.md), recorded in
  [ADR-011](../adr/ADR-011-live-source-validation.md). The word is underlined with a red wavy line about 400 ms
  after typing stops, and hovering it reads *No instruction is called MUV. Did you mean MOV?* The educational
  warnings that used to wait for a build now appear while typing too, in a Problems group of their own that never
  erases what the assembler reported.
- **Beyond the item:** a new `UnknownInstructionRule` (the item only asked for the existing rules), the parser now
  records what it used to drop (`UnknownStatementNode`, `MacroNode`), `Location` gained a `length` so a diagnostic
  can say how wide it is, and `AssemblyLexer` and `AssemblySyntaxHighlighter` both key on
  `InstructionCatalog.knownMnemonics()` — there were **three divergent mnemonic lists**, and colouring from one
  while judging from another would have contradicted itself. `BSWAP`, `MOVZX`, `XADD`, `CPUID` and about 20 more
  are coloured as instructions for the first time. The catalog gained `RETF`, the generic `MOVS`/`CMPS`/`LODS`/
  `STOS`/`SCAS` forms and the `REP` prefix family; `SAL` and `RETN` became variants of `SHL` and `RET`.
- **Evidence.** Verified in `richtextfx-0.11.7.jar` before designing on it (rule 6): `TextExt` exposes
  `-rtfx-underline-wave-radius` and `ParagraphText` builds the zig-zag `UnderlinePath` itself, so the squiggle is
  a CSS class and needs no custom node. Measured on a generated 104 KB / 7 600-line program: one lint pass 25 ms
  best / 37 ms average **off** the JavaFX thread (P2-06 asks for under 100 ms), one paragraph of highlighting
  0.014 ms despite the instruction alternation growing from 85 names to 173 (ADR-005 budgets p95 11 ms).
- **The real risk is a false positive**, so the rule errs on the side of silence behind five guards: the catalog,
  the shape of the word, the macros and symbols of the file, the project symbol index, and the families the
  catalog does not describe. Severity is `ERROR`, which is what paints the mark **red** as asked: once the guards
  clear, no assembler will accept the word. The educational rules keep `WARNING` and their amber underline, so the
  two kinds of mark mean different things. The guards, not the severity, are what keeps this honest.
- **Verified.** Full offline `mvn verify` green, 21 new tests. Contrary to expectation, **no existing lexer or
  parser test needed changing** despite the classification of 27 words moving.
- **Debt this grew:** the catalog still has no x87, SETcc or CMOVcc entries, and the rule skips those families
  wholesale to avoid warning about correct code. Registers and directives are still duplicated across
  `AssemblyLexer`, `QueryCompletion` and `AssemblySyntaxHighlighter`; only the mnemonics were unified.

### The debugger works with the debugger the IDE actually ships — 2026-09-23 (Claude)

- **The defect.** Every `DebugSession` method beyond `exit`/`state`/`stop` was a default that does nothing, and
  `DosBoxDebugSession` implemented only those three. Since `external` (Turbo Debugger or CodeView in a DOSBox
  window) was the default backend for new and imported DOS projects, pressing F5 and then F10 did nothing at all
  and the register table showed zeros, while the buttons looked enabled. The built-in emulator did all of it
  correctly but was reachable only by hand-editing `idearm.toml`.
- **Done: D1, P2-02, P2-03 and P2-09** of [`docs/action-plan.md`](action-plan.md), recorded in
  [ADR-010](../adr/ADR-010-debugger-capabilities-and-default-backend.md).
  `DebugCapability` + `DebugSession.capabilities()`: the emulator and GDB declare what they do, DOSBox declares
  nothing, and every control in the panel, menus, toolbar and palette is bound to a capability; a launch-only
  session replaces the panels with an explanation instead of dead buttons. The **built-in 8086 emulator is now
  the default** for DOS projects, and the debugger is chosen in New Project and Project Properties.
- **Pause (F6)** for the endless loop a student writes by accident, plus `setBreakpoints` on a live session, the
  execution line **highlighted in the editor** (there was only an 18 px `▶`), a navigable call stack, a
  breakpoint checkbox that actually persists (it only ticked before), hollow margin rings for disabled
  breakpoints, every stepping command in the palette and the toolbar, and `status.task.busy` instead of silence.
- **Also delivered what §14/FR-32 promised and never had:** a `Disassembler8086` (text-only decoder, separate
  from `ModRmDecoder`, which needs live registers) with a **DISASSEMBLY** panel, and a **binary column** in the
  register table, grouped in nibbles, hidden for 64-bit sessions.
- **Evidence.** Spike **S9** (`spikes/REPORT.md`): `-exec-interrupt` gets *no reply at all* from GDB until
  `mi-async` is on; with it the program stops in 12–17 ms, but on Windows the stop lands on an injected thread in
  `ntdll!DbgBreakPoint` with no source line, so the session selects the program's own thread before reporting.
  The disassembler is checked against the machine-code column of the real TASM 4.1 listing in
  `fixtures/listings`, comparing mnemonic and length. A new `EmulatorDebugIntegrationTest` walks the whole
  default path with no external tool: stop on the first line, read the bytes, step, hit a breakpoint, exit 0.
- **Verified.** Full offline `mvn test` green; the JavaFX startup smoke prints `SMOKE OK` and the visual smoke
  passes its editor and snapshot steps (its hover step still needs window focus, as noted on 2026-09-22).
  **Still needs a person:** clicking through F5/F6/F10 in the running IDE, the highlighted line, the Disassembly
  tab and the two new Debugger dropdowns.
- **Debt this grew:** `DebugProject` still selects the backend by comparing ids and `toolchainId.contains(...)`,
  against rule 4; this change added a branch there. P3-01 should come soon.

### Phase 1 of the action plan implemented — 2026-09-22 (Claude)

- Done: P1-01 … P1-07 of [`docs/action-plan.md`](action-plan.md), plus two items the user added: **P1-09**
  DOSBox 0.74-3 first for Build, Run and Debug (then DOSBox-X, then Staging) with builds that never show a window,
  and **P1-10** Windows and Linux support. D3 decided: Windows-1252 for sources that are not UTF-8.
- Highlights: automatic ASCII staging folder (user names with spaces or accents), `TextDecoding` + atomic save +
  encoding badge, keyboard input and a program console for the built-in emulator (`examples/hello-input`),
  emulator faults that pause on the line (`emu.*`), `config -securemode` in every DOSBox session, validated
  `[run] cycles/memsize/args`, MI c-string quoting, Restart Debug, project-name validation, linter and hover
  fixes, `scripts/idearm.sh`, `.github/workflows/ci.yml` (Windows + Linux).
- Evidence: spike S7 (`spikes/REPORT.md`, ADR-002 Amendment 1). On Windows the suite is green and the real-tool
  tests pass (`requires-dosbox` with DOSBox 0.74-3); the Linux CI job reproduced in Docker (Ubuntu 24.04) is green
  with the real NASM, ld, GDB and DOSBox 0.74-3, and found three bugs, fixed with tests (case-only duplicate
  names in the explorer, two Windows-only test assumptions, a GDB program reading the keyboard hung the session).
- The end-to-end check with a user folder named `José Pérez` found one more: the 8.3 staging folder was taken
  for a link (`path.link.disallowed`) when the build was published. Link checks now compare
  `toRealPath(NOFOLLOW_LINKS)` with `toRealPath()` (`SafePaths`, `TomlProjectRepository`; `SafePathsTest`). With it,
  TASM builds in DOSBox 0.74-3 without a window and the program runs, exit code 0.
- Desktop smoke: with that user folder the IDE opens a Windows-1252 file with accents (`windows-1252 · CRLF`,
  bytes unchanged) and the editor, recent-history and window-control checks pass; the tooltip check needs the
  window to have focus, so it fails while someone uses another window (it passes under Xvfb). Run the smoke with
  `IDEARM_USER_DATA_DIR` pointing to a scratch folder, or it adds entries to the user's real recent history.
- Not done (needs the user's approval): version `1.0.0`, git init/publish and the `v1.0.0` tag. Still open: window
  controls on a real Linux desktop, a packaged Linux build, macOS.

### Build fix and robustness pass — 2026-09-27 (Claude)

- **NetBeans Run failed with `cannot find symbol HoverKind.DIRECTIVE`.** The source was right: `javafx:run` builds
  only `idearm-app` and took `idearm-application` from a stale `~/.m2` jar. `idearm-app/nbactions.xml` now runs
  `build-with-dependencies` (install with also-make, tests skipped) before Run, Debug, Profile and jlink.
  `javafx:run` also grants native access to the infrastructure module (FFM), as the packaged app does.
- **Freezes and hangs fixed:** emulator output is sent in chunks and the Output panel coalesces writes and keeps
  the last 1 MB (a printing loop flooded the JavaFX thread); GDB breakpoints are applied off the JavaFX thread and a
  set changed while running is applied at the next stop; a failed GDB start, or GDB dying, ends the session and
  fails waiting commands; `close()` never blocks; Stop in the emulator no longer reports a false exit code 0; a
  stale Pause no longer stops the next run after one instruction.
- **Language:** one numeric-literal reader (`NumericLiteral`) for lexer, operand parser and hover (NASM `0b/0o/0h/0d`
  prefixes, `d/o/q` suffixes, unsigned 64-bit hover); `[esp+4]` is valid; `beach`/`fah` are labels, not numbers;
  16-bit addressing rules apply to 16-bit addresses on any CPU; addressing messages follow the UI language;
  `FREQUENCY EQU 1` resolves; `push -1` warns on 8086; "Pentium Pro/II" parse as P6; completion shows each register
  once and the real CPU of CPUID/CMOVcc/SYSCALL.
- **Editor and view models:** live lint keeps one pending pass per document and drops stale results; hover and
  completion read the current line instead of copying the whole document, and ignore words in comments/strings;
  the highlighter matches the lexer on strings and `.486/.586/.686`; the debugger view no longer runs `QueryHover`
  on every repaint (ArchUnit rule `viewsDoNotRunUseCases`); memory/watch refreshes read no JavaFX state off its
  thread; the corpus is warmed at startup (ADR-013) and its load errors are logged instead of swallowed.
- **Includes:** absolute includes (`\MASM\INCLUDE\DOS.INC`, `C:\...`) are left to the assembler; the 512-file cap
  is reported. A missing relative include is still an error, as before.
- **Known debt, not changed:** `CpuGeneration` duplicates `CpuLevel`; two classes named `CompatibilityResolver`;
  `KnowledgeEntityKind` and `language.knowledge.CompatibilityResolver` hold user-facing text (ADR-006); Pause does
  not interrupt an emulator program waiting for a key; MASM in DOS mode passes `/I` folders inline (126-character
  limit; TASM uses a response file); includes found only through the tool's own `INCLUDE` folders are reported as
  missing; sessions and `DebugProject` both emit `Exited`; the new default `[debug] backend = "emu8086"`.

### Full review and action plan — 2026-09-21 (Claude)

- Reviewed every module; `mvn test` green (410 tests, 0 failures, 1 skipped). No code was changed.
- Release blockers found (details, files and done criteria in [`docs/action-plan.md`](action-plan.md)):
  the IDE does not start when `%LOCALAPPDATA%` has a space or an accent; sources that are not UTF-8 cannot be
  opened; the built-in emulator never receives keyboard input (the user guide says it does), runs away on a
  division by zero and mishandles `CBW`/`AAM`; a DOS program can escape DOSBox through `MOUNT`, and `[run]
  cycles/args` are not validated.
- Also planned: INCLUDE dependencies, debugger choice in the UI, Pause and debugger capabilities, encoding
  choices, more emulator services, lint while typing, and architecture work (provider-driven debugger selection,
  application-layer file access, shared helpers, dead code).

### DOSBox dialect selection, drag-to-top maximize, debug dialect fix — 2026-09-18 (Claude)

- **Choose the DOSBox dialect per project.** Project → Properties now shows a dropdown (Auto / DOSBox-X /
  DOSBox Staging / DOSBox 0.74) listing the dialects installed on this machine, saved to `[run] environment` in
  `idearm.toml`. `"dosbox"` still means auto-pick, so every existing project is unchanged. Run, Build and Debug
  try the chosen dialect first and fall back to auto when it is not installed. A value that is not a DOSBox id is
  ignored (guarded), so a hand-edited `environment` cannot resolve an unrelated tool as the emulator.
- **Detection fix (was blocking the above):** classic 0.74 and Staging both ship as `dosbox.exe`, so
  `ToolDetector` never gave 0.74 its own registry key and could mislabel Staging. Each dialect now keeps a
  distinct id (`dosbox-0.74`, `dosbox-staging`, `dosbox-x`); a bare `dosbox.exe` is told apart by its install
  folder name (a folder containing "staging" is Staging, otherwise 0.74). Tool Doctor shows the specific dialect.
- **Window chrome:** dragging the title bar to the top edge of the screen maximizes the window, as native windows
  do (`WindowChrome`); dragging a maximized window back down still restores it.
- **Debug** now launches in the dialect the project selected — the DOS debug path previously ignored
  `[run] environment` and used its own hard-coded DOSBox order.
- Verified: full offline `mvn test` green. New tests in `ToolDetectorTest` (classic self-key, Staging-by-folder),
  `RunProjectTest` (honours/falls back/guards a corrupt value), `Microsoft16ToolchainProviderTest` and a new
  `BorlandToolchainProviderTest` (honours/fallback/still validates the executable). Drag-to-top maximize added to
  the `IDEARM_DRAG_SMOKE` Robot smoke. The interactive combo and the drag were not run in a live GUI this session.

### Header drag correction — 2026-09-17 (Codex)

- Capture title gestures before toolbar skins consume mouse events. Holding the primary button on empty
  header space moves the window; actual buttons and menus retain their own interactions.
- Track the gesture from its initial press and stop on release. The toolbar spacer is explicitly pickable.
- Verified compilation and native-pointer hold/move/release through `IDEARM_DRAG_SMOKE=1`; the window
  follows the pointer and remains stationary after release.

### Recent history, window chrome and branding — 2026-09-17 (Codex)

- Added persistent Open Recent via File, Ctrl+R, toolbar and palette: searchable project/file filters,
  twenty entries per category, reopen without duplicate tabs, remove/clear and safe missing-path handling.
- Added vector buttons and delayed bilingual hover descriptions, accessible names and focus states.
- Integrated minimize/maximize/restore/close controls, title dragging, edge resizing, Alt+Space,
  and unsaved-file protection for all close entry points.
- Designed an original Assembly monogram and integrated SVG/PNG/ICO assets into the header, JavaFX window
  icons and native packaging configuration. No dependencies were downloaded or installed.
- Verified offline `mvn clean test`: **394 tests, 0 failures/errors, 1 skipped**. Real JavaFX smoke passed
  editor shortcuts, recent navigation, window controls, delayed hover and close cancellation. Dark/light EN/ES
  captures are in `scratch/workbench-review/`.
- Handoff: [workbench guide](../user/workbench-shortcuts.md), [branding](../dev/branding.md),
  [ADR-009](../adr/ADR-009-workbench-history-and-window-chrome.md).

### Visual and keyboard update — 2026-09-16 (Codex)

- Implemented a VS Code-inspired dark/light workbench: compact header, activity bar, flat editor tabs,
  breadcrumbs, resizable sidebar and bottom panel, blue status bar, and coordinated Assembly colors.
- Added focus-scoped editor shortcuts, including cut/copy line with no selection, line move/duplicate,
  comment, indent, find/replace, go to line, and word wrap. Menus and palette share command metadata.
- Added sidebar/panel toggles, tab navigation, safe dirty-tab closing, Open File, Save As, and Save All chords.
- Verified all modules with offline Maven tests: 302 tests, 0 failures/errors, 1 skipped. Real JavaFX
  key-event smoke checks and dark/light EN/ES snapshots passed.
- Details, supported bindings, and handoff notes: [Workbench shortcuts](../user/workbench-shortcuts.md).

| Phase | Goal | Release | Status |
|---|---|---|---|
| F0 | Foundations and risk spikes | — | **Complete** (2026-09-14) |
| F1 | Headless core by layers: project model, TASM toolchain, diagnostics, CLI, ArchUnit layer tests | — | **Complete** (2026-09-15) |
| F2 | Run (isolated staging), Clean and dist/ in the core | — | **Complete** (2026-09-15) |
| F3 | JavaFX workbench (MVVM), editor highlighting, EN/ES infrastructure | — | **Complete** (2026-09-15) |
| F4 | UI integration, New Project wizard, properties, installer | **v0.1 (MVP)** | **Complete** (2026-09-15) |
| F5 | MASM 6.11, project import, multi-module, incremental builds | v0.2 | **Complete** (2026-09-15) |
| F5b | Hardening pass: architecture review, run isolation, reproducible builds, localized presentation | v0.2 | **Complete** (2026-09-15) |
| F6 | Intelligent Assembly editor | v0.3 | **Complete** (2026-09-15) |
| F7 | Integrated Debugger & Real-Mode Execution (TD/CodeView) + Breakpoints & Visual Panels | v0.4 | **Complete** (2026-09-15) |
| F8 | 8086 emulation engine & in-process debugger core (`idearm-emu8086`) | v0.5 | **Complete** (2026-09-15) |
| F9 | Integrated in-process debugger polish & cycle analytics | v0.5 | **Complete** (2026-09-16) |
| F10 | Educational assistant, terminal, polish | v0.6 | **Complete** (2026-09-16) |
| F11 | First 32/64-bit target: NASM + GNU ld, PE32/PE64 (ELF64 on Linux) | v0.7 | **Complete** (2026-09-16) |
| F12 | GDB/MI visual debugger backend, native packaging | v0.8 | **Complete** (2026-09-17) |
| F13 | Source-level debugging, call stack, watches, memory, release workflow | v0.9 | **Complete** (2026-09-17) |
| RC | User documentation, localized problems, full quality review | v1.0 RC | **Complete** (2026-09-17) |
| AP1 | Action plan Phase 1: release blockers, DOSBox 0.74-3 by default, Windows + Linux | v1.0 | **Complete** (2026-09-22) except the release steps |
| AA | Academic Assistant expansion (AA-P0 to AA-P7, 48 backlog packages, 298 instructions) | v1.0 | **Complete** (2026-09-26) |
| Next | Action plan Phases 2–4, external plugins, managed downloads, LSP/DAP, macOS | Future | — |

### Phase 0 checklist
- [x] **S1** Multi-module build on JDK 25 + JavaFX 25, smoke run with EN→ES switch, jlink image, AtlantaFX.
- [x] **S2** TASM/TLINK headless in DOSBox-X, 0.74-3 and Staging; Java `DosBoxBuildSpike` prototype.
- [x] **S2b** Response files for TASM, TLINK and LINK 5.31.
- [x] **S3** Real diagnostics, listings and maps exported to `fixtures/`.
- [x] **S4** Paths with spaces/non-ASCII characters and long file names.
- [x] **S5** Editor benchmark: RichTextFX 0.11.7 and JavaFX incubator `CodeArea`.
- [x] **S6** Process stop and Job Object against orphan processes.
- [x] **R11** Large real source (`loadmap.asm`) with TASM 3.2/4.1 and ML 6.11.
- [x] `spikes/REPORT.md`, ADR-002 and ADR-005 accepted, `[verify F0]` markers resolved in the technical plan.

### Phase 1 checklist
- [x] Multi-module Maven setup with JPMS: `idearm-domain` (L3), `idearm-application` (L2), `idearm-infrastructure` (L4), `idearm-toolchain-dos` (L4), `idearm-cli` (L1), and `idearm-app` (L1).
- [x] Enforcer JavaFX ban enforced and verified on all non-Presentation modules (`mvn enforcer:enforce`).
- [x] ArchUnit layer tests (`ArchitectureTest`) guaranteeing ADR-007 N-layer rules and dependency inversion.
- [x] Domain layer (`idearm-domain`): records (`Project`, `TargetProfile`, `ToolchainSelection`, `BuildPlan`), `FileNameRules` (8.3 strict/flexible), `CompatibilityResolver`, `BuildPlanner`, `TargetProfileCatalog`, and ports (`ProjectRepository`, `ToolRegistry`, `ToolchainProvider`, `AssemblerAdapter`, `LinkerAdapter`, `ToolRunner`, `DiagnosticParser`). 15/15 unit tests passing.
- [x] Toolchain DOS (`idearm-toolchain-dos`): Borland provider (TASM 4.1/3.2, TLINK 7.1/3.01), parsers (`TasmDiagnosticParser`, `TlinkDiagnosticParser`) verified against real fixtures in `fixtures/diagnostics/`, `PathMapper`, response file generator. 11/11 tests passing.
- [x] Infrastructure (`idearm-infrastructure`): `ProcessService` with Win32 Job Object (FFM), `DosBoxToolRunner` with ADR-002 rules (headless, `-fastlaunch`, `-exit`, ASCII mounts), `BinaryScanner` (MZ/PE/NE header inspector), `ToolDetector` (companion validation: RTM.EXE, DPMI16BI.OVL), `DefaultToolRegistry`, `TomlProjectRepository`, `FileBuildWorkspace`. 10/10 tests passing.
- [x] Application layer (`idearm-application`): `BuildProject` and `CleanProject` use cases with progress event stream, cancellation support, and fake-port unit tests (4/4 tests passing).
- [x] Presentation CLI (`idearm-cli`): `idearm build|clean|doctor <dir> [--json]`, service discovery via `ServiceLoader`, integration test on TASM/TLINK/DOSBox-X (8/8 tests passing).
- [x] 100% full reactor test suite passing (`mvn clean test` across all 7 modules).

### Phase 2 checklist
- [x] Domain layer (`idearm-domain`): `ExecutionEnvironmentProvider`, `ExecutionSession`, `LaunchSpec`, `ExitInfo`, `IsolationLevel`, `EnvCapability`, `SessionState` (`io.github.dinamo541.idearm.domain.execution`), `DistResult`, and `DistPackager` (`io.github.dinamo541.idearm.domain.dist`).
- [x] Application layer (`idearm-application`): `RunProject` (build coordination, staging, session monitoring, errorlevel retrieval, cancellation) and `PackageProject` (release target build, resource gathering, standalone bundle generation). `RunProjectTest` and `PackageProjectTest` passing (8/8 tests).
- [x] Infrastructure DOS Toolchain (`idearm-toolchain-dos`): `DosBoxExecutionEnvironmentProvider` (windowed run session, sandbox configuration, exit sentinel batch ladder), `DosBoxExecutionSession` (process tree kill, sentinel parsing), and `DosDistPackager` (portable `RUN.BAT`, `DOSBOX.CONF`, `README.TXT`). `DosDistPackagerTest` passing (14/14 tests).
- [x] Presentation CLI (`idearm-cli`): `idearm run <dir> [--keep-open]` and `idearm dist <dir> [--zip]`. `FilesystemIsolationTest` verifying host source immutability, `DistIntegrationTest` verifying standalone bundle portability.
- [x] Full reactor build passing across all 7 modules (59 tests passing, 0 failures, 0 errors).

### Phase 3 checklist
- [x] AtlantaFX theme integration: PrimerDark default, PrimerLight runtime toggle.
- [x] AssemblySyntaxHighlighter with regex token classification for instructions, registers, directives, labels, comments, numbers, strings.
- [x] RichTextFX 0.11.7 integration behind `EditorComponent` interface (ADR-005) with per-paragraph styling computation and line numbering.
- [x] MVVM ViewModels: `WorkbenchViewModel`, `ProjectExplorerViewModel`, `EditorAreaViewModel`, `EditorDocumentViewModel`, `BottomPanelViewModel`, `StatusBarViewModel`.
- [x] Workbench visual views: `WorkbenchView`, `WorkbenchMenuBar`, `WorkbenchToolBar`, `ProjectExplorerView`, `EditorAreaView`, `BottomPanelView`, `StatusBarView`.
- [x] Dynamic English and Spanish localization (i18n) with 100% key parity across `messages_en.properties` and `messages_es.properties`.
- [x] Problems panel integration with double-click navigation to file and line in editor.
- [x] Unit tests for highlighters and ViewModels (15/15 tests passing in `idearm-app`).

### Phase 4 checklist (v0.1 MVP Release)
- [x] Application layer (`idearm-application`): `CreateProject` use case with directory scaffolding, starter `MAIN.ASM`, standard `.gitignore`, and `idearm.toml` persistence (11/11 tests passing).
- [x] New Project Wizard (`NewProjectDialog`): graphical modal wizard for project name, directory selection, target profile (`dos-exe-16`), CPU (`8086`), and toolchain selection.
- [x] Clean & Build action: chained clean and build execution via menu, toolbar, and palette.
- [x] Tool Doctor (`DoctorDialog`): visual inspect table of detected host tools (DOSBox, TASM, TLINK, MASM, LINK) with versions, paths, and host kind.
- [x] Project Properties (`ProjectPropertiesDialog`): visual dialog displaying active project metadata, target profile, toolchain, run settings.
- [x] Command Palette (`CommandPaletteDialog`): VS Code-style `Ctrl+Shift+P` / `F1` fuzzy launcher for all workbench actions.
- [x] Bilingual parity for all new dialogs and actions in English and Spanish.
- [x] Full reactor clean test suite passing across all 7 modules (64 tests passing, 0 failures, 0 errors).
- [x] JavaFX automated smoke test (`$env:IDEARM_SMOKE="1"; mvn -f idearm-app/pom.xml javafx:run`) verified.
- Carried over to v0.2 / Packaging:
  - RichTextFX 0.11.7 automodule packaging: requires `--module-path` or jar patching rather than bare `jlink` image.
  - jpackage installer with WiX on Windows.
  - module name `dinamo541` terminal digit warning.

### Phase 5 checklist (v0.2 — MASM 6.11 + Multi-Module + Project Import)
- [x] Infrastructure DOS Toolchain (`idearm-toolchain-dos`):
  - `MasmAssemblerAdapter` (`ML.EXE` 6.11 native Win32 console, `/c /nologo /W2`, `/Fo<obj>`, `/Fl<lst>`, case-insensitive by default).
  - `MasmLinkerAdapter` (`LINK.EXE` 5.31 16-bit DOS in DOSBox, `/NOLOGO /ONERROR:NOEXE /BATCH`, response file with mandatory `;`).
  - `Microsoft16ToolchainProvider` (id `"microsoft-masm"`), registered in `module-info.java` and SPI services.
  - `MasmDiagnosticParser` and `MasmLinkerDiagnosticParser` (parses single and multi-module linker errors e.g. L2025 duplicate symbol).
  - `PathMapper` enhanced with `driveS` reverse mapping back to absolute project files.
- [x] Domain multi-module builds (`idearm-domain`):
  - `BuildPlanner` iterates over `sources.entry()` and `sources.modules()`, emits an `AssembleRequest` per file, and combines all `.OBJ` files into a single `LinkRequest`.
- [x] Workspace & Staging (`idearm-infrastructure` & `idearm-toolchain-dos`):
  - `FileBuildWorkspace` validates all entry and module paths.
  - `BuildWorkspace.GENERATED_MARKER` constants defined on port.
  - `HybridToolRunner` orchestrates Win32 host execution (`ML.EXE`) with DOSBox execution (`LINK.EXE`), staging intermediate `.OBJ` files safely in ASCII directories.
- [x] Application layer (`idearm-application`):
  - `ImportProject` use case discovers entry point and modules, detects TASM vs MASM directives, places `.idearm-generated` marker in existing `build`/`dist` directories, generates `idearm.toml` and `.gitignore` (7/7 tests passing).
- [x] Presentation layer (`idearm-cli` & `idearm-app`):
  - CLI: `idearm import <dir> [--toolchain <id>]`.
  - GUI: "Import Project..." menu item, command palette action, and `"microsoft-masm"` toolchain option in `NewProjectDialog`.
  - Bilingual UI parity (EN/ES) verified with `MessageBundlesTest`.
- [x] Real-world verification:
  - `Mastermind` imported and built with `microsoft-masm` 6.11; hybrid compilation verified; duplicate symbol diagnostic L2025 verified; single-module standalone build succeeded; `idearm dist` packaged into standalone bundle.
  - `Turtoria` imported with `borland-tasm` 4.1; built in DOSBox-X; packaged with `idearm dist` into standalone bundle.
- [x] Full reactor build passing across all 7 modules (114 tests passing, 0 failures, 0 errors, 0 ArchUnit violations).

### Phase 5b checklist (hardening pass over the code written so far)

Review of everything built in F1-F5, fixing what was wrong and finishing what was half-built. 147 tests passing.

**Correctness**
- [x] **Project lock is re-entrant for its owning thread** (`FileBuildWorkspace`). Run and Package hold the project
  and then delegate to a build, whose second `tryLock` reported the caller's own lock as `project.busy`: **Run and
  `idearm dist` failed whenever the executable had to be built first.** Another thread is still refused.
- [x] **The run session no longer overflows DOSBox's autoexec.** The 255-step errorlevel ladder lived in the
  `[autoexec]` section, which DOSBox copies into a 4 KiB AUTOEXEC.BAT: it aborted with
  `E_Exit: SYSTEM:Autoexec.bat file overflow` and every run reported exit code 1. The ladder now lives in
  `C:\RUN.BAT`, which autoexec calls (`call`, or the batch never returns and the emulator stays open).
- [x] **Run reports the program's exact DOS status** (verified: a program ending with `AH=4Ch, AL=7` reports 7).
- [x] **Run is owned by a Windows Job Object** through the new `ProcessLauncher` port, so the emulator dies with the
  IDE instead of being left behind (ADR-002). Verified: no `dosbox-x.exe` remains after a run.
- [x] **Every source pattern is expanded** (`SourceSet`): `modules = ["src/*.ASM"]` and `exclude` are part of the
  documented project format and were silently rejected as unsafe 8.3 names.
- [x] **Tool environments are reproducible**: processes inherit an explicit allowlist instead of the whole machine
  environment, so `INCLUDE`, `LIB`, `TASM` or `MASM` variables cannot change a build.
- [x] **Service registration completed**: `ExecutionEnvironmentProvider`, `DistPackager` and `ProcessLauncher` were
  only declared in `module-info`, so nothing was discovered on the class path (how the CLI and its tests run).
- [x] **A broken `idearm.toml` is reported** instead of silently replaced by a default project that would build
  something the user never described.
- [x] "Run (pause on exit)" overrides `keep-open` for that run; the menu entry did nothing before.
- [x] The packaged `DOSBOX.CONF` enables long file names, which programs loading resources such as
  `inv_bottom.spr` need.

**Architecture (ADR-007)**
- [x] Composition root extracted to `app.bootstrap.WorkbenchBootstrap`; `WorkbenchViewModel` receives ports through
  `WorkbenchServices` and no longer builds adapters. `PresentationArchitectureTest` enforces it, along with
  "view models never depend on views" and "view models never format user text".
- [x] `DoctorDialog` reads the same `ToolRegistry` the build uses (new `ToolRegistry.all()`) instead of detecting
  tools a second time, and reports whether each tool and its companions are still on disk.
- [x] `ProjectRepository.exists` lets the UI tell "not a project yet" from "broken project" without knowing the file name.

**Presentation**
- [x] Status text is published as a `Message` (key plus arguments) and resolved by the view, so switching language
  also retranslates what is on screen. Tooltips, severities, dialogs and errors are bilingual.
- [x] `MessageBundlesTest` now fails on a key used in code but missing from a bundle, and on text no screen shows.
- [x] Single-task guard is an atomic flag, not the `busy` property: Clean & Build could drop the build because the
  property is cleared on the JavaFX thread. Clean and build now run as one task.
- [x] Build timeout is configurable (`IDEARM_BUILD_TIMEOUT_SECONDS`), staging root stays `IDEARM_STAGING_DIR`.

**Coverage added**
- [x] `ProcessServiceTest` and `JobProcessLauncherTest` (the process layer had no tests): environment allowlist,
  timeout, cancellation, exit codes, stop and kill-on-close.
- [x] `DosBoxRunSessionTest`: autoexec under 4 KiB, `call`, the full ladder, the sentinel, staging cleanup.
- [x] `SourceSetTest`, `ServiceDiscoveryTest`, nested and cross-thread locking, presentation architecture rules.

**Verified end to end on this machine** (TASM 4.1 + DOSBox-X 2026.08.31)
- [x] `idearm build examples/hello`: 3.0 s cold, four artifacts published.
- [x] Two-module project with `include/`: both modules assembled despite the first failing, both errors mapped to
  `file:line` in the host paths, link skipped, then a clean build linking `MAIN.OBJ` and `UTILS.OBJ`.
- [x] `idearm run`: exit code 7 reported in 2.1 s, staging removed, no orphan emulator.
- [x] `idearm dist` from a clean tree: `MAIN.EXE`, `DOSBOX.CONF`, `RUN.BAT`, `README.TXT`.

### Phase 6 checklist (v0.3 — Intelligent Assembly Editor & Educational Assistant)
- [x] **Language domain layer (`idearm-language`)**:
  - Pure domain module in Layer 3 with zero JavaFX, zero I/O, zero process spawning.
  - `AssemblyLexer` & `Token`: high-speed tokenizer for MASM/TASM syntax.
  - `AssemblyParser` & AST: line-oriented parser extracting procedures, labels, data, constants, segments, includes, and instructions.
  - `ProjectSymbolIndex` & `FileSymbols`: thread-safe multi-file symbol index supporting incremental updates on edit/save.
  - `InstructionCatalog`: knowledge base of ~100 core 8086 instructions with affected flags, syntax variants, CPU requirements, and bilingual descriptions (English & Spanish).
  - `AssemblyLinter`: domain linting rules (`MissingTerminationRule`, `CpuBaselineRule`, `UndefinedSymbolRule`).
  - Unit tests: 18/18 tests passing.
- [x] **Application query use cases (`idearm-application`)**:
  - `QueryDefinition`: resolves definition location across project symbol index.
  - `QueryReferences`: gathers all references across project files.
  - `QueryCompletion`: generates contextual completions (instructions, registers, directives, symbols) filtered by CPU baseline.
  - `QueryHover`: formats bilingual instruction cards, numeric base conversions (Hex, Dec, Bin, ASCII), and symbol declarations.
  - `QueryOutline`: builds hierarchical tree of segments, procedures, and internal labels.
  - `LintSource`: executes educational linter rules.
  - Unit tests: 28/28 tests passing.
- [x] **Architecture enforcement (`idearm-cli`)**:
  - `ArchitectureTest` updated to enforce `..language..` in Layer 3 (Domain) with zero dependencies on Application, Infrastructure, Presentation, JavaFX, `Files`, or `ProcessBuilder`.
- [x] **Presentation layer (`idearm-app`)**:
  - `EditorComponent` & `RichTextFxEditorComponent`: implemented `getWordAtCaret`, `getPrefixAtCaret`, `replaceWordAtCaret`, `F12` (Definition), `Shift+F12` (References), `Ctrl+Space` (Completion), mouse hover (`MouseOverTextEvent`).
  - `HoverCardPopup`: card popup displaying instruction documentation, flag table, and numeric base conversions.
  - `CompletionPopup`: autocompletion popup dropdown with kind badges and CPU requirements.
  - `DocumentOutlineView`: sidebar tree showing document outline with click-to-jump navigation.
  - `BottomPanelView`: added References tab with table view for cross-file symbol usages.
  - Bilingual UI parity (EN/ES) verified with `MessageBundlesTest`.
  - Unit & Integration tests: 27/27 tests passing.
- [x] **Real-world project verification (`RealProjectLanguageVerificationTest`)**:
  - `Mastermind` (MASM 6.11): Go to Definition on `desigual` (line 30), Hover on `INT` (Spanish flag table), Hover on `21h` (base conversion), Document Outline (procedure `main` with nested labels), Linter warning on missing DOS exit (`4Ch / INT 21h`).
  - `Turtoria` (TASM 4.1): Symbol indexing of variable `mensaje`, Document Outline with `MAIN PROC`, clean termination verified (0 missing-exit warnings).
- [x] **Full reactor verification**: all 8 modules pass cleanly with **153 tests passing**, 0 failures, 0 errors, 0 ArchUnit violations.

### Phase 7 checklist (v0.4 — Integrated Debugger & Real-Mode Execution)
- [x] **Domain layer (`idearm-domain`)**:
  - `Breakpoint` record (file path, line number, enabled flag, immutability helpers).
  - `RegisterState` record (16-bit registers: AX, BX, CX, DX, SI, DI, BP, SP, CS, DS, ES, SS, IP, FLAGS; helper accessors for low/high 8-bit registers and individual condition code flags CF, ZF, SF, OF, PF, AF, IF, DF).
  - `MemoryView` record (base segment:offset, byte buffer, uppercase hex dump formatter, ASCII text preview).
  - `StackFrame` record (word value, SP offset, optional BP frame link).
  - `DebugLaunchSpec` record (environment, executable, debugger path, arguments, working dir, source directories, active breakpoints).
  - `DebugEvent` sealed interface (`Started`, `Paused`, `Resumed`, `Output`, `Stopped`, `Exited`).
  - Domain ports: `BreakpointStore`, `DebugSession`, `DebugEnvironmentProvider`.
  - Unit tests: `BreakpointTest`, `RegisterStateTest`, `MemoryViewTest` (27/27 tests passing).
- [x] **Infrastructure & Toolchain (`idearm-infrastructure` & `idearm-toolchain-dos`)**:
  - `ToolDetector`: Added detection for Borland Turbo Debugger (`TD.EXE` + `TDHELP.TDH`, `TDMEM.EXE`) and Microsoft CodeView (`CV.EXE` + `CVPACK.EXE`). Registered aliases `"td"`, `"turbo-debugger"`, `"cv"`, `"codeview"`.
  - `FileBreakpointStore`: JSON persistence of project breakpoints in `.idearm/breakpoints.json`.
  - `DosBoxDebugSession`: Monitors debug process exit, sentinel extraction, and staging directory cleanup.
  - `DosBoxDebugEnvironmentProvider`: Stages executable to Drive `C:`, source tree to Drive `S:` for source-level debugging, debugger tools to Drive `T:`, generates `DEBUG.BAT` with source directory switches (`TD.EXE -sdS:\;S:\SRC C:\MAIN.EXE` or `CV.EXE /S:S:\ C:\MAIN.EXE`), executes inside DOSBox under Win32 Job Object isolation.
  - Unit tests: `FileBreakpointStoreTest`, `ToolDetectorTest`, `DosBoxDebugEnvironmentProviderTest` (71 tests passing).
- [x] **Application layer (`idearm-application`)**:
  - `DebugResult` outcome record (`state`, `exitInfo`, `diagnostics`, `output`).
  - `ManageBreakpoints` use case: CRUD operations on breakpoints, file filtering, toggle logic.
  - `DebugProject` use case: coordinates debug build (`/zi` / `/Zi` and `/v` / `/CO`), tool resolution, breakpoint loading, and session monitoring.
  - Unit tests: `ManageBreakpointsTest`, `DebugProjectTest` (31/31 tests passing).
- [x] **Presentation layer (`idearm-app`)**:
  - `EditorComponent` & `RichTextFxEditorComponent`: Compound gutter with line numbers and clickable breakpoint column (`●` red active, ghost hover indicator), execution line indicator arrow (`▶`), `F9` toggle shortcut.
  - CSS styling in `editor.css`: `.idearm-compound-gutter`, `.idearm-gutter-breakpoint`, `.idearm-breakpoint-active`, `.idearm-breakpoint-ghost`, `.idearm-execution-arrow`.
  - ViewModels: `BreakpointItemViewModel`, `RegisterItemViewModel`, `DebugViewModel`.
  - Views: `DebuggerPanelView` (16-bit registers table with hex/dec formatting, condition flags badges CF/ZF/SF/OF/PF/AF/IF/DF, memory hex dump with segment:offset inputs, project breakpoints table with enabled checkboxes and double-click navigation).
  - `BottomPanelView`: added `DEBUG` tab.
  - `WorkbenchViewModel`: integrated `DebugProject`, `ManageBreakpoints`, single-task execution guard, breakpoint syncing with open editors, caret breakpoint toggling, clear all breakpoints, execution line highlighting, and status bar updates.
  - Menu, toolbar, command palette: "Start Debugging" (`F5`), "Toggle Breakpoint" (`F9`), "Clear All Breakpoints", toolbar debug button (warning outlined style).
  - Bilingual UI parity: 100% key parity in `messages_en.properties` and `messages_es.properties`, verified by `MessageBundlesTest`.
  - Unit & Integration tests: 30/30 tests passing.
- [x] **Full reactor verification**: all 8 modules pass cleanly with **180+ tests passing**, 0 failures, 0 errors, 0 ArchUnit violations.

### Phase 8 checklist (v0.5 — 8086 Emulation Engine & In-Process Debugger Core)
- [x] **Layer 4 Infrastructure Module (`idearm-emu8086`)**:
  - Registered in root `pom.xml`, module descriptor `module-info.java`, and SPI `META-INF/services/io.github.dinamo541.idearm.domain.port.DebugEnvironmentProvider`.
  - ArchUnit architecture compliance verified: zero JavaFX dependencies, properly fits Layer 4 (Infrastructure) implementing Domain ports.
- [x] **CPU Registers & 1 MB Real-Mode Memory**:
  - `CpuRegisters`: 16-bit general/pointer/index/segment registers (`AX, BX, CX, DX, SI, DI, BP, SP, CS, DS, ES, SS, IP`), low/high byte accessors (`AL/AH, BL/BH, CL/CH, DL/DH`), condition and control flags (`CF, PF, AF, ZF, SF, TF, IF, DF, OF`), domain `RegisterState` mapping.
  - `RealModeMemory`: 1,048,576 bytes physical address space, little-endian word read/write, physical address calculation `(segment << 4) + offset`, stack `push` and `pop`.
- [x] **ModR/M Decoder & 8086 Instruction Interpreter**:
  - `ModRmDecoder`: Decodes ModR/M byte with all 8 addressing modes (`[BX+SI]`, `[BX+DI]`, `[BP+SI]`, `[BP+DI]`, `[SI]`, `[DI]`, `[BP]`, `[BX]`, plus 8-bit/16-bit displacements and direct addressing), segment override prefixes (`CS, DS, ES, SS`).
  - `Cpu8086`: Fetch-decode-execute loop covering:
    - Data transfer: `MOV` (reg/mem, immediate, segment registers), `XCHG`, `LEA`, `LDS`, `LES`, `PUSH`, `POP`, `PUSHF`, `POPF`, `SAHF`, `LAHF`, `CBW`, `CWD`.
    - Arithmetic & Logic: `ADD`, `ADC`, `SUB`, `SBB`, `CMP`, `NEG`, `INC`, `DEC`, `MUL`, `IMUL`, `DIV`, `IDIV`, `AND`, `OR`, `XOR`, `NOT`, `TEST`, shifts and rotates (`SHL/SAL, SHR, SAR, ROL, ROR, RCL, RCR`).
    - BCD Adjustments: `DAA`, `DAS`, `AAA`, `AAS`, `AAM`, `AAD`.
    - Control Transfer: `JMP` (short/near/indirect), `CALL` (near/indirect), `RET` / `RETF` with optional pop bytes, conditional jumps (`JZ/JE, JNZ/JNE, JS, JNS, JC/JB, JNC/JNB, JO, JNO, JP, JNP, JL, JGE, JLE, JG, JCXZ`), `LOOP`, `LOOPZ/LOOPE`, `LOOPNZ/LOOPNE`.
    - String operations with `REP`, `REPE/REPZ`, `REPNE/REPNZ` prefixes: `MOVSB`, `MOVSW`, `STOSB`, `STOSW`, `LODSB`, `LODSW`, `CMPSB`, `CMPSW`.
    - Processor control: `CLC, STC, CMC, CLD, STD, CLI, STI, NOP, HLT, WAIT`.
    - Interrupts: `INT imm8`, `INTO`, `IRET`.
- [x] **Program Loaders & DOS/BIOS Interrupt Services**:
  - `ComLoader`: Loads flat `.COM` binaries at `0x0100` with simulated 256-byte PSP (Program Segment Prefix).
  - `MzLoader`: Parses DOS MZ EXE headers (magic `MZ`/`ZM`, header paragraphs, image size, initial `CS:IP`, `SS:SP`), applies 16-bit segment relocation table, and initializes PSP.
  - `DosInterruptHandler`:
    - `INT 21h`: AH=01h (read char), AH=02h (write char), AH=06h (direct console I/O), AH=07h/08h (unfiltered char input), AH=09h (print $-terminated string), AH=0Ah (buffered input), AH=0Bh (check input status), AH=25h (set interrupt vector), AH=30h (get DOS version 5.0), AH=35h (get interrupt vector), AH=4Ch (terminate with return code).
    - `INT 10h`: AH=0Eh (teletype output), AH=00h (set video mode), AH=0Fh (get video mode).
    - `INT 16h`: AH=00h (blocking keyboard read), AH=01h (keyboard status).
    - `INT 20h`: Program termination.
- [x] **Source Mapping & In-Process DebugSession**:
  - `SourceLocation` & `SourceMap`: Parses TASM/MASM `.LST` listing files to map between `(sourceFile, lineNumber)` and physical/relative instruction offsets.
  - `Emu8086DebugSession`: Implements `DebugSession` with initial pause at program entry point (`CS:IP`), `stepInto()`, `stepOver()` (advancing through calls and interrupts without stopping inside subroutines), `resume()` (continuous execution until breakpoint or termination), `readMemory()`, and `stack()` frames.
  - `Emu8086DebugEnvironmentProvider`: Discovered by `ServiceLoader` with backend ID `"emu8086"`.
- [x] **Application & Domain Integration**:
  - `DebugEvent.SessionAttached(session)`: Enables dynamic binding between domain sessions and presentation view models.
  - `DebugProject`: Automatically selects `emu8086` backend when configured or when external DOSBox is unavailable.
  - `MemoryView`: Added `toHexDump()` formatting helper.
- [x] **Presentation Layer Controls & Bilingual Parity (`idearm-app`)**:
  - `DebugViewModel`: Session attachment/detachment, actions for Step Over (`F10`), Step Into (`F11`), Resume/Continue (`F5`), Stop (`Shift+F5`), automatic memory refresh on pause.
  - `DebuggerPanelView`: Action toolbar with Continue, Step Over, Step Into, and Stop buttons bound to session pause/active state.
  - `WorkbenchMenuBar`: Run menu entries for Continue (`F5`), Step Over (`F10`), Step Into (`F11`).
  - Resource bundles updated with 100% EN/ES key parity, strictly validated by `MessageBundlesTest`.
- [x] **Full Reactor Verification**:
  - 9 modules, over 200 tests passing with 0 failures, 0 errors, 0 ArchUnit violations.

### Phase 8b checklist (quality pass, explorer and naming, 2026-09-16)

290 tests pass by default, plus the TASM integration tests under `-Plocal-tools`.

**Naming rule (user requirement): extensions are never upper case, and names keep the spelling the user typed.**
- [x] `FileNames` (domain) is the single convention. New projects create `src/main.asm` and declare
  `modules = ["src/*.asm"]`, so any `.asm` added to `src/` joins the build.
- [x] Build outputs are `obj/<name>.obj`, `lst/<name>.lst`, `bin/<name>.exe`, `map/<name>.map`: the source's own
  spelling with lower-case folders and extensions (`src/Game.ASM` gives `bin/Game.exe`). DOS still upper-cases
  names inside the emulator, so runners copy artifacts out under the planned names (`DosStaging.exportArtifacts`)
  instead of relying on a case-insensitive file system.
- [x] `dist/` holds `<name>.exe`, `dosbox.conf`, `run.bat`, `readme.txt`; a previous package is cleared first, and a
  `dist/` folder without the IDEARM marker is refused instead of overwritten.
- [x] Files the IDE writes for DOSBox are lower case too (`build.bat`, `run.bat`, `debug.bat`, `s001.rsp`); only
  what DOS itself creates inside the emulator (logs, `EXITCODE.TXT`) keeps DOS's upper case. That staging lives
  outside the project and is deleted after each session.
- [x] `examples/hello` uses `src/main.asm`.

**VS Code style explorer**
- [x] Header with New File, New Folder, Refresh and Collapse Folders; empty state with an Open Folder button.
- [x] Like VS Code, the tree shows every entry on disk: hidden files, dotfiles, `.git`, `.idearm`, `build/`, `dist/`
  and linked folders included (only `.git/objects` is left out of the file watcher).
- [x] Inline creation and rename in the tree. While typing, the field explains the result: an error blocks
  (existing name, reserved Windows/DOS names, invalid characters, leading/trailing spaces, `..`), a warning allows
  (name DOS tools cannot see, not 8.3), and an info line shows the stored name (`Utils.ASM` is saved as
  `Utils.asm`). `lib/io.asm` creates the folders; a trailing slash creates a folder. Enter confirms, Escape
  cancels, leaving the field keeps a valid name. Rename selects the name without its extension.
- [x] Context menu: New File, New Folder, Open, Copy Path, Copy Relative Path, Rename (F2), Delete (Delete key),
  Refresh. Delete goes to the Windows Recycle Bin (`SHFileOperationW` through FFM, never destroying silently) and
  asks before any permanent deletion.
- [x] File > New File (Ctrl+N) / New Folder and command palette entries; new files open in the editor.
- [x] The tree follows the disk: one recursive watch per project on Windows (per-folder watches keep deleted
  folders "pending delete" and broke the build's delete-and-recreate of `build/debug`), refresh keeps expanded
  folders and the selection, and the explorer reveals the active editor's file.
- [x] Ports and layers: `ProjectFiles` port (domain) · `ManageProjectFiles` use case (application) ·
  `LocalProjectFiles`, `WindowsRecycleBin`, `ProjectTreeWatcher` (infrastructure) · `ProjectExplorerViewModel`
  and `ProjectExplorerView` (presentation). Name rules live in `EntryNames` (domain).

**Connected workbench**
- [x] Renaming a file or folder moves its open tabs and its breakpoints, and updates `idearm.toml` when it is the
  entry, an explicit module or an include folder. Deleting closes unmodified tabs (a modified tab stays and saving
  recreates the file) and drops its breakpoints.
- [x] Opening a project clears the previous project's symbol index and opens the entry `idearm.toml` names; the
  index skips `build/`, `dist/`, `.git/` and `.idearm/`.
- [x] Menu, toolbar and palette agree on shortcuts (F5 debug or continue, Ctrl+F5 run, F7 build, Shift+F7 clean and
  build, F9 breakpoint, F10/F11 step). Remaining hard-coded English in dialogs and the palette is translated.
- [x] Listener leaks fixed (caret position and outline listeners were added again on every tab switch).
- [x] The editor paints plain text with the theme colour (it was black on the dark theme) and highlights with
  theme colours, so both themes stay readable.

**Correctness**
- [x] **Run, Debug and Package no longer use a stale program.** They reused any executable that existed, so after
  the first build every Run showed the old code. `FreshBuild` rebuilds whenever an artifact is missing or older
  than `idearm.toml`, a source or an include file, and forwards that build's log to the run output. Verified with
  TASM: run (exit 7), edit, run again (rebuilt, exit 9).
- [x] **The 8086 debugger maps real listings.** It looked for the listing in the wrong folder (always an empty
  source map), and TASM numbers *listing* lines, not source lines: included lines and wrapped `DB` strings shift
  every later number. `SourceMap` now matches each listing line to the source text (TASM and MASM), maps only
  code-segment instructions, and reports project-relative paths the editor can open; breakpoints stop only on
  their own instruction. Verified on a real TASM build: entry at `src/MAIN.ASM:9`, breakpoint at line 14, exit 9.
- [x] An include folder may be the source folder (`include = ["src"]`); staging copied those files twice and failed.
  Verified with a MASM 6.11 hybrid build.
- [x] Breakpoints follow renamed files and folders (`ManageBreakpoints.movePath/removePath`).

**Verification tooling**
- [x] `IDEARM_SMOKE_SNAPSHOT=<folder>` with `IDEARM_SMOKE_PROJECT=<scratch copy>` runs a scripted explorer walk
  (New File, type `Utils.ASM`, Enter) and saves screenshots; it creates a file, so point it at a copy.
- [x] Real-listing tests (`RealListingSourceMapTest`) run against `fixtures/listings` for TASM 3.2, 4.1 and ML 6.11.

---

### Phase 10 checklist (educational assistant, terminal, and polish, 2026-09-16)

**Educational Assistant & Register/Flag Diffing**
- [x] `RegisterState` (`idearm-domain`): Added `isChanged(name, previous)` and `changedRegisters(previous)` helper methods.
- [x] `DebugViewModel` (`idearm-app`): Tracks previous register and flag snapshots; exposes dynamic change indicators (`cfChangedProperty`, etc.).
- [x] `DebuggerPanelView` (`idearm-app`): Custom cell factories highlight changed registers with `-color-danger-emphasis` and bold typography; condition code badges highlight changed flags with active borders.

**Complete CPU-Baseline Linting**
- [x] `InstructionCatalog` (`idearm-language`): Cataloged 80186, 80286, and 80386 instructions (`INS`, `OUTS`, `BOUND`, `ARPL`, `LAR`, `LSL`, `MOVSX`, `MOVZX`, `BSF`, `BSR`, `BT`, `BTC`, `BTR`, `BTS`, `CWDE`, `CDQ`).
- [x] `CpuBaselineRule` (`idearm-language`): Extended lint rule to detect and warn on 32-bit registers (`EAX`, `EBX`, `ECX`, etc.) and 32-bit segment registers (`FS`, `GS`) when target CPU baseline is < 80386.

**Interactive Host Terminal**
- [x] Domain ports: `TerminalSession` and `TerminalRunner` defined in `idearm-domain.port`.
- [x] Infrastructure: `HostTerminalRunner` and `HostTerminalSession` in `idearm-infrastructure.process` spawn interactive shells (`PowerShell`/`CMD` on Windows, `bash` on Unix) owned by Windows Job Objects to guarantee no orphan processes.
- [x] Presentation: `TerminalViewModel` and `TerminalPanelView` with monospace console area, input prompt (`❯`), command history navigation (Up/Down arrow), restart, and clear controls.
- [x] Bottom panel integration: Added "Terminal" tab alongside Problems, Build, Output, References, and Debug. Accessible via Menu "View > Terminal" and shortcut `Ctrl+``, plus Command Palette.

**Advanced Command Palette**
- [x] `CommandPaletteDialog`: Categorized commands with pill badges (`[File]`, `[Build]`, `[Run]`, `[View]`, `[Help]`) and multi-term fuzzy/token search.

**Localization & Quality**
- [x] 100% EN/ES localization parity verified by `MessageBundlesTest`.
- [x] Clean 4-layer architecture verified by `PresentationArchitectureTest` and ArchUnit.

---

### Phase 11 checklist (v0.7 — First 32/64-bit target: NASM, GNU ld/gcc, PE32/PE64 & ELF64, 2026-09-16)

**Architecture & Decisions (ADR-008)**
- [x] Adopted Option C: Unified NASM toolchain with Windows PE32/PE64 and Linux ELF64 target profiles, native host tool runner, and supervised execution under Win32 Job Objects. Documented in `docs/adr/ADR-008-first-32-64-bit-target.md`.

**Domain Extensions (`idearm-domain`)**
- [x] Target profiles: `WIN_PE64_CONSOLE` (`win-pe64-console`), `WIN_PE32_CONSOLE` (`win-pe32-console`), and `LINUX_ELF64` (`linux-elf64`) cataloged in `TargetProfileCatalog`.
- [x] Extended registers: Added `Map<String, Long> extended` to `RegisterState`, with `getExtended(...)`, `isChanged(...)`, and `changedRegisters(...)` to track 32/64-bit registers.
- [x] Nullable toolchain environment in `ResolvedToolchain` for host-native toolchains.

**Language Intelligence (`idearm-language`)**
- [x] `CpuLevel.CPU_X86_64` (level 6) added to CPU hierarchy.
- [x] Added 64-bit instructions to `InstructionCatalog` (`SYSCALL`, `SYSRET`, `CQO`, `CDQE`, `MOVABS`) with bilingual documentation.
- [x] `AssemblyLexer` recognizes 64-bit registers (`RAX`–`R15`, `R8D`–`R15B`, `SIL`, `DIL`, `BPL`, `SPL`, `RIP`), 64-bit data sizes (`DQ`, `RESQ`), and NASM directives (`default rel`, `global`, `extern`, `section`, `bits`, `use64`).

**New Infrastructure Module (`idearm-toolchain-nasm`)**
- [x] Registered JPMS submodule `idearm-toolchain-nasm` in root `pom.xml`.
- [x] `NasmAssemblerAdapter`: format options `-f win64`, `-f win32`, `-f elf64`, debug formats `-gcv8` and `-g -F dwarf`.
- [x] `GnuLinkerAdapter`: links via GNU `ld` or `gcc` with subsystem and entry switches.
- [x] `NasmDiagnosticParser` and `GnuLinkerDiagnosticParser`: parses `file:line: error/warning` messages.
- [x] `NasmToolchainProvider`: discovered by `ServiceLoader` under ID `"nasm"`.

**Infrastructure & Host Execution (`idearm-infrastructure`)**
- [x] `HostProcessToolRunner`: invokes host-native tools directly without DOSBox wrappers.
- [x] `CompositeToolRunner`: cleanly dispatches tool execution between host-native tools and DOSBox/hybrid tools.
- [x] `HostExecutionEnvironmentProvider` & `HostExecutionSession`: native process execution managed by Win32 Job Objects to ensure complete process tree termination.
- [x] `NativeDistPackager`: packages native executables and resources into standalone `dist/`.
- [x] `ToolDetector`: detects `nasm`, `gcc`, `ld`, and `gdb` from system paths and MSYS2/MinGW environments.

**Presentation & Workflows (`idearm-app`, `idearm-cli`)**
- [x] `CreateProject`: Scaffolds 32-bit and 64-bit starter templates for `win-pe64-console`, `win-pe32-console`, and `linux-elf64`.
- [x] `NewProjectDialog`: target profiles, CPU `x86-64`, and `"nasm"` toolchain selections with auto-linking bindings.
- [x] `RegisterItemViewModel`: formats 16/32/64-bit values (`%016X`, `%08X`, `%04X`).
- [x] `DebugViewModel`: dynamically populates extended 32/64-bit registers from `RegisterState.extended()`.
- [x] `WorkbenchBootstrap` and `Main`: wires `CompositeToolRunner` with `HostProcessToolRunner`.
- [x] 100% EN/ES bilingual parity verified by `MessageBundlesTest`.
- [x] Sample project `examples/hello64-nasm` created.
- [x] Full reactor build passing: **325 tests passing** across 10 modules, 0 failures, 0 errors, 0 ArchUnit violations.

---

### Phase 12 checklist (v0.8 — GDB-MI Visual Debugger Backend & Native Packaging, 2026-09-17)

**Architecture & Decisions**
- [x] Adopted GDB Machine Interface (GDB/MI over stdio `gdb.exe --interpreter=mi3`) supervised by Win32 Job Objects. Avoids firewall popups, eliminates port collisions, and provides robust token-sequenced command/response processing.

**Domain Layer (`idearm-domain`)**
- [x] Extended `RegisterState`: added `fromExtended(Map<String, Long> regs)` factory method mapping 64-bit registers (`RAX`..`R15`, `RIP`) and low 16 bits to `AX`..`DX` and flags.
- [x] Tested factory creation and register mapping in `RegisterStateTest` (58/58 tests passing).

**Infrastructure Layer (`idearm-infrastructure`)**
- [x] `GdbMiRecord`: Immutable data model representing GDB/MI output (result records, exec/status/notify async records, console/target streams, prompt tokens).
- [x] `GdbMiParser`: High-performance recursive-descent parser for GDB/MI lines with guaranteed forward-progress safety to prevent infinite loops.
- [x] `GdbProcessDebugSession`: Bidirectional stdio GDB/MI debug session managing `gdb.exe --interpreter=mi3` under `WindowsJob` supervision. Atomic token sequencing, register queries (`-data-list-register-names`, `-data-list-register-values`), memory reading (`-data-read-memory-bytes`), stepping (`-exec-step-instruction`), continue (`-exec-continue`), and breakpoints (`-break-insert`).
- [x] `GdbDebugEnvironmentProvider`: SPI provider (`id="gdb"`) supporting 32-bit and 64-bit targets (`win-pe64-console`, `win-pe32-console`, `linux-elf64`). Registered in `module-info.java` and `META-INF/services/io.github.dinamo541.idearm.domain.port.DebugEnvironmentProvider`.
- [x] Unit tests: `GdbMiParserTest` (7 tests), `GdbProcessDebugSessionTest` (4 tests), `GdbDebugEnvironmentProviderTest` (1 test). (53/53 tests passing).

**Application Layer (`idearm-application`)**
- [x] `DebugProject`: Execution environment resolution automatically selects `GdbDebugEnvironmentProvider` for 32/64-bit target profiles or `"gdb"` backend.
- [x] Unit tests: `DebugProjectTest` verifying GDB session resolution for 64-bit target profiles (46/46 tests passing).

**Presentation Layer & CLI (`idearm-app`, `idearm-cli`)**
- [x] `DebuggerPanelView`: Widened register table columns (hex and dec columns set to 130px) and adjusted horizontal splitter ratios (0.36, 0.68) for full 64-bit value visibility without truncation.
- [x] `idearm-cli`: Module declaration consumes `DebugEnvironmentProvider` SPI.
- [x] `ServiceDiscoveryTest`: Verified discovery of `gdb`, `emu8086`, and `dosbox` debug environment providers via `ServiceLoader`.
- [x] Preserved 100% bilingual UI parity (`MessageBundlesTest`) and architectural compliance (`PresentationArchitectureTest`, `ArchitectureTest`).

**Native Distribution Packaging (`scripts/`)**
- [x] `scripts/package-native.ps1`: Automated PowerShell script detecting `jpackage`, checking WiX Toolset for `.msi` output or generating a standalone native portable application directory (`--type app-image`).

**Build & Verification**
- [x] Full Maven reactor passes: **362 tests passing** across all 10 modules, 0 failures, 0 errors.

---

### Phase 13 checklist (v0.9 — Source-level Debugging, Memory Visualizer & Release Packaging, 2026-09-17)

**Domain Layer (`idearm-domain`)**
- [x] `CallFrame`: Immutable record representing stack frames in call traces with `#level addr in func at file:line` display formatting.
- [x] `DebugSession`: Added `callStack(int depth)` and `evaluateExpression(String expr)` default methods to the debugging session SPI.
- [x] Unit tests: `CallFrameTest` (3 tests). (61/61 domain tests passing).

**Infrastructure Layer (`idearm-infrastructure`)**
- [x] `GdbProcessDebugSession`:
  - Prioritizes `fullname` over `file` in `*stopped` GDB/MI async event frame records for exact DWARF source file and line mapping.
  - Implements `callStack(int depth)` using GDB/MI `-stack-list-frames`.
  - Implements `evaluateExpression(String expr)` using GDB/MI `-data-evaluate-expression`.
  - Supports 64-bit flat linear memory addressing in `readMemory(int segment, int offset, int length)`.
- [x] Unit tests: Added tests in `GdbProcessDebugSessionTest` for call stack parsing, expression evaluation, and `fullname` prioritization (56/56 tests passing).

**Toolchain Alignment (`idearm-toolchain-nasm`)**
- [x] Verified `NasmAssemblerAdapter` generates `-g -F cv8` for Windows targets and `-g -F dwarf` for ELF targets. (11/11 tests passing).

**Presentation Layer & UI (`idearm-app`)**
- [x] `WorkbenchViewModel`: Enhanced `resolvePath` to normalize path separators, resolve absolute DWARF paths, and locate sources in `src/` or configured entry paths.
- [x] `WatchItemViewModel`: View model for user-defined watch expressions with reactive value properties.
- [x] `DebugViewModel`:
  - Added watch expressions management (`getWatches()`, `addWatch(...)`, `removeWatch(...)`, `refreshWatches()`).
  - Added 64-bit unsigned address parsing for memory dumps.
  - Formats call stack frames from `callStack(16)` with automatic fallback to 16-bit stack words `stack(8)`.
  - Evaluates active watch expressions on every debugger pause.
- [x] `DebuggerPanelView`:
  - Split Center Panel into a `TabPane`: Tab 1 "Memory" (address fields, hex dump area, and interactive Read button); Tab 2 "Call Stack" (monospace ListView of call stack frames).
  - Split Right Panel into a `TabPane`: Tab 1 "Breakpoints" table; Tab 2 "Watches" table (Expression and Value columns, input field with placeholder, Add button, and reactive Remove button).
- [x] 100% bilingual UI parity verified across `messages_en.properties` and `messages_es.properties`.
- [x] Unit tests: Added `DebugViewModelTest` (48/48 tests passing in idearm-app).
- [x] Preserved ADR-007 architectural constraints verified by `ArchitectureTest` and `PresentationArchitectureTest`.

**Automated Release CI Pipeline (`.github/workflows/`)**
- [x] `.github/workflows/release.yml`: GitHub Actions pipeline for tag-triggered (`v*`) and manual builds, executing `mvn clean verify`, running `package-native.ps1 -Type app-image`, archiving ZIP artifacts, and publishing GitHub Releases.

**Build & Verification**
- [x] Full Maven reactor passes: **348 tests passing** (0 failures, 0 errors, 1 skipped) across all 10 modules.

---

### v1.0 RC checklist (documentation, localization and quality review, 2026-09-17)

This pass reviewed every layer end to end with the real tools and corrected several earlier claims: the F11–F13
notes above describe what was *planned*; the items below describe what the code does now.

**Documentation**
- [x] `docs/user-guide.md`: requirements, tool registration, DOS workflow (TASM/MASM, DOSBox-X), 32/64-bit workflow
  (NASM, ld, GDB, calling conventions), visual debugger (registers, call stack, watches, memory), shortcuts, CLI,
  local state and environment variables. Written against the running application.
- [x] `docs/troubleshooting.md`: tool, pre-build, assembler, linker, run, debug and packaging problems, quoting
  output captured from TASM 4.1, TLINK 7.1, MASM 6.11, NASM 3.01 and ld 2.46.
- [x] `README.md` written (it was empty).

**Localized problems (ADR-006 open question closed)**
- [x] `DomainException` carries `arguments()` (the values its message mentions); `Diagnostic` carries them too.
  Every construction site passes its values (≈ 130 sites).
- [x] Bundles define `diagnostic.<code>` for every code in EN and ES (≈ 130 keys). The app's `Problem` value and
  `Localization.describe(...)` translate them when shown (Problems panel, status bar, explorer, Tool Doctor), falling
  back to the English sentence when a translation needs a value the problem lacks. Tool output stays in the tool's words.
- [x] Lint warnings (`lint.*`) carry arguments and are translated too.
- [x] `MessageBundlesTest` fails when a code has no translation, a translation has no code, or a text has a lone quote.
- [x] UI texts that said "in DOSBox" for every target were corrected; build failures count errors, not warnings.

**Tools**
- [x] `ToolDetector` no longer contains paths of the development machine. It searches `IDEARM_TOOL_PATH`,
  `%LOCALAPPDATA%\IDEARM\tools` (four levels), common install folders and `PATH`.
- [x] Native tools report their real version (`nasm -v`, `--version`); DOSBox-X's version is read from its Windows
  version resource; nothing invents a version any more.
- [x] Registering a folder: Tool Doctor **Add Tools Folder...**, `idearm tools add <folder>`, `ToolRegistry.registerFolder`.
  `tools.toml` keeps only registered tools (never detected ones), with their role, and is written atomically.
- [x] `DebugProject` no longer invents a GDB installation; a missing GDB is a clear `debug.gdb.missing` problem.

**Native builds and debugging (verified end to end)**
- [x] `HostProcessToolRunner` runs NASM/ld from the project folder with outputs redirected into a staging session and
  published only on success (tests rewritten for this behavior).
- [x] Debug builds for Windows assemble ELF objects with DWARF (`-f elf64|elf32 -g -F dwarf`); GDB cannot read the
  CodeView that NASM attaches to COFF. ld links them into the same PE program.
- [x] ld: `-m i386pep|i386pe`, `-e main|_main`, `--subsystem console`, `--enable-stdcall-fixup` for PE32, system DLLs
  linked directly (`-L%SystemRoot%\System32|SysWOW64 -lkernel32`).
- [x] Native programs run in their own console window (`cmd /c start "" /wait cmd /c run.cmd`), with the exit code
  returned through a sentinel file and an optional "press any key" pause.
- [x] `GnuLinkerDiagnosticParser` rewritten for real Windows output (ld prefixes lines with its full path; DWARF joins
  NASM's compilation folder and the source name). A missing entry label (ld only warns) now fails the build.
- [x] GDB session: events are delivered on their own thread (listeners asking for memory, stack or watches used to
  block the only thread that reads GDB's answers, so those panels stayed empty); only general-purpose registers are
  listed, in reading order (GDB reports 92 including FPU and pseudo registers); memory is read at flat 64-bit
  addresses; watches written as in the source (`RAX`, `[RSP+8]`, `byte [msg]`, labels) are translated to GDB syntax;
  exit codes are parsed as octal; `new-console on` gives the program its own window.
- [x] `DebugViewModel`: switches between 8086 and native register sets, applies changes on the JavaFX thread,
  queries the session off the UI thread, addresses native memory by hex or register name (default RSP/ESP), and
  DOS memory from the program's DS.
- [x] Built-in 8086 emulator: watches implemented (registers, `[BX+2]`, `byte [bp+2]`, `[DS:DX]`, numbers); panels
  fill for the first stop at the entry point.
- [x] `NativeToolchainIntegrationTest` (`requires-nasm`): a new 32-bit and 64-bit project builds, runs with exit code 0
  and stops on a source line under GDB. Real-UI checks of both native widths and of the DOS emulator also passed.

**Other corrections**
- [x] The desktop app did not start: `idearm-infrastructure` loaded `ProcessLauncher` without `uses` in its module
  descriptor (the CLI and tests run on the class path and never noticed). `ModuleDescriptorTest` now checks every module.
- [x] Educational warnings were never shown (the use case was not wired). `LintProject` adds them to Problems after
  each build of a DOS project; native projects get none (the rules describe MASM/TASM DOS programs).
- [x] `dist/`: resources keep their project layout (as in Run) and folders are copied; the zip is written inside
  `dist/` so Clean removes it.
- [x] Problems panel shows project-relative paths for every tool; the message column follows the UI language with
  the English original as a tooltip.
- [x] `scripts/idearm.ps1` named a class that does not exist; fixed and verified on the module path.
  `examples/hello64-nasm` now prints its greeting.

**Build & Verification**
- [x] `mvn install -Plocal-tools`: **388 tests, 0 failures, 0 errors, 1 skipped** (real TASM, DOSBox-X, NASM, ld, GDB).
- [x] `mvn test` (no tools, as in CI): **384 tests, 0 failures, 0 errors, 1 skipped**.
- [x] Visual smoke (`IDEARM_VISUAL_SMOKE`) and scripted UI checks of Problems (ES), Tool Doctor and the debugger panel.

---

## 9. Next steps: v1.0.0 release and student feedback

**Rust and React rewrite (2026-11-24, ADR-017):** phase 0 and waves 1 and 2 are done (§7).

From 2026-11-27 the work follows [the roadmap](../product/roadmap.md) and [the product
vision](../product/vision.md). The roadmap already holds the wave-3 list below.

Done on 2026-11-27, once the Claude settings stopped denying folders named `Debug` and `dist`:

- `DosDistPackager` is ported (`idearm-infrastructure/src/workspace/dos_dist_packager.rs`, next to the
  native packager whose helpers it shares) and wired into the CLI; `packages_hello_world_project_successfully`
  passes with the local tools.
- `idearm-emu8086` was compared with the Java `debug` package. Fixed to match Java: only the entry
  module's listing maps source lines (merging every listing mapped other modules at wrong offsets), and
  an address more than 16 bytes past a mapped instruction has no line. Kept on purpose: `supports()`
  also requires DOS, and the source is read byte for byte like the listing (Java decodes it, which
  loses lines with non-ASCII text).

Still different from Java, for the debugger parity agent of wave 3:

- `evaluate_variable` returns `None`: the Rust source map keeps no data offsets (Java's
  `addDataMapping` and `findDataOffset`), which `DebugViewModel` uses to show variable values.
- `Resumed` is emitted on every step; Java emits none for Step Into or for a Step Over that is one
  instruction.
- Source lines are matched to the listing with no limit ahead; Java looks at most 64 lines ahead.
- An empty `dist` folder without the marker is refused; Java accepts it.

Next, by hand: open `examples/hello` in the app and click through open, build (F7), run (Ctrl+F5) and
debug (F5); the vertical slice (§7) proved the commands, not the React side.

Wave 3. One agent registers the remaining Tauri commands (they all touch `app/src-tauri/src/lib.rs`);
parity by area is parallelized only after that.

- Remaining commands: editor queries, `clean_project`, knowledge, recent items, terminal. Use the new
  contract fields (`DocumentRef.path` optional and `name`, `HoverInfo.knowledge_id`).
- Slice shortcuts to settle: a run or debug session that never starts has no event in the contract, so
  the shell logs its diagnostics and ends with exit code 1 or `Stopped`; a finished task is forgotten, so
  `debug_registers` after exit fails with `task.unknown`; `debug_start` ignores its configuration;
  `read_file` and `write_file` use `std::fs` in the shell without a port or an inside-the-project check;
  the build timeout is fixed at 60 s.
- Contract: `RegisterState.extended` is still a `BTreeMap` and loses the register order; `hover`,
  `complete` and `search_knowledge` take no locale; `KnowledgeEntry` is generic and should follow the
  Java Academic Center views.
- Domain gaps: terminal resize and size at start, the shell name, the memory addressing mode on
  `DebugSession`, ports for the staging root and tool detection, public names for `HostKind`,
  `BuildStatus`, `SessionState` and `Severity` (copied three times today). Decide whether adapters may
  fail (`assemble` and `link` return no `Result`, so Java's adapter-level rejections are gone) and where
  `compatibility_context` lives (Java: language; Rust: application).
- EN/ES text for `debug.executable.unreadable` and translated editor markers; recent items should
  remember every opened file, as Java does.
- Open the app and check what wave 2 only compiled: hover link, pickers, full screen, terminal panel.
- Parity review, packaging (third-party notices for the fonts and Lucide), Linux build (the `cfg(unix)`
  code has never been compiled). Install `rustfmt`; wave 2 code was formatted by hand.

Open questions for the user: natively linked programs link only `kernel32` (Java and Rust alike), so
calling `user32` or `msvcrt` fails; and the product name, since "IDEARM" suggests ARM.

**New requested work (2026-10-13):** follow [Assembly IDE parity and editor modernization](assembly-ide-parity-plan.md).
M1 (save-before-launch, project pause-on-exit, console paste) is implemented with focused verification;
continue the classroom workflow, debugger refinement and regression coverage. Evaluate Monaco behind the
editor contract before replacing RichTextFX. Parallel implementation remains under review; see §7.

**Academic Center and contextual navigation handoff (2026-10-04):** preserve smart filter retention in
`AcademicCenterView` (do not indiscriminately clear filters when deep-linking if the item is already visible);
keep `ArchitectureBitness` domain model pure in `idearm-language`; maintain `Shift+F1` editor shortcut and
problems table context menu parity in both languages. See ADR-016.

**Native-window handoff (2026-10-02):** keep JavaFX preview opt-in in development/test/native launchers and
keep preview API calls isolated in `WindowChrome`. Revalidate on JavaFX upgrades. Run `NativeWindowChromeTest`
on Windows and `IDEARM_WINDOW_SMOKE` after layout changes. Manually check the top-edge Snap Layout picker,
maximize hover and cross-monitor/DPI dragging with Windows snapping enabled; the desktop comparison was
stopped with Escape before those interactive checks completed. See ADR-015.

**PNG icon handoff (2026-09-26):** use downloaded resources through `WorkbenchIcons`, not Java geometry or
symbol fonts. Extend `scripts/workbench-icons.json` and the enum together; preserve pinned provenance and
license notices. Keep state colors in `-wb-icon-color` selectors. `docs/branding.md` describes regeneration;
inspect `png-icons-*` and `gutter-icons-*` alongside the academic and About smoke captures.

**Visual-polish handoff (2026-09-26):** extend the shared 16 px icon enum for future academic entities, keep
category/group mappings in presentation and preserve wrapping metadata at the 840 px reference-window minimum.
The design smoke now covers all four theme/language combinations; inspect its academic and About captures too.

**Visual-system handoff (2026-09-24):** keep shared colors and control metrics in `workbench.css`, and use
`WorkbenchTheme` / `DialogWindow` for secondary surfaces. Re-run `IDEARM_DESIGN_SMOKE` after broad UI changes;
check both themes, both languages and a compact window. Native Linux rendering and desktop scaling remain
platform checks before release. See ADR-012.

**Release packaging (2026-09-22):** `scripts/package-native.ps1` (PowerShell 7, Windows and Linux) builds the
release files from the poms' version: MSI and portable zip, or DEB and tar.gz, into `dist/release` with a
`.sha256` beside each one. `release.yml` runs the tests, builds both systems (the DEB on Ubuntu 22.04) and
publishes the GitHub release. Keep README, `docs/user-guide.md` §1 and `docs/release-notes/` in step with it.

**Title dragging:** keep the header mouse event filters in `WindowChrome`; bubbling handlers miss events
consumed by JavaFX toolbar skins. Only arm dragging on a noninteractive title-bar press.

**Workbench handoff (2026-09-17, Codex):** recent history, hover help, integrated window controls and original
branding are implemented. Future refinements can add session restoration and configurable keybindings.
Keep persistence behind `RecentItemsStore`, preserve corrupt history until explicit reset, and route every exit
through the close-request event. Keep the editable brand SVG and bundled PNG synchronized when changing the
mark; `BrandLogo` now loads that PNG. Use `scripts/export-branding.py` to regenerate packaged launcher icons.
See ADR-009 for current limits, including native Snap Layout hover behavior.

**RC status:** complete (2026-09-17): documentation, localized problems and the quality review above.

**Action plan (2026-09-21):** a full review found release blockers. Phase 1 of
[`docs/action-plan.md`](action-plan.md) is implemented (2026-09-22, see §7); what remains of P1-08 is step 1
below. Of Phase 2, the debugger items are done (2026-09-23: D1, P2-02, P2-03, P2-09 — ADR-010) and so is lint
while typing (2026-09-23: P2-06 — ADR-011); the rest follows the release. Each item lists its files, the fix and
the tests that prove it.

1. **Release:** `v1.0.0` is published. `v2.0.0` is prepared on `release/2.0.0` (see §7): merge it through a PR
   with green CI, tag `v2.0.0-rc.1` to check the published files, then tag `v2.0.0`, and afterwards move `main` to
   `2.1.0-SNAPSHOT`.
2. **Click through the debugger in the running IDE:** F5 on a new DOS project stops on the first line and
   highlights it, F10/F11/Shift+F11 step, F6 pauses an endless loop, the Disassembly tab follows, and the
   Debugger dropdown in New Project and Properties saves the choice. The automated tests cover the pipeline and a
   whole emulator session; only the clicking still needs a person.
3. **Click through the live validation:** type `MUV AX, 1` in a DOS project and check that only `MUV` is
   underlined with a wavy red line, that the hover suggests `MOV`, that correcting the word clears the mark
   without a build, and that `BSWAP` and `MOVZX` are now coloured and never underlined. Check both themes and
   both languages, since the wave takes its colour from a theme token.
4. **Student feedback:** have a class build, run and debug the examples following `docs/user-guide.md`; turn every
   confusing step into a guide fix or an issue.
5. **Known limits to consider next:** the instruction catalog covers 298 instructions across 18 families including x87, SETcc, CMOVcc, MMX, SSE, SSE2, AVX/AVX2 outlines, and system opcodes; the built-in emulator focuses on 8086 baseline and has no DOS file services or graphics output; native programs link only `kernel32`; on Linux the window controls are unverified on a real desktop and there is no packaged build; under GDB on Linux the program's input is empty; macOS is untested; the explorer shows every file, including `.idearm/`.

### Notes for future AI agents and contributors:
- Always preserve the N-layer architecture (ADR-007):
  - L1 (Presentation: CLI, GUI) -> L2 (Application) -> L3 (Domain) <- L4 (Infrastructure).
  - Never import JavaFX in Domain, Application, or Infrastructure.
  - Never put concrete file I/O or process spawning in the Domain.
  - In the desktop app, only `io.github.dinamo541.idearm.app.bootstrap` may name an adapter; views and view models
    receive ports (`WorkbenchServices`). `PresentationArchitectureTest` fails the build otherwise.
  - View models publish `Message` keys, never finished sentences, so both languages switch at runtime.
  - Keep all code, comments, identifiers, tests, and documentation in English.
  - UI remains 100% bilingual (EN/ES) with key parity in `messages_en.properties` and `messages_es.properties`.
  - Run `mvn clean test` across the root to verify all submodules pass before finishing any phase.

---

## 11. Open questions for the user

- Whether native programs should link more libraries than `kernel32` (for example `user32` or `msvcrt`).
- The final product name ("IDEARM" may suggest the ARM architecture) and whether module names keep the GitHub
  handle (`dinamo541` triggers a javac warning).
- The decisions still open in [`docs/action-plan.md`](action-plan.md) §0: building while a program runs, the
  charset for new DOS files, and a real console for the Terminal. (D1, the default DOS debugger, and D3, the
  fallback charset, are decided; git, the v1.0.0 tag and WiX were settled with the 1.0.0 release.)
