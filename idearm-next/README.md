# idearm-next

The Rust and React rewrite of IDEARM (ADR-017). The Java modules in the repository root remain the shipped
product and the reference for behaviour until this reaches parity.

## Layout

```
idearm-next/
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

Every Java module except `idearm-app` has its crate. Still missing: the DOS distribution packager, and the
Tauri commands that serve the workbench (only `app_info` answers today).

## Commands

Run from `idearm-next/` unless noted.

- Test one crate: `cargo test -q -p <crate>`
- Tests that need local tools (TASM, MASM, NASM, DOSBox, gcc, GDB): add `-- --ignored`
- Run the command line: `cargo run -q -p idearm-cli -- --help`
- Regenerate the TypeScript contract: `cargo test -q -p idearm-contract`
- Type-check and build the frontend: `pnpm build` (in `app/`)
- Test the frontend: `pnpm test` (in `app/`)
- Try the workbench in a browser against the mock backend: `pnpm dev` (in `app/`)
- Run the app: `pnpm tauri dev` (in `app/`)
- Build the executable without an installer: `pnpm tauri build --debug --no-bundle` (in `app/`)

## Rules

- Domain crates have no I/O, no Tauri and no dependency on `idearm-contract`.
- The frontend reaches the backend only through `app/src/contract/api.ts`.
- Never edit `app/src/contract/generated/`. Change the Rust type and regenerate.
- A crate declares its own dependencies; only what several crates share goes in the workspace table.
- A crate is done when the Java tests of the module it replaces are ported and pass.
- Every UI string exists in English and Spanish.
