// The languages of the UI. Kept apart from the bundles so the store can check a saved choice without
// loading them.

/** Each language under its own name, in the order the picker lists them. English is the source (ADR-027). */
export const LANGUAGES = [
  { locale: "en", name: "English" },
  { locale: "es", name: "Español" },
  { locale: "pt-BR", name: "Português (Brasil)" },
  { locale: "it", name: "Italiano" },
  { locale: "de", name: "Deutsch" },
  { locale: "ja", name: "日本語" },
  { locale: "ru", name: "Русский" },
  { locale: "fr", name: "Français" },
] as const;

export type Locale = (typeof LANGUAGES)[number]["locale"];

/** A saved or given language code as one of the languages, or English when it is none of them. */
export function localeOf(code: unknown): Locale {
  return LANGUAGES.find((language) => language.locale === code)?.locale ?? "en";
}
