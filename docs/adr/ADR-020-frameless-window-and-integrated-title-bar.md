# ADR-020: Frameless window with the app's own title bar

Date: 2026-11-27. Status: Accepted (owner, 2026-12-04). The automatic part of the spike passed. The visual
steps T4 to T13 of [`docs/dev/hand-check.md`](../dev/hand-check.md) that have no result at 150 % stay open
there as follow-ups; they no longer hold the decision. Follows
[ADR-015](ADR-015-native-windows-window-management.md), where the Java product met the same problem, and
[ADR-017](ADR-017-rust-and-react-rewrite.md).

## Context

The Rust app showed the Windows title bar above its own bar. The vision asks for one integrated bar, as
VS Code's custom title bar, that still behaves as a native one: drag to move, double click to maximize,
Snap Layouts on the maximize button, resize by the edges and the system menu with `Alt+Space`.

A window without decorations loses those behaviours unless something gives them back. The known hard part
is the Windows 11 Snap Layouts flyout: Windows shows it for a window that answers `WM_NCHITTEST` with
`HTMAXBUTTON`, and in a WebView2 application the page is drawn by child windows of WebView2 that answer
every hit test themselves, so the application's window is never asked about a button the page draws.

## Decision

- `decorations: false` in `app/src-tauri/tauri.conf.json`, keeping Tauri's default shadow. With the shadow,
  tao keeps the window styles (`WS_CAPTION`, `WS_THICKFRAME`, the system menu) and removes only the
  caption in `WM_NCCALCSIZE`, so the left, right and bottom resize borders stay the system's own.
- The bar is a drag region in CSS: `app-region: drag` on `.title-bar` and `no-drag` on its buttons and
  menus. wry turns on WebView2's non-client region support (`SetIsNonClientRegionSupportEnabled(true)` in
  `wry-0.57.3/src/webview2/mod.rs`), so WebView2 answers `HTCAPTION` there and Windows itself moves the
  window, maximizes it on a double click, opens the system menu on a right click and offers Aero Snap. No
  JavaScript takes part. One mechanism per system: on Windows the bar does not carry Tauri's
  `data-tauri-drag-region`, because Tauri's own double-click handler could maximize a second time; on the
  systems whose WebView has no `app-region` (Linux, macOS) that attribute is what moves the window
  (`dragRegionProps` in `workbench/chrome.ts`). The two were never run together, and the Linux path was not
  run at all. Menus, the palette, dialogs and their backdrop are `no-drag`, so a click on them over the bar
  does not move the window.
- Minimize, maximize or restore and close are buttons of the page that call the window API
  (`api.windowMinimize`, `windowToggleMaximize`, `windowClose`). `capabilities/default.json` grants, beyond
  `core:default`: `minimize`, `toggle-maximize` and `close` for those buttons; `is-maximized` and
  `is-fullscreen` so the bar shows the right button; `set-fullscreen` for the full-screen command; and
  `start-dragging` with `internal-toggle-maximize`, which Tauri's drag region uses outside Windows.
  Focus, resize, move and scale changes arrive as events and need no window permission.
- **Snap Layouts:** `app/src-tauri/src/window_chrome.rs` creates one small native child window and the page
  tells it where its maximize button is (`set_maximize_button_bounds`, physical pixels, each time the
  button may have moved). That child answers `HTMAXBUTTON` and never paints, so the page's button shows
  through it. Because it takes the pointer there, it emits `maximize-button-hover` so the page can show the
  hover, and it maximizes or restores the window on a click with `WM_SYSCOMMAND`. It is written against
  `user32` directly: no crate was added. On other systems the module does nothing.
- The child is above everything the page draws, so the page takes it away (a rectangle without area) while
  a dialog, the command palette or a menu is open, and in full screen (`maximizeButtonShown`). In full
  screen the three window buttons are not shown either: F11 or Ctrl+Alt+F11 leaves it.
- The place is reported again when the window is resized or moved, when the scale of the window or the
  `devicePixelRatio` of the page changes, and when the button's box changes; the conversion to physical
  pixels is `maximizeButtonBounds`, tested at 100 %, 125 % and 150 %.
- The bar dims while the window is not focused (`onFocusChanged` sets `.workbench.unfocused`).
- The minimum window size goes from 900 x 600 to 500 x 360, the size ADR-015 chose: Windows only snaps a
  window into a zone it can shrink to. Below 760 px the six menus fold into one and the layout toggles
  leave the bar. The panes shrink, and then leave, so the editor keeps at least 240 x 120
  ([ADR-021](ADR-021-vs-code-look.md)); 500 x 360 is the smallest size at which that was computed to hold,
  with the side bar at 205 px and the panel at 167 px. It was computed and tested as a function, not seen.

Rejected: a third-party plugin for the Snap Layouts (`tauri-plugin-snap-layout`, `tauri-plugin-frame`,
`tauri-plugin-decorum`): the technique is small enough to own, and the brief forbids new crates that can
be done without. Simulating `Win+Z` on hover was rejected because it injects input.

## Evidence (2026-11-27, Windows 11 26300, tao 0.37.3, wry 0.57.3, tauri 2.12.7)

The real app ran with `pnpm tauri dev` on its own ports and was driven through user32 from PowerShell and
through the DevTools protocol (`WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS=--remote-debugging-port=9344`). The
machine has two monitors: the primary at 100 % (1920 x 1080) and a second one at 125 %. All of this ran
on the primary monitor.

