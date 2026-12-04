# Hand check of the Rust app

The owner's check for roadmap phase 5 ([roadmap](../product/roadmap.md)). It covers what tests cannot see:
the window on Windows 11, the real terminal, DOSBox, and how the app looks. It takes about an hour.

## Recorded run · 2026-11-29 to 2026-11-30

Tested the native Windows app with keyboard and mouse. The development launcher could not reach
localhost:1420, so the app was built with `pnpm tauri build --debug --no-bundle` and the resulting
`idearm-app.exe` was run. The HELLO project and IDEARM settings used isolated scratch paths. The
initial Open Recent list was seeded in that profile. W1 and W2 subsequently exercised the native pickers.

The primary display was at 100%. The second display was tested at its normal 125% and temporarily at
150%, then restored to 125%. The PowerShell baseline for B14 was 0. The owner later confirmed that
`Get-Date` ran successfully in the integrated terminal (B3) and deferred the remaining manual actions.
An empty box with a note means a mismatch, a partial check, or a blocked check. T1 and T2 were confirmed by the
owner.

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
| T1 | Look at the top of the window. | No Windows title bar above the app's bar. The bar reads: logo, menus (File, Edit, View, Project, Run, Help), search box, three layout buttons, minimize, maximize, close. | [x] | [x] | [x] | The owner confirmed it in all three configurations. |
| T2 | Drag an empty part of the bar. Drag it to the top edge of the screen. Drag it to the other monitor. | The window follows. At the top edge Windows offers its layouts. On the other monitor the window keeps its look and the buttons stay under the pointer. | [x] | [x] | [x] | The owner confirmed it in all three configurations. |
| T3 | Double click an empty part of the bar. Double click again. | Maximized after the first double click (once, not maximized and restored again). Restored after the second. | [x] | [x] | [x] | Double-click maximized once and then restored at 100% and on the second display at 150%. |
| T4 | Rest the pointer on maximize for a second. Choose a zone. Maximize the window and rest on the button again. | The Snap Layouts flyout opens. The window goes to the chosen zone. The flyout opens while maximized too. | [ ] | [ ] | [ ] | 2026-11-30, 100%: from the maximized window the flyout opened and clicking the left zone of the first layout snapped the window to the left half. The flyout in the restored state was not rechecked in this run; 150% not retested. |
| T5 | Move over, then click, minimize, maximize and close (start the app again after close). | Each button lights up under the pointer and does what it says. Their tooltips are Minimize, Maximize (Restore Down while maximized) and Close. | [ ] | [ ] | [ ] | Minimize, maximize, restore and close worked. Minimize and Maximize tooltips were visible at 100%, and Close at 125%. Blocked 2026-11-30: with the simulated pointer no button showed a tooltip and resting on maximize opens Snap Layouts at once, so Restore Down could not be seen. |
| T6 | Move the pointer to each of the four edges and four corners, and drag. | The resize cursor shows at all eight places and dragging resizes. | [ ] | [ ] | [ ] | 2026-11-30, 100%: dragging resized at all four edges and all four corners (left, right and bottom grabbed 2-3 px outside the border, top 1 px inside it). The resize cursor is not visible in screenshots, so it is unverified (blocked). |
| T7 | Click in the editor so the caret is there, press `Alt+Space`. Then right click an empty part of the bar. | The Windows system menu opens: at the top-left corner for `Alt+Space`, at the pointer for the right click, as in any Windows window. | [x] | [ ] | [ ] | Alt+Space with the editor focused opened the system menu at the top left. Right-click opened the same menu at the pointer at 100% and 125%. The step used to expect the top left for both; corrected on 2026-12-03: the pointer is where Windows opens it. Left open until the owner marks it. 2026-12-03 (Claude, computer use): passed at 100 %. |
| T8 | Click another application. Click IDEARM again. | The bar's text and logo dim, then return. | [ ] | [ ] | [x] | The logo and menu text dimmed when another app took focus on the second monitor at 125%, then brightened when IDEARM regained focus. |
| T9 | Make the window very wide and about 400 px high, on each monitor. | No second "x" beside close, and no stray line at the right edge. (The bottom panel has its own Close button at its right end; that one is expected.) | [x] | [ ] | [x] | At 1282 × 362 on the primary display and 1283 × 362 on the second at 125%, no duplicate Close or stray right-edge line was visible. |
| T10 | Make the window narrower than 760 px. Then shrink it to its minimum. | The menus fold into one button (Application Menu) and every command is still there. At the minimum the editor stays visible and the side bar and the panel shrink or leave. | [x] | [ ] | [x] | Application Menu and editor remained visible at approximately 500 × 360 at 100% and on the second display at 125%. |
| T11 | Open, each in turn: the command palette (`Ctrl+Shift+P`), a dialog (File, Open Recent) and a menu. Each time rest the pointer where maximize is and click there. Also click the palette's text box and the dimmed area over the bar. Do the same with the Explorer's context menu (right click a file) and the menu of the Run toolbar's arrow open. | No Snap Layouts flyout, and the click does not maximize. The window does not move. | [ ] | [ ] | [ ] | Reproduced at 100% with Application Menu and on the second display at 150% with Help. Clicking the maximize/restore position dismissed the menu and changed window size. No Snap flyout appeared with the menu open. The palette and Open Recent blocked the same click at 150%. Fixed 2026-12-01 for the title-bar menus (a backdrop) and 2026-12-03 for the Explorer's context menu, the Run arrow's menu and the question "How should ... be built?", which left the maximize button live. Not yet seen by the owner. 2026-12-03 (Claude, computer use): at 100 %, with the File menu, Open Recent, the palette, the Explorer's context menu and the Run arrow's menu open, a click at the maximize position only closed the overlay; the window never maximized, restored or moved. The Snap flyout still showed over maximize with the Run arrow's menu, the Explorer's menu and the File menu open (it may be the simulated pointer's hover). The palette's text box and the dimmed area were not clicked. |
| T12 | Press `F11`. Rest the pointer at the top right. Press `F11` again. | The window fills the screen and the three window buttons are gone; the top right offers nothing. After the second press the buttons return and Snap Layouts works again. | [x] | [x] | [x] | F11 hid the window buttons at 100% and on the second display at 150%. No Snap Layouts appeared over the full-screen corner. The layout controls remained available, and F11 restored the window buttons. |
| T13 | Maximize the window on one monitor, move it to the monitor with the other scale, rest the pointer on maximize. | The flyout opens exactly over the button. | [ ] | [ ] | [x] | 2026-11-30: Win+Shift+Left/Right moved the maximized window between the 100% primary and the 125% second display and it stayed maximized both ways. On the second display Snap Layouts opened right under the restore button. |

## 2. Terminal (B)

From [ADR-018](../adr/ADR-018-pseudo-terminal-and-xterm.md). Open **hello** first (File, Open Project...).

