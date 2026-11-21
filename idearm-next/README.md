# idearm-next

The Rust and React rewrite of IDEARM (ADR-017). The Java modules in the repository root remain the shipped
product and the reference for behaviour until this reaches parity.

## Layout

```
idearm-next/
├── Cargo.toml                 workspace; every folder under crates/ joins automatically
├── crates/
│   ├── idearm-contract/       wire types, command names and event channels shared with the frontend
│   └── idearm-domain/         domain model, rules and ports; no I/O
└── app/
    ├── src/                   React and TypeScript frontend
    │   └── contract/          api.ts (typed commands and events) and generated/ (from idearm-contract)
    └── src-tauri/             Tauri shell: registers the commands and maps domain types to wire types
```

Planned crates and the Java modules they replace:

| Crate | Replaces |
|---|---|
| `idearm-domain` | `idearm-domain` |
| `idearm-language` | `idearm-language` |
| `idearm-application` | `idearm-application` |
| `idearm-emu8086` | `idearm-emu8086` |
| `idearm-infrastructure`, `idearm-toolchain-dos`, `idearm-toolchain-nasm` | the modules of the same name |
| `idearm-cli` | `idearm-cli` |

## Commands

Run from `idearm-next/` unless noted.

- Test one crate: `cargo test -q -p <crate>`
- Regenerate the TypeScript contract: `cargo test -q -p idearm-contract`
- Type-check and build the frontend: `pnpm build` (in `app/`)
- Run the app: `pnpm tauri dev` (in `app/`)
- Build the executable without an installer: `pnpm tauri build --debug --no-bundle` (in `app/`)

## Rules

- Domain crates have no I/O, no Tauri and no dependency on `idearm-contract`.
- The frontend reaches the backend only through `app/src/contract/api.ts`.
- Never edit `app/src/contract/generated/`. Change the Rust type and regenerate.
- A crate declares its own dependencies; only what several crates share goes in the workspace table.
- A crate is done when the Java tests of the module it replaces are ported and pass.
- Every UI string exists in English and Spanish.
