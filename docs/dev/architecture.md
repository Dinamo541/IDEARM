# Architecture

This file describes IDEARM 3: the Rust crates under `crates/`, and the React frontend and the Tauri shell in
`app/`. The rewrite from Java was decided in [ADR-017](../adr/ADR-017-rust-and-react-rewrite.md). The Java
application it replaced (2.x) is in the tag `v2-java-final`; its layers were set by
[ADR-007](../adr/ADR-007-n-layer-architecture.md), which still rules this code.

## Stack

- **Shell:** Tauri 2.
- **Frontend:** React and TypeScript with the Monaco editor.
- **Logic:** Rust.

A VS Code fork was rejected: it means maintaining a very large Electron/TypeScript codebase, and it would not
put the backend in Rust. Monaco gives the same editing experience without the fork.

## Layout

```
IDEARM/
├── Cargo.toml                 workspace; every folder under crates/ joins automatically
├── crates/
│   ├── idearm-contract/       wire types, command names and event channels shared with the frontend
│   ├── idearm-domain/         domain model, rules and ports; no I/O
│   ├── idearm-language/       lexer, parser, symbol index, instruction catalog, linter, knowledge base
│   ├── idearm-application/    use cases: build, run, debug, clean, create, import, package, editor, knowledge
│   ├── idearm-infrastructure/ adapters: persistence, workspace, tool registry, processes, terminal, GDB
│   ├── idearm-toolchain-dos/  TASM and MASM through DOSBox, with Turbo Debugger and CodeView
│   ├── idearm-toolchain-nasm/ NASM with the GNU linker
│   ├── idearm-emu8086/        8086 emulator, loaders, DOS/BIOS services, source map, debug session
│   └── idearm-cli/            the headless `idearm` binary; `src/composition.rs` wires every provider
└── app/
    ├── src/                   React and TypeScript frontend
    │   └── contract/          api.ts (typed commands and events) and generated/ (from idearm-contract)
    └── src-tauri/             Tauri shell: registers the commands and maps domain types to wire types
```

Every module of the Java product except `idearm-app` had its crate; the React frontend and the Tauri shell
in `app/` took the place of `idearm-app`.

## Layers

The N-layer rule of ADR-007 carries over:

- domain crates hold no I/O and no UI;
- tool families stay behind providers;
- assembler-specific behaviour never becomes a conditional on the assembler.

Domain crates have no Tauri and no dependency on `idearm-contract`. A crate declares its own dependencies;
only what several crates share goes in the workspace table.

## The contract

`idearm-contract` is the only thing the frontend and the backend share.

- It holds the wire types, the command names (`src/commands.rs`) and the event channels (`src/events.rs`).
  Every type crosses the Tauri bridge as JSON.
- Its Rust types generate the TypeScript ones: `cargo test -q -p idearm-contract` writes them to
  `app/src/contract/generated/`. Never edit that folder; change the Rust type and regenerate.
- The frontend reaches the backend only through `app/src/contract/api.ts`.
- The domain crates do not depend on the contract. The Tauri shell in `app/src-tauri/` maps between domain
  types and wire types.

## Composition

`idearm-cli/src/composition.rs` wires every provider for the command line. The Tauri shell works over a copy
of that composition root (`PLAN.md` §7, vertical slice of 2026-11-24).

## The Tauri shell

`app/src-tauri/src/` has two parts:

- `commands.rs` holds the functions Tauri calls, one per command of the contract, and `lib.rs` registers
  them. A command only hands its arguments to the backend.
- `backend/` holds what each command does: the composition root, the running tasks and terminals, and the
  mapping to the wire types. Nothing in it may name `tauri`.

The tests of the shell are the unit tests under `backend/`, and they run from `app/src-tauri/tests/backend.rs`,
which compiles that folder on its own. Built into the library they would link Tauri's dialogs, and on Windows
such a test program does not start without the manifest of the application. One of those tests fails when a
command of the contract is not registered.

### The start of the app

The window is created hidden, with the colour of the theme last used (`startup.rs`; the colour is kept in
`window-background.json` of the settings folder, because the theme itself lives in the page's storage). It is
placed, sized and maximized while hidden. `index.html` carries a skeleton of the workbench and loads
`tokens.css`, `skeleton.css` and `public/startup-theme.js` before the app's bundle, so the first paint needs no
script of the app; `public/startup-shown.js` then calls `startup_painted` and the shell shows the window. React
replaces the skeleton when the workbench is drawn, and the Explorer and the editor keep placeholders until
the last session is back (`starting` in the store). Then the page calls `startup_ready` and the shell writes
both times to the session log. A page that never calls is shown anyway after four seconds. Neither time
waits for the screen: `state/startupPaint.ts` reads the browser's paint entries and calls
`startup_presented`, which logs when the first frame and the first text were on the screen.

## When a crate is done

A crate was done when the Java tests of the module it replaced were ported and passed under `cargo test`.
Every UI string exists in `en.json` and in every other language file ([translations](translations.md)).

## What ADR-017 left to prove

The [roadmap](../product/roadmap.md) says which phase settled each one:

- The emulator's source map, debugger engine and debug session were rebuilt from the Java tests and
  documents, so behaviour the tests do not cover may differ. The comparison of 2026-11-27 with the Java
  `debug` package left the differences listed in roadmap phase 3, package E.
- The `cfg(unix)` code in `idearm-infrastructure` had never been compiled: it compiles and its tests run on
  Linux in CI since roadmap phase 7.
- Release bundling and a Linux build: the MSI, the AppImage and the `.deb` are built since roadmap phase 7
  (ADR-024, ADR-028).
