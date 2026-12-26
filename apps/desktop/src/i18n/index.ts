import { ref } from "vue";
import zhCN from "./messages/zh-CN.json";
import en from "./messages/en.json";
import type { Language } from "@sweep/contracts";

type Messages = Record<string, unknown>;

const dictionaries: Record<"zh-CN" | "en", Messages> = {
  "zh-CN": zhCN,
  en,
};

export const activeLocale = ref<"zh-CN" | "en">("zh-CN");

export function resolveLocale(language: Language): "zh-CN" | "en" {
  if (language === "zh-CN" || language === "en") return language;
  if (typeof navigator !== "undefined" && navigator.language.toLowerCase().startsWith("zh")) {
    return "zh-CN";
  }
  return "en";
}

export function setLocale(language: Language): void {
  activeLocale.value = resolveLocale(language);
  if (typeof document !== "undefined") {
    document.documentElement.lang = activeLocale.value;
  }
}

function lookup(dict: Messages, key: string): string | null {
  const parts = key.split(".");
  let cur: unknown = dict;
  for (const part of parts) {
    if (typeof cur !== "object" || cur === null || !(part in cur)) return null;
    cur = (cur as Record<string, unknown>)[part];
  }
  return typeof cur === "string" ? cur : null;
}

export function t(key: string, params?: Record<string, string | number>): string {
  const raw =
    lookup(dictionaries[activeLocale.value], key) ?? lookup(dictionaries.en, key) ?? key;
  if (!params) return raw;
  return raw.replace(/\{(\w+)\}/g, (_, k: string) =>
    k in params ? String(params[k]) : `{${k}}`,
  );
}
