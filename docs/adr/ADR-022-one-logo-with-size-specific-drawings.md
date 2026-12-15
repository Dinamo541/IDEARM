# ADR-022: One logo, with a drawing for each range of sizes

Date: 2026-11-30. Status: Accepted (owner's decision of 2026-11-30); the owner's look at each place is hand
check step W17. It applies to the Rust app. The Java app is frozen and keeps its own files
([branding](../dev/branding.md)).

## Context

The Rust app showed two marks. The page used the official logo, the hexagon with the bracketed A
(`app/src/assets/idearm.svg`), while the window and the taskbar still showed Tauri's default icon, the
yellow and cyan rings in `app/src-tauri/icons/`.

One drawing does not serve every size. The full logo has code brackets drawn with a stroke of 2 units in a
64-unit box: at 16 pixels that stroke is half a pixel, and the brackets and the edges of the hexagon turn
into a blur.

## Decision

1. **One logo.** Every icon of the Rust app comes from the official logo. Tauri's default icons are gone.
2. **Three drawings**, in `idearm-next/app/src/assets/logo/`, chosen by the size in pixels:

   | Size | Source | What it shows |
   |---|---|---|
   | 16 px | `idearm-16.svg` | The hexagon and the A, no brackets, drawn on a 16-pixel grid |
   | 24 px | `idearm-24.svg` | The same mark on a 24-pixel grid |
   | 32 to 48 px | `idearm-32.svg` | The hexagon, the A and thicker brackets |
   | 64 px and up | `idearm-full.svg` | The full logo |

   The small marks keep the vertical edges of the hexagon on whole pixels. Sizes between the ranges use the
   drawing of the range they fall in (30, 44 and 50 px use `idearm-32.svg`).
3. **A script generates the icons**: `node scripts/make-icons.mjs`, run in `idearm-next/app/`. `pnpm tauri
   icon` draws every size from one picture, so the script asks it for the whole set from the full logo
   (`icon.icns` included), then draws the PNG files below 64 px from their own source and writes `icon.ico`
   itself with 16, 24, 32, 48 and 256 px inside. It adds no dependency.
4. **Where each drawing is used.**
   - Title bar: `idearm-16.svg` at 100 % and 200 %, `idearm-24.svg` at 125 % and 150 % (`srcset`).
   - Window: its small icon and its big icon are loaded from `icon.ico` at the sizes of the window's scale
     (16 and 32 px at 100 %, 24 and 48 px at 150 %), in `window_chrome.rs`. Tauri alone gives a window one
     picture for both.
   - Welcome page: the full logo at 72 px; in a short window, `idearm-32.svg` at 40 px.
   - About: the full logo at 56 px. It is the one place below 64 px that shows the full logo, because the
     owner listed About with the full logo.
   - Installer, Start menu and Explorer: `icon.ico` and the PNG set.

## Consequences

- A change of the logo means editing up to four files and running the script. The sources are small and the
  script is the only step.
- `icon.icns` is drawn from the full logo at every size: the macOS icon has no small drawing. Nothing is
  packaged for macOS yet (roadmap phase 7).
- The images inside `icon.ico` are PNG, which Windows reads at every size since Vista.
- The window's icons are chosen once, when the window is created. Moved to a monitor with another scale, the
  window keeps them and Windows scales them.
- The taskbar is expected to draw its button from the window's big icon, scaled to its own size (24 px at
  100 %): the 32 px drawing scaled down, not `idearm-24.svg`. This was not seen (see Verification).

## Verification

- [x] The magnified PNG of each size was looked at: 16, 24, 32, 48 and 64 px (2026-11-30).
- [x] Screenshots of the page at 100 % and at an emulated 150 %: the title bar mark, the welcome logo (72 px
      and the 40 px one of a short window) and About. The 150 % scale was set through the WebView's
      debugging port, not in Windows.
- [x] The icons of the running window, read back from Windows at 100 %: the small one is the 16 px mark and
      the big one the 32 px drawing. Before the change of `window_chrome.rs` the window had one 32 px icon.
- [ ] Not seen: the taskbar button (the taskbar was hidden and nothing moved the pointer), the window at a
      real 150 % display scale, the installer and the Start menu. The owner's step W17 covers them.
