# ADR-027: The UI speaks eight languages, and English is their source

Date: 2026-12-04. Status: Accepted (owner, 2026-12-04). It applies to the Rust rewrite and amends ADR-006
for it. The Java application stays English and Spanish.

## Context

ADR-006 made every repository artifact English and the IDE's UI bilingual, English by default and Spanish,
with every UI string in both bundles. The owner asked for more languages on 2026-12-04: Brazilian
Portuguese, Italian, German, Japanese, Russian and French.

## Decision

- The UI of the Rust app has eight languages: English, Español, Português (Brasil), Italiano, Deutsch,
  日本語, Русский and Français. A picker lists each under its own name; it opens from the status bar, the
  activity bar, the View menu and the command palette. The choice is remembered with the theme and the
  layout.
- **`app/src/i18n/en.json` is the source.** Every other language is one JSON next to it, named by its code
  (`es.json`, `pt-BR.json`, `it.json`, `de.json`, `ja.json`, `ru.json`, `fr.json`), with the same keys. A
  new UI string is written in `en.json` and added to the other files under the same key.
  `i18n.test.ts` fails when a language misses a key, has an extra one or changes a placeholder.
- A text a language lacks is shown in English at runtime, and so is everything when the saved language is
  one the build does not have.
- **Only UI strings are translated.** The Academic Center's content, the user guide and the texts the
  backend writes (hover, completion, lint messages without a key) stay English and Spanish; for the six new
  languages they are English. What the assemblers print is never translated.
- The six new translations are machine-made and marked so in
  [`docs/dev/translations.md`](../dev/translations.md), for native speakers to review.

## Consequences

- The rule "every UI string goes into both languages" becomes "every UI string goes into `en.json`, and the
  other languages follow its keys" (`CLAUDE.md`, `PLAN.md` §2).
- The backend needs no change: it already answers in English to any language code that is not Spanish.
- The fonts are the system's. Japanese and Cyrillic are drawn by the fonts Windows falls back to; the hand
  check has a step for them and for the longer German and Russian labels in narrow layouts.
- Spanish keeps its own arguments for `diagnostic.lint.addressing.invalid`; the other languages use the
  English ones.
