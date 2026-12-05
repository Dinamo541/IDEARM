# How to build and run

IDEARM has two products in this repository until the rewrite reaches parity (ADR-017): the Java
application in the repository root, which is the shipped one, and the Rust and React rewrite in
`idearm-next/`. The Java commands come from the former `PLAN.md` §10 and the Rust ones from
[`idearm-next/README.md`](../../idearm-next/README.md).

## Rust and React rewrite (`idearm-next/`)

Run from `idearm-next/` unless noted.

- Test one crate: `cargo test -q -p <crate>`
- Tests that need local tools (TASM, MASM, NASM, DOSBox, gcc, GDB): add `-- --ignored`
- Run the command line: `cargo run -q -p idearm-cli -- --help`
- Regenerate the TypeScript contract: `cargo test -q -p idearm-contract`
- Type-check and build the frontend: `pnpm build` (in `app/`)
- Test the frontend: `pnpm test` (in `app/`)
- Try the workbench in a browser against the mock backend: `pnpm dev` (in `app/`)
- Run the app: `pnpm tauri dev` (in `app/`)
- Regenerate the icons after changing a logo source in `app/src/assets/logo/`: `node scripts/make-icons.mjs`
  (in `app/`, ADR-022)
- Build the executable without an installer: `pnpm tauri build --debug --no-bundle` (in `app/`)
- Build the Windows installer: `pnpm tauri build --bundles msi` (in `app/`); the MSI lands in
  `target/release/bundle/msi/`. The AppImage and the `.deb` are built by `.github/workflows/rust.yml` only.
- Share the executable without the installer: copy `target/release/idearm-app.exe` together with
  `target/release/WebView2Loader.dll`. Built with the `windows-gnu` toolchain, the executable alone ends at
  once with `0xC0000135` (DLL not found); the MSI installs both
  ([verified facts](verified-facts.md), "Packaging of the Rust app").
- Refresh the third-party notices after a dependency changes: `node scripts/third-party-notices.cjs` (at the
  repository root, after `pnpm install`). It writes `idearm-next/THIRD-PARTY-NOTICES.txt` from Cargo's metadata
  and `node_modules`: the crates and npm packages inside the app, the font, and their license files.
  `--check` exits 1 when the file is out of date. The three packages carry the file and `LICENSE` as
  resources (`bundle.resources` in `tauri.conf.json`).

The checks the roadmap runs before a phase is closed are `cargo test --workspace -q` from `idearm-next/`,
and `pnpm build` and `pnpm test` from `idearm-next/app/`
([roadmap](../product/roadmap.md), "How to run this plan").

The rewrite was proven on Windows 11 with the `stable-x86_64-pc-windows-gnu` toolchain (1.100.0) and MSYS2
UCRT64 gcc 16.1 (ADR-017). The MSI builds here (ADR-024, ADR-028); the Linux build and its two bundles are proven only by the first
green run of the Rust workflow on GitHub.

## Java application (repository root)

```powershell
mvn clean install                                              # product build (requires JDK 25+); rerun after changing any module before javafx:run
$env:IDEARM_SMOKE = '1'; mvn -f idearm-app/pom.xml javafx:run  # smoke run: shows the window, switches EN→ES, exits
Remove-Item Env:IDEARM_SMOKE; mvn -f idearm-app/pom.xml javafx:run
mvn -f idearm-app/pom.xml javafx:jlink                         # runtime image in idearm-app/target/idearm
mvn install -Plocal-tools                                      # plus the requires-tasm/-nasm/-dosbox tests with real tools
```

Visual smoke without touching your own recent history: set `IDEARM_USER_DATA_DIR` to a scratch folder together
with `IDEARM_VISUAL_SMOKE=<folder for screenshots>`.

Linux: the same Maven commands; `sh scripts/idearm.sh` is the CLI launcher. The CI Linux job
(`.github/workflows/ci.yml`) runs `xvfb-run -a mvn -B verify -DexcludedGroups=requires-tasm,requires-masm` with
apt's `nasm binutils gdb dosbox xvfb xauth`; `spikes/REPORT.md` has the Docker recipe used to reproduce it.

Spikes: every command with its parameters is listed in [`spikes/REPORT.md`](../../spikes/REPORT.md#how-to-reproduce).

## Documentation

- Check the Markdown links of the repository: `node scripts/check-doc-links.cjs`. It lists every link or
  image that points at a missing local file and exits with 1 when it finds one.
