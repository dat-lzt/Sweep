import { defineStore } from "pinia";
import { ref } from "vue";
import type {
  ExternalVolume,
  KeepAwakeMode,
  KeepAwakeStatus,
  PrivacyStatus,
} from "@sweep/contracts";
import * as api from "../lib/api";
import { formatError } from "../lib/errors";

export const useUtilitiesStore = defineStore("utilities", () => {
  const keepAwake = ref<KeepAwakeStatus>({
    active: false,
    mode: "off",
    expiresAtMs: null,
    supported: true,
    reasonKey: null,
  });
  const keepAwakeLoading = ref(false);
  const volumes = ref<ExternalVolume[]>([]);
  const volumesLoading = ref(false);
  const ejectingDeviceId = ref<string | null>(null);
  const privacy = ref<PrivacyStatus>({
    cameraActive: false,
    microphoneActive: false,
    supported: false,
    reasonKey: "utilities.privacyUnsupported",
  });
  const privacyWatchEnabled = ref(false);
  const cleanScreenActive = ref(false);
  const error = ref<string | null>(null);

  let privacyTimer: ReturnType<typeof setInterval> | null = null;

  async function loadKeepAwake(): Promise<void> {
    try {
      keepAwake.value = await api.utilitiesGetKeepAwake();
    } catch (err) {
      error.value = formatError(err);
    }
  }

  async function setKeepAwake(mode: KeepAwakeMode): Promise<void> {
    if (keepAwakeLoading.value) return;
    keepAwakeLoading.value = true;
    error.value = null;
    try {
      keepAwake.value = await api.utilitiesSetKeepAwake(mode);
    } catch (err) {
      error.value = formatError(err);
    } finally {
      keepAwakeLoading.value = false;
    }
  }

  async function loadVolumes(): Promise<void> {
    if (volumesLoading.value) return;
    volumesLoading.value = true;
    try {
      volumes.value = await api.utilitiesListVolumes();
    } catch (err) {
      error.value = formatError(err);
    } finally {
      volumesLoading.value = false;
    }
  }

  async function ejectVolume(deviceId: string): Promise<boolean> {
    if (ejectingDeviceId.value) return false;
    ejectingDeviceId.value = deviceId;
    error.value = null;
    try {
      await api.utilitiesEjectVolume(deviceId);
      volumes.value = volumes.value.filter((v) => v.deviceId !== deviceId);
      return true;
    } catch (err) {
      error.value = formatError(err);
      return false;
    } finally {
      ejectingDeviceId.value = null;
    }
  }

  async function loadPrivacyStatus(): Promise<void> {
    try {
      privacy.value = await api.utilitiesPrivacyStatus();
    } catch (err) {
      error.value = formatError(err);
    }
  }

  function setPrivacyWatch(enabled: boolean): void {
    privacyWatchEnabled.value = enabled;
    if (privacyTimer !== null) {
      clearInterval(privacyTimer);
      privacyTimer = null;
    }
    if (enabled) {
      void loadPrivacyStatus();
      privacyTimer = setInterval(() => {
        void loadPrivacyStatus();
      }, 5000);
    }
  }

  function startCleanScreen(): void {
    cleanScreenActive.value = true;
  }

  function stopCleanScreen(): void {
    cleanScreenActive.value = false;
  }

  async function refreshAll(): Promise<void> {
    await Promise.all([
      loadKeepAwake(),
      loadVolumes(),
      privacyWatchEnabled.value ? loadPrivacyStatus() : Promise.resolve(),
    ]);
  }

  return {
    keepAwake,
    keepAwakeLoading,
    volumes,
    volumesLoading,
    ejectingDeviceId,
    privacy,
    privacyWatchEnabled,
    cleanScreenActive,
    error,
    loadKeepAwake,
    setKeepAwake,
    loadVolumes,
    ejectVolume,
    loadPrivacyStatus,
    setPrivacyWatch,
    startCleanScreen,
    stopCleanScreen,
    refreshAll,
  };
});
