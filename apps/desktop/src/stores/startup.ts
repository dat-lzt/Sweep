import { defineStore } from "pinia";
import { computed, ref } from "vue";
import type { StartupEntry, StartupScope } from "@sweep/contracts";
import * as api from "../lib/api";
import { formatError } from "../lib/errors";
import { useShellStore } from "./shell";
import { useSweepStore } from "./sweep";

export const useStartupStore = defineStore("startup", () => {
  const entries = ref<StartupEntry[]>([]);
  const loading = ref(false);
  const scopeFilter = ref<"all" | StartupScope>("all");

  const filteredEntries = computed(() => {
    if (scopeFilter.value === "all") return entries.value;
    return entries.value.filter((entry) => entry.scope === scopeFilter.value);
  });

  const userEntries = computed(() =>
    entries.value.filter((entry) => entry.scope === "user"),
  );

  const systemEntries = computed(() =>
    entries.value.filter((entry) => entry.scope === "system"),
  );

  async function loadStartup(): Promise<void> {
    if (loading.value) return;
    loading.value = true;
    try {
      entries.value = await api.startupList();
    } catch (err) {
      useSweepStore().showToast(formatError(err));
    } finally {
      loading.value = false;
    }
  }

  async function toggleEnabled(entry: StartupEntry): Promise<void> {
    if (entry.control !== "controllable" || entry.orphaned) return;
    try {
      const updated = await api.startupSetEnabled(entry.id, !entry.enabled);
      entries.value = entries.value.map((item) =>
        item.id === updated.id ? updated : item,
      );
    } catch (err) {
      useSweepStore().showToast(formatError(err));
    }
  }

  async function removeOrphan(entry: StartupEntry): Promise<void> {
    if (!entry.orphaned || entry.control !== "controllable") return;
    try {
      await api.startupRemoveOrphan(entry.id);
      entries.value = entries.value.filter((item) => item.id !== entry.id);
    } catch (err) {
      useSweepStore().showToast(formatError(err));
    }
  }

  async function openLoginItemsSettings(): Promise<void> {
    await useShellStore().openSettingsPane("loginItems");
  }

  return {
    entries,
    loading,
    scopeFilter,
    filteredEntries,
    userEntries,
    systemEntries,
    loadStartup,
    toggleEnabled,
    removeOrphan,
    openLoginItemsSettings,
  };
});
