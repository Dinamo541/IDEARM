# Hand check of the Rust app

The owner's check for roadmap phase 5 ([roadmap](../product/roadmap.md)). It covers what tests cannot see:
the window on Windows 11, the real terminal, DOSBox, and how the app looks. It takes about an hour.

## Before you start

- Windows 11 with TASM, MASM, NASM and DOSBox registered, and a second monitor if you have one.
- Start the app: `pnpm tauri dev` in `idearm-next/app/`. All labels below are the English ones: if the app
  opens in Spanish, click Cambiar idioma at the bottom of the activity bar first.
- Copy `examples/hello` to a folder outside the repository (for example `%TEMP%\hello`). Wherever a step
  says **hello**, it means that copy, so builds and edits never touch the repository. The samples under
  `examples/one-click/` are opened in place, on purpose: section C checks that nothing is written there.
- Keep a PowerShell window outside the app. Before starting the app, run
  `(Get-Process powershell -ErrorAction SilentlyContinue).Count` in it and write the number here: `____`
  (step B14 needs it).

How to mark: put `x` in the `[ ]` of a step that passes. For a step that fails, leave it empty and write
what you saw in **Note**. Cite steps by their id (`T4`, `B7`). The last section lists what is known not to be
done: do not report those.

Names used below: the **activity bar** is the strip of icons at the far left; the **bottom panel** has the
tabs Problems, Build Log, Debug Console, Terminal and Debugger; the **Run toolbar** is the group at the top
right of the editor (a label, the Run button, and an arrow that opens Run, Debug and Build); the **status
bar** is the line at the bottom of the window.

## 1. Title bar on Windows 11 (T)

These are the 13 steps of [ADR-020](../adr/ADR-020-frameless-window-and-integrated-title-bar.md), unchanged
in content. Do the list three times: at 100 % scaling, at 150 % (Settings, System, Display, Scale) and on
the second monitor. Mark each run in its own column. T9 is the window in which a faint second "x" and stray
lines were seen on 2026-11-27.

| Id | Do | Must see | 100 % | 150 % | 2nd monitor | Note |
|---|---|---|---|---|---|---|
| T1 | Look at the top of the window. | No Windows title bar above the app's bar. The bar reads: logo, menus (File, Edit, View, Project, Run, Help), search box, three layout buttons, minimize, maximize, close. | [ ] | [ ] | [ ] | |
| T2 | Drag an empty part of the bar. Drag it to the top edge of the screen. Drag it to the other monitor. | The window follows. At the top edge Windows offers its layouts. On the other monitor the window keeps its look and the buttons stay under the pointer. | [ ] | [ ] | [ ] | |
| T3 | Double click an empty part of the bar. Double click again. | Maximized after the first double click (once, not maximized and restored again). Restored after the second. | [ ] | [ ] | [ ] | |
| T4 | Rest the pointer on maximize for a second. Choose a zone. Maximize the window and rest on the button again. | The Snap Layouts flyout opens. The window goes to the chosen zone. The flyout opens while maximized too. | [ ] | [ ] | [ ] | |
| T5 | Move over, then click, minimize, maximize and close (start the app again after close). | Each button lights up under the pointer and does what it says. Their tooltips are Minimize, Maximize (Restore Down while maximized) and Close. | [ ] | [ ] | [ ] | |
| T6 | Move the pointer to each of the four edges and four corners, and drag. | The resize cursor shows at all eight places and dragging resizes. | [ ] | [ ] | [ ] | |
| T7 | Click in the editor so the caret is there, press `Alt+Space`. Then right click an empty part of the bar. | The Windows system menu opens at the top-left corner, both times. | [ ] | [ ] | [ ] | |
| T8 | Click another application. Click IDEARM again. | The bar's text and logo dim, then return. | [ ] | [ ] | [ ] | |
| T9 | Make the window very wide and about 400 px high, on each monitor. | No second "x" beside close, and no stray line at the right edge. (The bottom panel has its own Close button at its right end; that one is expected.) | [ ] | [ ] | [ ] | |
| T10 | Make the window narrower than 760 px. Then shrink it to its minimum. | The menus fold into one button (Application Menu) and every command is still there. At the minimum the editor stays visible and the side bar and the panel shrink or leave. | [ ] | [ ] | [ ] | |
| T11 | Open, each in turn: the command palette (`Ctrl+Shift+P`), a dialog (File, Open Recent) and a menu. Each time rest the pointer where maximize is and click there. Also click the palette's text box and the dimmed area over the bar. | No Snap Layouts flyout, and the click does not maximize. The window does not move. | [ ] | [ ] | [ ] | |
| T12 | Press `F11`. Rest the pointer at the top right. Press `F11` again. | The window fills the screen and the three window buttons are gone; the top right offers nothing. After the second press the buttons return and Snap Layouts works again. | [ ] | [ ] | [ ] | |
| T13 | Maximize the window on one monitor, move it to the monitor with the other scale, rest the pointer on maximize. | The flyout opens exactly over the button. | [ ] | [ ] | [ ] | |

