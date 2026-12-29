import { defineStore } from "pinia";
import { computed, ref } from "vue";
import type {
  AppResidual,
  AppSortKey,
  InstalledAppEntry,
  UninstallMode,
} from "@sweep/contracts";
import * as api from "../lib/api";
import { t } from "../i18n";
import { formatError } from "../lib/errors";
import { formatBytes } from "../lib/format";
import { useSweepStore } from "./sweep";

export type AppsSubTab = "uninstall" | "startup" | "updates";

export interface UninstallModalState {
  open: boolean;
  app: InstalledAppEntry | null;
  mode: UninstallMode;
  keepPreferences: boolean;
  residuals: AppResidual[];
}

function compareNullableTimestamp(
  a: number | null | undefined,
  b: number | null | undefined,
  asc: boolean,
): number {
  const aMissing = a === null || a === undefined;
  const bMissing = b === null || b === undefined;
  if (aMissing && bMissing) return 0;
  if (aMissing) return 1;
  if (bMissing) return -1;
  return asc ? a - b : b - a;
}

function cloneResiduals(residuals: AppResidual[]): AppResidual[] {
  return residuals.map((r) => ({
    ...r,
    selected: r.protectedReasonKey ? false : r.selected,
  }));
}

export const useAppsStore = defineStore("apps", () => {
  const entries = ref<InstalledAppEntry[]>([]);
  const includeCli = ref(false);
  const loading = ref(false);
  const residualsLoading = ref(false);
  const uninstalling = ref(false);
  const searchQuery = ref("");
  const sortKey = ref<AppSortKey>("size");
  const sortAsc = ref(false);
  const activeSubTab = ref<AppsSubTab>("uninstall");
  const selectedAppId = ref<string | null>(null);
  const batchSelectedIds = ref<Set<string>>(new Set());
  const batchModalOpen = ref(false);
  const batchItems = ref<
    Array<{ app: InstalledAppEntry; residuals: AppResidual[]; loading: boolean }>
  >([]);
  const batchRunning = ref(false);
  const droppedApp = ref<InstalledAppEntry | null>(null);
  const uninstallModal = ref<UninstallModalState>({
    open: false,
    app: null,
    mode: "full",
    keepPreferences: false,
    residuals: [],
  });

  const selectedApp = computed(
    () => entries.value.find((app) => app.id === selectedAppId.value) ?? null,
  );

  const sortedFilteredEntries = computed(() => {
    const query = searchQuery.value.trim().toLowerCase();
    const filtered = query
      ? entries.value.filter(
          (app) =>
            app.name.toLowerCase().includes(query) ||
            (app.bundleId?.toLowerCase().includes(query) ?? false) ||
            app.installPath.toLowerCase().includes(query),
        )
      : [...entries.value];

    const key = sortKey.value;
    const asc = sortAsc.value;
    const dir = asc ? 1 : -1;

    filtered.sort((a, b) => {
      if (key === "name") {
        return a.name.localeCompare(b.name) * dir;
      }
      if (key === "size") {
        return (a.sizeBytes - b.sizeBytes) * dir || a.name.localeCompare(b.name);
      }
      if (key === "lastUsed") {
        return (
          compareNullableTimestamp(a.lastUsedMs, b.lastUsedMs, asc) ||
          a.name.localeCompare(b.name)
        );
      }
      return (
        compareNullableTimestamp(a.installedMs, b.installedMs, asc) ||
        a.name.localeCompare(b.name)
      );
    });

    return filtered;
  });

  const totalBytes = computed(() =>
    entries.value.reduce((acc, app) => acc + app.sizeBytes, 0),
  );

  const selectedResiduals = computed(() =>
    uninstallModal.value.residuals.filter(
      (r) =>
        r.selected &&
        !r.protectedReasonKey &&
        !(uninstallModal.value.keepPreferences && r.isPreference),
    ),
  );

  const batchSelectedCount = computed(() => batchSelectedIds.value.size);

  function toggleBatchSelect(appId: string): void {
    const app = entries.value.find((e) => e.id === appId);
    if (!app || app.protectedReasonKey || app.isCli) return;
    const next = new Set(batchSelectedIds.value);
    if (next.has(appId)) {
      next.delete(appId);
    } else {
      next.add(appId);
    }
    batchSelectedIds.value = next;
  }

  function clearBatchSelect(): void {
    batchSelectedIds.value = new Set();
  }

  async function openBatchUninstall(): Promise<void> {
    const targets = entries.value.filter(
      (app) => batchSelectedIds.value.has(app.id) && !app.protectedReasonKey && !app.isCli,
    );
    if (!targets.length) return;
    batchItems.value = targets.map((app) => ({
      app,
      residuals: cloneResiduals(app.residuals),
      loading: app.residuals.length === 0 && api.inTauri(),
    }));
    batchModalOpen.value = true;
    await Promise.all(
      batchItems.value.map(async (item) => {
        if (!item.loading) return;
        const found = await api.appsResiduals(item.app.id).catch(() => [] as AppResidual[]);
        item.residuals = cloneResiduals(found);
        item.loading = false;
      }),
    );
  }

  function toggleBatchResidual(appId: string, residualId: string): void {
    const group = batchItems.value.find((g) => g.app.id === appId);
    if (!group) return;
    const r = group.residuals.find((res) => res.id === residualId);
    if (!r || r.protectedReasonKey) return;
    r.selected = !r.selected;
  }

  function closeBatchUninstall(): void {
    if (batchRunning.value) return;
    batchModalOpen.value = false;
  }

  async function confirmBatchUninstall(): Promise<void> {
    if (batchRunning.value || !batchItems.value.length) return;
    const sweep = useSweepStore();
    batchRunning.value = true;
    let totalRemoved = 0;
    let totalBytesReclaimed = 0;
    let totalSkipped = 0;
    let totalFailed = 0;
    const removedAppIds = new Set<string>();
    try {
      for (const item of batchItems.value) {
        const residualIds = item.residuals
          .filter((r) => r.selected && !r.protectedReasonKey)
          .map((r) => r.id);
        try {
          const res = await api.appsUninstall({
            appId: item.app.id,
            mode: "full",
            keepPreferences: false,
            residualIds,
          });
          if (res.appRemoved) removedAppIds.add(item.app.id);
          totalRemoved += res.removedCount;
          totalBytesReclaimed += res.reclaimedBytes;
          totalSkipped += res.skippedCount;
          totalFailed += res.failedCount;
        } catch {
          totalFailed += 1;
        }
      }
      if (removedAppIds.size > 0) {
        entries.value = entries.value.filter((app) => !removedAppIds.has(app.id));
        if (selectedAppId.value && removedAppIds.has(selectedAppId.value)) {
          selectedAppId.value = null;
        }
      }
      clearBatchSelect();
      batchModalOpen.value = false;
      sweep.showToast(
        t("apps.uninstallDone", {
          removed: totalRemoved,
          size: formatBytes(totalBytesReclaimed),
          skipped: totalSkipped,
          failed: totalFailed,
        }),
      );
      void sweep.refreshHistory();
    } finally {
      batchRunning.value = false;
    }
  }

  function setSort(key: AppSortKey): void {
    if (sortKey.value === key) {
      sortAsc.value = !sortAsc.value;
      return;
    }
    sortKey.value = key;
    sortAsc.value = key === "name";
  }

  async function loadApps(): Promise<void> {
    if (loading.value) return;
    loading.value = true;
    try {
      entries.value = await api.appsList(includeCli.value);
      if (
        selectedAppId.value &&
        !entries.value.some((app) => app.id === selectedAppId.value)
      ) {
        selectedAppId.value = null;
      }
    } catch (err) {
      useSweepStore().showToast(formatError(err));
    } finally {
      loading.value = false;
    }
  }

  async function loadResiduals(appId: string): Promise<AppResidual[]> {
    residualsLoading.value = true;
    try {
      const residuals = await api.appsResiduals(appId);
      const target = entries.value.find((app) => app.id === appId);
      if (target) {
        target.residuals = residuals;
      }
      if (droppedApp.value?.id === appId) {
        droppedApp.value = { ...droppedApp.value, residuals };
      }
      if (uninstallModal.value.open && uninstallModal.value.app?.id === appId) {
        uninstallModal.value.residuals = cloneResiduals(residuals);
      }
      return residuals;
    } catch (err) {
      useSweepStore().showToast(formatError(err));
      return [];
    } finally {
      residualsLoading.value = false;
    }
  }

  async function inspectDropped(paths: string[]): Promise<InstalledAppEntry[]> {
    if (!paths.length) return [];
    try {
      const inspected = await api.appsInspectDrop(paths);
      if (!inspected.length) return [];

      const existingIds = new Set(entries.value.map((app) => app.id));
      const newEntries = inspected.filter((app) => !existingIds.has(app.id));
      if (newEntries.length) {
        entries.value = [...newEntries, ...entries.value];
      }
      droppedApp.value = inspected[0];
      selectedAppId.value = inspected[0].id;
      return inspected;
    } catch (err) {
      useSweepStore().showToast(formatError(err));
      return [];
    }
  }

  function openUninstall(app: InstalledAppEntry, mode: UninstallMode): void {
    const sweep = useSweepStore();
    if (mode === "full" && (app.protectedReasonKey || app.isCli)) {
      if (app.protectedReasonKey) {
        sweep.showToast(t(app.protectedReasonKey));
      }
      return;
    }
    uninstallModal.value = {
      open: true,
      app,
      mode,
      keepPreferences: mode === "dataOnly",
      residuals: cloneResiduals(app.residuals),
    };
    if (app.residuals.length === 0 && api.inTauri()) {
      void loadResiduals(app.id);
    }
  }

  function toggleResidual(id: string): void {
    const residual = uninstallModal.value.residuals.find((r) => r.id === id);
    if (!residual || residual.protectedReasonKey) return;
    residual.selected = !residual.selected;
  }

  function closeUninstall(): void {
    uninstallModal.value.open = false;
  }

  async function confirmUninstall(): Promise<void> {
    const modal = uninstallModal.value;
    if (!modal.open || !modal.app || uninstalling.value || residualsLoading.value) return;

    const sweep = useSweepStore();
    const residualIds = selectedResiduals.value.map((r) => r.id);
    const appId = modal.app.id;

    uninstalling.value = true;
    try {
      const result = await api.appsUninstall({
        appId,
        mode: modal.mode,
        keepPreferences: modal.keepPreferences,
        residualIds,
      });

      uninstallModal.value.open = false;
      if (result.appRemoved) {
        entries.value = entries.value.filter((app) => app.id !== appId);
        if (selectedAppId.value === appId) selectedAppId.value = null;
        if (droppedApp.value?.id === appId) droppedApp.value = null;
      } else if (result.removedCount > 0) {
        const cleanedItems = result.items.filter((i) => i.status === "cleaned");
        const cleanedIds = new Set(cleanedItems.map((i) => i.id));
        const cleanedPaths = new Set(cleanedItems.map((i) => i.path));
        if (cleanedIds.size > 0 || cleanedPaths.size > 0) {
          const keepResidual = (r: AppResidual) =>
            !cleanedIds.has(r.id) && !cleanedPaths.has(r.path);
          const target = entries.value.find((app) => app.id === appId);
          if (target) {
            target.residuals = target.residuals.filter(keepResidual);
          }
          if (droppedApp.value?.id === appId) {
            droppedApp.value = {
              ...droppedApp.value,
              residuals: droppedApp.value.residuals.filter(keepResidual),
            };
          }
        }
      }

      sweep.showToast(
        t("apps.uninstallDone", {
          removed: result.removedCount,
          size: formatBytes(result.reclaimedBytes),
          skipped: result.skippedCount,
          failed: result.failedCount,
        }),
      );
      void sweep.refreshHistory();
    } catch (err) {
      sweep.showToast(formatError(err));
    } finally {
      uninstalling.value = false;
    }
  }

  return {
    entries,
    includeCli,
    loading,
    residualsLoading,
    uninstalling,
    searchQuery,
    sortKey,
    sortAsc,
    activeSubTab,
    selectedAppId,
    selectedApp,
    batchSelectedIds,
    batchSelectedCount,
    batchModalOpen,
    batchItems,
    batchRunning,
    droppedApp,
    uninstallModal,
    sortedFilteredEntries,
    totalBytes,
    selectedResiduals,
    setSort,
    loadApps,
    loadResiduals,
    inspectDropped,
    openUninstall,
    toggleResidual,
    closeUninstall,
    confirmUninstall,
    toggleBatchSelect,
    clearBatchSelect,
    openBatchUninstall,
    toggleBatchResidual,
    closeBatchUninstall,
    confirmBatchUninstall,
  };
});
