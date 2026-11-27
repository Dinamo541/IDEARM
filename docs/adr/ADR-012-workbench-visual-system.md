# ADR-012: One visual system for the desktop workbench

- **Status:** Accepted
- **Date:** 2026-09-24

## Context

The editor already resembled a code workbench, but dialogs, popups and tool panels used different palettes,
spacing and control sizes. The dictionary did not follow a theme change while open. The debugger's labeled
controls and three columns compressed into unreadable fragments on narrow windows.

## Decision

Use a VS Code-inspired neutral palette and compact geometry while retaining IDEARM's original icons and
branding. Keep the implementation in the presentation module, using existing JavaFX and AtlantaFX controls.

- `workbench.css` defines dark and light surface, text, semantic and syntax colors, plus shared control,
  selection, hover and keyboard-focus states. Color is reinforced with icons, labels and active borders.
- `WorkbenchTheme` applies the same stylesheet to owned stages and popups. Visible secondary windows follow
  their owner's theme; listeners are detached when they hide. `DialogWindow` provides consistent form headings
  and sizing based on content. Native operating-system file choosers retain their system appearance.
- The welcome screen offers real project, history, command and reference actions with visible shortcuts.
  Empty tool panels explain the next relevant action without creating sample output.
- The debugger uses icon controls with accessible names and tooltips, wrapping flags, a useful minimum panel
  height and horizontal scrolling when its inspection columns cannot fit. The welcome screen also scrolls
  when the available height is small.
- Both localization bundles contain the new copy. Existing project, build, editor, debugger and persistence
  operations remain behind their existing view models.

## Verification

`mvn verify` runs the standard suite, including form-layout and window-control regressions. Set
`IDEARM_DESIGN_SMOKE` to an output folder and `IDEARM_USER_DATA_DIR` to an isolated directory to capture the
editor, welcome screen, consoles, debugger, forms, history, palette, dictionary and editor popups. This mode
requires an open project with a source file; `IDEARM_SMOKE_PROJECT` can select the example project explicitly.
It captures dark English and light Spanish surfaces, checks live reference-window theming, and renders an
800 × 600 workbench. It does not build or execute the project.

The existing `IDEARM_VISUAL_SMOKE` workflow still checks editor shortcuts, undo, recent navigation and native
window controls. Inspect captured images in addition to checking the logs: a successful render alone cannot
prove that a layout is readable. Desktop scaling and native window behavior on Linux still need platform
verification.

## Addendum: visual polish and academic iconography — 2026-09-26

- Keep all line icons in `WorkbenchIcons`, on its existing 16 px grid with the shared 1.25 px stroke.
  Eleven instruction symbols distinguish transfer, arithmetic, logic, flow, strings, flags, stack,
  interrupts, I/O, bit manipulation and floating point. Six register symbols distinguish general storage,
  pointers, segments, execution, vectors and system registers. Academic lists, category filters and metadata
  badges reuse these symbols. Operand classes reuse the existing reference, arithmetic, configuration,
  include and segment symbols. The presentation view owns these mappings; the corpus and view model stay unchanged.
- Explorer actions, folders and generic files now use the same enum and fixed icon canvas. The new
  `-wb-icon-folder` token preserves the existing warm folder hue in dark mode and uses a darker counterpart
  in light mode; other file colors use existing tokens. Brand geometry and colors remain unchanged.
- Titles sit above wrapping metadata and muted summaries. List descriptions elide with full tooltips;
  the three narrow academic tabs remain text-only to preserve room for their bilingual labels.
- Forms and pickers share 24 px horizontal padding and 12 px vertical spacing. Content cards have quiet
  token-based borders; keyboard focus and hover use the shared accent and hover tokens, including family links.
- The design smoke now captures all four dark/light × English/Spanish combinations, academic categories,
  registers, operands, search and minimum-width cards, plus the real About dialog. Continue inspecting the
  PNGs; a PASS line alone does not establish visual quality.

## Addendum: downloaded PNG icon assets — 2026-09-26

The user's subsequent request replaces all custom code-drawn icons with downloaded bitmap assets while
explicitly retaining IDEARM's existing brand PNG. This supersedes the earlier hand-drawn SVG icon convention.

- `WorkbenchIcons` retains its semantic API and fixed canvas, mapping 64 identifiers to 61 Lucide 1.48.0
  PNG resources. Eleven instruction categories and six register groups keep their presentation mappings.
  Editor breakpoint/execution markers and both console input prompts also use these assets.
- PNGs are transparent 96 px exports of pinned upstream SVGs. The application ships only the raster assets,
  their license and a provenance manifest. The maintenance script requires an existing Sharp installation;
  no new Maven or runtime dependency is introduced.
- `RasterIcon` recolors each PNG's alpha mask using the styleable `-wb-icon-color` property. Theme and state
  selectors reuse existing color tokens, and tinted images are cached. There is no runtime icon geometry.
- `BrandLogo` displays the unchanged 512 px `idearm.png` through `ImageView`, including About/header marks
  and window icons. The original SVG remains the design master, separate from Java rendering.
