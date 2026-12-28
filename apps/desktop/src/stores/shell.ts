import { defineStore } from "pinia";
import { computed, ref } from "vue";
import type {
  CapabilityId,
  CapabilityReport,
  CapabilitySupport,
  PrivacyPane,
  TopTab,
} from "@sweep/contracts";
import * as api from "../lib/api";
import { formatError } from "../lib/errors";
import { useSweepStore } from "./sweep";

export const useShellStore = defineStore("shell", () => {
  const activeTab = ref<TopTab>("clean");
  const capabilities = ref<CapabilityReport | null>(null);
  const fdaDismissed = ref(false);

  const showFdaBanner = computed(
    () => capabilities.value?.permissions.fullDiskAccess === "denied" && !fdaDismissed.value,
  );
  const optimizeBasicSupported = computed(
    () => capabilityById("optimizeBasic")?.supported ?? false,
  );
  const trayMonitorSupported = computed(
    () => capabilityById("trayMonitor")?.supported ?? false,
  );

  function setTab(tab: TopTab): void {
    activeTab.value = tab;
  }

  function dismissFda(): void {
    fdaDismissed.value = true;
  }

  function capabilityById(id: CapabilityId): CapabilitySupport | undefined {
    return capabilities.value?.capabilities.find((cap) => cap.id === id);
  }

  async function initCapabilities(): Promise<void> {
    try {
      capabilities.value = await api.getCapabilities();
    } catch {
      capabilities.value = null;
    }
  }

  async function openSettingsPane(pane: PrivacyPane): Promise<void> {
    try {
      await api.openSystemSettings(pane);
    } catch (err) {
      useSweepStore().showToast(formatError(err));
    }
  }

  return {
    activeTab,
    capabilities,
    fdaDismissed,
    showFdaBanner,
    optimizeBasicSupported,
    trayMonitorSupported,
    setTab,
    dismissFda,
    capabilityById,
    initCapabilities,
    openSettingsPane,
  };
});
