# ADR-023: Creating, setting up and changing a project from the app

Date: 2026-12-03. Status: Accepted (owner's request of 2026-12-03, parity items P2 and P6). It applies to the
Rust app.

## Context

A person who tried the app from nothing could not create a project or its `idearm.toml` from the window.
The use cases exist and are tested: `CreateProject` (`create_in_parent`, `create_in_directory`),
`ImportProject`, the target profiles of the domain and `ProjectRepository`. Only the CLI reaches them.

Two things in them do not fit what the window needs:

- `create_in_directory` always writes `src/main.asm` and `.gitignore` when they are missing, and always
  names `src/main.asm` as the entry. A folder that already holds a student's sources needs neither.
- Opening a folder without `idearm.toml` fails with an error, which reads as "you did something wrong".

## Decision

### One use case, extended, not a second one

`CreateProject::create_in_directory` takes a `FolderSetup`: which files to write (`description`,
`gitignore`, `starter`) and the entry file when the folder already has one. It writes only what is asked,
never replaces a file and never moves one. With an entry given, the other `.asm` files of the folder become
the modules, found by the same scan `ImportProject` uses. `create_in_parent` keeps its behaviour: everything
is written. `ProjectOptions` is unchanged.

A read-only query, `survey_folder`, tells the dialog what the folder has: whether `idearm.toml` and
`.gitignore` exist, its `.asm` files, and the main file to propose (the only source that declares a start,
else the only source, else none). It shares the scan and the start detection of `ImportProject`.

Import Project is not offered in the app: opening a folder does the same with the user's consent. The CLI
keeps `import`.

### Commands

| Command | What it wraps |
|---|---|
| `project_options` | The target profiles, and for each one the toolchains whose tools this machine has, the debuggers and the run environments. Everything comes from the providers and the tool registry. |
| `create_project` | `create_in_parent`. Returns the project's summary and its starter source. |
| `survey_folder` | The query above. |
| `set_up_folder` | `create_in_directory` with a `FolderSetup`. Returns the summary when `idearm.toml` was written, nothing otherwise. |
| `get_project_properties` | `ProjectRepository::load`, as the fields the dialog edits. |
| `save_project_properties` | Checks, then `load`, change, `save`. Returns the new summary. |

`save_project_properties` refuses with a coded error that names the field: an unknown profile, a toolchain
that does not build the profile, a main file that does not exist, an include folder that does not exist.
Nothing is written when a check fails. The checks live in the application layer.

### The three dialogs

- **New Project** (`Ctrl+Shift+N`, File, the welcome page): name, parent folder, target, toolchain,
  debugger. The target is chosen in two steps: one of two families, each on its own line ("DOS 16-bit
  (TASM/MASM)", "Windows/Linux (NASM)"), then the profile inside it. The family is a property of the
  profile, not a test on the assembler. After creating, the project and its starter source open.
- **Set up this folder**: shown when Open Project meets a folder without `idearm.toml`. It is a quiet
  question, not an error, and it does not say "create a project". Each file has a check box:
  `idearm.toml` (checked), `.gitignore` (checked, absent when the folder has one), a starter `.asm`
  (unchecked, absent when the folder has sources). Below are the target, toolchain, debugger and main file.
  "Not now" opens the folder all the same.
- **Project Properties** (Project menu, the context menu of the explorer's root): target profile, CPU,
  toolchain, run environment, debugger, main file, include folders.

### A folder without a project

The workbench can hold a folder that is not a project: the explorer shows it and its file operations work.
Its files open as files on their own, so Run builds them through the implicit project of ADR-019, as
before. A small notice in the explorer offers the set-up dialog again.

### A description broken by hand

When `idearm.toml` cannot be read, the message names the line. The app offers to open the file at that line.
It also offers Properties when the backend still holds the last description it read for that folder in this
session: the dialog then shows those values, and saving writes a valid file again. Without one, only the
file is offered.

## As built (2026-12-03)

- `project_options` lists every toolchain that builds a profile, each with `installed`, and the debuggers
  under each toolchain, because the DOS debugger depends on it. The dialogs offer the installed ones; with
  none installed, New Project says so, offers the Tool Doctor and creates with the profile's usual one.
- `survey_folder` also proposes a target profile, from the classifier of ADR-019.
- `ProjectRepository` gained `replace`, which writes over a description that cannot be read; `save` still
  refuses to. Properties uses it for a recovered description. What the broken file held is lost, with no
  backup copy: open for the owner.
- The start detection is the one of `ImportProject` (`.STARTUP`, or a `MAIN`, `START` or `INICIO`
  procedure). It does not see `END label` or NASM's `global main`, so such a folder with several sources
  gets no proposal.
- The line of a broken description is exact for a syntax error. For a wrong value it is given only when
  one line alone names the field.
- In a plain folder the explorer checks new names with the DOS 8.3 rules, because a folder whose project
  cannot be read counts as a DOS target.

## Amendment 1 (2026-12-03): the owner's three decisions

They replace the matching lines of "As built" above.

- **A copy before replacing.** `ProjectRepository::replace` copies a description that cannot be read to
  `idearm.toml.bak` before it writes the valid one; an older copy gives way to it, and when the copy fails
  nothing is written. A description that can be read gets no copy. The Properties dialog says so in its
  warning.
- **No project without a toolchain.** New Project and Set up this folder keep Create disabled while no
  toolchain that is ready builds the chosen target, with a note and the button that opens the Tool Doctor.
  Set up this folder still creates the other files when `idearm.toml` is unticked. This is a rule of the
  two dialogs: the commands and the CLI's `new` still create with the profile's usual toolchain.
- **The main file by what the source says.** `survey_folder` proposes the only source that names its
  start: `END label` or `.STARTUP` (TASM, MASM), or a public `main`, `_main`, `_start`, `start` or
  `WinMain` (NASM's `global`). It is the test the classifier of ADR-019 already uses. Only when no source
  or several do so does it fall back to the only source with a `MAIN`, `START` or `INICIO` procedure, and
  then to the only source. Several programs in one folder still get no proposal: the user chooses.

## Amendment 2 (2026-12-03): what the hand check found

- **Another program is not a module.** `create_in_directory` with an entry leaves out of `modules` every
  source that names its own start, by the test of amendment 1. A folder with two programs that share a
  module gives a project of the chosen program and the module.
- **Leaving a folder closes its tabs.** When another project or folder becomes the open one, the documents
  that do not belong to it close, as in VS Code. With unsaved changes the user is asked first, with the
  question the window asks before it closes; New Project asks before it opens. Opening the folder that is
  already open asks nothing.
- **The Tool Doctor returns.** Opened from New Project or Set up this folder it keeps that dialog with
  what was typed, and closing it shows the dialog again with the toolchains read anew.
- **A failure's message** leaves the dialog as soon as the user changes a field.
- **The broken description** is reported with a sentence in the UI's language that names the line; what
  the TOML reader said, in English, follows as a detail.

## Alternatives

- **A second use case for existing folders.** It would repeat the defaults, the name check and the starter
  of `CreateProject`.
- **Calling `ImportProject` from the dialog.** It decides the entry and the toolchain by itself and always
  writes `.gitignore`; the dialog lets the user decide each of them.
- **Keeping the error and adding an Import command.** That is what failed for the first person who tried.

## Consequences

- `create_in_directory` gains a parameter; its callers (the CLI's `new` with a folder) pass the set-up that
  writes everything, so the CLI behaves as before.
- The store holds either a project or a plain folder; what needs a project (Build, Run and Debug of the
  project, Properties) stays off for a plain folder.
- The backend remembers the last description it read per folder, in memory only.
