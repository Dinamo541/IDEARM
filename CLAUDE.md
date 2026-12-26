# IDEARM

Desktop IDE for learning, building and debugging x86 Assembly, written in Rust, React and Tauri 2 (ADR-017). The Java and JavaFX application it replaced, IDEARM 2.x, is kept by the tag `v2-java-final`.

## Commands

From the repository root:

- All tests: `cargo test --workspace -q`
- One crate: `cargo test -q -p <crate>`
- Tests with local tools: `cargo test -q -p idearm-cli --test local_tools -- --include-ignored`
- Regenerate the TypeScript contract: `cargo test -q -p idearm-contract`
- Format and lint: `cargo fmt --all --check` and `cargo clippy --workspace --all-targets`
- Command line: `cargo run -q -p idearm-cli -- <command>`

From `app/`:

- Frontend: `pnpm build` and `pnpm test`
- Workbench in a browser against the mock backend: `pnpm dev`
- Run the app: `pnpm tauri dev`
- Build the installer: `pnpm tauri build`

## Crates

`crates/` holds `idearm-domain`, `idearm-language`, `idearm-application`, `idearm-infrastructure`, `idearm-toolchain-dos`, `idearm-emu8086`, `idearm-toolchain-nasm`, `idearm-cli` and `idearm-contract`. `app/src` is the React and TypeScript frontend and `app/src-tauri` is the Tauri shell.

## Rules

- Write code, comments, docs, scripts, file names and commit messages in English.
- Every UI string goes into `app/src/i18n/en.json`, the source, and the other languages follow its keys: `es.json`, `pt-BR.json`, `it.json`, `de.json`, `ja.json`, `ru.json` and `fr.json` get the same key (ADR-027; `docs/dev/translations.md`). Those files are the UI's only text that is not English.
- `docs/prompts/` and `docs/academic-assistant/` are in Spanish on purpose. Do not translate them.
- Dependency direction: `Presentation → Application → Domain ← Infrastructure`. No Tauri or React below Presentation and no I/O in the Domain.
- Add assembler-specific behavior through providers and adapters, never with `if assembler == TASM`.
- A new command of the backend goes into the contract crate and into `app/src-tauri/src/commands.rs`.
- Keep proprietary tools out of the repo, CI and installer, and never download them.
- Files the IDE creates use lower-case extensions. Names the user types keep their spelling.
- Prove technical hypotheses before code depends on them, and mark unknowns explicitly.
- Do not overengineer: create a crate when its first type exists.

## Project docs

Start with `docs/product/vision.md`, which says what the product must be, and `docs/product/roadmap.md`, which says the order of the work and how an orchestrator session runs it.

`PLAN.md` is the entry point, at most 250 lines: rules (§2), key decisions (§3), architecture (§4), repository map (§5), machine facts (§6) and the latest status entries (§7). The rest lives in `docs/`:

- `docs/dev/verified-facts.md`: facts already proven, which should not be re-investigated
- `docs/dev/build.md`: build and run commands
- `docs/dev/architecture.md`: the Rust crates and the contract
- `docs/user/`: user guide, troubleshooting and shortcuts
- `docs/history/`: archive, not current guidance; `plan-history.md` holds the older `PLAN.md` status entries and handoff notes

At the end of a work session, add a dated entry at the top of `PLAN.md` §7, tick the roadmap boxes whose checks passed, and record new decisions as ADRs in `docs/adr/`. Keep `PLAN.md` within 250 lines by moving its oldest entries to `docs/history/plan-history.md`.

After moving or renaming a doc, run `node scripts/check-doc-links.cjs`; it must report no missing link.
