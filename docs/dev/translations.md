# UI translations

The rules are in [ADR-027](../adr/ADR-027-ui-languages-follow-the-english-bundle.md). The bundles are in
`idearm-next/app/src/i18n/`.

| File | Language | Made by | Reviewed by a native speaker |
|---|---|---|---|
| `en.json` | English | written with the code; the source of the keys | — |
| `es.json` | Español | written with the code | the owner |
| `pt-BR.json` | Português (Brasil) | machine, 2026-12-04 | no |
| `it.json` | Italiano | machine, 2026-12-04 | no |
| `de.json` | Deutsch | machine, 2026-12-04 | no |
| `ja.json` | 日本語 | machine, 2026-12-04 | no |
| `ru.json` | Русский | machine, 2026-12-04 | no |
| `fr.json` | Français | machine, 2026-12-04 | no |

## Reviewing a machine-made file

- Change values only. Keys, their order and the placeholders (`{0}`, `{1}`) stay as in `en.json`.
- Names are not translated: tools (TASM, DOSBox, GDB), files (`idearm.toml`), registers, flags,
  instructions, key names in shortcuts and encodings.
- Labels of menus, tabs, buttons and the status bar must stay short: a long one is cut or pushes its
  neighbours.
- Run `pnpm test` in `idearm-next/app/`: `i18n.test.ts` tells a missing key, an extra one or a changed
  placeholder.
- When a file is reviewed, write who and when in the table above.

## Adding a string or a language

- A new string goes into `en.json` first, then into every other file under the same key. A language that
  lacks it would show the English text, and the test fails until it is there.
- A new language is one more JSON here and one more row in `LANGUAGES` (`src/i18n/languages.ts`).

## What is not translated

The Academic Center's content, the user guide, and the texts the backend writes are English and Spanish;
the other languages read them in English.
