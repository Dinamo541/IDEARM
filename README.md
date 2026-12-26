<p align="center">
  <img src="app/src/assets/logo/idearm-full.svg" width="96" height="96" alt="IDEARM logo">
</p>

<h1 align="center">IDEARM</h1>

<p align="center">
  <strong>Write Assembly. See how it works.</strong><br>
  A desktop IDE for learning, building and debugging x86 Assembly.
</p>

<p align="center">
  <a href="https://github.com/Dinamo541/IDEARM/actions/workflows/ci.yml"><img src="https://github.com/Dinamo541/IDEARM/actions/workflows/ci.yml/badge.svg" alt="CI workflow: tests on Windows and Linux"></a>
  <a href="https://github.com/Dinamo541/IDEARM/actions/workflows/release.yml"><img src="https://github.com/Dinamo541/IDEARM/actions/workflows/release.yml/badge.svg" alt="Release workflow"></a>
  <img src="https://img.shields.io/badge/Rust%20%2B%20React-Tauri%202-3976F6?style=flat" alt="Rust, React and Tauri 2">
  <img src="https://img.shields.io/badge/Assembly-x86%20%7C%20x86--64-101B2D?style=flat" alt="x86 and x86-64 Assembly">
  <a href="LICENSE"><img src="https://img.shields.io/badge/License-MIT-79EFD2?style=flat" alt="MIT License"></a>
</p>

<p align="center">
  <a href="#installation">Install</a> ·
  <a href="#first-project">First project</a> ·
  <a href="#inside-the-workbench">Screenshots</a> ·
  <a href="#documentation">Documentation</a> ·
  <a href="#building-from-source">Build from source</a> ·
  <a href="#contributing-and-support">Contribute</a>
</p>

IDEARM brings your editor, assembler, linker and debugger into one workspace. Create a project, write your
program, then build, run or debug it with a keyboard shortcut. Every tool command remains visible in the
**Build Log**, so you can learn what happens between source code and a running program.

