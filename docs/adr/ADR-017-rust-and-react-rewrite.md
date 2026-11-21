# ADR-017: Rewrite IDEARM in Rust and React

Date: 2026-11-20. Status: accepted, in progress. Supersedes ADR-001 and ADR-005 once the rewrite reaches
parity; until then the Java application stays the shipped product and the behavioural reference.

## Context

The user asked to move IDEARM off Java/JavaFX to a stack that is more usual for an IDE, with a simpler and
more intuitive interface, keeping what the program does. Two routes were considered: a fork of Visual Studio
Code, or a new desktop shell around the editor VS Code uses.

## Decision

- **Shell:** Tauri 2. **Frontend:** React and TypeScript with the Monaco editor. **Logic:** Rust.
- A VS Code fork is rejected: it means maintaining a very large Electron/TypeScript codebase, and it would
  not put the backend in Rust. Monaco gives the same editing experience without the fork.
- The rewrite lives in `idearm-next/` and the Java modules are left untouched until parity.
- The N-layer rule of ADR-007 carries over: domain crates hold no I/O and no UI, tool families stay behind
  providers, and assembler-specific behaviour never becomes a conditional on the assembler.
- `idearm-contract` is the only thing the frontend and backend share. Its Rust types generate the
  TypeScript ones, and the domain crates do not depend on it; the Tauri shell maps between them.
- A module is done when its Java tests are ported and pass under `cargo test`.

## Evidence (2026-11-20, Windows 11, `stable-x86_64-pc-windows-gnu` 1.100.0, MSYS2 UCRT64 gcc 16.1)

- `cargo test -p idearm-contract` passes and writes the TypeScript bindings.
- `pnpm tauri build --debug --no-bundle` builds `idearm-app.exe`, and it opens a window titled `IDEARM`
  with its WebView2 processes running.
- With the scaffold's default `crate-type = ["staticlib", "cdylib", "rlib"]` the link fails on this
  toolchain with `export ordinal too large`. The `cdylib` is only for mobile targets, so it is removed.

## Not yet proven

- That the frontend renders the reply of `app_info`: the window was checked, its contents were not.
- Monaco inside the Tauri WebView, including its web workers.
- Release bundling (MSI/NSIS) and a Linux build.

## Consequences

- `CLAUDE.md`, `PLAN.md` §3–§5 and §10, the CI workflows and the release packaging describe the Java
  product and must change when the rewrite becomes the product.
- The 53 tool-output fixtures in `fixtures/` and the sample projects in `examples/` are reused as they are.
