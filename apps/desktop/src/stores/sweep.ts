import { defineStore } from "pinia";
import { computed, ref } from "vue";
import {
  ALL_MODULES,
  type CleanDonePayload,
  type CleanHistoryEntry,
  type CleanProgressPayload,
  type DeleteStrategy,
  type KeepStrategy,
  type Mode,
  type ModuleId,
  type ModuleSummary,
  type RiskLevel,
  type ScanItem,
  type ScanProgressPayload,
  type ScanReport,
} from "@sweep/contracts";
import * as api from "../lib/api";
import { t } from "../i18n";
import { formatError } from "../lib/errors";
import { formatBytes } from "../lib/format";
import { formatScanReportMarkdown } from "../lib/markdown";
import { useSettingsStore } from "./settings";

export type QuickPhase = "idle" | "scanning" | "ready" | "cleaning" | "done";

export interface DeepFilters {
  risk: "all" | RiskLevel;
  keyword: string;
  minSizeMb: number;
  minIdleDays: number;
  keepStrategy: KeepStrategy;
}

function pathDepth(path: string): number {
  return path.split(/[/\\]/).filter(Boolean).length;
}

function pickKeepId(items: ScanItem[], strategy: KeepStrategy): string | null {
  if (!items.length) return null;
  const sorted = [...items].sort((a, b) => {
    if (strategy === "oldest") {
      return (
        a.modifiedMs - b.modifiedMs ||
        pathDepth(a.path) - pathDepth(b.path) ||
        a.path.localeCompare(b.path)
      );
    }
    if (strategy === "newest") {
      return (
        b.modifiedMs - a.modifiedMs ||
        pathDepth(a.path) - pathDepth(b.path) ||
        a.path.localeCompare(b.path)
      );
    }
    return (
      pathDepth(a.path) - pathDepth(b.path) ||
      a.modifiedMs - b.modifiedMs ||
      a.path.localeCompare(b.path)
    );
  });
  return sorted[0].id;
}

