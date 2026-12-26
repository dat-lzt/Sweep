import { watch } from "vue";
import { useSettingsStore, applyTheme } from "../stores/settings";
import { setLocale } from "../i18n";

export function useThemeAndLocale(): void {
  const settingsStore = useSettingsStore();
  watch(
    () => settingsStore.settings.appearance,
    (next) => applyTheme(next),
    { immediate: true },
  );
  watch(
    () => settingsStore.settings.language,
    (next) => setLocale(next),
    { immediate: true },
  );
}
