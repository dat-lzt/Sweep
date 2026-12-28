import { defineStore } from "pinia";
import { computed, ref } from "vue";
import type {
  DiskGrowthDelta,
  DiskMapProgressPayload,
  DiskNode,
  DiskTypeStat,
} from "@sweep/contracts";
import * as api from "../lib/api";
import { OTHER_RECT_ID } from "../lib/treemap";
import { t } from "../i18n";
import { formatError } from "../lib/errors";
import { formatBytes } from "../lib/format";
import { useSettingsStore } from "./settings";
import { useSweepStore } from "./sweep";

export type DiskMapViewMode = "current" | "largest";

function indexNodesById(root: DiskNode | null, extra: DiskNode[]): Map<string, DiskNode> {
  const map = new Map<string, DiskNode>();
  const stack: DiskNode[] = [];
  if (root) stack.push(root);
  while (stack.length > 0) {
    const node = stack.pop();
    if (!node) continue;
    map.set(node.id, node);
    for (const child of node.children) {
      stack.push(child);
    }
  }
  for (const node of extra) {
    if (!map.has(node.id)) {
      map.set(node.id, node);
    }
  }
  return map;
}

function normalizePathForMatch(path: string): string {
  const slash = path.replace(/\\/g, "/");
  if (slash === "/") return "/";
  return slash.replace(/\/+$/, "");
}

function isSameOrDescendant(path: string, dirPath: string): boolean {
  const p = normalizePathForMatch(path);
  const d = normalizePathForMatch(dirPath);
  if (!p || !d) return false;
  if (d === "/") return p.startsWith("/");
  return p === d || p.startsWith(`${d}/`);
}

function pruneNodeTree(node: DiskNode, removedIds: Set<string>): DiskNode | null {
  if (removedIds.has(node.id)) return null;
  if (!node.isDir || node.children.length === 0) return node;

  const nextChildren: DiskNode[] = [];
  let removedBytes = 0;
  let removedCount = 0;
  for (const child of node.children) {
    const pruned = pruneNodeTree(child, removedIds);
    if (!pruned) {
      removedBytes += child.sizeBytes;
      removedCount += child.itemCount;
    } else {
      removedBytes += Math.max(0, child.sizeBytes - pruned.sizeBytes);
      removedCount += Math.max(0, child.itemCount - pruned.itemCount);
      nextChildren.push(pruned);
    }
  }
  return {
    ...node,
    sizeBytes: Math.max(0, node.sizeBytes - removedBytes),
    itemCount: Math.max(0, node.itemCount - removedCount),
    children: nextChildren,
  };
}

