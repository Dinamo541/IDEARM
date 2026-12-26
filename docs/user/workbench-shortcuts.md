# Workbench appearance and keyboard shortcuts

Updated 2026-09-17 by Codex. Build and debug services retain their existing behavior.

## Appearance

The workbench now uses a compact command header, a 48 px activity bar, a resizable explorer/outline sidebar,
flat document tabs with file icons, breadcrumbs, a bottom panel, and a blue status bar. The dark and light
palettes include Assembly token colors. Theme and language controls are in the upper right.
The command palette opens near the top center of the window.

The title bar is rendered inside the app: original logo, menu, command center, vector actions and
minimize/maximize/restore/close controls. Drag empty header space to move the window; double-click it to
maximize/restore. Resize from edges and corners. Closing asks about unsaved buffers, including Alt+F4 and
File → Exit. The Windows Snap Layout hover flyout is not implemented.

Button hover help appears after 450 ms, with explanations and shortcuts. Shared vector icons, hover/pressed/
focus states and translated accessible names cover the workbench, explorer, debugger, terminal, find widget
and recent picker. See [branding](../dev/branding.md) for the SVG, PNG and Windows icon.

Source control, extensions, multi-cursor editing, folding, and the complete VS Code command set are not
implemented by this update.

## Open Recent

Use **File → Open Recent**, **Ctrl+R**, the history icon, or the command palette. Search names or full paths;
filter All / Projects & folders / Files; open with arrows and Enter or a double-click. Escape closes the picker.
Each category retains twenty entries, newest first. An already open file activates its existing tab.
The row's × or Delete removes an entry. Clear history forgets all entries. These actions never delete files.

History survives restarting in `%APPDATA%/IDEARM/recent.json` (fallback `~/.idearm/recent.json`). Set
`IDEARM_USER_DATA_DIR` for an alternative directory. Missing or inaccessible locations show an explanation
without replacing the active project or creating empty buffers. Unreadable history is preserved until
explicitly cleared; write failures leave the entries available for the current session.

## Editor shortcuts

These commands apply when the code editor has focus. They are also listed in Edit and in the command palette.
Find and replace are literal, case-insensitive searches in the active document, with wraparound navigation.

