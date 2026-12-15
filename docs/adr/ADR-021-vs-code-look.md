# ADR-021: The workbench looks like VS Code

Date: 2026-11-27. Status: Accepted. The owner gave the explicit yes on 2026-12-03, with the
differences from VS Code listed below. Replaces the visual system of [ADR-012](ADR-012-workbench-visual-system.md) for the Rust app;
the title bar itself is [ADR-020](ADR-020-frameless-window-and-integrated-title-bar.md).

## Context

Pillar 4 of the vision: a VS Code user should feel at home at first sight, while IDEARM keeps its logo, its
accent colour and its Midnight theme. The owner captured VS Code 1.147.0 (Dark Modern and Light Modern,
1280 x 800, scale 1, a copy of `examples/hello` with `src/main.asm`, the Explorer and the Terminal open) into
`.reference/vscode/`, a folder git ignores. Those images were measured; nothing was copied from them, nor
from VS Code's code or icons.

## What was measured

Pixels of `vscode-dark-modern-1280x800.png`, where one pixel is one CSS pixel. The capture has 8 px of
window frame at the left, right and bottom, so the content is 1264 x 792.

| Element | Measured | Token or rule |
|---|---|---|
| Title bar | 35 px high | `--size-title-bar` |
| Command Center | 22 px high, about 480 px wide (38 % of the window), 6 px radius | `--size-command-center`, `.command-center` |
| Window buttons | 46 px wide each, as high as the bar | `--size-window-button` |
| Areas | cards with a 1 px border and rounded corners, 4 px apart and 4 px from the window's sides | `.card`, `--size-gap`, `--radius-card` |
| Activity bar | 42 px wide inside its card, items 44 px apart, the active one on a rounded 30 px square | `--size-activity-bar`, `--size-activity-item` |
| Side bar | 299 px wide by default; its title 35 px high, 13 px bold | `--size-side-title` |
| Section header | 26 px high, bold, with a chevron | `.side-section-header` |
| Tree row | 22 px high; 8 px of indent per level; the selected row is rounded and inset 5 px | `--size-tree-row` |
| Editor tabs | 32 px high; the active tab has the editor's background | `--size-tab` |
| Breadcrumbs | 22 px high, starting 16 px from the card's edge | `--size-breadcrumbs` |
| Code | 14 px font, 19 px lines, no gap under the breadcrumbs | `CodeEditor.tsx` |
| Panel header | 32 px high; text tabs with 16 px of padding, the active one with the panel's background | `--size-panel-header` |
| Status bar | the 32 px under the cards; 12 px text | `--size-status-bar` |
| UI font | Segoe UI 13 px | `--font-ui`, `--font-size-ui` |
| Icons | 16 px line icons; 22 px in the activity bar | `--size-icon` |

Colours of Dark Modern as measured: window `#1f1f1f`, side bar and panel `#181818`, tab and panel strips
`#2b2b2b`, selected row `#37373d`, Command Center `#262626`. Light Modern: window and side bar `#f8f8f8`,
editor `#ffffff`, strips `#e5e5e5`, selected row `#e4e6f1`, Command Center `#f0f0f0`.

## Decision

- **Layout** (`Workbench.tsx`): title bar; then, as cards over the window colour, the activity bar with the
  side bar, the editor over the bottom panel, and the debug side bar; then the status bar. The gaps between
  the cards are the sashes: they resize the areas and light up in the accent colour under the pointer.
- **Side bar:** a title and collapsible sections (`SideSection.tsx`). The Explorer has the project's tree and,
  as in VS Code, the Outline as a second section; "Show Outline" opens the Explorer with it unfolded. The
  Academic Center keeps its own view. Folders show a chevron and no folder icon.
- **Activity bar:** Explorer, Academic Center and the debug side bar at the top; theme and language at the
  bottom, where VS Code has the account and settings.
