# ADR-019: A loose file runs as an implicit project

Date: 2026-11-27. Status: accepted. The decision on where the choices are remembered was taken by the
project owner on 2026-11-27 (open decision 3 of the [roadmap](../product/roadmap.md)). The parts of the
experience that only a person can judge are listed under "Pending verification".

## Context

Pillar 3 of the [vision](../product/vision.md) keeps the gesture of the course's IDE: select a file, press
Run, and it builds and runs once. In IDEARM that only worked inside a project, because Build, Run and Debug
take a project root and read `idearm.toml` from it. A student who opens `HELLO.ASM` from a folder of
exercises has no project, and must not get one written into the folder without asking.

Three things had to be settled:

- how IDEARM knows what a loose source is, without a project that says so;
- where the build writes, since a build writes a lock, a `build` folder and reads a project description,
  all under the project root;
- where the one answer the user may have to give is kept.

## Decision

### What runs

- **A file inside a project runs that project.** The project is the nearest folder above the file that
  holds `idearm.toml`. Run uses its entry and toolchain, as before. With a project open, "Build Project"
  (F7) builds that project even while a file from outside it is in the editor.
- **Any other `.asm` file is an implicit project**: the file is the entry and its folder is the project
  folder. An `.inc` file is never a program, and neither is a source that does not say where a program
  starts (a module of another program): the Run button is disabled for both, with the reason.
- **An implicit project always builds the `debug` configuration.** It has no configurations to choose from.
- **One session at a time.** The window starts nothing while a task runs or a press is still being
  served, and the backend refuses a second run or debug session, of a file or of a project, while one is
  alive (`task.program-running`).

### How a source is recognized

A source classifier in `idearm-application` (`classify.rs`) recognizes the program. It grew from the
import's choice between TASM and MASM, which now asks the same providers.

- **Each toolchain provider declares its own dialect** through `ToolchainProvider::dialect`: the marks only
  it has, the marks of a syntax it shares with other toolchains, and the version constraint a project for
  it starts with. The classifier and the import name no toolchain: they combine what the registered
  providers declare, so a new toolchain needs no change in `idearm-application`. A provider that declares
  nothing is never guessed, and is offered when the user is asked.
- **A mark counts only where a directive can stand**: as the first word of a statement, after its label,
  or after the name it defines, whichever the provider says (`SECTION .text`, `show PROTO`,
  `OPTION CASEMAP`, `extern printf` without a `:type`). A word followed by a definition (`bits DB 8`,
  `times DW ?`, `invoke = 2`) is a symbol. Comments, strings and `COMMENT ! ... !` blocks are not read.
  NASM writes `segment .data`; the MASM family writes `DATA SEGMENT`, and that is how the two are told
  apart.
- What each toolchain can build, and whether its tools are on the machine, is asked of the providers too
  (`supports` and `resolve`, the latter through the tool registry).
- **The dialect is settled** when one toolchain's own marks appear, or when only the shared syntax
  appears: every toolchain of that family builds such a source, so the first one installed, in the order
  of the providers, is used and nobody is asked. Own marks of several toolchains at once, or no mark at
  all, leave it open.
- **The code size and the system** matter only for a toolchain with several targets. The size is the last
  `BITS n` of the source (what follows it is the code the program ends in), else a 64-bit register or
  `SYSCALL`, else a 32-bit-only instruction (`PUSHAD`), a pushed 32-bit register, or a name decorated as
  `_Name@4`. The 32-bit registers alone say nothing, because 64-bit code uses them. The system is Linux
  for `SYSCALL` or `INT 80h`, Windows for a function of the Windows API.
- **Modules** are the sources beside the file that declare `PUBLIC` or `GLOBAL` a name the program
  declares `EXTRN` or `EXTERN`, and the modules those need in turn. A source that declares its own start
  is a separate program and is left out, as the addendum of [ADR-003](ADR-003-project-file-format.md)
  does for patterns. A program that declares nothing external is built alone, which is what a folder of
  one-file exercises needs.
- **Included files** are followed from `INCLUDE` and `%include`, beside the including file and then in the
  folder. An include that leaves the folder through `..` or names a drive stops the run with a message
  that names it (`run.implicit.include-outside`). A path from the root of the drive, such as
  `\TASM\DOS.INC`, belongs to the assembler's installation and is left to the assembler.
- The answer carries its reasons, as codes the UI words, and a confidence. A toolchain or a target among
  a reason's arguments is its id, which the UI replaces by its name.

### When the user is asked

- **When the classifier is sure, nobody is asked**, and its answer cannot be overridden: a source IDEARM
  gets wrong needs a project.
- **When it is not sure, the user gets one quick pick** with the ways the source can be built, the ones
  whose tools are missing marked as such. Nothing starts until it is answered.
- **The answer is remembered in IDEARM's app data, keyed by the folder path** (owner's decision), with one
  answer per file inside the folder's record, so answering for `b.asm` never re-targets `a.asm`. The file
  is `implicit-projects.json` in the folder the recent items use: `%APPDATA%\IDEARM`, or `~/.idearm`, or
  the folder `IDEARM_USER_DATA_DIR` names. It is reached through the domain port `ImplicitChoiceStore`,
  with the adapter `FileImplicitChoiceStore` in `idearm-infrastructure`.
