import { defineStore } from "pinia";
import { computed, ref } from "vue";
import type { UnlistenFn } from "@tauri-apps/api/event";
import {
  normalizeSettings,
  type SelfUpdateStatus,
  type UpdateEntry,
  type UpdateRunDonePayload,
  type UpdateRunProgressPayload,
  type UpdateSource,
  type UpdateSourceError,
} from "@sweep/contracts";
import * as api from "../lib/api";
import { formatError } from "../lib/errors";
import { useSettingsStore } from "./settings";

export type UpdateSourceFilter = "all" | UpdateSource | "manual";

export const useUpdatesStore = defineStore("updates", () => {
  const settingsStore = useSettingsStore();

  const entries = ref<UpdateEntry[]>([]);
  const sourceErrors = ref<UpdateSourceError[]>([]);
  const selfUpdate = ref<SelfUpdateStatus>({
    enabled: false,
    checked: false,
    currentVersion: "0.1.0",
    latestVersion: null,
    hasUpdate: false,
    reasonKey: "updates.selfUpdateNotConfigured",
  });

  const checkGenerationId = ref<number | null>(null);
  const checkedAtMs = ref<number | null>(null);
  const checking = ref(false);
  const running = ref(false);
  const activeRunGenerationId = ref<number | null>(null);
  let nextRunGen = 1;

  const sourceFilter = ref<UpdateSourceFilter>("all");
  const showIgnored = ref(false);
  const sessionConsented = ref(false);
  const error = ref<string | null>(null);

  const completed = ref(0);
  const total = ref(0);
  const inFlightIds = ref<Set<string>>(new Set());
  const lastDone = ref<UpdateRunDonePayload | null>(null);

  let unlisteners: UnlistenFn[] = [];
  let listenersActive = false;

  const isAuthorized = computed(
    () => settingsStore.settings.updatesNetworkEnabled || sessionConsented.value,
  );

  const filteredEntries = computed(() => {
    return entries.value.filter((entry) => {
      if (!showIgnored.value && entry.status === "ignored") return false;
      if (sourceFilter.value === "all") return true;
      if (sourceFilter.value === "manual") {
        return entry.source === "sparkle" || entry.source === "direct" || !entry.canAutoUpdate;
      }
      return entry.source === sourceFilter.value;
    });
  });

  const updatableEntries = computed(() =>
    entries.value.filter((e) => e.canAutoUpdate && e.status === "available"),
  );

  const updatableCount = computed(() => updatableEntries.value.length);
  const ignoredCount = computed(
    () => entries.value.filter((e) => e.status === "ignored").length,
  );
  const waitingCount = computed(
    () => entries.value.filter((e) => e.status === "waitingForExit").length,
  );
  const actionableCount = computed(
    () =>
      entries.value.filter(
        (e) => e.status !== "upToDate" && e.status !== "ignored" && e.status !== "updated",
      ).length,
  );
  const activeConcurrency = computed(() => Math.min(3, inFlightIds.value.size));

  function handleProgress(payload: UpdateRunProgressPayload): void {
    if (activeRunGenerationId.value !== payload.generationId) return;
    completed.value = payload.completed;
    total.value = payload.total;

    const nextInFlight = new Set(inFlightIds.value);
    if (payload.status === "updating") {
      nextInFlight.add(payload.itemId);
    } else {
      nextInFlight.delete(payload.itemId);
    }
    inFlightIds.value = nextInFlight;

    const idx = entries.value.findIndex((e) => e.id === payload.itemId);
    if (idx >= 0) {
      entries.value[idx] = {
        ...entries.value[idx],
        status: payload.status,
        reasonKey: payload.reasonKey ?? null,
        detail: payload.detail ?? null,
      };
    }
  }

  function handleDone(payload: UpdateRunDonePayload): void {
    if (activeRunGenerationId.value !== payload.generationId) return;
    running.value = false;
    activeRunGenerationId.value = null;
    inFlightIds.value = new Set();
    lastDone.value = payload;
  }

  async function initListeners(): Promise<void> {
    if (listenersActive) return;
    listenersActive = true;
    const [u1, u2] = await Promise.all([
      api.onUpdatesProgress(handleProgress),
      api.onUpdatesDone(handleDone),
    ]);
    unlisteners = [u1, u2];
  }

  function disposeListeners(): void {
    for (const fn of unlisteners) {
      try {
        fn();
      } catch {
        // Ignore teardown errors
      }
    }
    unlisteners = [];
    listenersActive = false;
  }

  async function checkUpdates(oneTimeConsent = false): Promise<void> {
    if (!settingsStore.settings.updatesNetworkEnabled && !sessionConsented.value && !oneTimeConsent) {
      return;
    }
    checking.value = true;
    error.value = null;
    try {
      const consent = oneTimeConsent || (!settingsStore.settings.updatesNetworkEnabled && sessionConsented.value);
      const res = await api.updatesCheck(consent);
      checkGenerationId.value = res.generationId;
      checkedAtMs.value = res.checkedAtMs;
      entries.value = res.entries;
      sourceErrors.value = res.sourceErrors;
      selfUpdate.value = res.selfUpdate;
    } catch (err) {
      error.value = formatError(err);
    } finally {
      checking.value = false;
    }
  }

  async function enableNetworkAndCheck(): Promise<void> {
    error.value = null;
    try {
      await settingsStore.update({ updatesNetworkEnabled: true });
      sessionConsented.value = false;
      await checkUpdates(false);
    } catch (err) {
      error.value = formatError(err);
    }
  }

  async function checkOnce(): Promise<void> {
    sessionConsented.value = true;
    await checkUpdates(true);
  }

  async function runItems(itemIds: string[]): Promise<void> {
    if (!isAuthorized.value || checkGenerationId.value === null || !itemIds.length || running.value) {
      return;
    }
    await initListeners();
    const runGen = nextRunGen;
    nextRunGen += 1;
    activeRunGenerationId.value = runGen;
    running.value = true;
    lastDone.value = null;
    completed.value = 0;
    total.value = itemIds.length;
    inFlightIds.value = new Set();
    error.value = null;

    const idSet = new Set(itemIds);
    entries.value = entries.value.map((e) =>
      idSet.has(e.id) && e.canAutoUpdate ? { ...e, status: "queued" } : e,
    );

    try {
      const consent = !settingsStore.settings.updatesNetworkEnabled && sessionConsented.value;
      await api.updatesRun({
        generationId: runGen,
        checkGenerationId: checkGenerationId.value,
        itemIds,
        oneTimeConsent: consent,
      });
    } catch (err) {
      running.value = false;
      activeRunGenerationId.value = null;
      inFlightIds.value = new Set();
      error.value = formatError(err);
    }
  }

  async function runAll(): Promise<void> {
    await runItems(updatableEntries.value.map((e) => e.id));
  }

  async function cancelRun(): Promise<void> {
    if (activeRunGenerationId.value === null) return;
    await api.updatesCancel(activeRunGenerationId.value);
  }

  async function ignoreItem(id: string, version?: string | null): Promise<void> {
    const saved = await api.updatesIgnore(id, version);
    settingsStore.settings = normalizeSettings(saved);
    entries.value = entries.value.map((e) =>
      e.id === id ? { ...e, status: "ignored" } : e,
    );
  }

  async function unignoreItem(id: string): Promise<void> {
    const saved = await api.updatesUnignore(id);
    settingsStore.settings = normalizeSettings(saved);
    entries.value = entries.value.map((e) =>
      e.id === id
        ? {
            ...e,
            status: e.canAutoUpdate ? "available" : "manualOnly",
          }
        : e,
    );
  }

  async function clearAllIgnored(): Promise<void> {
    await settingsStore.update({ ignoredUpdates: [] });
    entries.value = entries.value.map((e) =>
      e.status === "ignored"
        ? {
            ...e,
            status: e.canAutoUpdate ? "available" : "manualOnly",
          }
        : e,
    );
  }

  return {
    entries,
    sourceErrors,
    selfUpdate,
    checkGenerationId,
    checkedAtMs,
    checking,
    running,
    activeRunGenerationId,
    sourceFilter,
    showIgnored,
    sessionConsented,
    error,
    completed,
    total,
    inFlightIds,
    lastDone,
    isAuthorized,
    filteredEntries,
    updatableEntries,
    updatableCount,
    ignoredCount,
    waitingCount,
    actionableCount,
    activeConcurrency,
    handleProgress,
    handleDone,
    initListeners,
    disposeListeners,
    checkUpdates,
    enableNetworkAndCheck,
    checkOnce,
    runItems,
    runAll,
    cancelRun,
    ignoreItem,
    unignoreItem,
    clearAllIgnored,
  };
});
