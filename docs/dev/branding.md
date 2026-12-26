# IDEARM visual identity

Designed and integrated by Codex on 2026-09-17.

This file was written for the Java product (IDEARM 2.x). The `idearm-app/` paths, the Java classes and the
smoke variables it names are in the tag `v2-java-final`. In IDEARM 3 the logo sources are in
`app/src/assets/logo/`, `node scripts/make-icons.mjs` (in `app/`) makes the icons from them
([ADR-022](../adr/ADR-022-one-logo-with-size-specific-drawings.md)), and the colours are tokens in
`app/src/styles/tokens.css`.

The original mark combines an **A** for Assembly with code brackets inside a hexagon. The frame suggests a
hardware component. Its cyan-to-blue gradient and mint monogram work on both workbench themes.

## Deliverables

Assets: `idearm-app/src/main/resources/io/github/dinamo541/idearm/app/branding/`.

- `idearm.svg`: scalable source, 64 × 64 viewBox.
- `idearm.png`: transparent 512 × 512 PNG.
- `idearm.ico`: Windows launcher icon with 16, 24, 32, 48, 64, 128 and 256 px entries, configured for both
  `IDEARM.exe` and `idearm-cli.exe` in `scripts/package-native.ps1`.

The header and dialogs use `app.ui.BrandLogo` to display the existing `idearm.png` in an `ImageView`.
Java contains no brand paths or gradient definitions. The SVG remains the editable design master; when
changing the brand, export a matching transparent PNG and preserve its outer padding around the hexagon.
Native JavaFX window/taskbar icons load the same bundled PNG at multiple sizes.
`BrandLogo.apply` brands explicit stages before showing them; `BrandLogo.install` also covers JavaFX alerts
and other secondary stages. About dialogs show the mark alongside the product name.

Start the packaged `IDEARM.exe` for the IDEARM process name and embedded executable icon in Windows.
Development launches through Maven or `java.exe` still use the Java executable's process identity; setting
a JavaFX window icon cannot replace the icon embedded in that separate executable. No JDK files are modified.

| Color | Role |
|---|---|
| `#52D6EF` → `#3976F6` | Outer frame gradient |
| `#101B2D` | Dark inner field |
| `#79EFD2` | Assembly monogram |
| `#52C6FF` | Code brackets |

## Workbench palette and typography

The workbench colours grow out of the mark (ADR-012, "Hexcore" and "Midnight" addenda). Dark surfaces are an
opaque blue-black, in the manner of Visual Studio's dark theme; the light theme uses the brand hues on cool white.
All values are tokens in `idearm-app/src/main/resources/io/github/dinamo541/idearm/app/view/workbench.css`.

| Token | Dark | Light | Role |
|---|---|---|---|
| `-wb-rail` | `#07090D` | `#EDF0F5` | Title bar, activity bar, status bar |
| `-wb-sidebar` | `#0B0E14` | `#F5F7FA` | Explorer, outline, panel headers |
| `-wb-editor` | `#0E1219` | `#FFFFFF` | Editor canvas and panels |
| `-wb-raised` | `#141A23` | `#FFFFFF` | Cards, menus, popups |
| `-wb-selection` | `#1D3A5F` | `#D6E5FD` | Text selection, selected rows |
| `-wb-menu-focus` | `#1D3A5F` | `#2F6FED` | Menu row under the pointer |
| `-color-accent-emphasis` | `#3976F6` | `#2F6FED` | Primary buttons, focus, active markers (brand blue) |
| `-color-accent-fg` | `#6CB6FF` | `#1D5FD6` | Accent text and icons |
| `-wb-brand-gradient` | `#52D6EF` → `#3976F6` | same | Welcome title and dictionary mnemonic |

Dark syntax colours are the VS Code Dark+ hues: instructions `#569CD6`, registers `#4EC9B0`, directives
`#C586C0`, numbers `#B5CEA8`, strings `#CE9178`, labels `#DCDCAA` and comments `#6A9955` (upright). The light
theme keeps its own one-hue-per-family set (instructions blue, registers teal, directives violet, numbers
orange, strings green, labels amber, comments slate).

