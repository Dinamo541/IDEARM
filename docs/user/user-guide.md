# IDEARM user guide

IDEARM is a desktop IDE for x86 Assembly. You create a project, write your program, and press one key to build,
run, debug or package it. The IDE drives the assembler, the linker, DOSBox and the debugger for you, and shows
every command it runs in the **Build Log** panel, so nothing about Assembly is hidden.

This guide covers:

1. [Before you start](#1-before-you-start)
2. [A tour of the workbench](#2-a-tour-of-the-workbench)
3. [Registering your tools](#3-registering-your-tools)
4. [16-bit DOS projects (TASM or MASM)](#4-16-bit-dos-projects-tasm-or-masm)
5. [32-bit and 64-bit projects (NASM, GNU ld, GDB)](#5-32-bit-and-64-bit-projects-nasm-gnu-ld-gdb)
6. [The visual debugger](#6-the-visual-debugger)
7. [Keyboard shortcuts](#7-keyboard-shortcuts)
8. [The command line](#8-the-command-line)
9. [Where IDEARM keeps things](#9-where-idearm-keeps-things)
10. [What changed from IDEARM 2](#10-what-changed-from-idearm-2)

When something fails, see the [troubleshooting guide](troubleshooting.md).

---

## 1. Before you start

| You want to... | You need |
|---|---|
| Use the IDE | Windows 10 or 11 (64-bit), or 64-bit Linux (verified on Ubuntu 24.04). macOS should work but has not been tested. |
| Build 16-bit DOS programs with TASM | Your own copy of **TASM** and **TLINK** (3.x, 4.x or 5.x), and **DOSBox** (0.74-3 is used first; DOSBox-X or Staging also work) |
| Build 16-bit DOS programs with MASM | Your own copy of **MASM 6.11** (`ML.EXE`, the 16-bit `LINK.EXE` and, on Linux, `DOSXNT.EXE`), and **DOSBox** |
| Debug DOS programs in Turbo Debugger or CodeView | `TD.EXE` next to your TASM, or `CV.EXE` next to your MASM |
| Build 32/64-bit Windows programs | **NASM**, **GNU ld** and **GDB**, for example from [MSYS2](https://www.msys2.org/) |
| Build 64-bit Linux programs | **NASM**, **GNU ld** (binutils) and **GDB** from your Linux distribution |
| Build IDEARM from source | JDK 25 and Maven 3.9 |

IDEARM never includes or downloads TASM or MASM: they are proprietary, so you register the copy you already
have (§3). DOSBox, NASM, binutils and GDB are free; install them from their official sites or your
distribution's packages.

To install the 32/64-bit tools with MSYS2, open the **MSYS2 UCRT64** terminal and run:

```bash
pacman -S --needed mingw-w64-ucrt-x86_64-nasm mingw-w64-ucrt-x86_64-binutils mingw-w64-ucrt-x86_64-gdb
```

IDEARM finds them in `C:\msys64\ucrt64\bin` without further setup.

On Debian or Ubuntu, one command installs DOSBox 0.74-3 and the native tools:

```bash
sudo apt install dosbox nasm binutils gdb
```

### Which DOSBox IDEARM uses

With the default `environment = "dosbox"`, IDEARM uses the first one installed of **DOSBox 0.74-3**, DOSBox-X and
DOSBox Staging, for building, running and debugging. **Project → Properties... → Run Environment** picks one on
purpose; choose DOSBox-X when your program opens files with long names (§4.4). Builds run without a DOSBox window,
except when a project chooses DOSBox Staging on purpose: Staging cannot run hidden, so its window flashes briefly.

### Installing IDEARM

Download the file for your system from the [latest release](https://github.com/Dinamo541/IDEARM/releases/latest).
Every package carries its own Java runtime, and each one also contains `idearm-cli`, the command line (§8).

| System | File | What to do |
|---|---|---|
| Windows 10/11 | `IDEARM-<version>-windows-x64.msi` | Double-click it. It installs for your user only (`%LOCALAPPDATA%\Programs\IDEARM`), so it needs no administrator rights. Windows shows "Windows protected your PC" for the unsigned installer: choose **More info → Run anyway**. |
| Windows, no install | `IDEARM-<version>-windows-x64-portable.zip` | Unzip it and run `IDEARM\IDEARM.exe`. |
| Ubuntu/Debian | `IDEARM-<version>-linux-x64.deb` | `sudo apt install ./IDEARM-<version>-linux-x64.deb`, which also installs DOSBox, NASM, binutils and GDB. IDEARM lands in `/opt/idearm` with a menu entry. |
| Other Linux | `IDEARM-<version>-linux-x64.tar.gz` | Extract it and run `IDEARM/bin/IDEARM`. Needs GTK 3 (`libgtk-3-0`). |

### Installing and removing IDEARM 3

IDEARM 3, the rewrite that replaces the Java program, has no release yet: its packages are built from the
sources or taken from a run of the **Rust** workflow on GitHub (the artifacts `idearm-windows-msi` and
`idearm-linux-packages`). They hold the app only; the command line of §8 is not in them yet. None of them
contains or downloads an assembler, DOSBox or a debugger: register your own in **Help → Tool Doctor...**.

| System | File | Install | Remove |
|---|---|---|---|
| Windows 10/11 | `IDEARM_<version>_x64_en-US.msi` | Double-click it and follow the steps. It asks for administrator rights and adds IDEARM to the Start menu. It needs the WebView2 runtime, which Windows 11 has; on a Windows without it the installer downloads it from Microsoft. Windows may show "Windows protected your PC" because the file is not signed: **More info → Run anyway**. | **Settings → Apps → Installed apps → IDEARM → Uninstall**, or `msiexec /x IDEARM_<version>_x64_en-US.msi`. |
| Ubuntu/Debian | `IDEARM_<version>_amd64.deb` | `sudo apt install ./IDEARM_<version>_amd64.deb` | `sudo apt remove idearm` |
| Other Linux | `IDEARM_<version>_amd64.AppImage` | `chmod +x IDEARM_<version>_amd64.AppImage`, then run it. Nothing is installed. | Delete the file. |

Removing the program keeps your settings (section 9: the tools you registered, the recent list, the last
session and the log). Delete `%APPDATA%\IDEARM` on Windows, or `~/.config/idearm` and `~/.idearm` on Linux,
to forget them too.

The MSI was built and measured on Windows (about 7.6 MiB); installing it on a clean machine and the two
Linux packages are checked in roadmap phase 7.

### Starting IDEARM from source

```bash
mvn install -DskipTests
```

```bash
mvn -f idearm-app/pom.xml javafx:run
```

`pwsh scripts/package-native.ps1` builds the packages listed above for the system it runs on: `-Type app-image`
for the portable archive only, `-Type installer` for the MSI or the DEB (the MSI needs the WiX Toolset, the DEB
needs `dpkg-deb` and `fakeroot`). The files land in `dist/release`.

---

## 2. A tour of the workbench

- **Explorer** (left): every file and folder of the project, as on disk; the Rust app leaves out
  only the project's `.idearm/` folder, which holds the IDE's own files (§9). Right-click, or use the buttons at the
  top, to create, rename or delete files and folders. Files the IDE creates always get lower-case extensions.
- **Document outline** (below the explorer): the segments, procedures and labels of the open file.
- **Editor** (center): syntax highlighting for MASM/TASM and NASM, completion (`Ctrl+Space`), hover help for
  instructions, registers and numbers (hex/decimal/binary), go to definition (`F12`) and find references
  (`Shift+F12`). In an Assembly source (`.asm`, `.inc`, `.mac`, `.s`) the `Tab` key writes a tab character, four
  columns wide, not spaces; in other files it writes spaces, or what the file already uses. Select text to see
  which is which: a tab is drawn as an arrow and a space as a dot.
- **Bottom panel**: **Problems**, **Build Log** (every command the IDE ran and what the tools printed),
  **Terminal Output**, **References**, **Debugger** and **Terminal**.
- **Status bar**: what the IDE is doing, the target profile and CPU, the toolchain, the caret position, and the
  encoding of the active file (see below).
- **Top right**: the play/debug/stop buttons. The theme switch and the language picker are at the bottom of
  the activity bar; the picker also opens from the language shown in the status bar, from View, Change
  Language... and from the command palette. It lists English, Español, Português (Brasil), Italiano,
  Deutsch, 日本語, Русский and Français. The language changes immediately, including messages already on
  screen, and is remembered. Only the labels and messages of the IDE are translated: the Academic Center,
  this guide and the explanations in hovers and warnings are in English and Spanish, and the other six
  languages show them in English. Those six translations are machine-made and may read oddly in places.
- **Command palette** (`Ctrl+Shift+P`): every command, searchable.

### File encodings

IDEARM opens sources saved as UTF-8 and also older ones saved as **Windows-1252** (what Notepad calls "ANSI" on
a Spanish or English Windows), so accents in comments are shown correctly. The status bar shows how the active
file is stored, for example `UTF-8 · LF` or `windows-1252 · CRLF`, and saving keeps that encoding, the byte order
mark if there was one, and the line endings. If you type a character Windows-1252 cannot store, the file is
saved as UTF-8 instead and the status bar says so. Saving never leaves a half-written file: the new text is
written next to the file and then replaces it.

### Warnings while you type

About 400 ms after you stop typing, IDEARM checks the file you are editing and underlines with a red wavy line any
word written where an instruction belongs that no instruction is called — type `MUV AX, 1` and `MUV` is marked at
once, without waiting for a build. Hover the underlined word and the card tells you what is wrong and suggests the
closest real mnemonic: *No instruction is called MUV. Did you mean MOV?* Correct the word and the mark disappears.

A red mark means the file will not assemble until you fix it; the educational warnings, such as a program that
never returns to DOS, are marked in amber instead. The check covers every family the built-in dictionary
describes, floating-point (x87), `SETcc` and `CMOVcc` included, so a slip such as `FADDD` for `FADD` is caught
like any other. IDEARM still stays quiet when it cannot be sure: a macro or a label of your own is not reported.
[`docs/user/troubleshooting.md`](troubleshooting.md) explains what to do when a word of yours is marked anyway.

### The Problems panel

Build errors, linker errors and educational warnings are listed together, with the warnings found while typing
below the ones the build reported; a new check replaces only its own group, so neither erases the other.
Click a row to open the file at that line (IDEARM 2 needs a double click). Messages written by the tools (TASM, MASM, NASM, ld) keep the tool's own words, so you can search for
them online; messages written by IDEARM itself follow the language you selected, and hovering over one shows the
original text, labelled as English in every language: `Original message (English): ...`.

### Academic Assistance: Comprehensive Knowledge Base and Learning Center

Students and instructors can access IDEARM's integrated **Academic Assistance** system at any time:
- Via **Help → Academic Assistance: Mnemonics Dictionary...**
- With the global hotkey **`Shift+F1`**
- By clicking the **Academic Assistance** (book) icon in the left Activity Bar
- By hovering over any instruction, addressing mode, symbol, or directive in the editor
- By selecting any composite expression (e.g. `mov ax, [bx+si+4]`, `DS:DX`, `ES:[DI]`) and hovering or pressing `Shift+F1`
- Or typing **Academic Assistance** in the Command Palette (`Ctrl+Shift+P` / `F1`).

Features:
- **Examples you can run**: under an entry's example, **Copy Example** puts the code on the clipboard and
  **Open as Project** makes a new DOS project with it, in a folder of its own next to the open project (or in
  `IDEARM_Projects` in your home folder), and opens it. Nothing of yours is written over.
- **Three browsable layers**: the window opens the corpus as three tabs, so each kind of entity is reachable
  without having to know its name in advance.
  - *Mnemonics* — the instruction cards.
  - *Registers* — every architectural register, grouped, each row showing the widths its family covers.
  - *Special operands* — the signs, operators and predefined symbols (`:`, `[ ]`, `OFFSET`, `PTR`, `@data`),
    each marked as assemblable code or as documentation notation only.
  The search box still searches across all of them at once; results replace the tabs while a query is active, and
  choosing a result brings its layer back to the front.
- **Register width family**: a register card lists the same storage at 64, 32, 16 and 8 bits (RAX, EAX, AX, AH, AL),
  with the bit range each name covers, the width currently open marked as such, and every other width one click
  away. The card also states what a partial write does: writing AL or AX leaves the wider bits untouched, while
  writing EAX clears the upper 32 bits of RAX.
- **18 Instruction Families (F-01 to F-18)**: Complete coverage of 298 mnemonics, including core 16/32/64-bit integer, BCD arithmetic, string operations, x87 floating-point, privileged system opcodes, undocumented instructions (`SALC`, `ICEBP`), and SIMD extensions (MMX, SSE, SSE2, AVX).
- **Contextual Selection Deconstruction (`QueryExplain`)**: Selecting any composite expression (e.g., `mov ax, [bx+si+4]`) decomposes it into mnemonic, registers, effective address calculation formula (`BX + SI + 4`), default segment (`DS`), and 20-bit physical address translation (`(DS * 16) + EA`).
- **Colon Notation Disambiguation**: Clear distinction between assemblable syntax (`label:`, segment override `ES:[DI]`) and conceptual documentation notations (`DS:DX` buffer pair, `DX:AX` 32-bit arithmetic pair) refuting false concatenation myths.
- **Nine Guided Learning Paths (R-1 to R-9)**: Progressive curriculum paths covering:
  - *R-1: Reading an Instruction*
  - *R-2: Data and Registers*
  - *R-3: Memory and Segments*
  - *R-4: Conditions and Loops*
  - *R-5: Stack and Procedures*
  - *R-6: Environment Services*
  - *R-7: A Complete Program*
  - *R-8: Debugging*
  - *R-9: Advanced Topics (x87 FPU & SIMD)*
  Each path includes prerequisites, verifiable learning objectives, concept links, and original exercises with starter code and verified solutions.
- **Architectural Fundamentals (Block G)**: Authoritative conceptual guides for binary representations, two's complement sign extension, the fundamental difference between Carry Flag (CF) and Overflow Flag (OF) with identical operands, ASCII conversion, and boolean bitmasks.
- **Operating Environment APIs & Third-Party Guidance**: Complete contracts for DOS/BIOS interrupts (`INT 21h`, `INT 10h`, `INT 16h`), Windows `kernel32` console programming (`stdcall`), Linux 64-bit direct `SYSCALL` ABI (registers `RAX`, `RDI`..`R9`, 128-byte red zone), and explicit clarification that **Irvine32 is a third-party library not bundled by IDEARM**.
- **Pedagogical Diagrams**: High-contrast, theme-independent ASCII and structural diagrams for subregister slicing (RAX → EAX → AX → AH/AL, including 64-bit zero-extension on 32-bit writes), stack frames (growth downwards, caller/callee frames, parameters, local variables), and 20-bit physical address segmentation.
- **Non-Modal Side-by-Side Reference**: The dictionary and guide windows run non-modally so students can keep references open beside their code editor without interrupting their work.

---

## 3. Registering your tools

Open **Help → Tool Doctor...** to see every tool the IDE will use: its role, version, kind of program
(`DOS_REAL`, `DOS_DPMI`, `WIN32_CONSOLE`, `WIN64`), path, and whether its files are still there.

IDEARM looks for tools on its own in:

- the folders listed in the `IDEARM_TOOL_PATH` environment variable (separated by `;` on Windows and `:` on
  Linux), and their subfolders;
- `%LOCALAPPDATA%\IDEARM\tools` and its subfolders (a good place to unzip DOSBox-X); on Linux
  `~/.local/share/idearm/tools`;
- common install folders (`C:\TASM`, `C:\masm\MASM611\BIN`, `C:\Program Files (x86)\DOSBox-0.74-3`,
  `C:\Program Files\DOSBox-X`, `C:\msys64\ucrt64\bin`, `C:\Program Files\NASM`, ...; on Linux `/usr/games`);
- every folder on the system `PATH` (where `apt` installs DOSBox, NASM, ld and GDB).

If your TASM or MASM lives anywhere else, click **Add Tools Folder...** and pick the folder (or the folder
above it; three levels of subfolders are searched). The tools found there are remembered in
`%APPDATA%\IDEARM\tools.toml` (on Linux `~/.config/idearm/tools.toml`) and are preferred over the ones found
automatically. The same can be done from the command line:

```powershell
.\scripts\idearm.ps1 tools add "D:\Courses\Assembly\TASM\BIN"
```

On Linux: `sh scripts/idearm.sh tools add ~/courses/assembly/TASM/BIN`.

Versions are read without running DOS programs (they cannot run on 64-bit Windows or on Linux). DOSBox 0.74-3 and
DOSBox Staging both ship as `dosbox`, so IDEARM reads the version text inside the program to tell them apart.
NASM, ld, gcc and GDB are asked for their version. TLINK 4.x and later also need `RTM.EXE` and `DPMI16BI.OVL` in
the same folder; the Doctor shows **Files missing** when a companion file is gone.

---

## 4. 16-bit DOS projects (TASM or MASM)

### 4.1 Creating a project

**File → New Project...** (`Ctrl+Shift+N`):

| Field | Choose |
|---|---|
| Project Name | Letters, digits, `_`, `-` and `.`. The project folder gets this name. |
| Location | The folder that will contain the project folder. |
| Target Profile | `dos-exe-16`: a DOS `.exe` with 16-bit code. |
| Baseline CPU | `8086` for course work. The educational warnings use it to flag instructions your CPU does not have. |
| Toolchain | `borland-tasm` (TASM + TLINK) or `microsoft-masm` (MASM 6.11). |

The IDE creates:

```text
hello/
├── idearm.toml        the project description
├── src/main.asm       a program that prints a greeting and returns to DOS
└── .gitignore         keeps build/ and dist/ out of version control
```

Already have a folder of `.asm` files? Use **File → Import Project...**: IDEARM finds the sources, proposes the
entry file and writes `idearm.toml` for you.

### 4.2 The project file

`idearm.toml` describes *what* to build, never *where your tools are*, so the same project works on any machine:

```toml
schema = 1

[project]
name = "HELLO"
version = "0.1.0"

[target]
profile = "dos-exe-16"
cpu = "8086"

[toolchain]
id = "borland-tasm"
version = ">=3.2"          # an exact version, ">=" a version, or "*"

[sources]
entry = "src/main.asm"     # the module with the program's entry point
modules = ["src/*.asm"]    # other modules to assemble and link (optional)
include = ["sprite"]       # extra folders searched by INCLUDE (optional, see 4.3)
exclude = []               # files the patterns above should skip (optional)

[resources]
files = ["data/map.txt", "sprites"]   # copied next to the program for Run, Debug and dist

[build.debug]
debug-info = true
listing = true
map = true

[build.release]
debug-info = false
listing = true
map = true

[run]
environment = "dosbox"     # DOSBox 0.74-3 first, then DOSBox-X, then Staging; force one with "dosbox-0.74", "dosbox-x" or "dosbox-staging"
isolation = "required"
keep-open = true           # the DOSBox window waits for a key when the program ends
cycles = "auto"            # DOSBox speed: "auto", "max", "max 80%", "fixed 3000" or a number (optional)
memsize = 16               # memory in MB, 1 to 63 (optional)
args = []                  # the program's command line: plain ASCII, at most 126 characters (optional)

[debug]
backend = "emu8086"        # "emu8086" (default): built-in debugger, every IDE panel works
                           # "external": Turbo Debugger / CodeView, which debug in their own DOSBox window

[dist]
launcher = true
zip = false
```

DOS tools only understand **8.3 names**: up to eight letters, digits, `_` or `-`, a dot, and up to three more.
IDEARM checks every source path before building and tells you which one is too long.

#### The main file, and which one Run starts

`entry` is the **main file**: the source Run executes, the one assembled first, and the one the program is named
after, so `entry = "src/main.asm"` builds `bin/main.exe`. `modules` lists the other sources that are assembled and
linked next to it; the default `["src/*.asm"]` means every `.asm` you add to `src/` joins the build by itself.

Open **Project -> Properties...** to change it. **Main file** lists every `.asm` in the project, and under it sits
**Build only this file**, which is the difference between the two ways a folder of sources is usually meant:

| Your sources are | Leave the box | Because |
|---|---|---|
| One program split across files, one of them with the entry point and the others exporting procedures with `PUBLIC` / `EXTRN` | **unchecked** | all of them have to be assembled and linked together |
| Separate programs, one per exercise | **checked** | only the main file is built. Unchecked works too, because a pattern leaves out every other program (see below), but each one is then listed as a note on every build |

Checking the box empties `modules`; unchecking it brings back the pattern of the main file's folder. IDEARM asks
before it drops modules you had listed. Either way the choice is saved to `idearm.toml` straight away, and the
next Run rebuilds, because the project file counts as a source of the build.

A pattern such as `src/*.asm` gathers the **modules** of the main program, never other programs. A module of a
multi-file program ends with a bare `END`; a file that ends with its own `END label`, or uses `.STARTUP` /
`STARTUPCODE`, is a program of its own (a test, an older exercise). When the main file declares its start too,
IDEARM leaves such a file out of the build and says so in **Problems** with an *Info* note on that `END` line:
*src/Extras.asm was not built into src/main.asm: it declares its own start (END MAIN)...* To build that program,
choose it as **Main file**; the old main file is then the one left out. Without this, an include written for the
code segment of `main.asm` but pulled into the `.DATA` of the other file fails with *CS unreachable from current
segment*, and even a clean link would put both programs and both stacks in one executable that starts in the first.

A file listed **by name** in `modules` is always built, because you asked for exactly that file. Two programs
linked together start in whichever came first, and the link fails outright as soon as both export the same name:
*Error: MAIN defined in module EJERCIC2.ASM is duplicated in module EJERCIC1.ASM*.

#### Include files

A file you pull in with `INCLUDE` is not a module: it is assembled as part of the source that includes it, so it
never goes in `entry` or `modules`, and it does not need to be listed anywhere as long as it sits **in the same
folder as that source**:

```text
Project/
  src/
    main.asm        .DATA
                        INCLUDE manzana.inc
    manzana.inc
```

IDEARM reads the INCLUDE lines of every source before the build, copies the files it finds into the temporary
build folder, and tells the assembler which folders to search. Neither TASM nor MASM looks beside the file that
includes on its own, so this step is what makes the example above work.

When the included file lives in **another folder** of the project, name that folder once:

```text
Project/
  sprite/
    manzana.inc
  src/
    main.asm        INCLUDE manzana.inc
```

Open **Project → Properties...**, and under **Include Folders** press **Add...** and pick `sprite`. That writes
`include = ["sprite"]` in `idearm.toml`; you can also type it there yourself. A folder is searched for every
source in the project, and folders are searched in the order they are listed, after the folder of the source
being assembled. Until you declare it, the build stops with the file and the line of the INCLUDE, and the message
names the folder the file is actually in.

The folders must be inside the project and, for DOS targets, spelled as 8.3 names, because they are copied into
the emulated drive along with the files.

### 4.3 Building

**Project → Build Project** (`F7`) builds the *debug* configuration. **Clean & Build** (`Shift+F7`) deletes the
previous results first; **Clean** removes only `build/` and `dist/`.

What happens:

1. The sources and the tools are copied to a temporary folder outside the project
   (`%LOCALAPPDATA%\IDEARM\staging`, or `~/.cache/idearm/staging` on Linux). DOSBox cannot use a folder whose
   path has spaces or accents, so when your user folder has one IDEARM picks another folder by itself (§9).
2. DOSBox starts without a window and runs TASM and TLINK (for MASM: ML on Windows and LINK inside DOSBox; on
   Linux both run inside DOSBox, ML through the `DOSXNT.EXE` extender from your MASM `BIN` folder), with debug
   information in the debug configuration (`/zi` + `/v`, or `/Zi` + `/CO`).
3. The results are copied back only when the build succeeds:

```text
build/debug/
├── obj/main.obj
├── lst/main.lst      listing: the machine code of every line
├── map/main.map      linker map
└── bin/main.exe
```

A build that fails, or that you stop with `Shift+F5`, never leaves half-written files in the project. Run,
Debug and Package reuse the last build when no source, include file or setting changed since.

After each build, IDEARM also checks your sources for common mistakes and lists them as warnings, for example:

- a `main` procedure that never returns to DOS (`MOV AH, 4Ch` / `INT 21h`);
- an instruction the selected CPU does not have (`PUSH 5`, `SHL AX, 4` on an 8086);
- a 32-bit register (`EAX`) in an 8086 program;
- a jump or call to a label that does not seem to exist.

### 4.4 Running

**Run → Run** (`Ctrl+F5`) builds if needed and starts the program in a DOSBox window.
**Run (Pause on Exit)** keeps the window open until you press a key, whatever `keep-open` says.

The program runs from a copy of `bin/` and the declared resources, never from your project folder, so a program
that deletes or overwrites files cannot damage your sources. Resources keep their path relative to the project:
`data/map.txt` is at `C:\DATA\MAP.TXT` inside DOSBox, next to the program. After mounting that folder IDEARM
locks DOSBox (secure mode), so the program cannot `MOUNT` other folders of your disk. The status bar shows the
exit code when the program ends; **Stop** (`Shift+F5`) closes DOSBox.

DOSBox 0.74-3 and Staging show long file names only as 8.3 aliases (`INVENT~1.SPR`), so a program that opens
`inventory.spr` finds it only in DOSBox-X. When a declared resource has a long name and another DOSBox runs the
program, the Problems panel says so; choose **DOSBox-X** in **Project → Properties...**, or rename the file.

`[run] cycles`, `memsize` and `args` are checked before DOSBox starts; a value DOSBox would not accept, or that
could smuggle commands into its configuration, stops the run with a message in Problems.

### 4.5 Packaging

**Project → Package (dist/)...** builds the *release* configuration and writes:

```text
dist/
├── main.exe
├── data/map.txt       your resources, with the same layout as in Run
├── dosbox.conf        mounts the dist folder as C: and runs the program
├── run.bat            finds DOSBox-X (or DOSBox) and starts the program on Windows
└── readme.txt         how to run it elsewhere
```

With `zip = true` the IDE also writes `dist/<name>-<version>.zip`. The package never contains TASM, MASM or
your sources.

---

## 5. 32-bit and 64-bit projects (NASM, GNU ld, GDB)

### 5.1 Creating a project

In **New Project**, choose:

| Target Profile | Program | Baseline CPU | Toolchain |
|---|---|---|---|
| `win-pe64-console` | 64-bit Windows console program | `x86-64` | `nasm` |
| `win-pe32-console` | 32-bit Windows console program | `80386` | `nasm` |
| `linux-elf64` | 64-bit Linux program (offered when IDEARM runs on Linux) | `x86-64` | `nasm` |

The generated `src/main.asm` prints a greeting through the Windows API (or, for Linux, the `write` and `exit`
system calls) and exits with code 0. Read it: it shows the calling convention of each target.

**64-bit Windows** passes the first four arguments in `RCX`, `RDX`, `R8` and `R9`, the rest on the stack after
32 bytes of *shadow space* that the caller reserves, and expects the stack aligned to 16 bytes at each `call`:

```nasm
global main
extern GetStdHandle
extern WriteFile
extern ExitProcess

main:
    sub rsp, 40                 ; shadow space, keeps the stack aligned
    mov ecx, -11                ; STD_OUTPUT_HANDLE
    call GetStdHandle
    ...
    mov qword [rsp + 32], 0     ; fifth argument of WriteFile
    call WriteFile
    xor ecx, ecx
    call ExitProcess
```

**32-bit Windows** (stdcall) pushes the arguments from last to first. Symbols carry a leading underscore and,
for the Windows API, `@` and the size of the arguments in bytes; the entry label is `_main`:

```nasm
global _main
extern _GetStdHandle@4
extern _WriteFile@20
extern _ExitProcess@4

_main:
    push -11
    call _GetStdHandle@4
    ...
```

The entry label must be declared `global`: `main` for 64-bit and Linux programs, `_main` for 32-bit Windows.

### 5.2 Building

`F7` runs, from the project folder:

```text
nasm -f win64 -l <lst> -o <obj> src/main.asm                   (release)
nasm -f elf64 -g -F dwarf -l <lst> -o <obj> src/main.asm       (debug)
ld -m i386pep -e main --subsystem console -o <exe> -Map=<map> <obj> -L<System32> -lkernel32
```

For 32-bit programs the formats are `win32` / `elf32` and the linker uses `-m i386pe -e _main` with the 32-bit
system libraries (`SysWOW64`). Debug builds are assembled as ELF objects on purpose: GDB cannot read the
CodeView information NASM attaches to Windows objects, but it reads DWARF, and ld links ELF objects into the same
Windows program.

The outputs are written to a temporary folder and copied into `build/<configuration>/obj`, `lst`, `map` and
`bin` when the build succeeds, exactly as for DOS projects. The Windows system DLLs are linked directly, so no C
runtime or import library is needed.

### 5.3 Running

On Windows, `Ctrl+F5` starts the program in its **own console window**, the way a DOS program opens in DOSBox.
The program runs from a copy of `bin/` and its resources in the staging folder. The status bar shows the exit
code (`ExitProcess` argument, or the `exit` system call's status on Linux). With **Run (Pause on Exit)**, or `keep-open = true`, the window waits for a key before
closing, so you can read the output. **Stop** ends the program and everything it started.

On Linux the program has no window of its own: what it prints appears in **Terminal Output**, and when it
reads the keyboard you type a line in the field below the output and press `Enter` (the line is sent with its
newline, as a terminal would). From the command line, the program uses the terminal you started it from.

Native programs run directly on the operating system, without an emulator: only run code you understand.

### 5.4 Packaging

**Package (dist/)** copies the release program and its resources (same layout as in Run) into `dist/`, plus
`dist/<name>-<version>.zip` when `zip = true`.

### 5.5 Project settings for native targets

```toml
[run]
environment = "host"
isolation = "native"
keep-open = true

[debug]
backend = "gdb"
```

### 5.6 Linux targets

`linux-elf64` programs are built with NASM and GNU ld, and debugged with GDB, on a Linux machine; IDEARM offers
this profile when it runs on Linux. Building, running (with keyboard input) and stopping on a breakpoint were
verified on Ubuntu 24.04 with NASM 2.16, GNU ld 2.42 and GDB 15.1. Under GDB the program's input is empty (a
read returns 0 bytes, as after `Ctrl+D`), because GDB's own input carries the IDE's commands; run the program
with `Ctrl+F5` when it needs the keyboard. On Windows, the MSYS2 linker can only produce Windows
programs, so IDEARM explains this instead of building.

---

## 6. The visual debugger

### 6.1 Which debugger runs

Pick it in **Project → Properties → Debugger**, or in the New Project wizard. The choice is saved to
`[debug] backend` in `idearm.toml`.

| Project | `[debug] backend` | What happens on Start Debugging |
|---|---|---|
| DOS | `emu8086` (default) | IDEARM's built-in 8086 emulator runs the program; every panel described below works. It stops at the entry point first. |
| DOS | `external` | Turbo Debugger (TASM) or CodeView (MASM) opens inside a DOSBox window with your program and its symbols. **You debug in that window:** the IDE cannot step line by line or show registers, so it says so and hides those controls instead of offering buttons that would do nothing. |
| 32/64-bit | `gdb` | GDB runs the program (in its own console window on Windows); every panel works. It runs until the first breakpoint (or stops at `main` when there is none). |

The step, pause and register controls follow what the chosen debugger can actually do, so a control you can see
is a control that works.

The built-in emulator covers the 8086 instruction set and the console services student programs use: `INT 21h`
character and string input/output, file handles 0 (stdin), 1 (stdout) and 2 (stderr) via functions `3Fh` and `40h`,
system date (`2Ah`) and time (`2Ch`), and program exit; `INT 10h` teletype output (`0Eh`), cursor positioning
(`02h`/`03h`), repeated character write (`09h`/`0Ah`), string output (`13h`), and video mode queries (`0Fh`);
`INT 16h` keyboard input with BIOS scan codes (including Enter, Esc, and arrow keys); and `INT 1Ah` system timer ticks
(`00h`). Programs that open disk files, draw graphics, or depend on sound or hardware interrupts are better debugged
with the external backend.

### 6.2 Breakpoints

Click the margin left of a line number, or press `F9` on the line, to toggle a breakpoint (a red dot).
Breakpoints are kept per project in `.idearm/breakpoints.json`, and **Run → Clear All Breakpoints** removes them.

Put breakpoints on lines that contain an instruction. A breakpoint on a comment, a label alone or a data line
cannot stop the program; GDB says so in the **Terminal Output** panel.

A breakpoint set or cleared **while the program is paused** takes effect on the next Continue, so you can stop,
look around, decide where to look next and carry on. Unticking a breakpoint in the **BREAKPOINTS** list keeps the
line but stops it from interrupting the program; its margin dot becomes a hollow ring. Turbo Debugger and
CodeView do not receive the IDE's breakpoints at all — set them inside their own window.

### 6.3 Controlling the program

| Action | Key | Toolbar |
|---|---|---|
| Start Debugging / Continue | `F5` | Continue |
| Pause (interrupt a running program) | `F6` | Pause |
| Step Over (runs a whole `CALL` or `INT`) | `F10` | Step Over |
| Step Into | `F11` | Step Into |
| Step Out of the current procedure | `Shift+F11` | Step Out |
| Stop | `Shift+F5` | Stop |
| Restart Debugging | `Ctrl+Shift+F5` | Restart |

The line about to run is **highlighted in the editor** and marked with **▶** in the margin, so stepping is easy
to follow. The program's output appears in the DOSBox window (external backend), in **Terminal Output**
(built-in emulator, and GDB on Linux) or in the program's console window (GDB on Windows).

**Pause** is for the program that never comes back: a loop whose counter never reaches zero, a `JMP` that lands
on itself. Instead of only being able to stop it, press `F6` and the debugger reports where it is, with its
registers, so you can see which line it is going round on. It works with the built-in emulator and with GDB; the
step buttons stay available afterwards.

### 6.4 Registers

The **REGISTERS** table shows each register in hexadecimal, decimal and binary. Values that changed since the
last stop are shown in red. Right-click a register to copy its value in the base you need.

- DOS programs show `AX BX CX DX SI DI BP SP CS DS ES SS IP FLAGS`, and one badge per flag
  (`CF ZF SF OF PF AF IF DF`), lit when the flag is set and highlighted when it changed. Hover over a badge to
  read what that flag means.
- The binary column groups the bits in fours, so each group reads against its hexadecimal digit
  (`0A41h` is `0000 1010 0100 0001`). It is hidden for 32/64-bit programs, where 64 binary digits say little.
- 64-bit programs show `RAX`...`R15`, `RIP`, `EFLAGS` and the segment registers; 32-bit programs show
  `EAX`...`ESP`, `EIP`, `EFLAGS` and the segment registers. The flag badges read `EFLAGS`.

### 6.5 Call stack

The **CALL STACK** tab lists, for GDB sessions, the active procedures from the innermost one:
`#0 0x00007ff65f0c102e in main at C:\...\src\main.asm:31`. Double-click a frame to open its line. The built-in
emulator shows the words on the stack instead: `[SP+02] 1014:0102 = 0000`, which have no line to open.

### 6.5b Disassembly

The **DISASSEMBLY** tab shows the machine instructions from where the program stands, the current one
highlighted, with the bytes each one occupies:

```
0710:0003  BB 78 56       MOV BX, 5678h
```

This is where one line of source turns out to be several instructions. On an 8086 baseline, `shl ax, 3`
assembles to three `SHL AX, 1`, and `push 5` to a short sequence the assembler writes for you — the disassembly
shows exactly what the processor will run.

### 6.6 Watches

In the **WATCHES** tab, type an expression and click **Add**. Watches are evaluated again at every stop.
Numbers are shown in decimal and hexadecimal: `4660 (0x1234)`.

| You write | Built-in 8086 emulator | GDB (32/64-bit) |
|---|---|---|
| A register | `AX`, `DL`, `SI`, `FLAGS` | `RAX`, `ecx`, `R8` |
| Register arithmetic | `BX+SI+2`, `100h-1` | `rax + 8` |
| Memory, word or pointer size | `[BX+2]`, `[DS:DX]` (through `DS`, or `SS` when `BP` is used) | `[RSP+32]` (8 bytes in 64-bit programs, 4 in 32-bit) |
| Memory of a given size | `byte [SI]`, `word [DI]` | `byte [message]`, `dword [count]`, `qword [rsp]` |
| A label | — | `message` gives its address |
| GDB syntax | — | anything with `$`, casts or parentheses, e.g. `(char)$al` |

*cannot be read here* means the expression could not be evaluated at this stop (for example `RSP` in a 32-bit
program, or a label in the built-in emulator, which does not know label names).

### 6.7 Memory dump

The **MEMORY DUMP** tab shows 64 bytes in hexadecimal and ASCII. Type an address and press `Enter` or the
arrow button.

- DOS programs use `segment:offset` in hexadecimal. The first view is the program's data segment (`DS`) at
  offset `0000`.
- 32/64-bit programs use one address: a hexadecimal number (`403000`, `0x403000` or `403000h`) or a register
  name (`RSP`, `rip`). The first view is the stack (`RSP` or `ESP`). An address the program cannot read shows
  nothing.

### 6.8 Hover while paused

While the built-in emulator is paused, hovering over a variable defined with `DB` or `DW` shows its current
value, next to the usual instruction and number help.

### 6.9 Typing for the program (built-in emulator)

When the program reads the keyboard (`INT 21h` functions `01h`, `07h`, `08h` or `0Ah`, or `INT 16h`), the
**Terminal Output** tab opens with a field below the output, and the status bar says the program is waiting.
Type there: each key goes to the program at once, as on a real PC. `Enter` ends a line, `Backspace` deletes the
last character, and the program itself echoes what you type (function `08h`, for example, does not). Try it with
`examples/hello-input`, which asks for your name and greets you.

### 6.10 When the program fails (built-in emulator)

A division by zero, an instruction the emulator does not have, an interrupt with no handler, or an `INT 21h`
function `09h` string without its `$` would make a real PC crash or hang. The emulator instead **stops on that
line**: the line is marked with **▶**, the reason is written in **Terminal Output** and **Problems**, and the
status bar shows it. Look at the registers and memory to find the cause; **Continue** or a step then ends the
program with exit code 255. A DOS function the emulator does not provide (files, for example) only adds a
warning to Problems, and the program goes on. The [troubleshooting guide](troubleshooting.md#the-built-in-8086-emulator-backend--emu8086)
explains each message.

---

## 7. Keyboard shortcuts

| Key | Action |
|---|---|
| `Ctrl+Shift+N` | New project |
| `Ctrl+O` / `Ctrl+S` / `Ctrl+Shift+S` | Open file / Save / Save As |
| `F7` / `Shift+F7` | Build / Clean & Build |
| `Ctrl+F5` | Run |
| `F5` | Start debugging, or continue when paused |
| `F9` | Toggle breakpoint |
| `F6` | Pause the running program |
| `F10` / `F11` / `Shift+F11` | Step over / into / out |
| `Ctrl+Shift+F5` | Restart debugging |
| `Shift+F5` | Stop the running task |
| `Ctrl+Shift+P` or `F1` | Command palette |
| `Shift+F1` | Academic Assistance: Assembly Mnemonics Dictionary |
| `Ctrl+Space` / `F12` / `Shift+F12` | Completion / Go to definition / Find references |
| `Ctrl+B` / `Ctrl+J` | Toggle sidebar / bottom panel |

The complete editor list is in [workbench-shortcuts.md](workbench-shortcuts.md).

---

## 8. The command line

Everything the IDE builds can also be built from a terminal, which is handy for scripts and for checking a
project without opening the IDE. After `mvn install -DskipTests`:

```powershell
.\scripts\idearm.ps1 build examples/hello --config debug
```

On Linux (and macOS) use `sh scripts/idearm.sh` with the same commands. There, `run` shows the program's output
in the terminal and passes what you type to it.

| Command | What it does |
|---|---|
| `build <dir> [--config debug\|release] [--json]` | Builds (debug by default) |
| `run <dir> [--release] [--json]` | Builds if needed and runs the program |
| `dist <dir> [--json]` | Builds the release configuration and fills `dist/` |
| `clean <dir> [--json]` | Removes `build/` and `dist/` |
| `import <dir> [--toolchain <id>] [--json]` | Writes `idearm.toml` for an existing folder of sources |
| `doctor` | Lists the tools IDEARM will use |
| `tools add <folder>` | Registers the tools found in a folder |

---

## 9. Where IDEARM keeps things

| Location (Windows) | Location (Linux) | Contents |
|---|---|---|
| `%LOCALAPPDATA%\Programs\IDEARM` | `/opt/idearm` | The installed program; a portable package lives where you extracted it. |
| `<project>/idearm.toml` | same | The project description; commit it. |
| `<project>/build/`, `<project>/dist/` | same | Generated; Clean deletes them. |
| `<project>/.idearm/` | same | Breakpoints and a lock file for this machine; do not commit it. |
| `%APPDATA%\IDEARM\tools.toml` | `~/.config/idearm/tools.toml` | The tools you registered. Delete it to forget them. |
| `%APPDATA%\IDEARM\recent.json` | `~/.idearm/recent.json` | Recent projects and files. |
| `%APPDATA%\IDEARM\session.json` | `~/.idearm/session.json` | The folder, the tabs and the carets of the last session, shown again at the next start. Delete it to start empty. |
| `%APPDATA%\IDEARM\window.json` | `~/.idearm/window.json` | Where the window was and how large. Delete it to get the default place. |
| `%APPDATA%\IDEARM\logs\session.log` | `~/.idearm/logs/session.log` | One dated line for each build, run and debug session that ended, saying how. See [troubleshooting](troubleshooting.md), section 8. Safe to delete. |
| inside the app's WebView data | same | IDEARM 3 only: the theme, the language and the layout of the panels. There is no file to edit. |
| `%LOCALAPPDATA%\IDEARM\staging` | `~/.cache/idearm/staging` | Temporary build and run folders; old ones are removed automatically. |
| `%LOCALAPPDATA%\IDEARM\tools` | `~/.local/share/idearm/tools` | A place for tools you unzip yourself, such as DOSBox-X; searched automatically. |

DOSBox can only use a temporary folder whose path is plain ASCII without spaces. When your user folder has a
space or an accent (`C:\Users\Juan Pérez`), IDEARM uses the first of these that works: the short 8.3 name of
`%LOCALAPPDATA%\IDEARM\staging`, `%ProgramData%\IDEARM\staging`, then `C:\IDEARM\staging`; on Linux,
`/tmp/idearm-<user>/staging`, readable only by you.

| Environment variable | Effect |
|---|---|
| `IDEARM_TOOL_PATH` | Extra folders to search for tools, separated by `;` on Windows and `:` on Linux. |
| `IDEARM_STAGING_DIR` | Another temporary folder; it must be outside your projects and, for DOS builds, have an ASCII path without spaces. |
| `IDEARM_BUILD_TIMEOUT_SECONDS` | How long a build may take before it is stopped (60 seconds by default). |

---

## 10. What changed from IDEARM 2

IDEARM 3 is a new program that does what IDEARM 2 did. These things work differently on purpose:

| In IDEARM 2 | In IDEARM 3 |
|---|---|
| Help → Academic Assistance opens the Mnemonics Dictionary in a window | The **Academic Center** is a view of the side bar (`Shift+F1`), with instructions, registers, concepts, services, syntax, learning paths and examples. |
| Build, Run and Debug are buttons of a toolbar | One **Run** group at the top right, and the Run menu. |
| The Terminal tab runs one command line at a time | The Terminal tab is a real terminal of your system. |
| A double click on a problem opens its file | One click does. |
| The window's theme and language are in a settings file | They are kept, with the layout of the panels, inside the app's own data; there is no file to edit. |
| Each assembler has its own highlighting | One highlighting for TASM, MASM and NASM. It knows every instruction, register and directive of the Academic Center, so a word of another dialect is coloured too; the assembler still decides what is valid. |
| The built-in emulator can read the keyboard key by key (KEYS mode) | You type a whole line for the program and press `Enter` (section 6.9). |
| The call stack is in the debugger's side bar | It is in the **Debugger** tab of the bottom panel, with the breakpoints and the watches. |
| Run and "Run (keep open)" are two commands | Run always waits for a key before the DOSBox window closes. |
