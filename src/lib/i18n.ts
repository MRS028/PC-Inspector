import { create } from "zustand";
import type { Language } from "@/ipc/model";
import { bn } from "./bn";

/** The English text is the key, so a string without a translation does not compile. */
export type Text = keyof typeof bn;

export const useLanguage = create<{ language: Language }>(() => ({ language: "en" }));

export function translate(language: Language, text: Text, values?: Record<string, string | number>): string {
  let result: string = language === "bn" ? bn[text] : text;
  for (const [key, value] of Object.entries(values ?? {})) result = result.replaceAll(`{${key}}`, String(value));
  return result;
}

export function useT() {
  const language = useLanguage((s) => s.language);
  return (text: Text, values?: Record<string, string | number>) => translate(language, text, values);
}