## 2. Terminal (B)

From [ADR-018](../adr/ADR-018-pseudo-terminal-and-xterm.md). Open **hello** first (File, Open Project...).

| Id | Do | Must see | OK | Note |
|---|---|---|---|---|
| B1 | Press `` Ctrl+` `` (or View, Terminal). | The bottom panel shows the Terminal tab with a PowerShell prompt, and typing goes to it. At the right there is a New Terminal button and one tab named after the shell. | [ ] | |
| B2 | Read the prompt. | It is in the project folder (the path of **hello**). | [ ] | |
| B3 | Run `Get-Date`, then press the up arrow. | The command runs. The up arrow recalls `Get-Date`; left and right arrows move inside the line. | [ ] | |
| B4 | Type `Get-ChildIt` and press `Tab`. | It completes to `Get-ChildItem`. | [ ] | |
| B5 | Run `Write-Host "red" -ForegroundColor Red; Write-Host "green" -ForegroundColor Green`. | The words are drawn red and green, readable in the current theme. | [ ] | |
| B6 | Run `ping -t localhost`, wait for three replies, press `Ctrl+C`. | The ping stops and the prompt returns. | [ ] | |
| B7 | Run `cls`. | The screen is cleared, with the prompt on the first line. | [ ] | |
| B8 | Run `[Console]::ReadKey()` and press one key. | The program gets that one key at once, without Enter, and prints what it read. | [ ] | |
| B9 | Run `Get-ChildItem C:\Windows`. Drag the top edge of the bottom panel up and down, then toggle the side bar with `Ctrl+B` twice. | The text reflows to the new size; no line is cut off and the prompt stays usable. | [ ] | |
| B10 | Click New Terminal twice. Type something different in each, then click each tab in turn. | Three tabs. Each keeps its own text, and the new ones also start in the project folder. | [ ] | |
| B11 | Select text with the mouse and press `Ctrl+C`. Press `Ctrl+V` at the prompt. Then press `Ctrl+C` with nothing selected while `ping -t localhost` runs. | The selection is copied and pasted at the prompt. Without a selection `Ctrl+C` interrupts. | [ ] | |
| B12 | With the keyboard in the terminal press `` Ctrl+` ``. Press it again. | The panel hides and the editor gets the keyboard. The second press shows the panel again with its text. | [ ] | |
| B13 | In the outside PowerShell, note the `powershell` count. Click Kill Terminal (the bin) on one tab and count again. Kill the rest. Press `` Ctrl+` `` twice (hide, show). | Each kill removes the tab and one `powershell` process. With none left the panel reads "No terminal is open."; showing the terminal again with `` Ctrl+` `` opens a new one. | [ ] | |
| B14 | Open two terminals, close the app with its Close button, and run the count from "Before you start" again. | The same number you wrote there: no `powershell.exe` is left behind. | [ ] | |
| B15 | Optional, never tried (ADR-018): run a console program that draws the whole screen, if you have one. | Write what happens in the note; this step cannot fail. | [ ] | |

## 3. Build and Run (C)

Open **hello** and its `src/main.asm` from the Explorer.

