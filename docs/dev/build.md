# How to build and run

IDEARM is one product: the Rust, React and Tauri application (ADR-017). The Rust commands run from the
repository root and the frontend ones from `app/`. The Java application it replaced (2.x) and its Maven
commands are in the tag `v2-java-final`.

## Commands

From the repository root:

- Test everything: `cargo test --workspace -q`
- Test one crate: `cargo test -q -p <crate>`
- Tests that need local tools (TASM, MASM, NASM, DOSBox, gcc, GDB): add `-- --ignored`
- Run the command line: `cargo run -q -p idearm-cli -- --help`
- Regenerate the TypeScript contract: `cargo test -q -p idearm-contract`
- Check the formatting: `cargo fmt --all --check`

From `app/`:

- Install the frontend's packages: `pnpm install`
- Type-check and build the frontend: `pnpm build`
- Test the frontend: `pnpm test`
- Try the workbench in a browser against the mock backend: `pnpm dev`
- Run the app: `pnpm tauri dev`
- Regenerate the icons after changing a logo source in `app/src/assets/logo/`: `node scripts/make-icons.mjs`
  (ADR-022)
- Build the executable without an installer: `pnpm tauri build --debug --no-bundle`
- Build the packages for the system you are on: `pnpm tauri build`. On Windows,
  `pnpm tauri build --bundles msi` builds the installer; the MSI lands in `target/release/bundle/msi/` at
  the repository root. On Linux, `pnpm tauri build --bundles appimage,deb` builds the AppImage and the
  `.deb`, as the workflows in `.github/workflows/` do.
- Share the executable without the installer: copy `target/release/idearm-app.exe` together with
  `target/release/WebView2Loader.dll`. Built with the `windows-gnu` toolchain, the executable alone ends at
  once with `0xC0000135` (DLL not found); the MSI installs both
  ([verified facts](verified-facts.md), "Packaging of the Rust app").

Other commands:

- Refresh the third-party notices after a dependency changes: `node scripts/third-party-notices.cjs` (at the
  repository root, after `pnpm install` in `app/`). It writes `THIRD-PARTY-NOTICES.txt` at the root from
  Cargo's metadata and `node_modules`: the crates and npm packages inside the app, the font, and their license files.
  `--check` exits 1 when the file is out of date. The three packages carry the file and `LICENSE` as
  resources (`bundle.resources` in `tauri.conf.json`).

The checks the roadmap runs before a phase is closed are `cargo test --workspace -q` from the repository root,
and `pnpm build` and `pnpm test` from `app/`
([roadmap](../product/roadmap.md), "How to run this plan").

The product was proven on Windows 11 with the `stable-x86_64-pc-windows-gnu` toolchain (1.100.0) and MSYS2
UCRT64 gcc 16.1 (ADR-017). The MSI builds here (ADR-024, ADR-028); the Linux build and its two bundles
are built on GitHub's Ubuntu runners, and the `.deb` was checked by hand in an Ubuntu VM
([roadmap](../product/roadmap.md), phase 7).

## Documentation

- Check the Markdown links of the repository: `node scripts/check-doc-links.cjs`. It lists every link or
  image that points at a missing local file and exits with 1 when it finds one.