The interface is set in **Inter** and code in **JetBrains Mono**. Both are bundled under the SIL Open Font
License 1.1 in `idearm-app/src/main/resources/io/github/dinamo541/idearm/app/fonts/`, with their license files,
and loaded by `app.ui.WorkbenchFonts` before the first scene. Linux has neither Segoe UI nor Consolas, so without
bundled faces the editor fell back to a proportional font. JavaFX picks only a regular or a bold face within a
family; style sheets name "Inter Medium" and "Inter SemiBold" as families for the weights in between. The Inter
files are the 4.1.1 `inter-ui` web faces unpacked to TrueType; JetBrains Mono 2.305 ships as TrueType upstream.

## README screenshots

`docs/user/images/workbench-dark.png`, `docs/user/images/workbench-light-es.png` and `docs/user/images/welcome-dark.png` are
unedited copies of the real captures from the 2026-10-15 design smoke run (`IDEARM_DESIGN_SMOKE`). They show the
repository's `hello` example in English and Spanish, and the welcome screen. The README reuses the original SVG
logo directly from the app's branding folder.

When refreshing these screenshots, run the design smoke described in ADR-012 against a copy of `examples/hello`
in a folder named `hello`, inspect the images, and copy only the workbench and welcome captures into
`docs/user/images/`. Keep recent-history captures and local machine paths out of the public README images.

## Workbench icons

All custom workbench icons load local, transparent 96 × 96 PNGs from
`idearm-app/src/main/resources/io/github/dinamo541/idearm/app/icons/lucide/`.
The 64 semantic identifiers in `WorkbenchIcons` reuse 61 downloaded [Lucide 1.48.0](https://github.com/lucide-icons/lucide/releases/tag/1.48.0)
drawings, including the eleven instruction categories, six register groups, explorer, commands, debug controls,
gutter markers and console prompts. Their line style remains readable on the existing 16 px canvas; higher
resolution preserves detail in larger controls and on scaled displays. PNG retains transparency and sharp
edges without JPEG compression artifacts. IDEARM's original brand PNG is unchanged.

`RasterIcon` uses the downloaded PNG alpha mask and `-wb-icon-color` CSS to preserve the existing theme,
hover, selection and action colors. It caches tinted bitmaps; it never generates path geometry. The app
and Maven builds need neither network access nor an icon library.

The resource folder contains the upstream ISC/Feather MIT `LICENSE` and `manifest.json` with source URLs
and SVG/PNG SHA-256 hashes. To extend the set, update `scripts/workbench-icons.json` and the enum mapping,
then use an existing Node.js/Sharp maintenance environment:

```powershell
$env:NODE_PATH = '<directory containing the installed sharp module>'
node scripts/export-workbench-icons.cjs --download
```

Downloads are pinned to the manifest version. Omit `--download` to export the cached SVG sources in
`scratch/raster-icons/<version>/` again. Sharp is an export tool only, not an IDEARM dependency.
Run `RasterIconsTest` and the design smoke after changing assets; inspect the `png-icons-*.png` galleries
at 16/28 px and the actual controls in both themes.

## Regenerate launcher assets

Run with `IDEARM_VISUAL_SMOKE` naming an output directory and `IDEARM_USER_DATA_DIR` naming an isolated
history directory. The walkthrough writes `idearm-logo.png` and `idearm-icon-<size>.png` for all seven sizes. Then:

```powershell
python scripts/export-branding.py scratch/workbench-review
```

`BrandLogo` samples the existing brand PNG for these snapshots. The exporter validates their dimensions,
embeds the small PNGs in ICO without further resampling, and copies the 512 px snapshot as `idearm.png`.
This packages the current raster mark; it does not export a modified SVG design master. No imaging libraries,
network requests or font dependencies are needed.
