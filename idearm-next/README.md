# idearm-next

The Rust and React rewrite of IDEARM, decided in
[ADR-017](../docs/adr/ADR-017-rust-and-react-rewrite.md): a Tauri 2 shell, a React and TypeScript frontend
with the Monaco editor, and the logic in Rust crates. The Java modules in the repository root remain the
shipped product and the reference for behaviour until this reaches parity.

What the product must be is in [`docs/product/vision.md`](../docs/product/vision.md), and the order of the
work in [`docs/product/roadmap.md`](../docs/product/roadmap.md).

## What the app does today

- **Workbench.** A frameless window with an integrated title bar
  ([ADR-020](../docs/adr/ADR-020-frameless-window-and-integrated-title-bar.md)) and a VS Code-like layout
  ([ADR-021](../docs/adr/ADR-021-vs-code-look.md)): explorer, outline, editor tabs, breadcrumbs, command
  palette, bottom panel and status bar (`app/src/workbench/`, `app/src/panels/`).
- **Editor.** Monaco with an assembly language definition, completion, hover, document symbols and
  diagnostics shown as markers (`app/src/editor/`).
- **Build and one-click Run.** Run (`Ctrl+F5`), Debug (`F5`) and Build (`F7`) act on the active file. A file
  opened on its own runs as an implicit project
  ([ADR-019](../docs/adr/ADR-019-implicit-projects.md)); when IDEARM cannot classify it, it asks how to
  build it (`app/src/run/`).
- **Debugger.** Breakpoints, stepping, pause and continue, with views for registers and flags, memory, the stack, the
  call stack and the disassembly; registers that changed are highlighted (`app/src/panels/DebugPanel.tsx`,
  `DebugViews.tsx`).
- **Integrated terminal.** A real shell on a pseudo-terminal (`portable-pty`: ConPTY on Windows), drawn by
  xterm.js ([ADR-018](../docs/adr/ADR-018-pseudo-terminal-and-xterm.md); `app/src/terminal/`).
- **Academic Center.** Search and browsing of the knowledge base, with the reference works behind each
  entry (`app/src/academic/`).
- **Themes and languages.** Dark, light and Midnight themes (`app/src/styles/tokens.css`), and every UI
  text in English and Spanish (`app/src/i18n/`).
- **Command line.** The headless `idearm` binary in `crates/idearm-cli/`.

## What is proven and what is not

The automatic checks pass: the Rust tests, `pnpm build` and `pnpm test`. The roadmap's "Where we are" table
has the latest counts.

No one has checked the app by hand yet. ADR-018, ADR-020 and ADR-021 are still **Proposed**: only the
automatic part of their proofs passed. They become accepted once the owner runs
[`docs/dev/hand-check.md`](../docs/dev/hand-check.md) and its steps pass (roadmap phase 5).

## What is not there yet

See the [roadmap](../docs/product/roadmap.md), phases 5 to 8: the owner's check and its fixes, parity with
the Java product, CI with packaging and Linux, and the move of this folder to the repository root as 3.0.0.

## Where things are

- [`docs/dev/architecture.md`](../docs/dev/architecture.md): the crates, the layers, the contract between
  the frontend and the backend, the Tauri shell, and the rules that go with them.
- [`docs/dev/build.md`](../docs/dev/build.md): the commands to test, build and run.
- [`docs/dev/verified-facts.md`](../docs/dev/verified-facts.md): facts already proven.
- [`docs/adr/`](../docs/adr/): the decisions.