export const useDiskMapStore = defineStore("diskmap", () => {
  const rootPath = ref("");
  const rootNode = ref<DiskNode | null>(null);
  const navStack = ref<DiskNode[]>([]);
  const viewMode = ref<DiskMapViewMode>("current");
  const largestFiles = ref<DiskNode[]>([]);
  const typeStats = ref<DiskTypeStat[]>([]);
  const growthDeltas = ref<DiskGrowthDelta[]>([]);
  const scanning = ref(false);
  const trashing = ref(false);
  const progress = ref<DiskMapProgressPayload | null>(null);
  const diskUsedBytes = ref(0);
  const diskTotalBytes = ref(0);
  const isLowerBound = ref(false);
  const multiSelect = ref(false);
  const selectedIds = ref<Set<string>>(new Set());
  const confirmTrashOpen = ref(false);

  const generationSeq = ref(1);
  const activeScanGen = ref<number | null>(null);
  const snapshotScanGen = ref<number | null>(null);
  let snapshotIsLowerBound = false;
  let listenersBound = false;

  const currentNode = computed(
    () => navStack.value[navStack.value.length - 1] ?? rootNode.value,
  );

  const selectedNodes = computed(() => {
    if (selectedIds.value.size === 0) return [];
    const byId = indexNodesById(rootNode.value, largestFiles.value);
    const out: DiskNode[] = [];
    for (const id of selectedIds.value) {
      const node = byId.get(id);
      if (node) out.push(node);
    }
    return out;
  });

  const selectedCount = computed(() => selectedIds.value.size);
  const selectedBytes = computed(() =>
    selectedNodes.value.reduce((acc, node) => acc + node.sizeBytes, 0),
  );

  function nextGen(): number {
    generationSeq.value += 1;
    return generationSeq.value;
  }

  async function loadLargest(generationId: number): Promise<void> {
    try {
      const files = await api.diskmapLargestFiles(generationId, 100);
      if (snapshotScanGen.value === generationId) {
        largestFiles.value = files;
      }
    } catch {
      if (snapshotScanGen.value === generationId) {
        largestFiles.value = [];
      }
    }
  }

  async function bindEvents(): Promise<void> {
    if (listenersBound || !api.inTauri()) return;
    listenersBound = true;

    await api.onDiskMapProgress((payload) => {
      if (payload.generationId !== activeScanGen.value) return;
      progress.value = payload;
      isLowerBound.value = payload.isLowerBound;
    });

    await api.onDiskMapDone((payload) => {
      if (payload.generationId !== activeScanGen.value) return;
      scanning.value = false;

      if (!payload.cancelled && payload.rootNode) {
        snapshotScanGen.value = payload.generationId;
        snapshotIsLowerBound = payload.isLowerBound;
        diskUsedBytes.value = payload.diskUsedBytes;
        diskTotalBytes.value = payload.diskTotalBytes;
        isLowerBound.value = payload.isLowerBound;
        typeStats.value = payload.typeStats;
        growthDeltas.value = payload.growthDeltas;
        rootPath.value = payload.root;
        rootNode.value = payload.rootNode;
        navStack.value = [payload.rootNode];
        selectedIds.value = new Set();
        void loadLargest(payload.generationId);
      } else {
        isLowerBound.value = snapshotIsLowerBound;
      }

      if (payload.error && payload.error.code !== "CANCELLED") {
        useSweepStore().showToast(formatError(payload.error));
      }
    });
  }

  async function startScan(root?: string): Promise<void> {
    if (scanning.value) return;
    await bindEvents();

    const settingsStore = useSettingsStore();
    const targetRoot = root?.trim() || rootPath.value || settingsStore.info?.homeDir || "/";
    const gen = nextGen();
    activeScanGen.value = gen;
    rootPath.value = targetRoot;
    progress.value = null;
    confirmTrashOpen.value = false;
    multiSelect.value = false;
    selectedIds.value = new Set();
    scanning.value = true;

    if (!api.inTauri()) {
      scanning.value = false;
      return;
    }

    try {
      await api.diskmapScanStart({ generationId: gen, root: targetRoot });
    } catch (err) {
      scanning.value = false;
      useSweepStore().showToast(formatError(err));
    }
  }

  async function cancelScan(): Promise<void> {
    if (!scanning.value || activeScanGen.value === null) return;
    try {
      await api.diskmapScanCancel(activeScanGen.value);
    } catch (err) {
      useSweepStore().showToast(formatError(err));
    }
  }

  function drillInto(node: DiskNode): void {
    if (!node.isDir || node.id === OTHER_RECT_ID) return;
    const last = navStack.value[navStack.value.length - 1];
    if (last?.id === node.id) return;
    navStack.value = [...navStack.value, node];
    viewMode.value = "current";
    selectedIds.value = new Set();
  }

  function jumpToBreadcrumb(index: number): void {
    if (index < 0 || index >= navStack.value.length) return;
    navStack.value = navStack.value.slice(0, index + 1);
    viewMode.value = "current";
    selectedIds.value = new Set();
  }

  function setViewMode(mode: DiskMapViewMode): void {
    viewMode.value = mode;
    selectedIds.value = new Set();
  }

  function toggleMultiSelect(): void {
    multiSelect.value = !multiSelect.value;
    if (!multiSelect.value) {
      selectedIds.value = new Set();
    }
  }

  function toggleNodeSelected(id: string): void {
    if (!id || id === OTHER_RECT_ID) return;
    const next = new Set(selectedIds.value);
    if (next.has(id)) {
      next.delete(id);
    } else {
      next.add(id);
    }
    selectedIds.value = next;
  }

  function requestTrash(): void {
    if (selectedIds.value.size === 0) return;
    confirmTrashOpen.value = true;
  }

  function cancelTrash(): void {
    confirmTrashOpen.value = false;
  }

  async function confirmTrash(): Promise<void> {
    if (trashing.value) return;
    const scanGen = snapshotScanGen.value;
    if (scanGen === null || selectedIds.value.size === 0) {
      confirmTrashOpen.value = false;
      return;
    }
    const ids = [...selectedIds.value].filter((id) => id !== OTHER_RECT_ID);
    if (!ids.length) {
      confirmTrashOpen.value = false;
      return;
    }

    const sweep = useSweepStore();
    trashing.value = true;
    try {
      const done = await api.diskmapTrashItems(scanGen, ids);
      selectedIds.value = new Set();
      multiSelect.value = false;

      if (done.cleanedCount > 0 && done.skippedCount === 0 && done.failedCount === 0) {
        const removedSet = new Set(ids);
        const byIdBefore = indexNodesById(rootNode.value, largestFiles.value);
        const removedDirPaths: string[] = [];
        for (const id of removedSet) {
          const node = byIdBefore.get(id);
          if (node?.isDir) {
            removedDirPaths.push(node.path);
          }
        }
        if (rootNode.value) {
          const nextRoot = pruneNodeTree(rootNode.value, removedSet);
          rootNode.value = nextRoot;
          if (!nextRoot) {
            navStack.value = [];
          } else {
            const byId = indexNodesById(nextRoot, []);
            const nextStack: DiskNode[] = [];
            for (const crumb of navStack.value) {
              const updated = byId.get(crumb.id);
              if (updated) nextStack.push(updated);
            }
            navStack.value = nextStack.length > 0 ? nextStack : [nextRoot];
          }
        }
        largestFiles.value = largestFiles.value.filter(
          (file) =>
            !removedSet.has(file.id) &&
            !removedDirPaths.some((dirPath) => isSameOrDescendant(file.path, dirPath)),
        );
      } else if (done.cleanedCount > 0) {
        // Partial clean: refresh from disk so removed items do not stay stale in the tree.
        void startScan(rootPath.value);
      }

      sweep.showToast(
        t("deep.toast.cleanDone", {
          cleaned: done.cleanedCount,
          size: formatBytes(done.reclaimedBytes),
          skipped: done.skippedCount,
          failed: done.failedCount,
        }),
      );
      void sweep.refreshHistory();
    } catch (err) {
      sweep.showToast(formatError(err));
    } finally {
      confirmTrashOpen.value = false;
      trashing.value = false;
    }
  }

  return {
    rootPath,
    rootNode,
    navStack,
    currentNode,
    viewMode,
    largestFiles,
    typeStats,
    growthDeltas,
    scanning,
    trashing,
    snapshotScanGen,
    progress,
    diskUsedBytes,
    diskTotalBytes,
    isLowerBound,
    multiSelect,
    selectedIds,
    selectedNodes,
    selectedCount,
    selectedBytes,
    confirmTrashOpen,
    startScan,
    cancelScan,
    drillInto,
    jumpToBreadcrumb,
    setViewMode,
    toggleMultiSelect,
    toggleNodeSelected,
    requestTrash,
    cancelTrash,
    confirmTrash,
  };
});