| Shortcut | Action |
|---|---|
| Ctrl+X / Ctrl+C | Cut / copy selection; without a selection, cut / copy the current line |
| Ctrl+V | Paste |
| Ctrl+Z / Ctrl+Y / Ctrl+Shift+Z | Undo / redo |
| Alt+Up / Alt+Down | Move the current line or selected block |
| Shift+Alt+Up / Shift+Alt+Down | Duplicate the current line or selected block |
| Ctrl+Shift+K | Delete the current line or selected block |
| Ctrl+Enter / Ctrl+Shift+Enter | Insert a line below / above, retaining indentation |
| Ctrl+L / Ctrl+A | Select line / select all |
| Ctrl+/ | Toggle Assembly line comments using semicolons |
| Tab / Shift+Tab | Insert four spaces or indent a selected block / outdent |
| Ctrl+] / Ctrl+[ | Indent / outdent lines |
| Ctrl+F / Ctrl+H | Open find / replace |
| F3 / Shift+F3 | Next / previous match |
| Ctrl+G | Go to a line |
| Alt+Z | Toggle word wrap |
| Ctrl+Space | Existing completion popup |
| F12 / Shift+F12 | Existing definition / references commands |

Line moves and copies preserve selection direction. Each block operation is one undo step.
Replace All also uses one undo step, including replacements that change text length.
Cut/copy/paste shortcuts in text fields and the terminal retain those controls' own behavior.

## Files and layout

| Shortcut | Action |
|---|---|
| Ctrl+O | Open a file |
| Ctrl+R | Open recent projects, folders and files |
| Alt+Space | Window controls menu |
| Win+Z (Windows 11) | Windows Snap Layout picker |
| Win+Left / Win+Right (Windows) | Snap to the side of the current screen |
| Win+Up / Win+Down (Windows) | Windows maximize, restore and snap transitions |
| Alt+F4 | Close window, with unsaved-file confirmation |
| Ctrl+S / Ctrl+Shift+S | Save / Save As |
| Ctrl+K, then S | Save all modified documents |
| Ctrl+K, then Ctrl+O | Open a project folder |
| Ctrl+W / Ctrl+F4 | Close the current editor, with Save / Don't Save / Cancel for modified files |
| Ctrl+Tab / Ctrl+Shift+Tab | Next / previous editor tab |
| Ctrl+1 | Focus the active editor |
| Ctrl+B / Ctrl+J | Toggle sidebar / bottom panel |
| Ctrl+Shift+E | Show explorer |
| Ctrl+Shift+M / Ctrl+Shift+U / Ctrl+Shift+D | Show Problems / Output / Debugger |
| Ctrl+backtick | Show terminal |
| Ctrl+Shift+P / F1 | Command palette |
| Shift+F1 | Academic assistance: Assembly mnemonics dictionary |
| Ctrl+K or Ctrl+F, inside the Academic Center | Go to its search box |
| Alt+Left / Alt+Right, inside the Academic Center | Previous / next entry read |
| Ctrl+Shift+B / F7 | Build project |
| F11 | Full screen outside a debug session; Step Into during debugging |
| Ctrl+Alt+F11 | Toggle full screen, including during debugging |
| Esc | Exit full screen |

Full screen is also available from **View → Full Screen**, the command palette, and the four-corner button
beside Minimize. In full screen the Restore button exits full screen; the prior maximized state is preserved.
Double-click empty title space to maximize/restore, drag it to move the window, or drag it to a monitor's top
edge to maximize. Right-click empty title space or press Alt+Space for the window menu.

On Windows the title bar participates in the native window manager. Drag it to the sides/corners to snap,
or toward the top to use the Windows 11 layout bar. Hover over Maximize/Restore for Windows 11 Snap Layouts.
The available choices follow your Windows multitasking settings and display configuration. Resize from any
edge or corner, and drag a maximized or snapped window by its title to restore and move it.

The window can shrink to 500 × 360 logical pixels. At narrow widths the six menus move into the **☰** menu
and the command search becomes an icon; additional toolbar actions remain in its overflow menu. The sidebar
collapses below 720 pixels and the bottom panel below 480 pixels high, then returns when room is available.
Explicit panel/sidebar actions and Ctrl+B / Ctrl+J remain available in compact windows.

IDEARM remembers normal position, size and maximization in `window.properties` in the user data directory
(`%APPDATA%/IDEARM` on Windows, `~/.idearm` otherwise; `IDEARM_USER_DATA_DIR` overrides it). On restart, it
fits the saved window to an available monitor's usable area, including DPI changes or a disconnected screen.
Minimization and full screen are temporary and are not restored at startup. Close, Alt+F4 and File → Exit
all allow cancelling when there are unsaved changes.

Existing F5, Ctrl+F5, Shift+F5, F9, F10, and Shift+F11 debug/run bindings remain.
IDEARM retains project-specific Ctrl+N (create file in explorer), Ctrl+Shift+N (new project), and Shift+F7
(clean and build). Keyboard chords expire after two seconds.

Reference: [VS Code's Windows shortcut sheet](https://code.visualstudio.com/shortcuts/keyboard-shortcuts-windows.pdf).

## Status in the Rust app (IDEARM 3)

Updated 2026-12-04. Everything above describes the Java product (IDEARM 2.x, in the tag `v2-java-final`).
This section says which of those bindings
work in the Rust and React app. "Done" bindings are checked by `app/src/commands/shortcuts.test.ts`, which
fails when one stops reaching its command. "Editor" bindings are Monaco's own and were not each tried by
hand.

| Shortcut | Rust app |
|---|---|
| Ctrl+X / Ctrl+C / Ctrl+V, Ctrl+Z / Ctrl+Y / Ctrl+Shift+Z | Editor |
| Alt+Up / Alt+Down, Shift+Alt+Up / Shift+Alt+Down, Ctrl+Shift+K | Editor |
| Ctrl+Enter / Ctrl+Shift+Enter, Ctrl+L / Ctrl+A, Ctrl+/ | Editor |
| Tab / Shift+Tab, Ctrl+] / Ctrl+[ | Editor |
| Ctrl+F / Ctrl+H, F3 / Shift+F3, Ctrl+G, Ctrl+Space | Editor |
| Alt+Z | Done |
| F12 / Shift+F12 | Editor, answered by the backend: Go to Definition, and Find References in Monaco's peek view. A definition in another file opens that file in a tab. The peek view is read-only, and there is no References tab. Both are also in the Edit menu and the palette |
| Ctrl+O, Ctrl+R, Ctrl+S / Ctrl+Shift+S, Ctrl+K then S, Ctrl+K then Ctrl+O | Done |
| Ctrl+W / Ctrl+F4, Ctrl+Tab / Ctrl+Shift+Tab, Ctrl+1 | Done |
| Ctrl+B / Ctrl+J, Ctrl+Shift+E, Ctrl+Shift+M / Ctrl+Shift+U / Ctrl+Shift+D | Done |
| Ctrl+Shift+P / F1, Shift+F1 | Done |
| Ctrl+Shift+B / F7, Shift+F7 | Done |
| F5, Ctrl+F5, Shift+F5, F9, F10, Shift+F11 | Done |
| F6 (Pause), Ctrl+Shift+F5 (Restart Debugging) | Done |
| F11 | Done: the key toggles full screen outside a debug session and steps into during one; Run, Step Into only steps |
| Ctrl+Alt+F11 | Done |
| Esc to exit full screen | Done, when nothing else wants the key: an open dialog, menu, palette, find box, suggestion list or peek view closes first, and a text box or the terminal keeps it |
| View menu: Toggle Activity Bar, Toggle Status Bar, Toggle Editor Area | Done, without a shortcut. Every area but the title bar can be hidden and the choice is saved. The editor area can only be hidden while no editor is open. With nothing left in the centre, a line says how to bring the areas back |
| Ctrl+backtick, Ctrl+Ñ | Shows the Terminal panel and gives it the keyboard; pressed in the terminal, hides the panel. The binding is the physical key left of `1`, labelled `º` on a Spanish keyboard; `Ctrl+Ñ` is the same command, where VS Code puts it on that layout. While a terminal has the keyboard, Ctrl with one letter goes to its shell, except Ctrl+B and Ctrl+J |
| Alt+Space | Windows' own: the system menu opened in the spike of ADR-020; with the caret in the editor it is still in that ADR's hand check |
| Win+Z, Win+Left / Win+Right, Win+Up / Win+Down | Windows' own; the window keeps the styles they need (ADR-020), not tried by hand yet |
| Alt+F4 | Closes the window, but does not ask about unsaved files yet |
| Ctrl+N | Opens a new untitled file instead of creating one in the explorer |
| Ctrl+Shift+N | Done: opens the New Project dialog (ADR-023) |

The title bar of the Rust app is described in
[ADR-020](../adr/ADR-020-frameless-window-and-integrated-title-bar.md) and its look in
[ADR-021](../adr/ADR-021-vs-code-look.md). Its window can shrink to 500 x 360; below 760 px wide the six menus
fold into one. In a small window the side bar, the debug side bar and the bottom panel shrink so the editor
keeps at least 240 x 120, and a pane that still does not fit is left out until the window grows; Ctrl+B and
Ctrl+J keep working.

## Maintenance and verification

This section describes the Java product (IDEARM 2.x); its files are in the tag `v2-java-final`.

- Styling: presentation resource `view/workbench.css`; theme colors are shared through JavaFX CSS lookup values.
- Editing: `EditorCommand` defines the common keyboard/menu/palette metadata; `LineEditing` computes pure
  text transformations; `EditorActions` applies them to RichTextFX and owns the find widget.
- Keep editing shortcuts local to the editor. Global clipboard menu accelerators can steal input from the
  terminal and explorer rename fields.
- Labels exist in both EN/ES bundles. Update both whenever commands change.
- Recents: `RecentItem` / `RecentItemsStore` (domain), `ManageRecentItems` (application),
  `FileRecentItemsStore` (infrastructure), `RecentItemsViewModel` / `OpenRecentDialog` (presentation).
- Shared UI helpers: `app.ui.WindowChrome`, `WorkbenchIcons`, `HoverHelp`, `BrandLogo`.
- Windows uses JavaFX 25 `HeaderBar` / `StageStyle.EXTENDED` with `-Djavafx.enablePreview=true`, configured
  in Maven and the packaged launcher. Direct Java launches must pass that property; otherwise the portable
  fallback chrome is used. See [ADR-015](../adr/ADR-015-native-windows-window-management.md).
- Decisions and limitations: [ADR-009](../adr/ADR-009-workbench-history-and-window-chrome.md).
- Test totals for the whole repository are kept in `PLAN.md`.
- `IDEARM_VISUAL_SMOKE=<output folder>` starts the existing desktop entry point in verification mode.
  Set `IDEARM_USER_DATA_DIR` to an isolated scratch directory. It verifies editor keys, Replace All + Undo,
  recent search/Enter, stale locations, minimize/maximize/restore, actual delayed pointer hover, and cancelling
  close with unsaved changes. It captures both themes, exports the logo and creates fixtures under its output
  directory. Original buffers and retrievable clipboard formats are restored; no example source edits are saved.
  Check for both `VISUAL SMOKE: ... PASS` and `EXPERIENCE SMOKE: ... PASS`, and no `FAILED` log lines.
- `IDEARM_DESIGN_SMOKE=<output folder>` captures all major application surfaces, including form windows,
  dictionary, completion and hover popups, in dark English and light Spanish. It also renders compact layouts
  and checks theme changes with the dictionary still open. Use isolated `IDEARM_USER_DATA_DIR` and an example
  selected through `IDEARM_SMOKE_PROJECT`; no build or program execution is performed.
- The visual-system conventions and theme propagation are recorded in
  [ADR-012](../adr/ADR-012-workbench-visual-system.md).
- Local verification artifacts are in the ignored `scratch/workbench-review/` folder.
- `IDEARM_WINDOW_SMOKE=<output folder>` checks the window controls, compact menus and automatic panel
  restoration at 1280 × 800, 960 × 540, 640 × 500 and 500 × 360 in dark English and light Spanish. It captures
  only IDEARM's scene and injects no desktop input. Use isolated `IDEARM_USER_DATA_DIR`; expect `WINDOW LAYOUT
  SMOKE: ... PASS` with no `FAILED` lines. `NativeWindowChromeTest` queries the test window's actual Win32
  hit tests for caption, maximize and all eight resizing directions, and exercises native close cancellation.

Next useful refinements: configurable keybindings, a project-wide Ctrl+P picker, regex search, and multi-cursor
support. Do not expose commands for these until their behavior exists.
