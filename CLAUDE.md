# IDEARM

Desktop IDE for learning, building and debugging x86 Assembly. The product is being rewritten in Rust, React and Tauri in `idearm-next/` (ADR-017). The Java 25 and JavaFX application, a multi-module Maven project, is frozen at 2.x until the rewrite reaches parity.

## Commands: Rust rewrite (`idearm-next/`)

- All tests: `cargo test --workspace -q`
- One crate: `cargo test -q -p <crate>`
- Tests with local tools: `cargo test -q -p idearm-cli --test local_tools -- --include-ignored`
- Regenerate the TypeScript contract: `cargo test -q -p idearm-contract`
- Frontend, in `app/`: `pnpm build` and `pnpm test`
- Workbench in a browser against the mock backend: `pnpm dev` (in `app/`)
- Run the app: `pnpm tauri dev` (in `app/`)

## Commands: Java application

- Compile: `mvn -q compile` (not `-o`: the enforcer plugin is not in the local Maven cache yet)
- One test: `mvn -q -pl <module> -am test -Dtest=<Class> -Dsurefire.failIfNoSpecifiedTests=false`
- Default tests, without TASM, MASM, NASM or DOSBox: `mvn test`
- Standard checks before submitting: `mvn verify`
- Tests with local tools: `mvn test -Plocal-tools`
- Run the app: `mvn -f idearm-app/pom.xml javafx:run`
- After changing another module, run first: `mvn -pl idearm-app -am install -DskipTests`
- Smoke run: `$env:IDEARM_SMOKE = '1'; mvn -f idearm-app/pom.xml javafx:run`

## Modules

`idearm-domain`, `idearm-language`, `idearm-application`, `idearm-infrastructure`, `idearm-toolchain-dos`, `idearm-emu8086`, `idearm-toolchain-nasm`, `idearm-cli` and `idearm-app`.

## Rules

- Write code, comments, docs, scripts, file names and commit messages in English.
- Every UI string of the Rust app goes into `app/src/i18n/en.json`, the source, and the other languages follow its keys: `es.json`, `pt-BR.json`, `it.json`, `de.json`, `ja.json`, `ru.json` and `fr.json` get the same key (ADR-027; `docs/dev/translations.md`). The Java app has `messages_en.properties` and `messages_es.properties`. Those files are the UI's only text that is not English.
- `docs/prompts/` and `docs/academic-assistant/` are in Spanish on purpose. Do not translate them.
- Dependency direction: `Presentation → Application → Domain ← Infrastructure`. No JavaFX below Presentation and no I/O in the Domain.
- Add assembler-specific behavior through providers and adapters, never with `if assembler == TASM`.
- Keep proprietary tools out of the repo, CI and installer, and never download them.
- Files the IDE creates use lower-case extensions. Names the user types keep their spelling.
- Prove technical hypotheses before code depends on them, and mark unknowns explicitly.
- Do not overengineer: create a module when its first class exists.

## Project docs

Start with `docs/product/vision.md`, which says what the product must be, and `docs/product/roadmap.md`, which says the order of the work and how an orchestrator session runs it.

`PLAN.md` is the entry point, at most 250 lines: rules (§2), key decisions (§3), architecture (§4), repository map (§5), machine facts (§6) and the latest status entries (§7). The rest lives in `docs/`:

- `docs/dev/verified-facts.md`: facts already proven, which should not be re-investigated
- `docs/dev/build.md`: build and run commands of both products
- `docs/dev/architecture.md`: the Rust crates and the contract
- `docs/user/`: user guide, troubleshooting and shortcuts
- `docs/history/`: archive, not current guidance; `plan-history.md` holds the older `PLAN.md` status entries and handoff notes

At the end of a work session, add a dated entry at the top of `PLAN.md` §7, tick the roadmap boxes whose checks passed, and record new decisions as ADRs in `docs/adr/`. Keep `PLAN.md` within 250 lines by moving its oldest entries to `docs/history/plan-history.md`.

After moving or renaming a doc, run `node scripts/check-doc-links.cjs`; it must report no missing link.
