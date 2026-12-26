# ADR-028: Packages and continuous integration for 3.0.0

Date: 2026-12-04. Status: Accepted (owner, 2026-12-04). It applies to the Rust rewrite and completes
[ADR-024](ADR-024-msi-installer-with-a-numeric-version.md).

## Context

Roadmap phase 7 left three things to the owner: which Linux package the product ships, whether the Rust
code is built and tested by a hosted service, and where the installed app is checked on a clean machine.

## Decision

- **Packages.** Windows gets the MSI of ADR-024. Linux gets an AppImage and a `.deb`. No other bundle is
  built (no NSIS, no RPM, no macOS bundle).
- **CI.** GitHub Actions builds and tests the Rust workspace and the frontend on `windows-latest` and
  `ubuntu-latest`: `cargo fmt --check`, `cargo test --workspace -q`, `pnpm test` and `pnpm build`. The
  tests that need TASM, MASM, DOSBox, GDB or another local tool stay ignored there. Proprietary tools are
  never downloaded (ADR-004). The Java workflow stays until phase 8.
- **Where the packages are built.** The MSI can be built on the owner's machine and by CI. The Linux
  bundles are built by CI only, and each run uploads them as artifacts; nothing on the owner's machine
  builds them.
- **The clean-machine check** of phase 7 is done by the owner in Windows Sandbox, following the steps of
  the hand check's section for it.

## Consequences

- `bundle.targets` in `tauri.conf.json` names `msi`, `appimage` and `deb` instead of `all`.
- The Linux bundles and the `cfg(unix)` code are proven only on GitHub: this machine cannot build them.
- A release workflow that publishes the packages is written in phase 8, when Rust becomes the product.