**IDEARM 3** is written in Rust, React and TypeScript on Tauri 2, with the Monaco editor
([ADR-017](docs/adr/ADR-017-rust-and-react-rewrite.md)). It replaces IDEARM 2, the Java application; see
[Coming from IDEARM 2](#coming-from-idearm-2).

## About this project / Acerca de este proyecto

**English.** IDEARM was built with artificial intelligence. The AI wrote practically all of the
code and designed the architecture, the interface and the features. My role was to write the
prompts, decide what the IDE should have and do, and check that it met what I needed. I chose
this approach because of time and complexity, and because I wanted a tool that supports my own
learning of Assembly language. I hope it is as useful to you as it is to me.

**Español.** IDEARM se desarrolló con inteligencia artificial. La IA escribió prácticamente todo
el código y diseñó la arquitectura, la interfaz y las funcionalidades. Mi papel fue escribir los
prompts, decidir qué debía tener y hacer el IDE, y comprobar que cumpliera con lo que yo
necesitaba. Elegí hacerlo así por tiempo y por complejidad, y porque quería una herramienta que
apoyara mi propio aprendizaje de ensamblador. Espero que les sea tan útil como lo es para mí.

## Installation

### 1. Get the app

Download the file for your system from the
[latest release](https://github.com/Dinamo541/IDEARM/releases/latest).

| Platform | Download | How to install | How to remove |
| --- | --- | --- | --- |
| Windows 10 / 11, x64 | `IDEARM_<version>_x64_en-US.msi` | Double-click it and follow the steps. It asks for administrator rights and adds IDEARM to the Start menu. It needs the WebView2 runtime, which Windows 11 has; on a Windows without it the installer downloads it from Microsoft. | **Settings → Apps → Installed apps → IDEARM → Uninstall** |
| Ubuntu / Debian, x64 | `IDEARM_<version>_amd64.deb` | `sudo apt install ./IDEARM_<version>_amd64.deb` | `sudo apt remove idearm` |
| Other Linux, x64 | `IDEARM_<version>_amd64.AppImage` | `chmod +x IDEARM_<version>_amd64.AppImage`, then run it. Nothing is installed. | Delete the file. |
| macOS | — | Untested, and no package is built for it. | — |

The installer is not signed, so Windows may show "Windows protected your PC": choose **More info → Run anyway**.

No package contains or downloads an assembler, DOSBox or a debugger: you install those in the next step.
The [user guide](docs/user/user-guide.md#1-before-you-start) has the details, and says where IDEARM keeps
your settings.

### 2. Install your Assembly tools

Choose the row that matches the programs you want to write. These tools are separate from the IDE itself.

| Your target | Required tools | Debugger |
| --- | --- | --- |
| 16-bit DOS with TASM | Your own TASM + TLINK, and DOSBox | Built-in 8086 emulator; optional Turbo Debugger |
| 16-bit DOS with MASM | Your own MASM 6.11 + 16-bit LINK, and DOSBox; `DOSXNT.EXE` on Linux | Built-in 8086 emulator; optional CodeView |
| 32-bit / 64-bit Windows | NASM + GNU ld | GDB |
| 64-bit Linux | NASM + GNU ld (binutils) | GDB |

**Windows, native Assembly tools:** install [MSYS2](https://www.msys2.org/), open its **UCRT64** terminal,
and run:

```sh
pacman -S --needed mingw-w64-ucrt-x86_64-nasm mingw-w64-ucrt-x86_64-binutils mingw-w64-ucrt-x86_64-gdb
```

IDEARM detects the default `C:\msys64\ucrt64\bin` location automatically. For DOS projects, install
[DOSBox](https://www.dosbox.com/), [DOSBox-X](https://dosbox-x.com/) or
[DOSBox Staging](https://www.dosbox-staging.org/), and register your TASM or MASM folder in the next step.

**Debian / Ubuntu, DOSBox and native Assembly tools:**

```sh
sudo apt update
sudo apt install dosbox nasm binutils gdb
```

TASM, TLINK, Turbo Debugger, MASM, LINK and CodeView are proprietary and are **never bundled or downloaded by
IDEARM**. You supply your own copies. The default DOSBox selection prefers 0.74-3, then DOSBox-X, then Staging.

### 3. Check your setup

Open **Help → Tool Doctor...** to see the detected tools, their versions and paths, and to register the
folder of a tool that was not found. IDEARM remembers it for future sessions.

## First project

1. Choose **File → New Project...** (`Ctrl+Shift+N`), select a target profile and toolchain, and create a project.
2. Open `src/main.asm` and edit the generated starter program.
3. Press **F7** to build, then **Ctrl+F5** to run.
4. Set a breakpoint with **F9** and press **F5** to debug. Inspect registers, flags, watches and memory as you step.

You can also open an existing example folder with **File → Open Project...**:

| Example | What you learn | Target / tools |
| --- | --- | --- |
| [`hello`](examples/hello) | Print a greeting and return to DOS | 16-bit DOS · TASM + TLINK + DOSBox |
| [`hello-input`](examples/hello-input) | Read keyboard input and inspect execution in the built-in debugger | 16-bit DOS · TASM + TLINK + DOSBox |
| [`hello64-nasm`](examples/hello64-nasm) | Write a native Windows console program | 64-bit Windows · NASM + GNU ld; GDB for debugging |

On Linux, create a project with the `linux-elf64` profile for a native starter program. The `hello64-nasm`
example uses the Windows API and is intended for Windows.

## Inside the workbench

![IDEARM in the dark theme: Assembly editor, project explorer, document outline and Problems panel](docs/user/images/workbench-dark.png)

<p align="center"><em>The workbench in English, with the dark theme and the hello project open.</em></p>

<details>
<summary><strong>See the light theme, the Spanish interface and the welcome screen</strong></summary>

![IDEARM in the light theme with Spanish menus, the Assembly editor and project panels](docs/user/images/workbench-light-es.png)

![The IDEARM welcome screen: action cards for new, open and recent projects, commands and the instruction reference](docs/user/images/welcome-dark.png)

</details>

These three captures were taken from IDEARM 2. IDEARM 3 keeps the same parts (explorer, outline, editor
tabs, bottom panel and status bar) with a look closer to VS Code
([ADR-021](docs/adr/ADR-021-vs-code-look.md)); new captures are pending.

| Capability | What you can do |
| --- | --- |
| **Assembly-aware editing** | Monaco with syntax highlighting, completion, hover help, go to definition, find references and educational warnings. |
| **Build, run and package** | Let IDEARM coordinate assemblers, linkers and execution environments; inspect every command in the Build Log. A file opened on its own runs as an implicit project. |
| **Visual debugging** | Breakpoints, stepping, pause and continue, with views for registers and flags, watches, memory, the stack, the call stack and the disassembly. |
| **Built-in 8086 emulator** | Debug DOS programs in the IDE, type a line for them and see a runtime fault at the failing instruction. |
| **Integrated terminal** | A real terminal of your system inside the bottom panel. |
| **Academic Center** | Search and browse instructions, registers, concepts, DOS and BIOS services, syntax, learning paths and examples (`Shift+F1`). |
| **Themes and languages** | Dark, light and Midnight themes. The interface is written in English and Spanish; Portuguese (Brazil), Italian, German, Japanese, Russian and French are machine translations not yet reviewed by a native speaker. |
| **Command-line workflow** | Build, run, package and diagnose projects from scripts, with JSON output for supported commands. |

### Execution and compatibility

Programs run from a staging copy of the project. DOSBox sessions enter secure mode after IDEARM mounts the
working folders, preventing the DOS program from mounting other host folders. **Native Windows and Linux
programs run with your operating-system permissions; staging is not an OS sandbox.**

- Native programs run and debug on their matching operating system.
- The built-in debugger focuses on the 8086 and selected DOS/BIOS services. For programs needing unsupported
  instructions, DOS file services or graphics, use Turbo Debugger or CodeView through DOSBox.
- macOS remains untested.

See the [user guide](docs/user/user-guide.md) for target configuration and the
[troubleshooting guide](docs/user/troubleshooting.md) for tool-specific limitations.

## Essential shortcuts

| Shortcut | Action |
| --- | --- |
| `Ctrl+Shift+N` | Create a project |
| `F7` / `Ctrl+Shift+B` | Build |
| `Ctrl+F5` | Run |
| `F5` / `Shift+F5` | Start or continue debugging / stop |
| `F9` | Toggle a breakpoint |
| `F10` / `F11` / `Shift+F11` | Step over / into / out during debugging |
| `Ctrl+Space` | Code completion |
| `F12` / `Shift+F12` | Go to definition / find references |
| `Ctrl+Shift+P` | Open the command palette |
| `Shift+F1` | Open the Academic Center |

See [all editor and workbench shortcuts](docs/user/workbench-shortcuts.md).

## Command line

The headless `idearm` binary builds everything the IDE builds. From a clone of the repository, with Rust
installed (see [Building from source](#building-from-source)):

```sh
cargo run -q -p idearm-cli -- doctor
cargo run -q -p idearm-cli -- build examples/hello64-nasm --config debug
cargo run -q -p idearm-cli -- run examples/hello64-nasm
cargo run -q -p idearm-cli -- dist examples/hello64-nasm
```

`cargo run -q -p idearm-cli -- --help` lists every command: `build`, `run`, `dist`, `clean`, `import`, `new`,
`doctor` and `tools add`. See the [CLI reference](docs/user/user-guide.md#8-the-command-line) for their options.

## Documentation

| Resource | Contents |
| --- | --- |
| [User guide](docs/user/user-guide.md) | Tool setup, project configuration, DOS and native workflows, debugger and CLI. |
| [Troubleshooting](docs/user/troubleshooting.md) | Build, link, run, debug and packaging problems with causes and fixes. |
| [Keyboard shortcuts](docs/user/workbench-shortcuts.md) | Editing commands, navigation and workbench controls. |
| [Release notes](docs/release-notes/v3.0.0.md) | What IDEARM 3.0.0 brings. |
| [Contributing](CONTRIBUTING.md) | Development setup, checks and pull request guidance. |
| [Project brief and status](PLAN.md) | Rules, key decisions, architecture and current status. |
| [Vision](docs/product/vision.md) and [roadmap](docs/product/roadmap.md) | What the product must be, and the order of the work. |
| [Architecture](docs/dev/architecture.md) | The crates, the layers, the contract between the frontend and the backend, and the Tauri shell. |
| [Build](docs/dev/build.md) and [verified facts](docs/dev/verified-facts.md) | Build and run commands, and facts about the tools that were already proven. |
| [Architecture decisions](docs/adr/) | Recorded decisions and their rationale. |
| [Project history](docs/history/README.md) | Archive: the original [technical plan](docs/history/technical-plan.md), the [action plan](docs/history/action-plan.md), reviews and older status entries. |

## Building from source

You need [Git](https://git-scm.com/downloads), a stable [Rust](https://rustup.rs/) toolchain,
[Node.js](https://nodejs.org/) and [pnpm](https://pnpm.io/). CI uses Node.js 24 and pnpm 10. On Linux, Tauri
also needs WebKitGTK and its companions; the [CI workflow](.github/workflows/ci.yml) lists the `apt` packages.

```sh
git clone https://github.com/Dinamo541/IDEARM.git
cd IDEARM
cargo test --workspace -q
```

The frontend and the app are built from `app/`:

```sh
cd app
pnpm install
pnpm build        # type-check and build the frontend
pnpm test         # frontend tests
pnpm tauri dev    # run the app
pnpm tauri build  # build the package for the system you are on
```

The repository is one Cargo workspace. Its crates follow the dependency direction
`Presentation → Application → Domain ← Infrastructure`.

| Layer | Where |
| --- | --- |
| Presentation | `app/src` (React and TypeScript frontend), `app/src-tauri` (Tauri shell), `crates/idearm-cli` (command line) |
| Application | `crates/idearm-application`: project, build, run, debug and packaging use cases |
| Domain | `crates/idearm-domain`: models, rules and ports; `crates/idearm-language`: Assembly language services |
| Infrastructure | `crates/idearm-infrastructure`, `crates/idearm-toolchain-dos`, `crates/idearm-toolchain-nasm`, `crates/idearm-emu8086` |
| Contract | `crates/idearm-contract`: the types and command names the frontend and the backend share |

The tests that need TASM, MASM, NASM, DOSBox or GDB are marked `#[ignore]` and do not run by default. See
[`docs/dev/build.md`](docs/dev/build.md) for running them and for the other commands, and
[`docs/dev/architecture.md`](docs/dev/architecture.md) for the design.
[CI](https://github.com/Dinamo541/IDEARM/actions/workflows/ci.yml) runs the default tests on Windows and
Linux; proprietary tools are never installed there.

## Coming from IDEARM 2

IDEARM 2.x was a Java and JavaFX application. IDEARM 3 is a new program that does what IDEARM 2 did; the
user guide lists [what works differently](docs/user/user-guide.md#10-what-changed-from-idearm-2).

The Java sources are no longer on `main`. They are kept in the tag
[`v2-java-final`](https://github.com/Dinamo541/IDEARM/tree/v2-java-final), and the 2.x packages stay on the
[releases page](https://github.com/Dinamo541/IDEARM/releases).

## Contributing and support

Bug reports, documentation improvements, reproducible examples and code contributions are welcome. Read
[CONTRIBUTING.md](CONTRIBUTING.md) before opening a pull request.

- **Need help?** Start with [troubleshooting](docs/user/troubleshooting.md).
- **Found a bug?** [Open a bug report](https://github.com/Dinamo541/IDEARM/issues/new?template=bug_report.yml)
  with steps to reproduce, your target profile, Tool Doctor results and the relevant Build Log.
- **Have an idea?** [Suggest an improvement](https://github.com/Dinamo541/IDEARM/issues/new?template=feature_request.yml)
  and explain the learning or development workflow it would improve.

## License and credits

Created by **Dominique Mariano Castro**. IDEARM is available under the [MIT License](LICENSE).

Built with Tauri, React, the Monaco editor and xterm.js, and designed to work with DOSBox, NASM, GNU binutils
and GDB. Third-party software retains its own licenses; [`THIRD-PARTY-NOTICES.txt`](THIRD-PARTY-NOTICES.txt)
lists what the app carries. TASM, TLINK, Turbo Debugger, MASM, LINK and CodeView belong to their respective
owners and are not included in this repository or its packages.

<p align="center"><a href="#idearm">Back to top ↑</a></p>