| Id | Do | Must see | OK | Note |
|---|---|---|---|---|
| C1 | Look at the Run toolbar and rest the pointer on its label. | The label reads `Project HELLO: TASM · DOS, 16-bit`. Its tooltip says the project starts in `src/main.asm`. | [ ] | |
| C2 | Press `F7`. | The Build Log tab comes to the front with the commands that ran and what the assembler and the linker printed. Its last lines are `BUILD SUCCEEDED [...]` (the configuration between the brackets) and one `->` line per file built. The status bar reads "Build succeeded". | [ ] | |
| C3 | Press `Ctrl+F5`. | The Run toolbar shows "Building..." and then "Running in ..." with the environment's name, and the Run button becomes Stop. The Debug Console tab says the program is running and that it prints in its own window. A DOSBox window shows `Hello from IDEARM!`. | [ ] | |
| C4 | Leave DOSBox alone for ten seconds. | DOSBox stays open with the message on screen. | [ ] | |
| C5 | While it runs, press `Ctrl+F5` twice and choose Run, Run in the menu. | Still one DOSBox window: no second session starts. | [ ] | |
| C6 | End the program in DOSBox (press a key there, or close its window). | The Run toolbar reads "Exit code 0", the Debug Console says the program ended with exit code 0 and after how many seconds, and the status bar reads "Program finished (exit code 0)". The Stop button is Run again. | [ ] | |
| C7 | Press `Ctrl+F5`, and once DOSBox is up press `Shift+F5` (or the Stop button). | DOSBox closes. The Run toolbar reads "Stopped", the Debug Console "The session was stopped.", the status bar "Execution stopped by the user". | [ ] | |
| C8 | Click the Run button twice as fast as you can. | One DOSBox window. Stop it. | [ ] | |
| C9 | Add a line `xyz ax` before `mov ah, 09h` and press `Ctrl+F5`. | No DOSBox window opens: the older program does not run. The Build Log ends with the error and a `BUILD FAILED [...]` line with its count of errors, and the Problems tab lists the error with its line. | [ ] | |
| C10 | Delete that line, save with `Ctrl+S`, press `Ctrl+F5`. | The program builds and runs again. Stop it. | [ ] | |

The six checks of one-click Run. Open each file in place with File, Open File… (`Ctrl+O`). The label beside
the Run button is what the classifier chose (assembler and target, such as `TASM · DOS, 16-bit`); its
tooltip gives the reasons. If a label already ends in "(your choice for this file)", an earlier session
answered for that file.

