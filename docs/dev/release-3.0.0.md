# Release 3.0.0: the steps of roadmap phase 8

Written on 2026-12-04, before any of it was done. **Executed on 2026-12-26, in local commits: steps 0 and
3 to 7. Not executed: steps 1, 2, 8, 9 and 10.** What differed from the text below is in `PLAN.md` §7. Every step marked
**owner's yes** changes something that is hard to take back (a tag, a deletion, a push, a release): the
session asks first and waits for the answer, once per step.

The commands are for Git Bash at the repository root, on `feature/rust-react-migration`. What a step
says about GitHub Actions was read from the workflow files, not tried.

## Facts the steps rely on (2026-12-04)

| Fact | Value |
|---|---|
| `main`, and the tag `v2.0.0-rc.1` | `f19f70566cfb6eb124b88eb715f970d3c1a9f2ee`; its `pom.xml` already says `2.0.0` |
| Last commit that changed Java code | `716bccc0e8201f4ecbed9d806a433ffae71e1cfd` (2026-11-27), on the feature branch |
| Commit for the tag `v2-java-final` | `5cb7325113f77055fb1b4611c8df62cc563d97e2` (2026-12-26): the branch's head right before step 3's commit. The tag is not created yet |
| Java code on the branch against `main` | 110 files differ: work done after `v2.0.0-rc.1` that no release has |
| Tags on `origin` | `v1.0.0`, `v2.0.0-rc.1`, `archive/develop-vscode-2026-look`, `archive/java-visual-smoke-fixture` |
| `release.yml` | Runs from the workflow file **of the tagged commit**. Since 2026-12-04 only a tag matching `v[0-9]*` starts it; at `f19f705` it is still every tag that starts with `v` |

## 0. Before starting

- Phases 6 and 7 are closed in `docs/product/roadmap.md`: the hand check has no open step that blocks, the
  Rust workflow is green on GitHub on Windows and Linux, and the clean-machine check (hand check M1 to
  M14) passed.
- `git status --short` prints nothing, and `cargo test --workspace -q`, `pnpm test` and `pnpm build` are
  green.
- Keep a way back that needs no remote:

  ```bash
  git branch backup/pre-3.0.0
  ```

  Undo of any local step below: `git reset --hard backup/pre-3.0.0` (it discards the commits made since;
  ask the owner before running it). Delete the branch only after `v3.0.0` is released.

## 1. Tag `v2.0.0` (owner's yes, twice: the tag and its push)

**Not done, by the owner's decision of 2026-12-26: `v2.0.0` is not tagged or published.** `v2.0.0-rc.1`
stays the last release of the Java product. What follows is kept as it was written.

The Java product 2.0.0 is the commit `v2.0.0-rc.1` points at; nothing was released after it.

```bash
git tag -a v2.0.0 f19f70566cfb6eb124b88eb715f970d3c1a9f2ee -m "IDEARM 2.0.0, the Java product"
git push origin v2.0.0
```

- **Consequence to accept before the push:** the tag starts the Release workflow of that commit, which
  builds the Java packages and **publishes the GitHub release 2.0.0**. Its check "the tag matches the
  project version" passes, since `pom.xml` says `2.0.0`.
- Check: `git rev-parse v2.0.0^{commit}` prints `f19f7056...`; on GitHub the Release run is green and the
  release has the MSI, the portable zip, the `.deb` and the `.tar.gz`.
- Undo: `git tag -d v2.0.0`; if pushed, `git push origin :refs/tags/v2.0.0` and delete the release on
  GitHub (`gh release delete v2.0.0`). People who already downloaded it keep it.

## 2. Tag `v2-java-final` (owner's yes, twice)

The tag keeps the last tree that still holds the Java product, with the 110 files changed after 2.0.0.
That is the branch's head **right before step 3's commit**, not `716bccc`: later commits changed only the
Rust product and the docs, and the tag should keep the docs that describe both.

Step 3 was done on 2026-12-26 before this tag, so the tag names its commit, written in the table above:

```bash
git tag -a v2-java-final 5cb7325113f77055fb1b4611c8df62cc563d97e2 -m "Last commit with the Java product (frozen at 2.x, ADR-017)"
git push origin v2-java-final
```