- **Editor:** a flat tab strip (`EditorTabs.tsx`): a 1 px accent line on the active file, a dot in place of
  the close button while a file has unsaved changes, the full path in the tooltip and "Unsaved changes"
  under it. Breadcrumbs under the strip (`Breadcrumbs.tsx`): folder, file, segment, procedure. The symbols
  follow the caret from the outline, which now carries each symbol's last line (a procedure ends at its
  `ENDP`, a classical segment at its `ENDS`, a simplified one where the next begins); a click on one moves
  the caret to its declaration. The behaviour is the one of the tag `archive/develop-vscode-2026-look`; no
  JavaFX code was ported.
- **Bottom panel:** text tabs Problems, Build Log, Debug Console and Terminal. A fifth tab, Debugger, with
  the breakpoints and the call stack, shows only while a debug session is live or while it is selected.
- **Status bar:** on the window colour; the whole bar takes `--status-debug` while a debug session is live.
- **Themes** (`styles/tokens.css`): `dark`, the default, close to Dark Modern; `light`, close to Light
  Modern; `midnight`, IDEARM's own blue-black, which was the only dark theme before. All three keep
  IDEARM's accent `#3976f6` (`#2f6fed` on light) where VS Code uses its blue, and the orange debugging bar.
  The theme command goes dark, light, Midnight, and the status bar names the one it lands on. Before this
  change the only dark theme was saved as `dark`; the saved state moves to version 2 and a saved `dark`
  becomes `midnight` (`migratePersisted` in `state/store.ts`), so whoever used the app keeps the look they
  had and only a new user starts on the new default. Every colour of `workbench.css` and `editor.css` is a token,
  and each theme defines the same tokens; `styles/tokens.test.ts` fails otherwise.
- **Fonts:** the UI uses Segoe UI on Windows and the system font elsewhere, so the bundled Inter files are
  removed from the Rust app. The code font stays JetBrains Mono, which is part of IDEARM's look and the
  same on every system; VS Code's default is Consolas.
- **Focus, hover, selection:** a 1 px focus border in the accent on whatever the keyboard reaches; list rows
  hover in `--hover` and select in `--selection`, neutral as in VS Code.
- **Small windows** (`fitLayout` in `workbench/chrome.ts`): the side bar, the debug side bar and the panel are
  given less than they ask for so the editor keeps at least 240 x 120, down to their minimums (170, 240 and
  100 px); a pane that still does not fit is left out, the side bar before the debug side bar. The saved
  layout is not changed, so the panes return when the window grows.
- **Welcome page:** centred by an auto margin instead of by its container, so a window too short for it
  scrolls from the logo down; under 560 px of height the brand shrinks.

## Evidence

- `pnpm test`: `workbench/workbench.test.tsx` (tabs, breadcrumbs, Command Center, window buttons, panel
  tabs, status bar), `styles/tokens.test.ts` (every theme defines every token, no colour outside a token,
  the measured sizes, the welcome page's layout rules) and `cargo test -p idearm-application outline`.
- Not done: the screenshots of IDEARM beside the references. The app was stopped by the machine's low
  memory guard after the title bar spike and was not started again in that session, so the new layout was
  checked by its tests and by the build, not by eye. Until the captures exist and the sizes are compared
  on them, the numbers above are the intent, not a verified result.

## Known differences from VS Code

- IDEARM's accent, logo and code font; coloured Assembly file icons from Lucide instead of VS Code's.
- The activity bar has three views and no search, source control or extensions.
- The title bar has no back and forward arrows; its layout buttons toggle the side bar, the panel and the
  debug side bar.
- The panel has no terminal toolbar of its own; the terminal is roadmap package B.
- The first activity icon sits about 2 px lower than VS Code's.
- The areas are rounded cards 4 px apart, as in the reference captures, where the roadmap says "flat
  surfaces". This is the owner's to confirm with the screenshots.

## To capture the screenshots

With the app running at 100 % scaling, open a copy of `examples/hello`, show the Explorer and the Terminal,
then from `.reference/vscode/`:

    .\capture.ps1 -TitleMatch "IDEARM" -OutFile ..\idearm\idearm-dark-1280x800.png -Resize

Switch the theme (the half-sun button at the bottom of the activity bar) and repeat for
`idearm-light-1280x800.png` and `idearm-midnight-1280x800.png`. Compare each with
`vscode-dark-modern-1280x800.png` or `vscode-light-modern-1280x800.png`.
