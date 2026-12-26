# ADR-017: Rewrite IDEARM in Rust and React

Date: 2026-11-20. Status: done (3.0.0). Supersedes ADR-001 and ADR-005. The rewrite reached parity on
2026-12-11 and the Java application left the repository on 2026-12-26; the tag `v2-java-final` keeps it.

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

- Monaco 0.57, bundled by Vite, renders inside the Tauri WebView with its editor worker loaded from
  `http://tauri.localhost/assets/` and a clean console, checked through the WebView2 DevTools protocol in
  both `tauri dev` and the built executable. It needs a real CSP with `'unsafe-inline'` styles and
  `dangerousDisableAssetCspModification: ["style-src"]`, because Monaco injects `<style>` elements.
- The status bar shows the reply of `app_info` inside Tauri.
- The emulator port matches the Java one byte for byte over 1.4 million random CPU steps, 800,000
  disassemblies and 150,000 DOS/BIOS calls.

- 2026-11-24: the CP437, CP850 and windows-1252 tables in `idearm-domain` equal the ones OpenJDK 25.0.3
  and Python's codecs produce, and a test pins them.
- 2026-11-24: with local tools, the Rust `idearm` binary builds and cleans `examples/hello` with TASM, runs
  a DOS program in DOSBox with exit code 7, and builds, runs, debugs with GDB and packages a NASM Windows
  project. Packaging a DOS project fails: there is no DOS packager yet.

## Not yet proven

- The emulator's source map, debugger engine and debug session were rebuilt from the Java tests and
  documents, not from the Java source, so behaviour the tests do not cover may differ. The Java `debug`
  packages are still unread: a permission rule on the development machine denies folders named `Debug`.
- The `cfg(unix)` code in `idearm-infrastructure` has never been compiled.
- Nobody has opened the workbench since wave 2 changed it; the new panels and commands are proven by
  compilation and unit tests only.
- Release bundling (MSI/NSIS) and a Linux build.

## Consequences

- `CLAUDE.md`, `PLAN.md` §3–§5 and §10, the CI workflows and the release packaging describe the Java
  product and must change when the rewrite becomes the product.
- The 53 tool-output fixtures in `fixtures/` and the sample projects in `examples/` are reused as they are.