- **Corrected on 2026-12-26, from the file, not tried:** the tag does start the Release workflow of the
  tagged commit, because its pattern `v[0-9]*` matches `v2-java-final` (`v`, a digit, then anything). The
  run tests the Java product, and then its step "Check that the tag matches the project version" fails
  both package jobs, since the tag is neither `v2.0.0` nor starts with `v2.0.0-`. The job that publishes
  needs them, so it is skipped: a red run and no release. Check on GitHub that no release was created.
- Check: `git ls-tree --name-only v2-java-final | grep -c '^pom.xml$'` prints `1`.
- Undo: `git tag -d v2-java-final`; if pushed, `git push origin :refs/tags/v2-java-final`.

## 3. Remove the Java product (owner's yes)

```bash
git rm -r -q pom.xml idearm-app idearm-application idearm-cli idearm-domain idearm-emu8086 \
  idearm-infrastructure idearm-language idearm-toolchain-dos idearm-toolchain-nasm spikes \
  scripts/package-native.ps1
git commit -m "Remove the Java product: the tag v2-java-final keeps it"
```

- Stays: `examples/`, `fixtures/` and `docs/` (the Rust tests read all three), `scripts/` except the
  packager, `LICENSE`, `CONTRIBUTING.md`. The Java jobs of `ci.yml` and `release.yml` go in step 5.
- The untracked folders `target/`, `dist/` and `scratch/` at the root are Maven's and the owner's: do not
  delete them without asking. `target/` must be gone or renamed before step 4, which puts Cargo's there.
- Check: `git ls-files | grep -c '\.java$'` prints `0`; in `idearm-next/`, `cargo test --workspace -q`
  is still green (it proves no Rust test read a Java file).
- Undo: `git revert HEAD`, or the reset of step 0.

## 4. Move `idearm-next/` to the root (owner's yes)

```bash
git mv idearm-next/Cargo.toml idearm-next/Cargo.lock idearm-next/.cargo idearm-next/crates idearm-next/app .
git rm -q idearm-next/.gitignore idearm-next/README.md   # after copying what they say into the root's files
```

Then fix what named the old place, and commit everything as one move:

- **Paths out of a crate lose one `..`.** List them with
  `git grep -nE '\.\./\.\./\.\./(examples|fixtures|docs)|\.\./\.\./\.\./\.\./\.\./docs|"\.\.", "\.\.", "\.\.", "fixtures"|join\("\.\./\.\./\.\."\)' -- crates`.
  On 2026-12-04 that is nine places: `create.rs`, `local_tools.rs`, `emu8086/tests/common/mod.rs`,
  `emulator_debug_integration.rs`, `knowledge/sources.rs`, `suite/knowledge/corpus.rs`, `suite/linter.rs`,
  `suite/sources.rs` and `toolchain-dos/src/testing.rs`. The frontend's `../../../crates/...` globs stay
  as they are.
- `.github/workflows/rust.yml`: drop `idearm-next/` from every `working-directory`, `workspaces`,
  `cache-dependency-path` and artifact `path`.
- The root `.gitignore` gets `target/` and `node_modules/` if it lacks them.
- `scripts/check-doc-links.cjs` and every doc that says `idearm-next/`:
  `git grep -l 'idearm-next' -- . ':!docs/history' ':!docs/adr'` must end up empty (history and ADRs
  keep the old name on purpose).
- The untracked `idearm-next/target` and `idearm-next/app/node_modules` do not move with Git: run
  `pnpm install` in `app/` and let Cargo build again, then delete the empty `idearm-next/`.

- Check: `cargo test --workspace -q`, then in `app/` `pnpm test`, `pnpm build` and
  `pnpm tauri build --bundles msi`; `node scripts/check-doc-links.cjs` reports no missing link.
- Undo: `git revert HEAD`, or the reset of step 0.

## 5. Rewrite the docs, the scripts and the workflows for the Rust product

No owner's yes is needed to edit; the owner reviews the result in the pull request.

- `README.md`: what IDEARM 3 is, badges of the Rust workflow, install steps (from the user guide),
  screenshots, building from source.
