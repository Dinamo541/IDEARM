// UI strings. English is the default and the source of the key set; `es.json` must define the same keys
// (checked by i18n.test.ts). Keys shared with the Java bundles keep their names and wording.
import { useCallback } from "react";

import { useWorkbench } from "../state/store";
import en from "./en.json";
import es from "./es.json";

export type Locale = "en" | "es";
export type MessageKey = keyof typeof en;
export type Translate = (key: MessageKey, ...args: Array<string | number>) => string;

const BUNDLES: Record<Locale, Record<MessageKey, string>> = { en, es };

/** Replaces `{0}`, `{1}`… with the arguments, as the Java bundles do. */
export function translate(locale: Locale, key: MessageKey, ...args: Array<string | number>): string {
  return BUNDLES[locale][key].replace(/\{(\d+)\}/g, (placeholder, index) => {
    const value = args[Number(index)];
    return value === undefined ? placeholder : String(value);
  });
}

export function useT(): Translate {
  const locale = useWorkbench((state) => state.locale);
  return useCallback((key, ...args) => translate(locale, key, ...args), [locale]);
}