export const useSweepStore = defineStore("sweep", () => {
  const mode = ref<Mode>("quick");
  const activeModule = ref<ModuleId>("junk");
  const deleteStrategy = ref<DeleteStrategy>("trash");

  const scanning = ref(false);
  const cleaning = ref(false);
  const generationSeq = ref(1);
  const activeScanGen = ref<number | null>(null);
  const activeCleanGen = ref<number | null>(null);

  const quickPhase = ref<QuickPhase>("idle");
  const quickProgress = ref<ScanProgressPayload | null>(null);
  const cleanProgress = ref<CleanProgressPayload | null>(null);
  const lastCleanDone = ref<CleanDonePayload | null>(null);
  const skippedSummaryDismissed = ref(false);

  const itemsByModule = ref<Record<ModuleId, ScanItem[]>>({
    junk: [],
    trash: [],
    dev: [],
    uninstall: [],
    large: [],
    duplicates: [],
    hygiene: [],
    ai: [],
  });
  const scannedModules = ref<Set<ModuleId>>(new Set());
  const summaries = ref<Partial<Record<ModuleId, ModuleSummary>>>({});

  const filters = ref<DeepFilters>({
    risk: "all",
    keyword: "",
    minSizeMb: 0,
    minIdleDays: 0,
    keepStrategy: "oldest",
  });

  const history = ref<CleanHistoryEntry[]>([]);
  const toastMessage = ref<string | null>(null);
  let toastTimer: ReturnType<typeof setTimeout> | null = null;

  const confirmModal = ref<{
    open: boolean;
    kind: "permanent" | "trash";
    count: number;
    bytes: number;
    itemIds: string[];
  }>({
    open: false,
    kind: "permanent",
    count: 0,
    bytes: 0,
    itemIds: [],
  });

  let listenersBound = false;

  function showToast(msg: string): void {
    toastMessage.value = msg;
    if (toastTimer) clearTimeout(toastTimer);
    toastTimer = setTimeout(() => {
      toastMessage.value = null;
    }, 3200);
  }

  function nextGen(): number {
    generationSeq.value += 1;
    return generationSeq.value;
  }

  function clearModule(mod: ModuleId): void {
    itemsByModule.value[mod] = [];
    delete summaries.value[mod];
  }

  const quickItems = computed(() =>
    itemsByModule.value.junk.filter((i) => i.risk === "safe"),
  );

  const quickTotalBytes = computed(() =>
    quickItems.value.reduce((acc, i) => acc + i.sizeBytes, 0),
  );

  const quickCategories = computed(() => {
    const map = new Map<string, { category: string; count: number; bytes: number }>();
    for (const item of quickItems.value) {
      const prev = map.get(item.category) ?? { category: item.category, count: 0, bytes: 0 };
      prev.count += 1;
      prev.bytes += item.sizeBytes;
      map.set(item.category, prev);
    }
    return [...map.values()].sort((a, b) => b.bytes - a.bytes);
  });

  const currentModuleItems = computed(() => itemsByModule.value[activeModule.value]);

  const filteredItems = computed(() => {
    const f = filters.value;
    const kw = f.keyword.trim().toLowerCase();
    const minBytes = f.minSizeMb > 0 ? f.minSizeMb * 1024 * 1024 : 0;
    return currentModuleItems.value.filter((item) => {
      if (f.risk !== "all" && item.risk !== f.risk) return false;
      if (minBytes > 0 && item.sizeBytes < minBytes) return false;
      if (f.minIdleDays > 0 && (item.idleDays ?? 0) < f.minIdleDays) return false;
      if (
        kw &&
        !item.name.toLowerCase().includes(kw) &&
        !item.path.toLowerCase().includes(kw)
      ) {
        return false;
      }
      return true;
    });
  });

  const allSelectedItems = computed(() => {
    const out: ScanItem[] = [];
    for (const mod of ALL_MODULES) {
      for (const item of itemsByModule.value[mod]) {
        if (item.selected) out.push(item);
      }
    }
    return out;
  });

  const moduleSelectedItems = computed(() =>
    currentModuleItems.value.filter((i) => i.selected),
  );

  const selectedCount = computed(() => moduleSelectedItems.value.length);
  const selectedBytes = computed(() =>
    moduleSelectedItems.value.reduce((acc, i) => acc + i.sizeBytes, 0),
  );

  const moduleStats = computed(() => {
    const map: Record<ModuleId, { count: number; bytes: number }> = {
      junk: { count: 0, bytes: 0 },
      trash: { count: 0, bytes: 0 },
      dev: { count: 0, bytes: 0 },
      uninstall: { count: 0, bytes: 0 },
      large: { count: 0, bytes: 0 },
      duplicates: { count: 0, bytes: 0 },
      hygiene: { count: 0, bytes: 0 },
      ai: { count: 0, bytes: 0 },
    };
    for (const mod of ALL_MODULES) {
      const list = itemsByModule.value[mod];
      map[mod] = {
        count: list.length,
        bytes: list.reduce((acc, i) => acc + i.sizeBytes, 0),
      };
    }
    return map;
  });

  function applyKeepStrategy(strategy: KeepStrategy): void {
    filters.value.keepStrategy = strategy;
    const list = itemsByModule.value.duplicates;
    const groups = new Map<string, ScanItem[]>();
    for (const item of list) {
      if (!item.groupId) continue;
      const g = groups.get(item.groupId) ?? [];
      g.push(item);
      groups.set(item.groupId, g);
    }
    for (const groupItems of groups.values()) {
      const keepId = pickKeepId(groupItems, strategy);
      for (const item of groupItems) {
        const isKeep = item.id === keepId;
        item.isKeepCandidate = isKeep;
        if (isKeep) item.selected = false;
      }
    }
  }

  function isItemUnselectable(item: ScanItem): boolean {
    return (
      Boolean(item.readOnly) ||
      (item.lockedBy?.length ?? 0) > 0 ||
      Boolean(item.hasActiveSocket)
    );
  }

  function dismissSkippedSummary(): void {
    skippedSummaryDismissed.value = true;
  }

  function toggleItem(itemId: string): void {
    const modItems = currentModuleItems.value;
    const item = modItems.find((i) => i.id === itemId);
    if (!item || isItemUnselectable(item)) return;

    if (!item.selected && item.module === "duplicates" && item.groupId) {
      const peers = modItems.filter((i) => i.groupId === item.groupId);
      const otherUnselected = peers.some((p) => p.id !== item.id && !p.selected);
      if (!otherUnselected) {
        showToast(t("deep.toast.dupKeepRequired"));
        return;
      }
    }
    item.selected = !item.selected;
  }

  function selectAllVisible(): void {
    const visibleIds = new Set(filteredItems.value.map((i) => i.id));
    if (activeModule.value === "duplicates") {
      const groups = new Map<string, ScanItem[]>();
      for (const item of itemsByModule.value.duplicates) {
        if (!item.groupId) continue;
        const g = groups.get(item.groupId) ?? [];
        g.push(item);
        groups.set(item.groupId, g);
      }
      for (const groupItems of groups.values()) {
        const keep = groupItems.find((i) => i.isKeepCandidate) ?? groupItems[0];
        for (const item of groupItems) {
          if (item.id === keep.id) {
            item.selected = false;
          } else if (visibleIds.has(item.id) && !isItemUnselectable(item)) {
            item.selected = true;
          }
        }
      }
      return;
    }
    for (const item of currentModuleItems.value) {
      if (visibleIds.has(item.id) && !isItemUnselectable(item)) {
        item.selected = true;
      }
    }
  }

  function deselectAllVisible(): void {
    const visibleIds = new Set(filteredItems.value.map((i) => i.id));
    for (const item of currentModuleItems.value) {
      if (visibleIds.has(item.id)) {
        item.selected = false;
      }
    }
  }

  function setMode(nextMode: Mode): void {
    mode.value = nextMode;
    const settingsStore = useSettingsStore();
    if (settingsStore.loaded) {
      void settingsStore.update({ lastMode: nextMode });
    }
  }

  function jumpToDeepJunk(): void {
    activeModule.value = "junk";
    setMode("deep");
  }

  async function bindEvents(): Promise<void> {
    if (listenersBound || !api.inTauri()) return;
    listenersBound = true;

    await api.onScanProgress((payload) => {
      if (payload.generationId !== activeScanGen.value) return;
      quickProgress.value = payload;
    });

    await api.onScanItemBatch((payload) => {
      if (payload.generationId !== activeScanGen.value) return;
      const sanitized = payload.items.map((item) => {
        if (payload.module === "ai" || item.module === "ai" || isItemUnselectable(item)) {
          return { ...item, selected: false };
        }
        return item;
      });
      itemsByModule.value[payload.module].push(...sanitized);
    });

    await api.onScanDone((payload) => {
      if (payload.generationId !== activeScanGen.value) return;
      scanning.value = false;
      for (const s of payload.summaries) {
        summaries.value[s.module] = s;
        scannedModules.value.add(s.module);
      }
      if (payload.mode === "quick") {
        quickPhase.value = payload.cancelled ? "idle" : "ready";
      }
      if (payload.error && payload.error.code !== "CANCELLED") {
        showToast(formatError(payload.error));
      }
    });

    await api.onCleanProgress((payload) => {
      if (payload.generationId !== activeCleanGen.value) return;
      cleanProgress.value = payload;
      if (payload.result.status === "cleaned") {
        const mod = payload.result.module;
        itemsByModule.value[mod] = itemsByModule.value[mod].filter(
          (i) => i.id !== payload.result.id,
        );
      }
    });

    await api.onCleanDone((payload) => {
      if (payload.generationId !== activeCleanGen.value) return;
      cleaning.value = false;
      lastCleanDone.value = payload;
      skippedSummaryDismissed.value = false;
      if (mode.value === "quick") {
        quickPhase.value = "done";
      } else {
        showToast(
          t("deep.toast.cleanDone", {
            cleaned: payload.cleanedCount,
            size: formatBytes(payload.reclaimedBytes),
            skipped: payload.skippedCount,
            failed: payload.failedCount,
          }),
        );
      }
      void refreshHistory();
    });
  }

  async function startQuickScan(): Promise<void> {
    if (scanning.value || cleaning.value) return;
    await bindEvents();
    const gen = nextGen();
    activeScanGen.value = gen;
    clearModule("junk");
    quickProgress.value = null;
    lastCleanDone.value = null;
    skippedSummaryDismissed.value = false;
    scanning.value = true;
    quickPhase.value = "scanning";
    if (!api.inTauri()) {
      scanning.value = false;
      quickPhase.value = "ready";
      return;
    }
    try {
      await api.scanStart({ generationId: gen, mode: "quick", modules: ["junk"] });
    } catch (err) {
      scanning.value = false;
      quickPhase.value = "idle";
      showToast(formatError(err));
    }
  }

  async function startDeepScan(modules: ModuleId[]): Promise<void> {
    if (scanning.value || cleaning.value) return;
    await bindEvents();
    const gen = nextGen();
    activeScanGen.value = gen;
    for (const m of modules) {
      clearModule(m);
    }
    quickProgress.value = null;
    lastCleanDone.value = null;
    skippedSummaryDismissed.value = false;
    scanning.value = true;
    if (!api.inTauri()) {
      scanning.value = false;
      for (const m of modules) scannedModules.value.add(m);
      return;
    }
    try {
      await api.scanStart({ generationId: gen, mode: "deep", modules });
    } catch (err) {
      scanning.value = false;
      showToast(formatError(err));
    }
  }

  async function cancelActiveScan(): Promise<void> {
    if (!activeScanGen.value || !scanning.value) return;
    await api.scanCancel(activeScanGen.value);
  }

  async function startQuickClean(): Promise<void> {
    if (scanning.value || cleaning.value || !activeScanGen.value) return;
    const ids = quickItems.value.map((i) => i.id);
    if (!ids.length) return;
    await bindEvents();
    const gen = nextGen();
    activeCleanGen.value = gen;
    cleanProgress.value = null;
    lastCleanDone.value = null;
    skippedSummaryDismissed.value = false;
    cleaning.value = true;
    quickPhase.value = "cleaning";
    try {
      await api.cleanStart({
        generationId: gen,
        scanGenerationId: activeScanGen.value,
        mode: "quick",
        strategy: "trash",
        itemIds: ids,
      });
    } catch (err) {
      cleaning.value = false;
      quickPhase.value = "ready";
      showToast(formatError(err));
    }
  }

  function requestDeepClean(): void {
    const selected = moduleSelectedItems.value;
    if (!selected.length) {
      showToast(t("deep.toast.noSelection"));
      return;
    }
    const totalBytes = selected.reduce((acc, i) => acc + i.sizeBytes, 0);
    const ids = selected.map((i) => i.id);

    if (activeModule.value === "trash") {
      confirmModal.value = {
        open: true,
        kind: "trash",
        count: selected.length,
        bytes: totalBytes,
        itemIds: ids,
      };
      return;
    }
    if (deleteStrategy.value === "permanent") {
      confirmModal.value = {
        open: true,
        kind: "permanent",
        count: selected.length,
        bytes: totalBytes,
        itemIds: ids,
      };
      return;
    }
    void executeDeepClean(ids, "trash");
  }

  async function confirmPendingClean(): Promise<void> {
    const ids = [...confirmModal.value.itemIds];
    const strategy: DeleteStrategy =
      confirmModal.value.kind === "trash" ? "permanent" : deleteStrategy.value;
    confirmModal.value.open = false;
    await executeDeepClean(ids, strategy);
  }

  function cancelPendingConfirm(): void {
    confirmModal.value.open = false;
  }

  async function executeDeepClean(itemIds: string[], strategy: DeleteStrategy): Promise<void> {
    if (!activeScanGen.value || cleaning.value || !itemIds.length) return;
    await bindEvents();
    const gen = nextGen();
    activeCleanGen.value = gen;
    cleanProgress.value = null;
    lastCleanDone.value = null;
    skippedSummaryDismissed.value = false;
    cleaning.value = true;
    try {
      await api.cleanStart({
        generationId: gen,
        scanGenerationId: activeScanGen.value,
        mode: "deep",
        strategy,
        itemIds,
      });
    } catch (err) {
      cleaning.value = false;
      showToast(formatError(err));
    }
  }

  async function cancelActiveClean(): Promise<void> {
    if (!activeCleanGen.value || !cleaning.value) return;
    await api.cleanCancel(activeCleanGen.value);
  }

  async function whitelistAndRemove(item: ScanItem): Promise<void> {
    const settingsStore = useSettingsStore();
    try {
      await settingsStore.addWhitelistPath(item.path);
      itemsByModule.value[item.module] = itemsByModule.value[item.module].filter(
        (i) => i.id !== item.id,
      );
      showToast(t("deep.toast.whitelisted", { path: item.name }));
    } catch (err) {
      showToast(formatError(err));
    }
  }

  function buildCurrentReport(): ScanReport {
    const settingsStore = useSettingsStore();
    const allItems: ScanItem[] = ALL_MODULES.flatMap((m) => itemsByModule.value[m]);
    const listSummaries: ModuleSummary[] = ALL_MODULES.map(
      (m) =>
        summaries.value[m] ?? {
          module: m,
          itemCount: itemsByModule.value[m].length,
          totalBytes: itemsByModule.value[m].reduce((a, b) => a + b.sizeBytes, 0),
          selectedCount: itemsByModule.value[m].filter((i) => i.selected).length,
          selectedBytes: itemsByModule.value[m]
            .filter((i) => i.selected)
            .reduce((a, b) => a + b.sizeBytes, 0),
        },
    );
    return {
      generatedAtMs: Date.now(),
      mode: mode.value,
      version: settingsStore.info?.version ?? "0.1.0",
      os: settingsStore.info?.os ?? "unknown",
      summaries: listSummaries,
      items: allItems,
    };
  }

  async function exportCurrentReport(): Promise<void> {
    const savePath = await api.pickReportSavePath();
    if (!savePath) return;
    try {
      await api.exportReport(savePath, buildCurrentReport());
      showToast(t("deep.toast.reportSaved"));
    } catch (err) {
      showToast(formatError(err));
    }
  }

  async function exportCurrentMarkdownReport(): Promise<void> {
    const savePath = await api.pickMarkdownReportSavePath();
    if (!savePath) return;
    try {
      await api.exportMarkdownReport(savePath, buildCurrentReport());
      showToast(t("deep.toast.markdownExported"));
    } catch (err) {
      showToast(formatError(err));
    }
  }

  async function copyCurrentMarkdownReport(): Promise<void> {
    try {
      const md = formatScanReportMarkdown(buildCurrentReport(), (key) => t(key));
      await navigator.clipboard.writeText(md);
      showToast(t("deep.toast.markdownCopied"));
    } catch (err) {
      showToast(formatError(err));
    }
  }

  async function refreshHistory(): Promise<void> {
    history.value = await api.loadHistory();
  }

  async function clearAllHistory(): Promise<void> {
    await api.clearHistory();
    history.value = [];
  }

  function hydrateFromSettings(): void {
    const settingsStore = useSettingsStore();
    mode.value = settingsStore.settings.lastMode;
    deleteStrategy.value = settingsStore.settings.defaultDeleteStrategy;
    filters.value.keepStrategy = settingsStore.settings.defaultKeepStrategy;
  }

  return {
    mode,
    activeModule,
    deleteStrategy,
    scanning,
    cleaning,
    quickPhase,
    quickProgress,
    cleanProgress,
    lastCleanDone,
    skippedSummaryDismissed,
    itemsByModule,
    scannedModules,
    summaries,
    filters,
    history,
    toastMessage,
    confirmModal,
    quickItems,
    quickTotalBytes,
    quickCategories,
    currentModuleItems,
    filteredItems,
    allSelectedItems,
    moduleSelectedItems,
    selectedCount,
    selectedBytes,
    moduleStats,
    showToast,
    setMode,
    jumpToDeepJunk,
    applyKeepStrategy,
    isItemUnselectable,
    dismissSkippedSummary,
    toggleItem,
    selectAllVisible,
    deselectAllVisible,
    startQuickScan,
    startDeepScan,
    cancelActiveScan,
    startQuickClean,
    requestDeepClean,
    confirmPendingClean,
    cancelPendingConfirm,
    cancelActiveClean,
    whitelistAndRemove,
    exportCurrentReport,
    exportCurrentMarkdownReport,
    copyCurrentMarkdownReport,
    refreshHistory,
    clearAllHistory,
    hydrateFromSettings,
  };
});