- `CLAUDE.md`: one set of commands, the crates instead of the Maven modules, no Java rules (JavaFX,
  `messages_*.properties`, `mvn`).
- `PLAN.md` §3 to §5 and §10; `docs/dev/build.md`; `docs/dev/architecture.md`; `CONTRIBUTING.md`.
- `docs/user/user-guide.md`: drop the Java install table, "Starting IDEARM from source" with Maven and
  what section 10 says the new program replaced; keep section 10 as the note for people coming from 2.x.
- `scripts/idearm.ps1` and `scripts/idearm.sh` start the Rust command line (parity item P16), and the
  packages carry `idearm-cli` if the owner wants the command line installed.
- `THIRD-PARTY-NOTICES.txt`: the fonts, Lucide, Monaco, xterm.js and every Rust crate whose license asks
  for a notice.
- `.github/workflows/ci.yml` becomes the Rust workflow (delete the Java jobs, keep the file name the
  badges use). `release.yml` builds the MSI, the AppImage and the `.deb` from a `v*.*.*` tag, checks the
  tag against the version in `Cargo.toml`, and publishes them with `docs/release-notes/v3.0.0.md`.
- Check: `node scripts/check-doc-links.cjs`; `git grep -n -i 'maven\|javafx\|mvn ' -- . ':!docs/history' ':!docs/adr' ':!docs/release-notes'`
  shows only sentences about the past.
- Undo: `git revert` of the commits of this step.

## 6. Set the version to 3.0.0

Change `3.0.0-alpha.0` to `3.0.0` in `Cargo.toml` (`[workspace.package]`) and `app/package.json`; run
`cargo check --workspace` so `Cargo.lock` follows. `bundle.windows.wix.version` in `tauri.conf.json`
already says `3.0.0` and can then be removed (ADR-024 needed it only for the pre-release version).

- Check: `git grep -n '3.0.0-alpha' -- . ':!docs'` prints nothing; the MSI is named
  `IDEARM_3.0.0_x64_en-US.msi`; Help, About shows 3.0.0.
- Undo: `git revert HEAD`.

## 7. Close the decisions

- `docs/adr/ADR-017-rust-and-react-rewrite.md`: status "Done (3.0.0)".
- `ADR-001` and `ADR-005`: status "Superseded by ADR-017". `ADR-006`: a line that the Java bundles are
  gone and ADR-027 rules the UI languages.
- `docs/product/roadmap.md`: tick the boxes of phase 8 as each is done; `PLAN.md` §7 gets its entry.

## 8. Pull request (owner's yes for the push and for the merge)

```bash
git push origin feature/rust-react-migration
gh pr create --base main --title "IDEARM 3.0.0: the Rust, React and Tauri product" --body-file docs/release-notes/v3.0.0.md
```

- Check: the Rust workflow is green on both systems for the pull request, and its artifacts install (the
  MSI as in hand check M2; the `.deb` and the AppImage on a Linux machine).
- The owner merges. Sessions never merge.
- Undo before the merge: close the pull request. After it: `git revert -m 1 <merge commit>` on `main`,
  with the owner's yes.

## 9. Release `v3.0.0` (owner's yes, twice: the tag and its push)

```bash
git checkout main && git pull --ff-only
git tag -a v3.0.0 -m "IDEARM 3.0.0"
git push origin v3.0.0
```

- The new `release.yml` builds and publishes the three packages.
- Check: the release page has the MSI, the AppImage and the `.deb`; download the MSI and repeat hand
  check M2 to M4 with it.
- Undo: `gh release delete v3.0.0`, `git push origin :refs/tags/v3.0.0`, `git tag -d v3.0.0`. A published
  release may already have been downloaded: prefer a `v3.0.1` that fixes the problem.

## 10. On GitHub, with the owner's yes

A `v3.0` milestone; the labels editor, debugger, toolchain-dos, toolchain-nasm, academic-center and
terminal; issues for what remains (open hand-check steps, `user32` and `msvcrt` for native programs, a DOS
`.COM` profile, a checkbox in the Windows installer for the desktop shortcut (for 3.0.1), the domain gaps of phase 6, native review of the six machine-made translations); the
repository description and topics. Then delete `backup/pre-3.0.0` and the merged feature branch.