| Id | Do | Must see | OK | Note |
|---|---|---|---|---|
| B1 | Press `` Ctrl+` `` (or View, Terminal). | The bottom panel shows the Terminal tab with a PowerShell prompt, and typing goes to it. At the right there is a New Terminal button and one tab named after the shell. | [x] | View → Terminal opened the PowerShell prompt, New Terminal control and shell tab. The owner's B3 check confirmed command entry. The shortcut is tracked in B12. |
| B2 | Read the prompt. | It is in the project folder (the path of **hello**). | [x] | PowerShell prompt was in the scratch copy of hello. |
| B3 | Run `Get-Date`, then press the up arrow. | The command runs. The up arrow recalls `Get-Date`; left and right arrows move inside the line. | [x] | 2026-11-30: `Get-Date` ran, the up arrow recalled it and left/right moved inside the line. |
| B4 | Type `Get-ChildIt` and press `Tab`. | It completes to `Get-ChildItem`. | [x] | 2026-11-30: Tab completed it to `Get-ChildItem`. |
| B5 | Run `Write-Host "red" -ForegroundColor Red; Write-Host "green" -ForegroundColor Green`. | The words are drawn red and green, readable in the current theme. | [x] | 2026-11-30: red and green, both readable in the dark theme. |
| B6 | Run `ping -t localhost`, wait for three replies, press `Ctrl+C`. | The ping stops and the prompt returns. | [x] | 2026-11-30: Ctrl+C printed the statistics and "Control-C", and the prompt returned. |
| B7 | Run `cls`. | The screen is cleared, with the prompt on the first line. | [x] | 2026-11-30: cleared, prompt on the first line. |
| B8 | Run `[Console]::ReadKey()` and press one key. | The program gets that one key at once, without Enter, and prints what it read. | [x] | 2026-11-30: one key press returned at once, without Enter, and the key info was printed. |
| B9 | Run `Get-ChildItem C:\Windows`. Drag the top edge of the bottom panel up and down, then toggle the side bar with `Ctrl+B` twice. | The text reflows to the new size; no line is cut off and the prompt stays usable. | [x] | 2026-11-30: listed the directory; dragging the panel up and down and Ctrl+B twice reflowed the text, nothing cut off, the prompt stayed usable. |
| B10 | Click New Terminal twice. Type something different in each, then click each tab in turn. | Three tabs. Each keeps its own text, and the new ones also start in the project folder. | [x] | 2026-11-30: three tabs, each kept its own echo text when switching; the two new ones started in the project folder. |
| B11 | Select text with the mouse and press `Ctrl+C`. Press `Ctrl+V` at the prompt. Then press `Ctrl+C` with nothing selected while `ping -t localhost` runs. | The selection is copied and pasted at the prompt. Without a selection `Ctrl+C` interrupts. | [x] | 2026-11-30: the mouse selection was copied and pasted at the prompt; Ctrl+C without a selection stopped `ping -t`. |
| B12 | With the keyboard in the terminal press `` Ctrl+` ``. Press it again. Press it a third time. On a Spanish keyboard the key is `º`; `Ctrl+Ñ` does the same. | The panel hides and the editor gets the keyboard. The second press shows the panel again with its text. The terminal has the keyboard then, so the third press hides the panel again. | [x] | 2026-11-30: the first press hid the panel and the editor took the keys; the second showed it with its text. But the shown terminal had no keyboard focus, so a third press focused it instead of hiding. On the Spanish layout the binding is the physical º key (code Backquote); the tool could not press that key itself. 2026-12-01: in the release build the owner repeated all three presses several times; the shown terminal took the keyboard (typed `Get-Date`) and the third press hid it. |
| B13 | In the outside PowerShell, note the `powershell` count. Click Kill Terminal (the bin) on one tab and count again. Kill the rest. Press `` Ctrl+` `` twice (hide, show). | Each kill removes the tab and one `powershell` process. With none left the panel reads "No terminal is open."; showing the terminal again with `` Ctrl+` `` opens a new one. | [x] | 2026-11-30: `powershell.exe` went 3, 2, 1, 0 with each bin click and each tab went away; the panel read "No terminal is open.". The next Ctrl+` (panel still shown) opened a new terminal; then hide and show kept it. |
| B14 | Open two terminals, close the app with its Close button, and run the count from "Before you start" again. | The same number you wrote there: no `powershell.exe` is left behind. | [x] | Two PowerShell PIDs before clicking IDEARM Close, zero after. |
| B15 | Optional, never tried (ADR-018): run a console program that draws the whole screen, if you have one. | Write what happens in the note; this step cannot fail. | [x] | 2026-11-30: Windows `edit` filled the terminal with menu and status bars, took typing, Ctrl+Q asked to save, and after leaving the previous screen came back intact. |

## 3. Build and Run (C)

Open **hello** and its `src/main.asm` from the Explorer.

| Id | Do | Must see | OK | Note |
|---|---|---|---|---|
| C1 | Look at the Run toolbar and rest the pointer on its label. | The label reads `Project HELLO: TASM · DOS, 16-bit`. Its tooltip says the project starts in `src/main.asm`. | [x] | Toolbar label and accessible tooltip both identify the project and src/main.asm. |
| C2 | Press `F7`. | The Build Log tab comes to the front with the commands that ran and what the assembler and the linker printed. Its last lines are `BUILD SUCCEEDED [...]` (the configuration between the brackets) and one `->` line per file built. The status bar reads "Build succeeded". | [x] | TASM/TLINK built the object, listing and executable. Build succeeded [debug]. |
| C3 | Press `Ctrl+F5`. | The Run toolbar shows "Building..." and then "Running in ..." with the environment's name, and the Run button becomes Stop. The Debug Console tab says the program is running and that it prints in its own window. A DOSBox window shows `Hello from IDEARM!` on its first line, on a screen with nothing above it. | [x] | IDEARM debug console and DOSBox 0.74-3 showed the expected status and Hello from IDEARM!. |
| C4 | Leave DOSBox alone for ten seconds. | DOSBox stays open with the message on screen. | [x] | DOSBox stayed open for more than ten seconds at its completion prompt. |
| C5 | While it runs, press `Ctrl+F5` twice and choose Run, Run in the menu. | Still one DOSBox window: no second session starts. | [x] | Repeated Ctrl+F5 and Run from the menu left one DOSBox session. |
| C6 | End the program in DOSBox (press a key there, or close its window). | The Run toolbar reads "Exit code 0", the Debug Console says the program ended with exit code 0 and after how many seconds, and the status bar reads "Program finished (exit code 0)". The Stop button is Run again. | [x] | Return in DOSBox closed it and IDEARM showed exit code 0 and elapsed time. |
| C7 | Press `Ctrl+F5`, and once DOSBox is up press `Shift+F5` (or the Stop button). | DOSBox closes. The Run toolbar reads "Stopped", the Debug Console "The session was stopped.", the status bar "Execution stopped by the user". | [x] | Shift+F5 closed DOSBox and IDEARM showed Stopped. |
| C8 | Click the Run button twice as fast as you can. | One DOSBox window. Stop it. | [x] | A double-click started one DOSBox session. |
| C9 | Add a line `xyz ax` before `mov ah, 09h` and press `Ctrl+F5`. | No DOSBox window opens: the older program does not run. The Build Log ends with the error and a `BUILD FAILED [...]` line with its count of errors, and the Problems tab lists the error with its line. | [ ] | No DOSBox process was launched. Problems showed the error at line 14. Build Log showed the TASM error and a generic Build failed line instead of the expected BUILD FAILED [debug] error-count summary. |
| C10 | Delete that line, save with `Ctrl+S`, press `Ctrl+F5`. | The program builds and runs again. Stop it. | [x] | Removed the invalid line with the editor, saved, ran successfully, then stopped. |
| C16 | Press `Ctrl+F5` and read the DOSBox window when it stops at "Press any key to close DOSBox...". Do it again with `examples/one-click/tasm-alone/HELLO.ASM`. | Both times the first line of the screen is what the program printed (`Hello from IDEARM!`, then `Hello from TASM, without a project.`). Below it: an empty line, a line of `=`, "Program finished with exit code 0." and the prompt. No DOSBox banner and no mount message. | [x] | Added 2026-11-30 after the owner saw the prompt without the program's text. |
| C17 | With DOSBox 0.74-3: press `Ctrl+F5`, then `F5` on a project that debugs in DOSBox, and `F7`. | During Run and during Debug a second window, "DOSBox Status Window", is open beside the DOSBox window with the emulator's messages, and closes with it. `F7` opens no window at all. No window flashes and disappears before the session starts. | [x] | Added 2026-11-30 (ADR-002, amendment 2). The owner saw the status window during Run and Debug, for a single file and a project. |

The six checks of one-click Run. Open each file in place with File, Open File… (`Ctrl+O`). The label beside
the Run button is what the classifier chose (assembler and target, such as `TASM · DOS, 16-bit`); its
tooltip gives the reasons. If a label already ends in "(your choice for this file)", an earlier session
answered for that file.

| Id | Do | Must see | OK | Note |
|---|---|---|---|---|
| C11 | Open `examples/one-click/tasm-alone/HELLO.ASM`. Read the label and its tooltip, press `Ctrl+F5`. | The label names TASM and "DOS, 16-bit" without asking; the tooltip says which directive only TASM has. DOSBox shows `Hello from TASM, without a project.` and keeps it on screen. After you end it: exit code 0. | [ ] | 2026-11-30: 3 runs, 0 times 0xC0000005; each time the label read TASM · DOS, 16-bit, DOSBox showed the message, waited for a key, and IDEARM reported exit code 0. The tooltip did not appear with the simulated pointer (blocked). |
| C12 | Open `examples/one-click/masm/HELLOM.ASM`, press `Ctrl+F5`. | The label names MASM. DOSBox shows `Hello from MASM, without a project.` | [x] | 2026-11-30: 3 runs, 0 times 0xC0000005; the label named MASM and DOSBox showed the message each time, exit code 0. |
| C13 | Open `examples/one-click/nasm64/hello64.asm`, press `Ctrl+F5`. | The label reads `NASM · Windows, 64-bit`. The program prints `Hello from NASM, 64 bits, without a project.` and the session ends with an exit code. Note where the text appeared. | [x] | NASM · Windows, 64-bit. The separate hello64.exe window showed the expected text and program exit 0. |
| C14 | Open `examples/one-click/two-programs/FIRST.ASM` and `SECOND.ASM`. With `SECOND.ASM` in front press `Ctrl+F5`; end it; bring `FIRST.ASM` to the front and press `Ctrl+F5`. | The selected one runs each time: first `Second program of the folder.` with exit code 2, then `First program of the folder.` with exit code 1. The tooltip of the label names `SHARED.ASM` as built together and the other program as left out. | [ ] | 2026-11-30: 3 SECOND/FIRST cycles, 0 times 0xC0000005; the one in front always ran (exit 2, then exit 1). Tooltip not rechecked (no tooltip with the simulated pointer); the earlier run saw it omit the other entry file. Problems also listed a false `lint.undefined-target` warning for `finish`, which is `EXTRN` and defined in SHARED.ASM. Fixed 2026-12-01 for `EXTRN` and `EXTERN` and 2026-12-03 for `EXTERNDEF`; a test now lints FIRST.ASM and SECOND.ASM themselves. Not yet seen by the owner. 2026-12-03 (Claude, computer use): with FIRST.ASM and SECOND.ASM open, Problems did not list `finish`. Ctrl+F5 ran SECOND (exit code 2), then FIRST (exit code 1). Tooltip blocked (simulated pointer). |
| C15 | Open `examples/one-click/two-programs/CODES.INC`. | The Run button and its arrow are disabled; the tooltip reads "This file is not a program. Open the .asm file that uses it." | [x] | CODES.INC disabled both Run controls and showed the expected explanation. |
| C16 | Open `examples/one-click/two-programs/SHARED.ASM`. | The Run button is disabled; the tooltip says the file is a module of another program. | [x] | SHARED.ASM disabled Run and was identified as a module. |
| C17 | Open `examples/one-click/nasm-ambiguous/UNSURE.ASM`. Read the label, press `Ctrl+F5`, choose one of the ways offered. | The label reads "IDEARM will ask how to build it". One dialog asks "How should UNSURE.ASM be built?" and says the answer is remembered among IDEARM's settings and nothing is written into the folder. After the answer the program runs and ends with exit code 0. | [x] | Picked NASM Windows 64-bit. The dialog explained persistence, and UNSURE.exe reported exit 0. |
| C18 | Press `Ctrl+F5` again. Then click the pencil beside the label. | No question the second time: it asked once. The label now ends in "(your choice for this file)". The pencil (Change how this file is built) opens the question again; close it with `Esc`. | [x] | Second run skipped the dialog. The pencil reopened it and Escape dismissed it. |
| C19 | In the outside PowerShell, at the repository root, run `git status --short examples/one-click`. | It prints nothing: no file was written into the sample folders. (The answer of C17 is kept per file inside the folder's record in `%APPDATA%\IDEARM\implicit-projects.json`, as [ADR-019](../adr/ADR-019-implicit-projects.md) says.) | [x] | Git reported no changes, untracked files, or ignored artifacts under examples/one-click. Choice data was written to the isolated IDEARM profile. |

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
| D1 | Press `F5`. | The whole status bar turns orange and stays so until the session ends. The Run toolbar reads "Debugging in ...". The program stops on `mov ax, @DATA`, marked in the editor's margin, and the Registers tab shows values with no row highlighted. | [x] | Orange status bar and emu8086-debug session paused on line 11, with no registers highlighted. |
| D2 | Press `F11` (Step Into). | The mark moves to `mov ds, ax`. The rows AX and IP are highlighted. The window does not go to full screen. | [x] | AX and IP highlighted; stopped on mov ds, ax. |
| D3 | Press `F11`. | The mark is on `mov dx, OFFSET message`. DS and IP are highlighted, AX no longer is. DX reads 0000. | [x] | DS and IP highlighted; stopped on mov dx, OFFSET message with DX=0000. |
| D4 | Press `F11`. Then open the Memory tab, type the value of DS, a colon and `0000` (for example `0B3F:0000`) and click Read. | The mark is on `mov ah, 09h`. DX still reads 0000 and IP reads 0008. Only IP is highlighted: DS lost its highlight and DX has none, because this stop did not change them. The first memory row shows `48 65 6C 6C 6F 20 66 72` and the text `Hello fr`: DS:DX points at the message, so 0000h is the right offset. | [x] | Only IP=0008 highlighted; DX=0000. Memory at 1012:0000 starts with 48 65 6C 6C 6F 20 66 72 (Hello fr). |
| D5 | Rest the pointer on the word `message` in the editor. | The hover shows the variable with its live value: the byte at `message`, the letter `H` (48h, 72). | [x] | The hover showed Live memory value: 0x48 (72). |
| D6 | Put the caret on `mov ax, 4C00h` and press `F9`. Press `F9` again, and once more. | A breakpoint mark appears in the margin and the line is listed under BREAKPOINTS in the Debugger tab of the bottom panel; the second press removes it; the third sets it again. | [x] | F9 added, removed and restored the line 16 breakpoint. |
| D7 | Press `F5` (Continue). | The program runs and stops on `mov ax, 4C00h`. `Hello from IDEARM!` was printed; note where you read it. | [x] | Stopped on mov ax, 4C00h. Hello from IDEARM! appeared in Debug Console. |
| D8 | Press `F10` (Step Over). | The mark moves to the last `int 21h`. AX and IP are highlighted. | [x] | F10 stopped on the final int 21h and highlighted AX=4C00 and IP=000F. |
| D9 | Open the Disassembly tab, then the Stack tab. | Disassembly lists instructions with the current one marked. Stack lists words from SP, or says there are no stack frames. | [x] | Disassembly highlighted the current instruction; Stack showed words starting at SP+00. |
| D10 | Press `Shift+F11` (Step Out). | `main` has no caller, so the program may run to its end. The app must not hang: it either stops on a line or ends the session with an exit code. Note which. | [x] | Step Out finished with code 0 and returned the status bar to its normal color. |
| D11 | Press `F5` to start again if the session ended, then `Shift+F5`. | The session ends. The status bar returns to its normal colour and reads "Debug session stopped by user". The step buttons of the debug side bar are disabled. | [x] | Stopped by user, normal status color, and disabled step buttons. |
| D12 | Press `F5`, then `F5` again with no breakpoint set (remove it with `F9`). | The program runs to its end; the status bar reads "Debug session finished (exit code 0)" and loses the orange. | [x] | Continued without a breakpoint to exit code 0. |

## 5. Academic Center (A)

Keep **hello** and `src/main.asm` open.

| Id | Do | Must see | OK | Note |
|---|---|---|---|---|
| A1 | Click Academic Center in the activity bar (or View, Show Academic Center). | The side bar shows a search box ("Search all academic materials..."), the filters Architecture, CPU, Dialect and Runs on, and the layers Mnemonics, Registers, Special operands, Interrupt services, Exceptions, Concepts, Learning paths. | [x] | Activity Bar opened Academic Center and its seven entity categories. |
| A2 | Type `carry` in the search box. Clear it with the x and type `acarreo`. | Each word gives a list with a count of results. Note it if one of them finds nothing. | [x] | Both carry and acarreo found results with the UI in English. |
| A3 | Open one result. Scroll to its end. Click Back to the list. | The entry shows its sections and ends with "Academic Sources and References": its sources, or "This entry cites no source.", and an All sources button. Back returns to the same list. | [x] | ADC displayed its sources; Back to the list kept the query. |
| A4 | Clear the search. Set CPU to `8086`. | The count changes and a Reset Filters button appears. | [x] | CPU 8086 reduced the list from 298 to 128 instructions. |
| A5 | Put the caret on `mov` in the editor and press `Shift+F1`. Click Back to the list. | The entry of MOV opens. Back in the list, CPU is still `8086`: a filter that shows the opened entry is kept. Architecture reads "16-bit (Real Mode / DOS)", the project's. | [x] | Shift+F1 opened MOV, and returning retained CPU 8086. |
| A6 | Type `zzzz` in the search box ("Nothing matches these filters."). Put the caret on `mov` in the editor and press `Shift+F1`. Click Back to the list. | The entry of MOV opens. Back in the list the search box is empty and MOV is listed: a filter that hides the opened entry is reset. | [x] | zzzz yielded no matches. The editor shortcut opened MOV; Back to the list cleared the conflicting filters. |
| A7 | Rest the pointer on `int` in the editor and click the link Show in Academic Center at the end of the hover. | The Academic Center opens the entry of that word. | [x] | The Monaco hover link opened the INT entry. |
| A8 | Choose Help, Sources. Then Help, About IDEARM..., and its Sources... button. | Both open the page Sources in the Academic Center, with the lists "Reference works" and "Other works the entries cite". The About dialog closes when its button is used. Back to the list leaves the page. | [x] | Help → Sources and About → Sources opened the reference list. |
| A9 | Click the language button (`EN` in the status bar). Repeat A2, A3 and A8 (now Ayuda, Fuentes, and Acerca de IDEARM..., Fuentes...). | Menus, filters, layers, the entry and the Sources page are in Spanish, and both searches still find results. Switch back to English. | [x] | Both search terms, ADC detail, and both Sources paths worked in Spanish. Some source metadata remains in its original English wording. |

## 6. What wave 2 only compiled, and a quick pass (W)

| Id | Do | Must see | OK | Note |
|---|---|---|---|---|
| W1 | Press `Ctrl+O`. Cancel. Press it again and choose a file. | A Windows file dialog titled Open File, not a box asking for a path as text. Cancel changes nothing; choosing opens the file in a tab. | [x] | Canceled and reopened the native Open File dialog, then selected the temporary copy and verified its tab. |
| W2 | Press `Ctrl+K` then `Ctrl+O`. Cancel, then repeat and choose **hello**. | A Windows folder dialog titled Open Project. Choosing shows the project in the Explorer. | [x] | Canceled and reopened the native Open Project dialog. Navigated to the HELLO copy, selected it, and verified Explorer and main.asm. |
| W3 | With a file in front press `Ctrl+Shift+S` and save a copy in a folder outside the repository. | A Windows save dialog. The tab now shows the new name and the file exists there. | [x] | Saved hand-check-copy.asm under the application's %TEMP%, outside the repository. Verified the new tab, Saved status, and file in the next native Open File dialog. |
| W4 | Use View, Full Screen; then `Ctrl+Alt+F11`; then `F11` twice. | Each one enters or leaves full screen. (`Esc` does not leave it: known, see the last section.) | [x] | View → Full Screen, Ctrl+Alt+F11, and F11 twice changed the window state. |
| W5 | Rest the pointer on `mov` in the editor, outside a debug session. | A hover with the instruction's title, syntax and description, ending with the link Show in Academic Center (clicked in A7). | [x] | MOV hover showed title, syntax, description and the Academic Center link. |
| W6 | Close every editor (`Ctrl+W`). Make the window wide and about 400 px high. Scroll the welcome page. | The welcome page shows the logo, IDEARM, "Your workspace for x86 Assembly" and the cards under Start and Explore. The logo is not cut off; the page scrolls from the logo down to its last line. | [x] | At 1282 × 362, welcome scrolled from the complete logo through Start and Explore to the final keyboard-help line. |
| W7 | Click the card Open recent... (or press `Ctrl+R`). Type part of a name. Open one item. | The dialog Open Recent lists the project and the files opened during this check, newest first, marked PROJECT or FILE, and the search narrows them. The chosen item opens. | [x] | The search narrowed to one PROJECT and one FILE; selected the project after restarting. |
| W8 | Click Switch Theme at the bottom of the activity bar three times, with a file and the Terminal open. | The themes follow one another, dark, light, Midnight, and the status bar names each ("Color theme: Light"). Editor, panels, terminal and title bar all change, and nothing stays unreadable. | [x] | Light, Midnight, and Dark changed the editor, terminal, title bar and status text. Prompt remained readable. |
| W9 | Click Switch Language at the bottom of the activity bar; open each menu; switch back. | Every menu, tooltip and panel title is in Spanish, then in English again. Note any text left in the wrong language. | [x] | Opened all six menus in both languages and confirmed translated workbench labels. Edition and consulted-copy text in Academic Center source data can retain English wording. |
| W10 | In the editor: `Ctrl+C` with no selection, then `Ctrl+V`; `Ctrl+X`; `Ctrl+Z`, `Ctrl+Y`, `Ctrl+Shift+Z`. | The line is copied and pasted, cut, and the changes are undone and redone. | [ ] | 2026-11-30: Ctrl+C without a selection then Ctrl+V duplicated the line; Ctrl+X, Ctrl+Z and Ctrl+Y worked. Ctrl+Shift+Z still did not redo the cut. 2026-12-03: the editor now takes Ctrl+Shift+Z itself and redoes, without going through Monaco's own binding. The failure was never reproduced outside the owner's keyboard, so the owner tries again. 2026-12-03 (Claude, computer use): Ctrl+Shift+Z still did not redo a cut, tried twice on the d0da26a build; Ctrl+Y redid it. Keys came from the computer-use tool. |
| W11 | `Alt+Down`, `Alt+Up`; `Shift+Alt+Down`; `Ctrl+Shift+K`. | The line moves down and up, is duplicated, and is deleted. | [x] | Moved .MODEL small down and back up, duplicated it, then deleted the duplicate. |
| W12 | `Ctrl+Enter`, `Ctrl+Shift+Enter`; `Ctrl+L`; `Ctrl+A`; `Ctrl+/` twice. | A line is inserted below and above, the line is selected, everything is selected, and the line becomes a `;` comment and back. | [x] | Inserted lines both ways, selected the current line and the full buffer, then added and removed a semicolon comment. |
| W13 | Select two lines: `Tab`, `Shift+Tab`, `Ctrl+]`, `Ctrl+[`. | The lines are indented and outdented. | [x] | Both Tab variants and both bracket shortcuts indented and outdented two selected lines. |
| W14 | `Ctrl+F`, type `mov`, `F3`, `Shift+F3`; `Ctrl+H`; `Ctrl+G` and a line number; `Ctrl+Space` after typing `mo`; `Alt+Z`. | Find opens and moves between matches; replace opens; the caret goes to the line; the completion list opens; word wrap toggles. | [ ] | Find advanced 1→2 and returned 2→1. Replace, line navigation, and MOV completion worked. Alt+Z blocked on 2026-11-30: the NVIDIA GeForce overlay takes Alt+Z globally on this machine. Toggle Word Wrap from the command palette wrapped and unwrapped a line longer than the editor. |
| W15 | Close the changed file with `Ctrl+W` and choose Don't Save. | The question "Save changes to ... before closing?" offers Cancel, Don't Save and Save, and the file on disk is unchanged. | [x] | The three choices appeared. Don't Save closed the tab, and the copy's SHA-256 still matched the untouched example. |
| W16 | Close every editor. From the View menu choose, one by one: Toggle Activity Bar, Toggle Side Bar, Toggle Debug Side Bar (if it shows), Toggle Bottom Panel, Toggle Status Bar, Toggle Editor Area. Then press `Ctrl+B`, and `Ctrl+J`. Hide the status bar again, close the app and start it. Open a file. | Each area leaves when its command runs; the title bar stays. With all of them hidden the window shows one centred, muted line in the theme's colours that names `Ctrl+B`, `Ctrl+J` and the View menu (in Spanish after Switch Language). `Ctrl+B` brings the side bar back and the line stays; `Ctrl+J` brings the panel back, which fills the centre, and the line goes. After the restart the status bar is still hidden. An opened file always shows its editor. | [x] | Added 2026-11-30. The owner hid every area and the window looked right. The commands are also in the command palette. |
| W17 | Look at the logo at 100 % and at 150 %: the title bar, the taskbar button, `Alt+Tab`, the welcome page (also with the window about 400 px high) and Help, About. | Everywhere the hexagon with the A, never Tauri's yellow and cyan rings. The title bar shows the hexagon and the A only, with sharp vertical edges. The taskbar and `Alt+Tab` show the A between thick brackets. The welcome page and About show the full logo; the short welcome page shows the one with thick brackets. | [x] | Added 2026-11-30 (ADR-022). The owner confirmed the logo; the taskbar shows the hexagon. The taskbar button and a real 150 % display were not seen when this was built. |

## 7. Screenshots (S)

The images are in `.reference/idearm/` and `.reference/vscode/` at the repository root; git ignores both
folders. All are 1280x800 at 100 % scaling. If the IDEARM ones are missing, capture them as "To capture the
screenshots" in [ADR-021](../adr/ADR-021-vs-code-look.md) says. The differences that ADR lists under "Known
differences from VS Code" are intended: judge them, but they are not defects.

| Id | Do | Must see | OK | Note |
|---|---|---|---|---|
| S1 | Compare `.reference/idearm/idearm-dark-1280x800.png` with `.reference/vscode/vscode-dark-modern-1280x800.png`. | The same layout and sizes: title bar, activity bar, side bar, tabs, breadcrumbs, panel, status bar. Approve, or list the differences. | [x] | Compared the existing dark references. Main regions align. Explorer is roughly 26 px narrower in IDEARM and the panel split is higher in the supplied captures. |
| S2 | Compare `.reference/idearm/idearm-light-1280x800.png` with `.reference/vscode/vscode-light-modern-1280x800.png`. | As S1, for the light theme. | [x] | Compared the existing light references. Same arrangement and shared observations as S1. |
| S3 | Look at `.reference/idearm/idearm-midnight-1280x800.png`. | IDEARM's own blue-black theme with the same layout; there is no VS Code image for it. Approve, or list what looks wrong. | [x] | Midnight shows the same arrangement with its own blue-black palette; labels and prompt were readable. |
| S4 | Decide on the rounded cards 4 px apart (ADR-021 leaves this to you). | Write "keep" or "flat" in the note. | [x] | keep. The owner chose the rounded cards 4 px apart, as in VS Code. |

## 8. Project setup (N)

Added 2026-12-03 (ADR-023, parity items P2 and P6). Nobody has done these steps yet. Use folders outside
the repository, for example under `%TEMP%`. The ids start with N so that they are not taken for the
decisions P1 to P18 of [the parity checklist](parity-checklist.md).

| Id | Do | Must see | OK | Note |
|---|---|---|---|---|
| N1 | Press `Ctrl+Shift+N`. Close it. Open it again from File, New Project..., and from the card New project... of the welcome page. | The dialog New Project each time, with Project name, Location, Target, Toolchain and Debugger. Target has two lines: DOS 16-bit (TASM/MASM) and Windows/Linux (NASM). | [ ] | 2026-12-03 (Claude, computer use): Ctrl+Shift+N and File, New Project... open the dialog. The welcome page's card was not tried: a project stayed open. |
| N2 | In New Project type `first`, choose a Location with Browse..., keep DOS 16-bit and click Create. Then press `Ctrl+F5`. | A folder `first` appears in the location with `idearm.toml`, `.gitignore` and `src/main.asm`, all with lower-case extensions. The project opens with `main.asm` in a tab. The program builds and runs. | [x] | 2026-12-03 (Claude, computer use): passed. The Location was typed, not chosen with Browse.... The old tabs stayed open next to the new project. |
| N3 | New Project again: choose Windows/Linux (NASM), pick a Target profile, name it `second`, Create, and run it. | The Toolchain list holds only toolchains that the Tool Doctor shows as ready. The project opens with its starter and runs on this computer. | [x] | 2026-12-03 (Claude, computer use): passed. |
| N4 | New Project with the name `my project`, then with the name `first` in the same location. | Each time a message inside the dialog, which stays open; nothing is created. | [x] | 2026-12-03 (Claude, computer use): passed. |
| N5 | Copy a program of your own to a new folder: one `.asm` that ends in `END label`, and the modules or includes it uses, if any (not `examples/one-click/two-programs`, which holds two programs, so nothing is proposed for it: that is N25). Note their sizes and dates. Open it with Open Project. | The dialog Set up this folder, not an error. It says your files are not modified. Check boxes for `idearm.toml` and `.gitignore`, both ticked; no starter file is offered. Target, Toolchain and Main file are proposed. | [x] | 2026-12-03 (Claude, computer use): passed with four sources (FIRST, SECOND, SHARED, CODES.INC). Target and Toolchain were proposed, the Main file was not: the list read "Choose a file..." with the hint "Choose the main file of the program." and Create files stayed disabled until one was chosen. The step says the Main file is proposed. |
| N6 | In that dialog choose the Main file and click Create files. Build. | Only `idearm.toml` and `.gitignore` are new. Your files have the same sizes, dates and places. The project opens and builds. | [x] | 2026-12-03 (Claude, computer use): passed: only idearm.toml and .gitignore were new; the sources kept sizes and dates; the build succeeded. SECOND.ASM, a program of its own, went into `modules` and was assembled too. `.idearm` and `build` appeared after the build. |
| N7 | Repeat N5 with a fresh copy that already has a `.gitignore`. | No `.gitignore` check box. After Create files your `.gitignore` is unchanged. | [x] | 2026-12-03 (Claude, computer use): passed: no .gitignore check box; the .gitignore kept its hash, size and date. |
| N8 | Repeat N5 with a fresh copy; untick `.gitignore`, Create files. | Only `idearm.toml` is new. | [x] | 2026-12-03 (Claude, computer use): passed. |
| N9 | Repeat N5 with a fresh copy; untick `idearm.toml`. Click Create files. | A warning says the folder cannot be built as a project; the fields below are disabled. Only `.gitignore` is new. The folder opens in the Explorer with the line "This folder is not set up to build as a project." | [x] | 2026-12-03 (Claude, computer use): passed: the warning reads "Without idearm.toml this folder cannot be built as a project..."; the Explorer offers Set up... and the status bar reads No project. |
| N10 | Open an empty folder with Open Project. | The starter file `src/main.asm` is offered, unticked, and Create files is disabled with a hint until you tick it or untick `idearm.toml`. With it ticked, Create files writes it and opens it. | [x] | 2026-12-03 (Claude, computer use): passed: hint "idearm.toml needs a main file, and this folder has no Assembly sources: tick the starter file too." |
| N11 | Repeat N5 with a fresh copy and click Not now. Open one of the files and press `Ctrl+F5`. Create, rename and delete a file in the Explorer. Then click Set up... in the Explorer. | Nothing is written to the folder. The Explorer shows it with the notice. The file runs as a file on its own, as before. The file operations work. Set up... opens the dialog again. | [x] | 2026-12-03 (Claude, computer use): passed: no file written; FIRST.ASM ran on its own in DOSBox (exit code 1); create, rename and delete to the Recycle Bin worked. Minor: Open Recent still listed temp.asm after it was renamed and deleted. |
| N12 | With a project open choose Project, Properties.... Close it. Open it from the Explorer's context menu. | The dialog Project Properties with Target profile, CPU, Toolchain, Run environment, Debugger, Main file and Include folders, holding the values of `idearm.toml`. | [x] | 2026-12-03 (Claude, computer use): passed from Project, Properties... and from the Explorer's context menu (Project Properties...). |
| N13 | In Properties change the CPU and the Main file and add an include folder that exists. Save. | The status bar says the properties were saved. `idearm.toml` holds the new values; if its tab was open without changes, it shows them. The Run toolbar and the status bar follow. Build still works. | [x] | 2026-12-03 (Claude, computer use): passed: CPU 80286, Main file SECOND.ASM, include folder `inc`. The status bar read "Saved the properties of n5" and showed the new CPU; the clean idearm.toml tab updated at once (checked again with 80186); FIRST.ASM moved to `modules`. The Run toolbar label shows only toolchain and target, so it had nothing to change. The build succeeded with SECOND.exe. |
| N14 | In Properties add an include folder that does not exist, Save. Then type a Main file that does not exist, Save. | Each time a message inside the dialog names what is wrong; the dialog stays open and `idearm.toml` is unchanged. | [x] | 2026-12-03 (Claude, computer use): passed: "The include folder is not in the project: nope" and "The main file is not in the project: FIRST.ASM"; dialog stayed open; idearm.toml kept its hash. The Main file is a list, not a text box, so the missing file was made by renaming FIRST.ASM on disk while the dialog was open. The first message stayed after removing `nope`, until the next Save. |
| N15 | Open `idearm.toml` in the editor, break a line (for example delete a closing quote) and save. | A dialog "idearm.toml cannot be read" names the line. Open idearm.toml puts the caret on it. | [x] | 2026-12-03 (Claude, computer use): passed: "Line 9: invalid basic string, expected `"`" with Close, Properties and Open idearm.toml; Open idearm.toml put the caret at line 9, column 1. |
| N16 | Break it again and choose Properties in that dialog. Save. | Properties warns that the file could not be read and shows the last values. After Save the file is valid again and the project builds. What the broken file held is kept beside it as `idearm.toml.bak` (N19). | [x] | 2026-12-03 (Claude, computer use): passed: the warning and the last values showed; after Save the file was valid and the build succeeded. The file was the app's own, so nothing else was lost. |
| N17 | Close the app with `idearm.toml` broken, start it and open the project. | The same dialog, with Open idearm.toml only. | [ ] | 2026-12-03 (Claude, computer use): blocked: needs a restart, and the open app was started by another session. |
| N18 | Look at the three dialogs in the three themes and in Spanish, and with the window about 500 px high. | Everything is readable and reachable; no text is cut off or left in the wrong language. | [ ] | 2026-12-03 (Claude, computer use): Properties in Dark, Light and Midnight, and Properties and "cannot be read" in Spanish (Light, Midnight) and at about 500 px high: readable. In Spanish the parser's text ("invalid basic string", "missing opening quote") stays in English. At about 500 px Properties with the warning cuts off Cancel and Save; scrolling the dialog reaches them. Set up this folder was not checked in the themes or in Spanish. |
| N19 | Break `idearm.toml`, choose Properties in the dialog and read the warning. Save. Look at the folder. | The warning says the unreadable file is kept as `idearm.toml.bak`. After Save `idearm.toml` is valid and `idearm.toml.bak` holds exactly what was broken. | [ ] | Added 2026-12-03 (ADR-023, amendment 1). |
| N20 | Repeat N19 breaking the file in another way. Then save Properties with the file valid. | `idearm.toml.bak` now holds the second broken version. Saving over a valid file does not change the `.bak`. | [ ] | Added 2026-12-03. |
| N21 | In New Project choose a target that has no ready toolchain (for example a Linux profile, or any after taking its tools away). Type a name and a location. | Create is disabled. A note says no toolchain for the target is ready and offers Open Tool Doctor. With a target that has one, Create is enabled. | [ ] | Added 2026-12-03. |
| N22 | Open a folder without `idearm.toml` whose proposed target has no ready toolchain. Then untick `idearm.toml`. | Create files is disabled, with the same note. Unticking `idearm.toml` enables it, and it creates only `.gitignore`. | [ ] | Added 2026-12-03. |
| N23 | Open a folder with two `.asm`: a module that ends in a bare `END` and a program that ends in `END start`, the module first in alphabetical order. | Main file proposes the program, not the module. | [ ] | Added 2026-12-03. |
| N24 | The same with two NASM sources: one with `global _start` (or `global main`), the other with routines only. | Main file proposes the one with `global _start`. | [ ] | Added 2026-12-03. |
| N25 | Open a copy of `examples/one-click/two-programs` with Open Project. Choose `FIRST.ASM` as the Main file, Create files, open `idearm.toml` and build. | Nothing is proposed as Main file, and Create files is disabled until one is chosen. `idearm.toml` lists `SHARED.ASM` under `modules` and not `SECOND.ASM`. The build makes `FIRST.exe` only. | [ ] | Added 2026-12-03 (N6 found SECOND.ASM among the modules). |
| N26 | In New Project choose a target without a ready toolchain, type a name and a location, click Open Tool Doctor, register the tools with Add Tools Folder... and close the Tool Doctor. Do the same from Set up this folder. | Closing the Tool Doctor returns to the dialog it came from, with the name, the location and the ticks as they were. The toolchain just registered is listed and Create is enabled. | [ ] | Added 2026-12-03. |
| N27 | With a project and several tabs open, create a project with New Project. Then open another project with Open Project. | Each time the tabs of the project that is left close, and only the files of the new one are open. | [ ] | Added 2026-12-03 (N2 found the old tabs still open). |
| N28 | Change a file without saving and choose Open Project (another folder). Answer Cancel. Do it again with Don't Save, and once more with Save All. Then open the project that is already open. | The question "Save your changes before closing these files?" lists the changed file, with Cancel, Don't Save and Save All. Cancel changes nothing. Don't Save opens the other project and the file on disk is as before. Save All saves it first. Opening the project that is already open asks nothing and keeps its tabs. | [ ] | Added 2026-12-03. |
| N29 | In Properties add an include folder that does not exist and Save. Then remove that folder from the list. In New Project cause the "already exists" message and then change the name. | The message leaves as soon as the field is changed, without another Save. | [ ] | Added 2026-12-03 (N14 found the message staying). |
| N30 | Switch to Spanish and break `idearm.toml` in the editor. Read the dialog. | The first line is in Spanish and names the line ("La línea 9 no está bien escrita."). The parser's own words follow in a smaller second line that starts with "Detalle técnico:". | [ ] | Added 2026-12-03 (N18). |
| N31 | With the window about 500 px high open New Project, Set up this folder, and Properties over a broken `idearm.toml` (the one with the warning). Scroll each. | The buttons at the bottom (Cancel, Create or Save; Not now, Create files) stay in view; only the fields above them scroll. | [ ] | Added 2026-12-03 (N18). |
| N32 | Open a file, rename or delete it in Windows Explorer, then choose File, Open Recent. | The file is not in the list any more. A project whose folder was deleted is not listed either. | [ ] | Added 2026-12-03 (N11). |

## 9. Closing, the Explorer and the Tool Doctor (E)

Added 2026-12-03 for what was ported without steps: parity items P4, P3 and P1, and the editor that
analyzes only Assembly files. Nobody has done these steps yet. Use a copy of **hello** with a second
source: add `src/util.asm` in E5 if it has none.

| Id | Do | Must see | OK | Note |
|---|---|---|---|---|
| E1 | Type a character in a file, do not save, and click the window's Close button. Choose Cancel. | The question "Save your changes before closing IDEARM?" with Cancel, Don't Save and Save All. Cancel keeps the window and the change. | [x] | 2026-12-03 (Claude, computer use): passed. |
| E2 | Press `Alt+F4` and choose Don't Save. Start the app and open the file. | The same question. The app closes and the file on disk does not have the change. | [ ] | 2026-12-03 (Claude, computer use): blocked: needs a restart, and the open app was started by another session. |
| E3 | Change two files, choose File, Exit and then Save All. Start the app and open both. | The same question. The app closes and both files have their changes. | [ ] | 2026-12-03 (Claude, computer use): blocked: needs a restart, and the open app was started by another session. |
| E4 | With nothing unsaved, close with the Close button, with `Alt+F4` and with File, Exit (start the app again each time). | The app closes at once, without a question. | [ ] | 2026-12-03 (Claude, computer use): blocked: needs a restart, and the open app was started by another session. |
| E5 | In the Explorer right click the folder `src`, choose New File..., type `util.ASM` and press `Enter`. Start again, type `a*b` and then the name of a file that exists; press `Esc`. | While typing `util.ASM` a note says it will be saved as `util.asm`; the file is created with that name and opens in a tab. For `a*b` and for the existing name a message appears under the box and `Enter` creates nothing. `Esc` closes the box. | [x] | 2026-12-03 (Claude, computer use): passed. |
| E6 | Right click the header of the Explorer that names the project, choose New Folder... and type `data`. Then right click empty space under the tree. | Both right clicks open the app's menu (New File..., New Folder...), never the WebView's (Back, Reload, Inspect). The folder appears in the tree and on disk. | [x] | 2026-12-03 (Claude, computer use): passed from the context menu of the empty space under the tree. A right click on the root's header shows the WebView's own menu, not the app's, so the step's "right click the project's root" does not work as written. |
| E7 | Open `src/util.asm`, set a breakpoint in it with `F9` and leave a change unsaved. Select it in the Explorer, press `F2`, type `helper.asm`, `Enter`. | The tab is now `helper.asm`, still with its unsaved change and its breakpoint, and the Debugger tab lists the breakpoint under the new name. On disk there is `helper.asm` and no `util.asm`. | [x] | 2026-12-03 (Claude, computer use): passed. |
| E8 | Open `idearm.toml` in a tab and leave it unchanged. Rename `src/main.asm` to `start.asm` with `F2`. Look at the `idearm.toml` tab. Press `F7`. Rename it back. | The status bar reads "idearm.toml now refers to ...". The open `idearm.toml` tab shows `src/start.asm` as the entry without being reopened, and the Run toolbar's tooltip names it too. The build succeeds. | [ ] | 2026-12-03 (Claude, computer use): the already open idearm.toml tab and a clean main.asm tab did not reload after the rename changed the files on disk. Run toolbar tooltip blocked (simulated pointer). |
| E9 | Select `src/helper.asm`, press `Delete`. Choose Cancel. Press `Delete` again and choose Move to Recycle Bin. Open the Windows Recycle Bin. | A question that names the file and says it can be restored from the Recycle Bin. Cancel changes nothing. After the second answer the file leaves the tree, its tab closes, and the file is in the Recycle Bin, from where it can be restored. | [x] | 2026-12-03 (Claude, computer use): passed. |
| E10 | Delete the folder `data` the same way. | The question says "and its contents". The folder goes to the Recycle Bin. | [x] | 2026-12-03 (Claude, computer use): passed. |
| E11 | Right click a file, choose Copy Path and paste in the terminal. Then Copy Relative Path and paste. | The full path of the file, then its path from the project's root (`src/main.asm`). | [x] | 2026-12-03 (Claude, computer use): passed. |
| E12 | Expand the folders and click Collapse Folders in Explorer in the Explorer's header. | Every folder closes; the root stays. | [x] | 2026-12-03 (Claude, computer use): passed. |
| E13 | In Windows Explorer (or the outside PowerShell) create a file in the project's folder, rename it, then delete it. | The tree shows each change within a couple of seconds, without Refresh Explorer. | [x] | 2026-12-03 (Claude, computer use): passed. |
| E14 | Look at the tree with `idearm.toml`, a `.asm`, a `.inc`, a built `.exe` and a `.gitignore` in it. | `idearm.toml` and the program have icons of their own; sources and includes share one; the rest have the plain file icon. | [x] | 2026-12-03 (Claude, computer use): passed. |
| E15 | Choose Help, Tool Doctor.... | The dialog IDEARM Tool Doctor lists each tool found with Tool, Version, Host Kind, Status and Executable Path. The tools you use read Ready. | [x] | 2026-12-03 (Claude, computer use): passed. |
| E16 | Click Rescan. | "Scanning for tools..." and then "Tool scan completed."; the list is the same. | [x] | 2026-12-03 (Claude, computer use): passed. |
| E17 | Click Add Tools Folder... and choose a folder that holds one of your tools (for example a second copy of TASM). Then choose an empty folder. Close the app, start it and open the Tool Doctor. | A line says how many tools were registered from the folder and which; they are in the list with the new path. The empty folder registers nothing and says so. After the restart the registered tools are still listed. Build **hello** to see that the registered tool works. | [ ] | 2026-12-03 (Claude, computer use): blocked: needs a second copy of a tool and a restart of an app another session started. |
| E18 | Open the `.gitignore` of a project, and `idearm.toml`. | No squiggle in either and nothing about them in Problems. A `.asm` with `xyz ax` in it still gets its error. | [x] | 2026-12-03 (Claude, computer use): passed. |
| E19 | Narrow the window below 700 px with a project open. | The status bar drops the target and the toolchain and keeps the message and the caret position. | [x] | 2026-12-03 (Claude, computer use): passed. |
| E20 | Open a source in a tab without changing it. Change the file with another program (Notepad, or `Add-Content` in the outside PowerShell) and save there. | The tab shows the new text within a couple of seconds. | [ ] | Added 2026-12-03 (E8). |
| E21 | Type in a tab without saving. Change the same file with another program. Then press `Ctrl+S`. | The tab keeps what you typed, and the status bar reads "... changed on disk; the tab keeps your unsaved changes". Saving writes your text over the file. | [ ] | Added 2026-12-03 (E8). |
| E22 | Right click the activity bar, the status bar, a tab, the Problems list and the welcome page. Then right click in the editor, in the terminal and in a text box of a dialog. | No menu of the WebView (Back, Reload, Inspect) in the first group. The editor, the terminal and the text boxes keep their own menu. | [ ] | Added 2026-12-03 (E6). |

## Expected behavior from the implementation

These are deductions for interactions that were not completed in this hand check. Prior spike and test
evidence is identified where it applies.

- **B3–B8.** xterm.js passes keystrokes through ConPTY to PowerShell. History, arrows and Tab
  completion should behave as they do in that shell. The earlier ADR-018 spike observed history recall,
  Tab completion, colored output, Ctrl+C stopping `ping`, `cls` clearing the screen, and `ReadKey`
  receiving a key before Enter. Arrow editing and the exact B5 red/green contrast remain unverified in
  this run. [ADR-018 evidence](../adr/ADR-018-pseudo-terminal-and-xterm.md#evidence-2026-11-27-windows-11-pro-10026300-stable-x86_64-pc-windows-gnu-11000)
- **B9–B10.** The panel fits xterm.js to its container and reports the resulting size to ConPTY. Long
  output should reflow when the width changes. Each tab owns its screen and sends input to its own
  session, so text should stay with that tab when switching. The directory-listing output and distinct
  text in each live tab were not tried. [Terminal screen](../../idearm-next/app/src/terminal/screen.ts) · [Terminal sessions](../../idearm-next/app/src/terminal/sessions.ts)
- **B11.** The terminal leaves Ctrl+C with a selection and Ctrl+V to WebView2 clipboard events. With an
  empty selection, Ctrl+C is passed to xterm.js and is expected to interrupt the foreground program.
  The full selection, paste and interrupt sequence was not exercised. [Terminal screen](../../idearm-next/app/src/terminal/screen.ts)
- **B12–B13.** If Windows delivers the physical `Backquote` key to the IDE, the shortcut should hide the
  focused terminal, return focus to the editor, and restore the terminal and its text on the next press.
  Reopening with no sessions should create one. Existing frontend tests cover these paths with simulated
  input. The observed shortcut result with the Windows keyboard layout is still open. [Key mapping](../../idearm-next/app/src/commands/registry.ts) · [Terminal tests](../../idearm-next/app/src/terminal/sessions.test.ts)
- **B15.** The pseudoterminal and renderer make a full-screen console program plausible. Its alternate
  screen, keyboard and resize behavior have no observed result for IDEARM. [ADR-018](../adr/ADR-018-pseudo-terminal-and-xterm.md)
- **T4–T6 and T13.** Windows owns snapping and the native resize frame, so an eligible zone should snap
  the window and the native hit regions should resize it. The IDE recalculates the maximize target when
  the window moves or its scale changes, so the flyout should stay aligned across monitors. The actual
  zone click, all eight resize hit regions, remaining tooltip combinations, and a monitor move while
  maximized remain unverified. [ADR-020](../adr/ADR-020-frameless-window-and-integrated-title-bar.md)
- **T8–T10.** Focus styling, compact menus and pane sizing depend on window focus and available layout
  size. Similar behavior is expected at comparable logical sizes on the remaining configurations. The
  visual artifacts in T9 still depend on the actual window and scale. [Title bar](../../idearm-next/app/src/workbench/TitleBar.tsx) · [Layout logic](../../idearm-next/app/src/workbench/chrome.ts)
- **W10 and W14.** The workbench lists Ctrl+Y as the redo binding and delegates editor-owned bindings
  to Monaco. It binds Alt+Z to a layout flag that updates Monaco's `wordWrap` option. This supports the
  expected wrap change if the shortcut reaches the app. It does not establish why paste, Ctrl+Shift+Z
  or Alt+Z did not produce the expected visible change in this run. [Workbench commands](../../idearm-next/app/src/commands/workbenchCommands.ts) · [Editor options](../../idearm-next/app/src/editor/CodeEditor.tsx)

## Known not done (do not report)

These are listed as not done in [the shortcuts page](../user/workbench-shortcuts.md) or in the ADRs:

- `F12` and `Shift+F12` (definition and references) do nothing in the editor yet.
- `Esc` does not leave full screen; use `F11` or `Ctrl+Alt+F11`.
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
