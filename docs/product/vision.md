# IDEARM product vision

Status: agreed with the project owner on 2026-11-27. This file says what IDEARM is and how it must behave.
`roadmap.md` says in which order it gets there. Decisions taken while implementing it go to `docs/adr/`.

## What IDEARM is

A desktop IDE for learning, writing, running and debugging x86 Assembly, with everything a student needs in
one window: editor, build, run, debugger, terminal and a reference library of the language.

Motto: *"Create the project, write main, run it, it works, package it."* IDEARM simplifies Assembly without
hiding it: every command it runs is visible in the Build Log.

## Who it is for

1. **First:** university students of computer architecture (for example the UNA course) who write 16-bit
   DOS programs for the 8086 with TASM or MASM and run them in DOSBox.
2. **Second:** students and hobbyists writing 32- and 64-bit NASM programs for Windows or Linux.
3. **Third:** teachers who want one tool for a whole class.

## The product

IDEARM is the Rust and React application at the repository root (ADR-017): Tauri 2, React and TypeScript,
Monaco, Rust crates. The Java application (2.x) was frozen until the Rust one reached parity; it is kept in
the tag `v2-java-final` and no longer on `main` (`roadmap.md`, phase 8).

**Parity means keeping what the Java product does**, not only what its tests cover. A Java feature is
dropped only when the owner says so.

## The four pillars

### 1. Academic Center: the built-in Assembly reference

A library of everything about x86 Assembly inside the IDE, so the student never has to leave it to look
something up: every instruction (298 today, 18 families, with forms, flags and examples), every register,
DOS and BIOS interrupts (INT 21h, 10h, 16h), CPU exceptions and the vector table, the syntax of TASM, MASM
and NASM, concepts and learning paths, in English and Spanish.

- Reachable from everywhere: its own view, hover in the editor, `Shift+F1` on a word, and links from
  diagnostics and the debugger.
- Filters by context (CPU, mode, dialect, backend) as ADR-014 and ADR-016 define, keeping the smart filter
  retention of the Java `AcademicCenterView`.
- **Credits are mandatory:** every entry shows its sources (the `sources` field of the corpus), and an
  About → Sources page lists every reference work with its edition. Content from a source is never
  presented without its credit. Local course books are cited, never redistributed.
- The corpus lives in `crates/idearm-language/resources/knowledge/` and is the same data as the Java one.

### 2. Integrated terminal that behaves like VS Code's

A real terminal docked in the bottom panel, not a log with an input box: a pseudo-terminal (ConPTY on
Windows) rendered with xterm.js, the same pair VS Code uses.

- Colors, cursor movement, arrow-key history, tab completion, `Ctrl+C`, `cls`/`clear` and interactive
  programs work as in a normal console.
- Several terminals in tabs, opened in the project folder, PowerShell by default on Windows and `$SHELL` on
  Linux, resized with the panel.
- `` Ctrl+` `` toggles it, as in VS Code.

### 3. One-click Run, like the course's IDE

The professor's Ensamblador IDE runs the file you are looking at: select it, press Run at the top right, and
it builds and runs once. IDEARM keeps that gesture and adds what that IDE could not do, because it only knew
one assembler.

- A Run button with a small menu (Run, Debug, Build) sits at the top right of the editor, as in VS Code.
  It is enabled for a runnable `.asm` file and disabled for an `.inc` file or nothing open.
- Pressing it saves, builds, then runs. A failed save or build never runs an older program. The program's
  last output stays visible (`Press any key to continue.`) according to the project's pause setting.
- **Inside a project** (`idearm.toml`), Run uses the project's entry and toolchain, as today.
- **On a loose file or a folder without `idearm.toml`**, IDEARM recognizes the program by itself: dialect
  (TASM, MASM or NASM), bitness and target profile from its directives, the tools installed on the machine,
  and its modules from `EXTRN` and `INCLUDE`. It shows what it chose next to the button. When it cannot
  decide, it asks once with a short list and remembers the answer for that folder. It never writes files
  into the student's folder unless the student saves it as a project.
- One session at a time; Stop ends it.

### 4. An editor that works and looks like VS Code

Explorer, tabs, bottom panels (Build Log, Problems, Debug, Terminal), status bar, command palette, themes
(light and Midnight) and VS Code's key bindings: F5 debug or continue, Ctrl+F5 run, Shift+F5 stop, F9
breakpoint, F10, F11 and Shift+F11 to step, F7 or Ctrl+Shift+B to build.

- **One integrated title bar, as VS Code's custom title bar.** The window has no Windows title bar above
  the app. The app's own bar holds the logo, the menus, a centered search box for the command palette
  (VS Code calls it the Command Center) and the minimize, maximize and close buttons. It still behaves as a
  native title bar: drag to move, double click to maximize, Windows 11 Snap Layouts on the maximize button,
  resize by the window edges, and the system menu with `Alt+Space`.
- **The look follows VS Code closely**, and also Google's Antigravity IDE, which is built on it. A VS Code
  user should feel at home at first sight: the same layout (activity bar, side bar, editor tabs with
  breadcrumbs, bottom panel, status bar), the same density and sizes, flat surfaces with thin borders,
  16 px line icons and the system UI font. The status bar changes color while debugging.
- **IDEARM keeps its identity:** its logo, name, accent color and Midnight theme, and its Assembly views:
  Academic Center, registers, memory and disassembly.
- VS Code and Antigravity are references for the experience only. Nothing is copied from their code or
  their assets, apart from assets whose license allows it, listed with their notices.

## What IDEARM is not

- Not a general-purpose editor: it is about x86 Assembly.
- It never ships, bundles or downloads proprietary tools (TASM, TLINK, TD, MASM, LINK, CodeView). It finds
  the student's own copies or lets the student register them.
- It never runs the student's program directly on the host by default: DOS programs run in DOSBox or the
  built-in 8086 emulator.
- The built-in emulator is not a full DOSBox: for graphics and DOS file services IDEARM says so and offers
  DOSBox instead of failing silently.

## Rules that do not change

English for every repository artifact; the UI in English and Spanish with every string in both
`app/src/i18n/en.json` and `es.json`; the N-layer rule; providers instead of `if assembler == TASM`; prove
before depending (ADR or spike). See `PLAN.md` §2.