| Id | Do | Must see | OK | Note |
|---|---|---|---|---|
| C11 | Open `examples/one-click/tasm-alone/HELLO.ASM`. Read the label and its tooltip, press `Ctrl+F5`. | The label names TASM and "DOS, 16-bit" without asking; the tooltip says which directive only TASM has. DOSBox shows `Hello from TASM, without a project.` and keeps it on screen. After you end it: exit code 0. | [ ] | |
| C12 | Open `examples/one-click/masm/HELLOM.ASM`, press `Ctrl+F5`. | The label names MASM. DOSBox shows `Hello from MASM, without a project.` | [ ] | |
| C13 | Open `examples/one-click/nasm64/hello64.asm`, press `Ctrl+F5`. | The label reads `NASM · Windows, 64-bit`. The program prints `Hello from NASM, 64 bits, without a project.` and the session ends with an exit code. Note where the text appeared. | [ ] | |
| C14 | Open `examples/one-click/two-programs/FIRST.ASM` and `SECOND.ASM`. With `SECOND.ASM` in front press `Ctrl+F5`; end it; bring `FIRST.ASM` to the front and press `Ctrl+F5`. | The selected one runs each time: first `Second program of the folder.` with exit code 2, then `First program of the folder.` with exit code 1. The tooltip of the label names `SHARED.ASM` as built together and the other program as left out. | [ ] | |
| C15 | Open `examples/one-click/two-programs/CODES.INC`. | The Run button and its arrow are disabled; the tooltip reads "This file is not a program. Open the .asm file that uses it." | [ ] | |
| C16 | Open `examples/one-click/two-programs/SHARED.ASM`. | The Run button is disabled; the tooltip says the file is a module of another program. | [ ] | |
| C17 | Open `examples/one-click/nasm-ambiguous/UNSURE.ASM`. Read the label, press `Ctrl+F5`, choose one of the ways offered. | The label reads "IDEARM will ask how to build it". One dialog asks "How should UNSURE.ASM be built?" and says the answer is remembered among IDEARM's settings and nothing is written into the folder. After the answer the program runs and ends with exit code 0. | [ ] | |
| C18 | Press `Ctrl+F5` again. Then click the pencil beside the label. | No question the second time: it asked once. The label now ends in "(your choice for this file)". The pencil (Change how this file is built) opens the question again; close it with `Esc`. | [ ] | |
| C19 | In the outside PowerShell, at the repository root, run `git status --short examples/one-click`. | It prints nothing: no file was written into the sample folders. (The answer of C17 is kept per file inside the folder's record in `%APPDATA%\IDEARM\implicit-projects.json`, as [ADR-019](../adr/ADR-019-implicit-projects.md) says.) | [ ] | |

## 4. Debugger (D)

Open **hello** and `src/main.asm`. The registers are in the debug side bar (tabs Registers, Memory, Stack,
Disassembly), which shows while a debug session is live.

About DX: in this program `mov dx, OFFSET message` writes 0000h, and DX is already 0000h when the program
starts, so the DX row does not change and is not highlighted. That is correct, and it is why no change was
seen on 2026-11-27: `message` is the first thing in `.DATA`, so its offset is 0. Step D4 shows how to see
that the value is right. The test `dx_holds_the_offset_of_message_in_the_hello_example` in
`idearm-next/crates/idearm-emu8086/tests/emulator_debug_integration.rs` proves the instruction does write DX.

| Id | Do | Must see | OK | Note |
|---|---|---|---|---|
| D1 | Press `F5`. | The whole status bar turns orange and stays so until the session ends. The Run toolbar reads "Debugging in ...". The program stops on `mov ax, @DATA`, marked in the editor's margin, and the Registers tab shows values with no row highlighted. | [ ] | |
| D2 | Press `F11` (Step Into). | The mark moves to `mov ds, ax`. The rows AX and IP are highlighted. The window does not go to full screen. | [ ] | |
| D3 | Press `F11`. | The mark is on `mov dx, OFFSET message`. DS and IP are highlighted, AX no longer is. DX reads 0000. | [ ] | |
| D4 | Press `F11`. Then open the Memory tab, type the value of DS, a colon and `0000` (for example `0B3F:0000`) and click Read. | The mark is on `mov ah, 09h`. DX still reads 0000 and IP reads 0008. Only IP is highlighted: DS lost its highlight and DX has none, because this stop did not change them. The first memory row shows `48 65 6C 6C 6F 20 66 72` and the text `Hello fr`: DS:DX points at the message, so 0000h is the right offset. | [ ] | |
| D5 | Rest the pointer on the word `message` in the editor. | The hover shows the variable with its live value: the byte at `message`, the letter `H` (48h, 72). | [ ] | |
| D6 | Put the caret on `mov ax, 4C00h` and press `F9`. Press `F9` again, and once more. | A breakpoint mark appears in the margin and the line is listed under BREAKPOINTS in the Debugger tab of the bottom panel; the second press removes it; the third sets it again. | [ ] | |
| D7 | Press `F5` (Continue). | The program runs and stops on `mov ax, 4C00h`. `Hello from IDEARM!` was printed; note where you read it. | [ ] | |
| D8 | Press `F10` (Step Over). | The mark moves to the last `int 21h`. AX and IP are highlighted. | [ ] | |
| D9 | Open the Disassembly tab, then the Stack tab. | Disassembly lists instructions with the current one marked. Stack lists words from SP, or says there are no stack frames. | [ ] | |
| D10 | Press `Shift+F11` (Step Out). | `main` has no caller, so the program may run to its end. The app must not hang: it either stops on a line or ends the session with an exit code. Note which. | [ ] | |
| D11 | Press `F5` to start again if the session ended, then `Shift+F5`. | The session ends. The status bar returns to its normal colour and reads "Debug session stopped by user". The step buttons of the debug side bar are disabled. | [ ] | |
| D12 | Press `F5`, then `F5` again with no breakpoint set (remove it with `F9`). | The program runs to its end; the status bar reads "Debug session finished (exit code 0)" and loses the orange. | [ ] | |

## 5. Academic Center (A)

Keep **hello** and `src/main.asm` open.

| Id | Do | Must see | OK | Note |
|---|---|---|---|---|
| A1 | Click Academic Center in the activity bar (or View, Show Academic Center). | The side bar shows a search box ("Search all academic materials..."), the filters Architecture, CPU, Dialect and Runs on, and the layers Mnemonics, Registers, Special operands, Interrupt services, Exceptions, Concepts, Learning paths. | [ ] | |
| A2 | Type `carry` in the search box. Clear it with the x and type `acarreo`. | Each word gives a list with a count of results. Note it if one of them finds nothing. | [ ] | |
| A3 | Open one result. Scroll to its end. Click Back to the list. | The entry shows its sections and ends with "Academic Sources and References": its sources, or "This entry cites no source.", and an All sources button. Back returns to the same list. | [ ] | |
| A4 | Clear the search. Set CPU to `8086`. | The count changes and a Reset Filters button appears. | [ ] | |
| A5 | Put the caret on `mov` in the editor and press `Shift+F1`. Click Back to the list. | The entry of MOV opens. Back in the list, CPU is still `8086`: a filter that shows the opened entry is kept. Architecture reads "16-bit (Real Mode / DOS)", the project's. | [ ] | |
| A6 | Type `zzzz` in the search box ("Nothing matches these filters."). Put the caret on `mov` in the editor and press `Shift+F1`. Click Back to the list. | The entry of MOV opens. Back in the list the search box is empty and MOV is listed: a filter that hides the opened entry is reset. | [ ] | |
| A7 | Rest the pointer on `int` in the editor and click the link Show in Academic Center at the end of the hover. | The Academic Center opens the entry of that word. | [ ] | |
| A8 | Choose Help, Sources. Then Help, About IDEARM..., and its Sources... button. | Both open the page Sources in the Academic Center, with the lists "Reference works" and "Other works the entries cite". The About dialog closes when its button is used. Back to the list leaves the page. | [ ] | |
| A9 | Click the language button (`EN` in the status bar). Repeat A2, A3 and A8 (now Ayuda, Fuentes, and Acerca de IDEARM..., Fuentes...). | Menus, filters, layers, the entry and the Sources page are in Spanish, and both searches still find results. Switch back to English. | [ ] | |

## 6. What wave 2 only compiled, and a quick pass (W)

| Id | Do | Must see | OK | Note |
|---|---|---|---|---|
| W1 | Press `Ctrl+O`. Cancel. Press it again and choose a file. | A Windows file dialog titled Open File, not a box asking for a path as text. Cancel changes nothing; choosing opens the file in a tab. | [ ] | |
| W2 | Press `Ctrl+K` then `Ctrl+O`. Cancel, then repeat and choose **hello**. | A Windows folder dialog titled Open Project. Choosing shows the project in the Explorer. | [ ] | |
| W3 | With a file in front press `Ctrl+Shift+S` and save a copy in a folder outside the repository. | A Windows save dialog. The tab now shows the new name and the file exists there. | [ ] | |
| W4 | Use View, Full Screen; then `Ctrl+Alt+F11`; then `F11` twice. | Each one enters or leaves full screen. (`Esc` does not leave it: known, see the last section.) | [ ] | |
| W5 | Rest the pointer on `mov` in the editor, outside a debug session. | A hover with the instruction's title, syntax and description, ending with the link Show in Academic Center (clicked in A7). | [ ] | |
| W6 | Close every editor (`Ctrl+W`). Make the window wide and about 400 px high. Scroll the welcome page. | The welcome page shows the logo, IDEARM, "Your workspace for x86 Assembly" and the cards under Start and Explore. The logo is not cut off; the page scrolls from the logo down to its last line. | [ ] | |
| W7 | Click the card Open recent... (or press `Ctrl+R`). Type part of a name. Open one item. | The dialog Open Recent lists the project and the files opened during this check, newest first, marked PROJECT or FILE, and the search narrows them. The chosen item opens. | [ ] | |
| W8 | Click Switch Theme at the bottom of the activity bar three times, with a file and the Terminal open. | The themes follow one another, dark, light, Midnight, and the status bar names each ("Color theme: Light"). Editor, panels, terminal and title bar all change, and nothing stays unreadable. | [ ] | |
| W9 | Click Switch Language at the bottom of the activity bar; open each menu; switch back. | Every menu, tooltip and panel title is in Spanish, then in English again. Note any text left in the wrong language. | [ ] | |
| W10 | In the editor: `Ctrl+C` with no selection, then `Ctrl+V`; `Ctrl+X`; `Ctrl+Z`, `Ctrl+Y`, `Ctrl+Shift+Z`. | The line is copied and pasted, cut, and the changes are undone and redone. | [ ] | |
| W11 | `Alt+Down`, `Alt+Up`; `Shift+Alt+Down`; `Ctrl+Shift+K`. | The line moves down and up, is duplicated, and is deleted. | [ ] | |
| W12 | `Ctrl+Enter`, `Ctrl+Shift+Enter`; `Ctrl+L`; `Ctrl+A`; `Ctrl+/` twice. | A line is inserted below and above, the line is selected, everything is selected, and the line becomes a `;` comment and back. | [ ] | |
| W13 | Select two lines: `Tab`, `Shift+Tab`, `Ctrl+]`, `Ctrl+[`. | The lines are indented and outdented. | [ ] | |
| W14 | `Ctrl+F`, type `mov`, `F3`, `Shift+F3`; `Ctrl+H`; `Ctrl+G` and a line number; `Ctrl+Space` after typing `mo`; `Alt+Z`. | Find opens and moves between matches; replace opens; the caret goes to the line; the completion list opens; word wrap toggles. | [ ] | |
| W15 | Close the changed file with `Ctrl+W` and choose Don't Save. | The question "Save changes to ... before closing?" offers Cancel, Don't Save and Save, and the file on disk is unchanged. | [ ] | |

## 7. Screenshots (S)

The images are in `.reference/idearm/` and `.reference/vscode/` at the repository root; git ignores both
folders. All are 1280x800 at 100 % scaling. If the IDEARM ones are missing, capture them as "To capture the
screenshots" in [ADR-021](../adr/ADR-021-vs-code-look.md) says. The differences that ADR lists under "Known
differences from VS Code" are intended: judge them, but they are not defects.

| Id | Do | Must see | OK | Note |
|---|---|---|---|---|
| S1 | Compare `.reference/idearm/idearm-dark-1280x800.png` with `.reference/vscode/vscode-dark-modern-1280x800.png`. | The same layout and sizes: title bar, activity bar, side bar, tabs, breadcrumbs, panel, status bar. Approve, or list the differences. | [ ] | |
| S2 | Compare `.reference/idearm/idearm-light-1280x800.png` with `.reference/vscode/vscode-light-modern-1280x800.png`. | As S1, for the light theme. | [ ] | |
| S3 | Look at `.reference/idearm/idearm-midnight-1280x800.png`. | IDEARM's own blue-black theme with the same layout; there is no VS Code image for it. Approve, or list what looks wrong. | [ ] | |
| S4 | Decide on the rounded cards 4 px apart (ADR-021 leaves this to you). | Write "keep" or "flat" in the note. | [ ] | |

## Known not done (do not report)

These are listed as not done in [the shortcuts page](../user/workbench-shortcuts.md) or in the ADRs:

- `F12` and `Shift+F12` (definition and references) do nothing in the editor yet.
- `Esc` does not leave full screen; use `F11` or `Ctrl+Alt+F11`.
- `Ctrl+Shift+N`: there is no new project wizard.
- `Alt+F4` and the Close button close the window without asking about unsaved files.
- `Ctrl+N` opens a new untitled file instead of creating one in the Explorer.
- `Win+Z`, `Win+Left`, `Win+Right`, `Win+Up` and `Win+Down` are Windows' own and were never tried by hand;
  a note about them is welcome, but they are not steps.
- A file run without a project does not get the run-time data files of its folder, and an include outside
  its folder is refused (ADR-019). Such a program needs a project.
- While a terminal has the keyboard, `Ctrl` with one letter goes to its shell, except `Ctrl+B` and `Ctrl+J`
  (ADR-018). That is intended.

## After the check

Each failed step becomes an item of roadmap phase 5, is fixed, and is checked again by its id. ADR-018
becomes Accepted when section B passes, ADR-020 when section T passes in its three columns, and ADR-021
when you approve the screenshots of section S.
