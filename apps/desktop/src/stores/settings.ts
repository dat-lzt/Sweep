import { defineStore } from "pinia";
import { ref } from "vue";
import {
  defaultSettings,
  normalizeSettings,
  type SettingsV1,
  type SystemInfo,
} from "@sweep/contracts";
import * as api from "../lib/api";
import { setLocale } from "../i18n";

export function applyTheme(appearance: SettingsV1["appearance"]): void {
  if (typeof document === "undefined") return;
  const root = document.documentElement;
  if (appearance === "system") {
    root.removeAttribute("data-theme");
  } else {
    root.setAttribute("data-theme", appearance);
  }
}

export const useSettingsStore = defineStore("settings", () => {
  const settings = ref<SettingsV1>(defaultSettings());
  const info = ref<SystemInfo | null>(null);
  const loaded = ref(false);

  async function init(): Promise<void> {
    const [s, sys] = await Promise.all([api.loadSettings(), api.systemInfo()]);
    settings.value = normalizeSettings(s);
    info.value = sys;
    loaded.value = true;
    applyTheme(settings.value.appearance);
    setLocale(settings.value.language);
  }

  async function update(patch: Partial<SettingsV1>): Promise<SettingsV1> {
    const next = normalizeSettings({ ...settings.value, ...patch });
    const saved = await api.saveSettings(next);
    settings.value = normalizeSettings(saved);
    applyTheme(settings.value.appearance);
    setLocale(settings.value.language);
    return settings.value;
  }

  async function reset(): Promise<SettingsV1> {
    const saved = await api.resetSettings();
    settings.value = normalizeSettings(saved);
    applyTheme(settings.value.appearance);
    setLocale(settings.value.language);
    return settings.value;
  }

  async function addWhitelistPath(path: string): Promise<SettingsV1> {
    const saved = await api.addWhitelist(path);
    settings.value = normalizeSettings(saved);
    return settings.value;
  }

  async function removeWhitelistPath(path: string): Promise<SettingsV1> {
    const saved = await api.removeWhitelist(path);
    settings.value = normalizeSettings(saved);
    return settings.value;
  }

  return {
    settings,
    info,
    loaded,
    init,
    update,
    reset,
    addWhitelistPath,
    removeWhitelistPath,
  };
});
