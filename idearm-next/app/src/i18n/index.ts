// UI strings. English is the default and the source of the key set: every other language is one JSON next
// to `en.json` with the same keys (checked by i18n.test.ts), and a text a language lacks is shown in English
// (ADR-027). Keys shared with the Java bundles keep their names and wording.
import { useCallback } from "react";

import { useWorkbench } from "../state/store";
import en from "./en.json";
import { LANGUAGES, type Locale } from "./languages";

export { LANGUAGES, localeOf, type Locale } from "./languages";
export type MessageKey = keyof typeof en;
export type Translate = (key: MessageKey, ...args: Array<string | number>) => string;

/** One bundle per language, found by its file name; a language whose file is missing has no text of its own. */
const files = import.meta.glob<Partial<Record<MessageKey, string>>>("./*.json", { eager: true, import: "default" });
const BUNDLES = Object.fromEntries(LANGUAGES.map(({ locale }) => [locale, files[`./${locale}.json`] ?? {}])) as Record<
  Locale,
  Partial<Record<MessageKey, string>>
>;

/** Replaces `{0}`, `{1}`… with the arguments, as the Java bundles do. */
export function translate(locale: Locale, key: MessageKey, ...args: Array<string | number>): string {
  return (BUNDLES[locale]?.[key] ?? en[key]).replace(/\{(\d+)\}/g, (placeholder, index) => {
    const value = args[Number(index)];
    return value === undefined ? placeholder : String(value);
  });
}

/**
 * The text of a code the backend reports, such as a diagnostic's or a command error's: `diagnostic.<code>`
 * in the bundles, as in the Java ones. A code the bundles do not have keeps the backend's English message.
 */
export function translateCode(locale: Locale, code: string, args: string[], fallback: string): string {
  const key = `diagnostic.${code}`;
  return key in en ? translate(locale, key as MessageKey, ...args) : fallback;
}

/** Whether the bundles have a text under this key, for a key the backend names. */
export function isMessageKey(key: string): key is MessageKey {
  return key in en;
}

export function useT(): Translate {
  const locale = useWorkbench((state) => state.locale);
  return useCallback((key, ...args) => translate(locale, key, ...args), [locale]);
}