- Regression tests cover all packaged assets, transparency, live theme/selection colors and brand reuse.
  The design smoke adds four 16/28 px icon galleries and four gutter-state captures to its existing
  theme/language and academic captures. Offline tests pass (832 tests, 2 skipped); design smoke passes with
  86 captures. The galleries and major surfaces were inspected for icon clarity, theme contrast, compact
  layout and unchanged brand appearance.

## Addendum: "Hexcore" visual refresh — 2026-10-15

The user asked for the most modern, attractive, intuitive and ergonomic interface the workbench can have. This
supersedes the VS Code-neutral palette above; the structure, tokens-first approach and icon assets remain.

- **Palette from the brand.** Surfaces are tinted towards the mark's navy field, in four layers: rail (title,
  activity and status bars), sidebar, editor and raised (cards, menus, popups). The accent is the brand blue
  `#3976F6`; registers use the mint of the monogram; the welcome title and the dictionary mnemonic use the
  frame's cyan-to-blue gradient. The light theme repeats the hues on cool white. `docs/dev/branding.md` lists the
  main tokens.
- **Bundled typefaces.** Inter for the interface and JetBrains Mono for code, both under the SIL OFL 1.1 and
  loaded by `WorkbenchFonts` at startup. Linux has neither Segoe UI nor Consolas, and the editor had fallen back
  to a proportional font that misaligned every column. Inline `'Consolas'` and `'Segoe UI'` styles now name
  the bundled families.
- **Shape and depth.** Controls use 7 px radii, cards 10–12 px; menus, popups, the palette and the hover card
  carry soft drop shadows. Primary buttons have a subtle vertical gradient. Editor tabs open into the canvas
  with a brand stripe; panel tabs are segmented pills; the activity bar marks the active view with a tinted
  pill instead of a thin edge.
- **Focus only when it helps.** Keyboard focus draws an accent ring through `:focus-visible`, so clicking a
  toolbar or card button no longer leaves an outline. Text fields keep a focus glow while typing.
- **Welcome cards.** Each entry is a card with an icon tile, a one-line description (new `welcome.*.description`
  texts in both bundles) and its shortcut as a keycap. The two groups sit side by side and stack below 640 px.
- **Fixes found on the way.** `editor.css` pinned dark colour tokens on every node through a `*` rule, which
  painted identifiers light grey on the light theme's white canvas; the rule is gone and the editor inherits the
  workbench tokens. Selected explorer rows no longer use white text on the light selection. The command centre
  takes only the width the actions leave, so the theme and language buttons no longer fall into the toolbar's
  overflow menu with the longer Spanish menu names. The hover card and completion list use style classes
  instead of inline styles; the completion badge no longer appends a style string on every cell reuse.
- **Status bar.** Quiet, on the rail colour, with hover pills; while debugging it turns into a warm gradient so
  the session state is visible at a glance.

Verification: the app module's tests pass under Xvfb (203 tests, 15 skipped), including the icon-tint test with
the new palette values. The design smoke passes with 90 captures; the four theme/language combinations,
welcome, debugger, consoles, dialogs, palette, hover and completion popups, Academic Center and the 800 × 600
compact layout were inspected in both themes.

## Addendum: "Midnight" dark refresh — 2026-10-17

The user asked for editing to look like Visual Studio, but darker: an opaque blue close to grey-black, clean and
minimal, with care for everything touched while editing. The structure and the light theme are unchanged; only
the dark tokens and a few editing rules move.

- **Whole dark palette.** Every dark surface drops towards blue-black while keeping the four layers: rail
  `#07090D`, sidebar `#0B0E14`, editor `#0E1219`, raised `#141A23`; borders and hover tones follow. The brand
  blue stays the accent for buttons, focus and the active tab stripe.
- **VS Code Dark+ syntax.** Instructions `#569CD6`, registers `#4EC9B0`, directives `#C586C0`, numbers
  `#B5CEA8`, strings `#CE9178`, labels `#DCDCAA`, comments `#6A9955` and no longer italic. The minimap follows.
- **Editing surface.** The caret line carries a hairline frame instead of a fill; line numbers are a quiet grey
  with the current one near-white rather than bold blue; the caret is a soft light blue; the selection is a deep
  `#1D3A5F` with the rounded edges it already had. New tokens: `-wb-caret`, `-wb-line-number`,
  `-wb-line-number-active`, `-wb-current-line-border`, `-wb-menu-focus` (light equivalents keep its look).
- **Menus.** Context and menu-bar menus are a quiet card with a deep-blue row under the pointer instead of the
  bright accent bar. The editor's right-click menu gains Select All and disables Paste on an empty clipboard.
- **Floating Find/Replace.** The search bar is now a compact card hanging over the top-right of the code, as in
  VS Code, so opening it no longer pushes the text down.
- Completion and hover popups share the menus' border and shadow; the selected completion uses the selection blue.
- **Fix found on the way.** A popup inherits CSS from its owner node, so the editor's right-click menu was set in
  JetBrains Mono; menus now name Inter themselves. The design smoke adds `find-*` and `context-menu-*` captures.

Verification: full offline `mvn install` green (app module: 210 tests, 1 skipped); the design and visual smokes
pass, and the dark captures of the editor, selection, completion, hover, find card and context menu were inspected.
