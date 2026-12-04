# ADR-024: The Windows installer is an MSI with a numeric version

Date: 2026-12-04. Status: Accepted (owner, 2026-12-04). It applies to the Rust rewrite.

## Context

Tauri can bundle the Windows app as an MSI (WiX) or as an NSIS setup program. On 2026-12-01
`pnpm tauri build` compiled the `.exe` and then failed in the MSI bundle: the version `3.0.0-alpha.0` is
not valid for MSI ("pre-release identifier must be numeric-only"). The roadmap left the choice between a
version MSI accepts and the NSIS bundler to the owner.

## Decision

- The installer is an **MSI**. NSIS is not used.
- The official installer carries a **purely numeric version**, such as `3.0.0`, with no `-alpha` or
  `-beta` suffix. MSI accepts it.
- Until then the workspace keeps `3.0.0-alpha.0`, and `bundle.windows.wix.version` in
  `app/src-tauri/tauri.conf.json` gives the MSI the numeric `3.0.0`, so a development build can be bundled.
  The override is removed, or kept equal to the version, when the workspace version becomes numeric.

## Evidence (2026-12-04, Windows 11, WiX 3.14 already in Tauri's cache)

With the override, `pnpm tauri build --bundles msi` finished: candle and light ran and wrote
`target/release/bundle/msi/IDEARM_3.0.0-alpha.0_x64_en-US.msi` (7.37 MiB). The file name keeps the
workspace version; the override sets the version inside the package.

Not done: the MSI was not installed, and the version Windows shows for it was not read. Both belong to the
clean-machine check of roadmap phase 7.

## Consequences

- Two development builds have the same MSI version, so Windows treats the second as the same product
  version. Uninstall the first, or raise the override, before installing another.
- The Linux package and `THIRD-PARTY-NOTICES.txt` of the same roadmap item are still to do.
- WiX is a downloaded tool. It was already on this machine; on another one Tauri downloads it on the first
  bundle, which needs the owner's yes there (PLAN.md rule 8).