| What | How it was asked | Observed |
|---|---|---|
| Window styles | `GetWindowLong(GWL_STYLE)` | `0x14CF0000`: caption, thick frame, system menu, minimize and maximize boxes all present; window 1280 x 800, client 1264 x 791 |
| Edges resize | `SendMessage(WM_NCHITTEST)` 3 px inside each edge and corner | left 10 (`HTLEFT`), right 11, bottom 15, top 12, top-left 13, bottom-right 17 |
| `Alt+Space` | `keybd_event` Alt+Space, then `FindWindowEx("#32768")` | a visible menu window owned by the app's process at the window's top-left corner; the system menu has 7 items |
| Bar is a caption | `WM_NCHITTEST` asked of the window under an empty point of the bar | class `Chrome_WidgetWin_0`, answer 2 (`HTCAPTION`) |
| Drag moves | real pointer: press on the bar, move 120 x 90 px, release | window went from (200, 150) to (320, 240), same size |
| Double click | real double click on the bar, twice | `IsZoomed` true with a 1920 x 1080 client, then back to 1280 x 800 at the same place |
| Snap Layouts | pointer left for 1.8 s over the child window placed with `set_maximize_button_bounds` | `WM_NCHITTEST` there answers 9 (`HTMAXBUTTON`, class `IDEARM_MAXIMIZE_BUTTON`); a screen capture shows the Windows 11 Snap Layouts flyout under the pointer |
| Hover reaches the page | listener on `maximize-button-hover` | `true` on entering, `false` on leaving |
| Click on maximize | real click on the child window, twice | maximized, then restored to the same rectangle |

Not proven by a program, so left for the hand check:

- choosing a zone in the flyout and the window landing in it;
- the same list at 150 % scaling and on the second monitor, and dragging the window from one to the other;
- the focus dimming as a person sees it, and `Alt+Space` while the caret is in the editor (it was proven
  with the window in the foreground, without knowing where the keyboard focus was);
- the overlay following the button from one scale to another, the overlay leaving under a dialog, the
  palette and a menu, and full screen: these were added after the app was stopped and have unit tests only;
- that a double click on the bar maximizes once and not twice;
- the spike ran against the bar of wave 2 with the drag region injected as a style sheet. The bar built on
  it afterwards (`TitleBar.tsx`) passes its tests and builds, but the app was stopped by the machine's low
  memory guard before that bar could be driven the same way.

## What the owner saw on two monitors

On a wide, low window the owner saw a faint second "x" beside the close button and stray lines at the right
edge. A capture of the wave 2 window at 1900 x 620 shows what was there: under the system's close button the
old bar ended with a separator line, a bordered language button and a disabled Stop square at 40 % opacity;
the welcome page, taller than its area, showed a scroll bar as a thin line down the right edge; and the
bottom panel's own close "x" sits at the right edge, near the top of a low window. The new bar ends with the
three window buttons and nothing else, the welcome page fits or scrolls ([ADR-021](ADR-021-vs-code-look.md)),
and scroll bars are flat. Which of those marks the owner meant could not be confirmed without the owner's
screen; the hand check below includes that window.

## Consequences

- The shell has Windows-only code with `unsafe` in one file. It depends on `user32` behaviour that Windows
  documents (`WM_NCHITTEST`, `HTMAXBUTTON`), not on WebView2 internals.
- The page must report the maximize button's place whenever it moves or is covered; `TitleBar.tsx` does it
  as listed above.
- Closing the window from the bar or with `Alt+F4` does not ask about unsaved documents yet, as before this
  change. The Java product asks; this is listed in `docs/user/workbench-shortcuts.md` as not done.
- If the hand check fails, the alternatives are: native decorations again with a title bar coloured to the
  theme through DWM (`DWMWA_CAPTION_COLOR`), which gives up the integrated bar; or one of the plugins above.

## Hand check for the owner

Run `pnpm tauri dev` in `idearm-next/app`. Do the list once at 100 % scaling, once at 150 %
(Settings, System, Display, Scale) and once on the second monitor.

1. No Windows title bar shows above the app's bar. The bar reads logo, menus, search box, three layout
   buttons, minimize, maximize, close.
2. Drag an empty part of the bar: the window follows. Drag it to the top edge: Windows offers its layouts.
   Drag it to the other monitor: it keeps its look and the buttons stay under the pointer.
3. Double click an empty part of the bar: maximized. Double click again: restored.
4. Rest the pointer on maximize for a second: the Snap Layouts flyout opens. Choose a zone: the window
   goes there. Rest on it again while maximized: the flyout opens too.
5. Click minimize, maximize and close: each does what it says, and each lights up under the pointer.
6. Move the pointer to each edge and corner: the resize cursor shows and dragging resizes.
7. Press `Alt+Space` with the caret in the editor: the system menu opens at the top-left corner.
   Right click an empty part of the bar: the same menu.
8. Click another application: the bar's text and logo dim. Click IDEARM: they return.
9. Make the window very wide and about 400 px high, on each monitor: no second "x" beside close and no
   stray line at the right edge.
10. Make the window narrower than 760 px: the menus fold into one button and every command is still there.
    Shrink it to its minimum: the editor stays visible and the side bar and the panel shrink or leave.
11. Open the command palette, a dialog (File, Open Recent) and a menu, each in turn, and rest the pointer
    where maximize is: no Snap Layouts flyout, and a click there does not maximize. Click the palette's
    text box and the dimmed area over the bar: the window does not move.
12. Press F11: the window fills the screen and the three window buttons are gone; resting the pointer at
    the top right offers nothing. Press F11 again: the buttons return and Snap Layouts works again.
13. With the window maximized on one monitor, move it to the monitor with the other scale and rest the
    pointer on maximize: the flyout opens exactly over the button.