- A remembered answer is used only for a source the classifier is not sure about, only when it is one of
  the ways that source can be built, and only while its tools are installed; otherwise the user is asked
  again. The user can change it with the pencil beside the label, which reopens the quick pick.
- **A file of answers that cannot be read is never written over.** A damaged file, or one written by a
  newer version, is left as it is; the user is asked, is told that the answer could not be kept
  (`run.choice.unreadable`), and the answer builds the program for that run.
- **IDEARM shows what it chose** beside the Run button, with its reasons as a tooltip.

### Where the build writes

- **Nothing is written into the student's folder.** The entry, its modules and its includes are mirrored
  to `implicit\<folder name>-<hash of the folder path>` in the same app data folder, with an `idearm.toml`
  describing them, and the ordinary Build, Run and Debug use cases work on the mirror. The copy is behind
  the domain port `SourceMirror` (`FileSourceMirror` in `idearm-infrastructure`). A file that did not
  change is not copied again, and the description is saved only when it changed, so a second Run does
  not rebuild.
- **One mirror per folder**, shared by the programs of the folder: running another program of it replaces
  the sources in the mirror and rebuilds.
- **The window never sees the mirror.** Every path a task of an implicit project reports is told with the
  path of the student's folder, in one place of the shell (`backend/run_file.rs`): diagnostics, where the
  debugger stopped, the frames of the call stack and the text of the build log. The artifacts a build
  lists keep their real place in the mirror, which is where the program is.

## Alternatives considered

- **Write `idearm.toml` into the folder on the first Run.** It is what Import does, and it is the wrong
  default for a folder the student did not ask to turn into a project. Rejected by the vision.
- **Remember the answer in a hidden file in the folder.** One file less in app data, and the answer would
  travel with the folder. Rejected by the owner: the student's folder stays clean.
- **Teach Build, Run and Debug to keep their outputs outside the project root.** It would avoid the
  mirror, at the price of a second root in the build workspace, the staleness check, the debugger's
  listings and the lock. The mirror reuses all of them unchanged.
- **A table of dialects in the application, keyed by toolchain id.** It was the first version. It made the
  classifier a place that had to change for each new toolchain, against the rule that assembler-specific
  behaviour lives behind providers.

## Consequences

- (+) A loose file runs with one press, with any of the three assemblers, and the folder is left as it was.
- (+) What tells dialects apart is declared by each provider; the classifier and the import use it.
- (-) An implicit project has no runtime resources: a program that opens a data file of its folder does
  not find it, because only sources are mirrored. Such a program needs a project.
- (-) An include outside the folder is refused, and one only found through a different letter case on a
  case-sensitive file system is not mirrored; the build reports the latter as missing.
- (-) A folder that is moved or renamed loses its answers and gets a new mirror: both are keyed by its path.
- (-) Breakpoints set in a loose file are not passed to its debug session yet: they are kept by project
  root, and the mirror is another root. The session still stops where the debugger starts.
- (-) The mirrors are never removed. They hold copies of sources and build outputs of each folder used.
- (-) The app has no command to open a folder that is not a project. A folder without `idearm.toml` is
  reached by opening one of its files.
- (-) `CreateProject` still has its own table of default toolchains and versions (`create.rs`): it takes
  no providers. It is the one place left in `idearm-application` that names a toolchain.

## Evidence (2026-11-27, Windows 11, TASM, TLINK, MASM, NASM, GNU ld and DOSBox from the tool registry)

- `cargo test -p idearm-application classify` and `implicit`: one dialect and code size per test, a DOS
  exercise whose symbols are called `bits`, `times` and `section`, directives inside comments, strings
  and comment blocks, a NASM source that says `segment`, a toolchain the classifier never heard of,
  modules from `EXTRN` and `INCLUDE`, a separate program left out, an ambiguous source with reasons and
  low confidence, one answer per file, answers that cannot be read.
- `cargo test -p idearm-app --test backend`: the same sources against what the real providers declare,
  a damaged and a newer `implicit-projects.json` left untouched, and the paths of a mirror told from the
  folder.
- `cargo test -p idearm-app --test backend -- --ignored --test-threads=1`, with the real tools:
  - a copy of `examples/hello/src/main.asm` alone in a folder builds and runs in DOSBox with exit code 0,
    the session reports its start and its end, and the text the program wrote, read back from a file of
    the emulated drive, is `Hello from IDEARM!`;
  - the TASM and MASM samples of `examples/one-click` run with the assembler each is written for;
  - in `examples/one-click/two-programs` each program ends with its own exit code, with the shared
    module and the include, and the other program is not built into it;
  - the NASM 64-bit sample runs as a Windows program, and the ambiguous sample runs as 32-bit and as
    64-bit once answered;
  - an edit that does not assemble never runs the program built before it, and its error names the
    student's file;
  - a debug session of a loose file stops in the student's file, its call stack names that file, and a
    second session is refused while it is alive;
  - after each run the student's folder holds exactly the files it held before.

## Pending verification

- [ ] By hand: the six checks of roadmap phase 3, package C, in the real window.
