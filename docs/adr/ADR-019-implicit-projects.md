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

- **A file inside a project runs that project.** The project is the nearest folder above the file that
  holds `idearm.toml`. Run uses its entry and toolchain, as before.
- **Any other `.asm` file is an implicit project**: the file is the entry and its folder is the project
  folder. An `.inc` file is never a program, so the Run button is disabled for it.
- **A source classifier** in `idearm-application` (`classify.rs`) recognizes the program. It grew from the
  import's choice between TASM and MASM, which now uses the same table.
  - The dialect comes from a table of words each assembler has of its own (`IDEAL`, `INVOKE`,
    `SECTION`...) and of the syntax TASM and MASM share. Comments and strings are not read as code.
  - What each toolchain can build, and whether its tools are on the machine, is asked of the toolchain
    providers (`supports` and `resolve`, the latter through the tool registry). The classifier holds no
    condition on an assembler.
  - The code size and the system matter only for a toolchain with several targets. `BITS n`, a 64-bit
    register, `SYSCALL` or a name decorated as `_Name@4` give the size; `SYSCALL` or a function of the
    Windows API gives the system. The 32-bit registers say nothing, because 64-bit code uses them.
  - Modules are the sources beside the file that declare `PUBLIC` or `GLOBAL` a name the program declares
    `EXTRN` or `EXTERN`, and the modules those need in turn. A source that declares its own start is a
    separate program and is left out, as the addendum of
    [ADR-003](ADR-003-project-file-format.md) does for patterns. A program that declares nothing external
    is built alone, which is what a folder of one-file exercises needs.
  - Included files are followed from `INCLUDE` and `%include`, beside the including file and then in the
    folder.
  - The answer carries its reasons, as codes the UI words, and a confidence.
- **When the classifier is sure, nobody is asked.** It is sure when the dialect is settled and one target
  is left for the leading toolchain. A source both DOS assemblers accept is settled too: either one builds
  it, so the first installed one, in the order of the providers, is used.
- **When it is not sure, the user gets one quick pick** with the ways the source can be built, the ones
  whose tools are missing marked as such. Nothing starts until it is answered.
- **The answer is remembered in IDEARM's app data, keyed by the folder path** (owner's decision). The file
  is `implicit-projects.json` in the folder the recent items use: `%APPDATA%\IDEARM`, or `~/.idearm`, or
  the folder `IDEARM_USER_DATA_DIR` names. It is reached through the domain port `ImplicitChoiceStore`,
  with the adapter `FileImplicitChoiceStore` in `idearm-infrastructure`. A remembered answer is used only
  for a source the classifier is not sure about and only when it is one of the ways that source can be
  built, so a TASM file and a NASM file in one folder do not disturb each other.
- **Nothing is written into the student's folder.** The entry, its modules and its includes are mirrored
  to `implicit\<folder name>-<hash of the folder path>` in the same app data folder, with an `idearm.toml`
  describing them, and the ordinary Build, Run and Debug use cases work on the mirror. A file that did
  not change is not copied again, and the description is saved only when it changed, so a second Run does
  not rebuild. The shell tells every path of the mirror with the path of the student's folder, so the
  window never sees the mirror.
- **IDEARM shows what it chose** beside the Run button, with its reasons as a tooltip.

## Alternatives considered

- **Write `idearm.toml` into the folder on the first Run.** It is what Import does, and it is the wrong
  default for a folder the student did not ask to turn into a project. Rejected by the vision.
- **Remember the answer in a hidden file in the folder.** One file less in app data, and the answer would
  travel with the folder. Rejected by the owner: the student's folder stays clean.
- **Teach Build, Run and Debug to keep their outputs outside the project root.** It would avoid the
  mirror, at the price of a second root in the build workspace, the staleness check, the debugger's
  listings and the lock. The mirror reuses all of them unchanged.

## Consequences

- (+) A loose file runs with one press, with any of the three assemblers, and the folder is left as it was.
- (+) The classifier's table is the one place that tells dialects apart; the import uses it too.
- (-) An implicit project has no runtime resources: a program that opens a data file of its folder does
  not find it, because only sources are mirrored. Such a program needs a project.
- (-) An include outside the folder, or one only found through a different letter case on a
  case-sensitive file system, is not mirrored; the build reports it as missing.
- (-) A sure classification cannot be overridden from the UI. A source IDEARM gets wrong needs a project.
- (-) Breakpoints set in a loose file are not passed to its debug session yet: they are kept by project
  root, and the mirror is another root. The session still stops where the debugger starts.
- (-) The mirrors are never removed. They hold copies of sources and build outputs of each folder used.
- (-) The app has no command to open a folder that is not a project. A folder without `idearm.toml` is
  reached by opening one of its files.

## Evidence (2026-11-27, Windows 11, TASM, TLINK, MASM, NASM, GNU ld and DOSBox from the tool registry)

- `cargo test -p idearm-application classify` and `implicit`: one dialect and code size per test, modules
  from `EXTRN` and `INCLUDE`, a separate program left out, an ambiguous source with reasons and low
  confidence, the folder left untouched, the answer kept by folder across sessions.
- `cargo test -p idearm-app --test backend -- --ignored --test-threads=1`, with the real tools:
  - a copy of `examples/hello/src/main.asm` alone in a folder builds and runs in DOSBox with exit code 0,
    the session reports its start and its end, and the text the program wrote, read back from a file of
    the emulated drive, is `Hello from IDEARM!`;
  - the TASM and MASM samples of `examples/one-click` run with the assembler each is written for;
  - in `examples/one-click/two-programs` each program ends with its own exit code, with the shared
    module and the include, and the other program is not built into it;
  - the NASM 64-bit sample runs as a Windows program, and the ambiguous sample runs as 32-bit and as
    64-bit once answered;
  - after each run the student's folder holds exactly the files it held before.

## Pending verification

- [ ] By hand: the six checks of roadmap phase 3, package C, in the real window.
