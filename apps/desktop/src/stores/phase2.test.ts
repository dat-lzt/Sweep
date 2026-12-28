import { beforeEach, describe, expect, it, vi } from "vitest";
import { createPinia, setActivePinia } from "pinia";
import type {
  AppResidual,
  CapabilityReport,
  DiskMapDonePayload,
  DiskMapProgressPayload,
  DiskNode,
  InstalledAppEntry,
  StartupEntry,
  UninstallResult,
} from "@sweep/contracts";

const apiMock = vi.hoisted(() => {
  let diskProgressHandler: ((p: DiskMapProgressPayload) => void) | null = null;
  let diskDoneHandler: ((p: DiskMapDonePayload) => void) | null = null;

  return {
    inTauri: vi.fn(() => true),
    loadHistory: vi.fn(async () => []),
    getCapabilities: vi.fn(async (): Promise<CapabilityReport> => ({
      permissions: { fullDiskAccess: "denied" },
      capabilities: [],
    })),
    openSystemSettings: vi.fn(async () => {}),
    appsList: vi.fn(async (_includeCli = false): Promise<InstalledAppEntry[]> => []),
    appsInspectDrop: vi.fn(async (_paths: string[]): Promise<InstalledAppEntry[]> => []),
    appsResiduals: vi.fn(async (_appId: string): Promise<AppResidual[]> => []),
    appsUninstall: vi.fn(async (request): Promise<UninstallResult> => ({
      appId: request.appId,
      mode: request.mode,
      appRemoved: request.mode === "full",
      reclaimedBytes: 2048,
      removedCount: 2,
      skippedCount: 0,
      failedCount: 0,
      items: [],
    })),
    startupList: vi.fn(async (): Promise<StartupEntry[]> => []),
    startupSetEnabled: vi.fn(async (id: string, enabled: boolean): Promise<StartupEntry> => ({
      id,
      name: id,
      path: `/Users/test/Library/LaunchAgents/${id}.plist`,
      scope: "user",
      kind: "launchAgent",
      control: "controllable",
      enabled,
      orphaned: false,
    })),
    startupRemoveOrphan: vi.fn(async () => {}),
    diskmapScanStart: vi.fn(async ({ generationId }: { generationId: number }) => ({
      generationId,
    })),
    diskmapScanCancel: vi.fn(async () => {}),
    diskmapTrashItems: vi.fn(async (scanGenerationId: number) => ({
      generationId: scanGenerationId,
      cancelled: false,
      reclaimedBytes: 4096,
      cleanedCount: 1,
      skippedCount: 0,
      failedCount: 0,
      historyId: "h-disk-1",
    })),
    diskmapLargestFiles: vi.fn(async (): Promise<DiskNode[]> => []),
    onDiskMapProgress: vi.fn(async (cb: (p: DiskMapProgressPayload) => void) => {
      diskProgressHandler = cb;
      return () => {};
    }),
    onDiskMapDone: vi.fn(async (cb: (p: DiskMapDonePayload) => void) => {
      diskDoneHandler = cb;
      return () => {};
    }),
    emitDiskMapProgress: (payload: DiskMapProgressPayload) => diskProgressHandler?.(payload),
    emitDiskMapDone: (payload: DiskMapDonePayload) => diskDoneHandler?.(payload),
    resetHandlers: () => {
      diskProgressHandler = null;
      diskDoneHandler = null;
    },
  };
});

vi.mock("../lib/api", () => apiMock);

import { OTHER_RECT_ID, layoutSquarifiedTreemap, type TreemapRect } from "../lib/treemap";
import { useShellStore } from "./shell";
import { useAppsStore } from "./apps";
import { useStartupStore } from "./startup";
import { useDiskMapStore } from "./diskmap";

function makeDiskNode(
  id: string,
  sizeBytes: number,
  overrides: Partial<DiskNode> = {},
): DiskNode {
  return {
    id,
    name: id,
    path: `/${id}`,
    isDir: false,
    sizeBytes,
    isLowerBound: false,
    fileKind: "other",
    itemCount: 1,
    children: [],
    ...overrides,
  };
}

function makeResidual(id: string, overrides: Partial<AppResidual> = {}): AppResidual {
  return {
    id,
    appId: "app-1",
    name: id,
    path: `/Users/test/Library/Application Support/${id}`,
    category: "app_support",
    sizeBytes: 1024,
    confidence: "exact",
    isPreference: false,
    selected: true,
    ...overrides,
  };
}

function makeApp(id: string, overrides: Partial<InstalledAppEntry> = {}): InstalledAppEntry {
  return {
    id,
    name: id,
    bundleId: `com.example.${id}`,
    version: "1.0.0",
    installPath: `/Applications/${id}.app`,
    sizeBytes: 1024,
    isLowerBound: false,
    arch: "arm64",
    source: "system",
    isCli: false,
    installedMs: 1000,
    lastUsedMs: 2000,
    residuals: [],
    relatedStartupIds: [],
    ...overrides,
  };
}

function makeStartup(id: string, overrides: Partial<StartupEntry> = {}): StartupEntry {
  return {
    id,
    name: id,
    path: `/Users/test/Library/LaunchAgents/${id}.plist`,
    scope: "user",
    kind: "launchAgent",
    control: "controllable",
    enabled: true,
    orphaned: false,
    ...overrides,
  };
}

function assertValidTreemap(rects: TreemapRect[], width: number, height: number): void {
  const eps = 1e-6;
  let areaSum = 0;
  for (const r of rects) {
    expect(Number.isFinite(r.x)).toBe(true);
    expect(Number.isFinite(r.y)).toBe(true);
    expect(Number.isFinite(r.w)).toBe(true);
    expect(Number.isFinite(r.h)).toBe(true);
    expect(r.w).toBeGreaterThanOrEqual(0);
    expect(r.h).toBeGreaterThanOrEqual(0);
    expect(r.x).toBeGreaterThanOrEqual(-eps);
    expect(r.y).toBeGreaterThanOrEqual(-eps);
    expect(r.x + r.w).toBeLessThanOrEqual(width + eps);
    expect(r.y + r.h).toBeLessThanOrEqual(height + eps);
    areaSum += r.w * r.h;
  }
  expect(Math.abs(areaSum - width * height)).toBeLessThanOrEqual(1e-3);
  for (let i = 0; i < rects.length; i += 1) {
    for (let j = i + 1; j < rects.length; j += 1) {
      const a = rects[i];
      const b = rects[j];
      const ox = Math.min(a.x + a.w, b.x + b.w) - Math.max(a.x, b.x);
      const oy = Math.min(a.y + a.h, b.y + b.h) - Math.max(a.y, b.y);
      expect(Math.max(0, ox) * Math.max(0, oy)).toBeLessThanOrEqual(eps);
    }
  }
}

describe("layoutSquarifiedTreemap", () => {
  it("returns empty for empty input, zero sizes, negative bounds, NaN, or overflow", () => {
    expect(layoutSquarifiedTreemap([], 800, 600)).toEqual([]);
    expect(layoutSquarifiedTreemap([makeDiskNode("a", 0)], 800, 600)).toEqual([]);
    expect(layoutSquarifiedTreemap([makeDiskNode("a", 10)], 0, 600)).toEqual([]);
    expect(layoutSquarifiedTreemap([makeDiskNode("a", 10)], 800, -5)).toEqual([]);
    expect(layoutSquarifiedTreemap([makeDiskNode("a", 10)], Number.NaN, 600)).toEqual([]);
    expect(layoutSquarifiedTreemap([makeDiskNode("a", 10)], Number.MAX_VALUE, 2)).toEqual([]);
  });

  it("conserves area, respects bounds, avoids overlap, and rolls tail into __other__", () => {
    const nodes = [
      makeDiskNode("n1", 600),
      makeDiskNode("n2", 600),
      makeDiskNode("n3", 400),
      makeDiskNode("n4", 300),
      makeDiskNode("n5", 200),
      makeDiskNode("n6", 200),
      makeDiskNode("n7", 100),
      makeDiskNode("zero", 0),
    ];

    const full = layoutSquarifiedTreemap(nodes, 1000, 600, 10);
    expect(full).toHaveLength(7);
    assertValidTreemap(full, 1000, 600);

    const capped = layoutSquarifiedTreemap(nodes, 1000, 600, 4);
    expect(capped).toHaveLength(4);
    const other = capped.find((r) => r.isOther);
    expect(other).toBeDefined();
    expect(other?.id).toBe(OTHER_RECT_ID);
    expect(other?.otherCount).toBe(4);
    expect(other?.sizeBytes).toBe(300 + 200 + 200 + 100);
    assertValidTreemap(capped, 1000, 600);
  });

  it("folds pre-existing backend __other__ node into a single synthetic bucket with exact count", () => {
    const backendOther = makeDiskNode(OTHER_RECT_ID, 500, {
      itemCount: 12,
      isLowerBound: true,
      name: "Other",
      path: OTHER_RECT_ID,
    });
    const realNodes = [
      makeDiskNode("a", 1000),
      makeDiskNode("b", 700),
      makeDiskNode("c", 300),
      makeDiskNode("d", 200),
    ];

    // (a) Pre-existing __other__ within maxItems emits isOther: true with exact itemCount
    const withinLimit = layoutSquarifiedTreemap([realNodes[0], backendOther, realNodes[1]], 1000, 500, 10);
    const singleOther = withinLimit.filter((r) => r.id === OTHER_RECT_ID);
    expect(singleOther).toHaveLength(1);
    expect(singleOther[0].isOther).toBe(true);
    expect(singleOther[0].sizeBytes).toBe(500);
    expect(singleOther[0].otherCount).toBe(12);
    expect(singleOther[0].isLowerBound).toBe(true);
    assertValidTreemap(withinLimit, 1000, 500);

    // (b) Combined with > maxItems real items emits ONLY ONE __other__ rect summing size, count, and OR'd isLowerBound
    const overflow = layoutSquarifiedTreemap([...realNodes, backendOther], 1000, 500, 3);
    expect(overflow).toHaveLength(3);
    const mergedOthers = overflow.filter((r) => r.id === OTHER_RECT_ID);
    expect(mergedOthers).toHaveLength(1);
    expect(mergedOthers[0].isOther).toBe(true);
    expect(mergedOthers[0].sizeBytes).toBe(500 + 300 + 200);
    expect(mergedOthers[0].otherCount).toBe(12 + 2);
    expect(mergedOthers[0].isLowerBound).toBe(true);
    assertValidTreemap(overflow, 1000, 500);

    // Even when backend __other__ is not flagged lowerBound, OR propagates from folded real tail item
    const nonLbOther = makeDiskNode(OTHER_RECT_ID, 400, { itemCount: 5, isLowerBound: false });
    const lbTail = makeDiskNode("tail", 100, { isLowerBound: true });
    const mergedLb = layoutSquarifiedTreemap([makeDiskNode("big", 900), nonLbOther, lbTail], 800, 400, 2);
    expect(mergedLb).toHaveLength(2);
    const lbBucket = mergedLb.find((r) => r.id === OTHER_RECT_ID);
    expect(lbBucket?.isOther).toBe(true);
    expect(lbBucket?.sizeBytes).toBe(400 + 100);
    expect(lbBucket?.otherCount).toBe(6);
    expect(lbBucket?.isLowerBound).toBe(true);
    assertValidTreemap(mergedLb, 800, 400);
  });
});

describe("shell store", () => {
  beforeEach(() => {
    setActivePinia(createPinia());
    vi.clearAllMocks();
    apiMock.resetHandlers();
  });

  it("flips showFdaBanner based on permissions and dismissFda", async () => {
    const shell = useShellStore();
    expect(shell.activeTab).toBe("clean");
    expect(shell.showFdaBanner).toBe(false);

    apiMock.getCapabilities.mockResolvedValueOnce({
      permissions: { fullDiskAccess: "denied" },
      capabilities: [],
    });
    await shell.initCapabilities();
    expect(shell.showFdaBanner).toBe(true);

    shell.dismissFda();
    expect(shell.showFdaBanner).toBe(false);

    apiMock.getCapabilities.mockResolvedValueOnce({
      permissions: { fullDiskAccess: "granted" },
      capabilities: [],
    });
    await shell.initCapabilities();
    expect(shell.showFdaBanner).toBe(false);
  });

  it("switches tabs and opens privacy settings pane", async () => {
    const shell = useShellStore();
    shell.setTab("diskmap");
    expect(shell.activeTab).toBe("diskmap");

    await shell.openSettingsPane("fullDiskAccess");
    expect(apiMock.openSystemSettings).toHaveBeenCalledWith("fullDiskAccess");
  });
});

describe("apps store", () => {
  beforeEach(() => {
    setActivePinia(createPinia());
    vi.clearAllMocks();
    apiMock.resetHandlers();
  });

  it("sorts null lastUsed timestamps last in both asc and desc order and filters search query", () => {
    const apps = useAppsStore();
    apps.entries = [
      makeApp("Alpha", { bundleId: "com.acme.alpha", lastUsedMs: null, sizeBytes: 300 }),
      makeApp("Beta", { bundleId: "com.other.beta", lastUsedMs: 100, sizeBytes: 100 }),
      makeApp("Gamma", { bundleId: "com.acme.gamma", lastUsedMs: 500, sizeBytes: 200 }),
    ];

    expect(apps.totalBytes).toBe(600);

    apps.sortKey = "lastUsed";
    apps.sortAsc = false;
    expect(apps.sortedFilteredEntries.map((a) => a.id)).toEqual(["Gamma", "Beta", "Alpha"]);

    apps.sortAsc = true;
    expect(apps.sortedFilteredEntries.map((a) => a.id)).toEqual(["Beta", "Gamma", "Alpha"]);

    apps.searchQuery = "com.acme";
    expect(apps.sortedFilteredEntries.map((a) => a.id)).toEqual(["Gamma", "Alpha"]);

    apps.searchQuery = "beta";
    expect(apps.sortedFilteredEntries.map((a) => a.id)).toEqual(["Beta"]);
  });

  it("respects protectedReasonKey on toggleResidual and keepPreferences on confirmUninstall", async () => {
    const apps = useAppsStore();
    const app = makeApp("Editor", {
      residuals: [
        makeResidual("r-data", { selected: true, isPreference: false }),
        makeResidual("r-pref", { selected: true, isPreference: true }),
        makeResidual("r-prot", { selected: false, protectedReasonKey: "apps.protectedApp" }),
      ],
    });
    apps.entries = [app];

    apps.openUninstall(app, "full");
    expect(apps.uninstallModal.open).toBe(true);

    apps.toggleResidual("r-prot");
    expect(apps.uninstallModal.residuals.find((r) => r.id === "r-prot")?.selected).toBe(false);

    apps.uninstallModal.keepPreferences = true;
    await apps.confirmUninstall();
    expect(apiMock.appsUninstall).toHaveBeenCalledWith({
      appId: "Editor",
      mode: "full",
      keepPreferences: true,
      residualIds: ["r-data"],
    });
    expect(apps.uninstallModal.open).toBe(false);
    expect(apps.entries).toHaveLength(0);
  });

  it("deduplicates inspected dropped apps", async () => {
    const apps = useAppsStore();
    const existing = makeApp("Old", { id: "app-old" });
    const dropped = makeApp("New", { id: "app-new" });
    apps.entries = [existing];
    apiMock.appsInspectDrop.mockResolvedValueOnce([dropped, existing]);

    await apps.inspectDropped(["/Applications/New.app"]);
    expect(apps.droppedApp?.id).toBe("app-new");
    expect(apps.entries.map((a) => a.id)).toEqual(["app-new", "app-old"]);
  });

  it("blocks full uninstall modal for CLI entries while pruning droppedApp residuals on dataOnly", async () => {
    const apps = useAppsStore();
    const cliApp = makeApp("brew-tool", { id: "cli-1", isCli: true });
    apps.openUninstall(cliApp, "full");
    expect(apps.uninstallModal.open).toBe(false);

    const dropped = makeApp("DropApp", {
      id: "drop-1",
      residuals: [
        makeResidual("r-1", { appId: "drop-1", path: "/Users/test/Library/Caches/DropApp" }),
        makeResidual("r-2", { appId: "drop-1", path: "/Users/test/Library/Logs/DropApp" }),
      ],
    });
    apps.entries = [dropped];
    apps.droppedApp = dropped;
    apiMock.appsUninstall.mockResolvedValueOnce({
      appId: "drop-1",
      mode: "dataOnly",
      appRemoved: false,
      reclaimedBytes: 1024,
      removedCount: 1,
      skippedCount: 0,
      failedCount: 0,
      items: [
        {
          id: "r-1",
          module: "uninstall",
          path: "/Users/test/Library/Caches/DropApp",
          name: "r-1",
          status: "cleaned",
          strategyUsed: "trash",
          reclaimedBytes: 1024,
        },
      ],
    });

    apps.openUninstall(dropped, "dataOnly");
    expect(apps.uninstallModal.open).toBe(true);
    await apps.confirmUninstall();
    expect(apps.droppedApp?.residuals.map((r) => r.id)).toEqual(["r-2"]);
    expect(apps.entries[0].residuals.map((r) => r.id)).toEqual(["r-2"]);
  });
});

describe("startup store", () => {
  beforeEach(() => {
    setActivePinia(createPinia());
    vi.clearAllMocks();
    apiMock.resetHandlers();
  });

  it("enforces control and orphan guards for toggleEnabled and removeOrphan", async () => {
    const startup = useStartupStore();
    const controllable = makeStartup("ctl");
    const sysManaged = makeStartup("sys", { control: "systemManaged", orphaned: true });
    const readOnly = makeStartup("ro", { control: "readOnly" });
    const orphan = makeStartup("orph", { orphaned: true });
    startup.entries = [controllable, sysManaged, readOnly, orphan];

    await startup.toggleEnabled(sysManaged);
    await startup.toggleEnabled(readOnly);
    await startup.toggleEnabled(orphan);
    expect(apiMock.startupSetEnabled).not.toHaveBeenCalled();

    await startup.toggleEnabled(controllable);
    expect(apiMock.startupSetEnabled).toHaveBeenCalledWith("ctl", false);
    expect(startup.entries.find((e) => e.id === "ctl")?.enabled).toBe(false);

    await startup.removeOrphan(controllable);
    await startup.removeOrphan(sysManaged);
    expect(apiMock.startupRemoveOrphan).not.toHaveBeenCalled();

    await startup.removeOrphan(orphan);
    expect(apiMock.startupRemoveOrphan).toHaveBeenCalledWith("orph");
    expect(startup.entries.find((e) => e.id === "orph")).toBeUndefined();

    await startup.openLoginItemsSettings();
    expect(apiMock.openSystemSettings).toHaveBeenCalledWith("loginItems");
  });
});

describe("diskmap store", () => {
  beforeEach(() => {
    setActivePinia(createPinia());
    vi.clearAllMocks();
    apiMock.resetHandlers();
  });

  it("handles scan events, drill-down breadcrumbs, multi-select guards, and trash confirmation", async () => {
    const diskmap = useDiskMapStore();
    const subFile = makeDiskNode("file-1", 4096, { path: "/root/sub/file-1", isDir: false });
    const subDir = makeDiskNode("sub", 4096, {
      path: "/root/sub",
      isDir: true,
      children: [subFile],
    });
    const root = makeDiskNode("root", 4096, {
      path: "/root",
      isDir: true,
      children: [subDir],
    });

    apiMock.diskmapLargestFiles.mockResolvedValueOnce([subFile]);
    await diskmap.startScan("/root");
    const gen = apiMock.diskmapScanStart.mock.calls[0][0].generationId;

    apiMock.emitDiskMapProgress({
      generationId: gen,
      currentPath: "/root/sub",
      estimatedBytes: 2048,
      pendingDirs: 1,
      isLowerBound: true,
    });
    expect(diskmap.progress?.estimatedBytes).toBe(2048);
    expect(diskmap.isLowerBound).toBe(true);

    apiMock.emitDiskMapDone({
      generationId: gen,
      root: "/root",
      cancelled: false,
      durationMs: 25,
      totalBytes: 4096,
      diskUsedBytes: 50000,
      diskTotalBytes: 100000,
      isLowerBound: false,
      rootNode: root,
      typeStats: [{ kind: "other", bytes: 4096, count: 1 }],
      growthDeltas: [],
    });

    await vi.waitFor(() => {
      expect(diskmap.largestFiles).toHaveLength(1);
    });
    expect(diskmap.scanning).toBe(false);
    expect(diskmap.currentNode?.id).toBe("root");

    // Drill ignores files and __other__
    diskmap.drillInto(subFile);
    expect(diskmap.navStack).toHaveLength(1);
    diskmap.drillInto(makeDiskNode(OTHER_RECT_ID, 100, { isDir: true }));
    expect(diskmap.navStack).toHaveLength(1);

    // Drill into directory and jump back
    diskmap.drillInto(subDir);
    expect(diskmap.navStack.map((n) => n.id)).toEqual(["root", "sub"]);
    expect(diskmap.currentNode?.id).toBe("sub");

    diskmap.toggleMultiSelect();
    expect(diskmap.multiSelect).toBe(true);
    diskmap.toggleNodeSelected(OTHER_RECT_ID);
    expect(diskmap.selectedIds.size).toBe(0);

    diskmap.toggleNodeSelected("file-1");
    expect(diskmap.selectedIds.has("file-1")).toBe(true);

    diskmap.toggleMultiSelect();
    expect(diskmap.multiSelect).toBe(false);
    expect(diskmap.selectedIds.size).toBe(0);

    // Trash flow with confirmation modal
    diskmap.toggleMultiSelect();
    diskmap.toggleNodeSelected("file-1");
    diskmap.requestTrash();
    expect(diskmap.confirmTrashOpen).toBe(true);
    diskmap.cancelTrash();
    expect(diskmap.confirmTrashOpen).toBe(false);

    diskmap.requestTrash();
    await diskmap.confirmTrash();
    expect(apiMock.diskmapTrashItems).toHaveBeenCalledWith(gen, ["file-1"]);
    expect(diskmap.confirmTrashOpen).toBe(false);
    expect(diskmap.selectedIds.size).toBe(0);

    diskmap.jumpToBreadcrumb(0);
    expect(diskmap.navStack.map((n) => n.id)).toEqual(["root"]);
  });

  it("preserves previous snapshot on cancelled or errored rescan and removes largestFiles inside trashed dirs", async () => {
    const diskmap = useDiskMapStore();
    const nested = makeDiskNode("nested", 2048, { path: "/root/sub/nested.bin", isDir: false });
    const sibling = makeDiskNode("sibling", 1024, { path: "/root/sub2/keep.bin", isDir: false });
    const subDir = makeDiskNode("sub", 2048, {
      path: "/root/sub",
      isDir: true,
      children: [nested],
    });
    const root = makeDiskNode("root", 3072, {
      path: "/root",
      isDir: true,
      children: [subDir, sibling],
    });

    apiMock.diskmapLargestFiles.mockResolvedValueOnce([nested, sibling]);
    await diskmap.startScan("/root");
    const gen1 = apiMock.diskmapScanStart.mock.calls[0][0].generationId;

    apiMock.emitDiskMapDone({
      generationId: gen1,
      root: "/root",
      cancelled: false,
      durationMs: 10,
      totalBytes: 3072,
      diskUsedBytes: 10_000,
      diskTotalBytes: 20_000,
      isLowerBound: true,
      rootNode: root,
      typeStats: [{ kind: "other", bytes: 3072, count: 2 }],
      growthDeltas: [
        {
          path: "/root/sub",
          name: "sub",
          previousBytes: 1024,
          currentBytes: 2048,
          deltaBytes: 1024,
        },
      ],
    });
    await vi.waitFor(() => {
      expect(diskmap.largestFiles).toHaveLength(2);
    });

    // Cancelled rescan must not clobber snapshotScanGen or committed snapshot metadata
    await diskmap.startScan("/root");
    const gen2 = apiMock.diskmapScanStart.mock.calls[1][0].generationId;
    apiMock.emitDiskMapProgress({
      generationId: gen2,
      currentPath: "/root/tmp",
      estimatedBytes: 999,
      pendingDirs: 2,
      isLowerBound: false,
    });
    apiMock.emitDiskMapDone({
      generationId: gen2,
      root: "/root",
      cancelled: true,
      durationMs: 5,
      totalBytes: 0,
      diskUsedBytes: 0,
      diskTotalBytes: 0,
      isLowerBound: false,
      rootNode: null,
      typeStats: [],
      growthDeltas: [],
    });

    expect(diskmap.snapshotScanGen).toBe(gen1);
    expect(diskmap.rootNode?.id).toBe("root");
    expect(diskmap.diskUsedBytes).toBe(10_000);
    expect(diskmap.diskTotalBytes).toBe(20_000);
    expect(diskmap.isLowerBound).toBe(true);
    expect(diskmap.typeStats).toEqual([{ kind: "other", bytes: 3072, count: 2 }]);
    expect(diskmap.growthDeltas).toHaveLength(1);

    // Errored rescan must also keep the previous snapshot intact
    await diskmap.startScan("/root");
    const gen3 = apiMock.diskmapScanStart.mock.calls[2][0].generationId;
    apiMock.emitDiskMapDone({
      generationId: gen3,
      root: "/root",
      cancelled: false,
      durationMs: 5,
      totalBytes: 0,
      diskUsedBytes: 0,
      diskTotalBytes: 0,
      isLowerBound: false,
      rootNode: null,
      typeStats: [],
      growthDeltas: [],
      error: { code: "PERMISSION_DENIED", retryable: false },
    });

    expect(diskmap.snapshotScanGen).toBe(gen1);
    expect(diskmap.rootNode?.id).toBe("root");
    expect(diskmap.diskUsedBytes).toBe(10_000);

    // Trashing /root/sub uses snapshotScanGen (gen1) and removes /root/sub/nested.bin
    // while preserving /root/sub2/keep.bin (segment boundary check)
    diskmap.toggleNodeSelected("sub");
    diskmap.requestTrash();
    await diskmap.confirmTrash();
    expect(apiMock.diskmapTrashItems).toHaveBeenCalledWith(gen1, ["sub"]);
    expect(diskmap.largestFiles.map((f) => f.id)).toEqual(["sibling"]);
  });

  it("refreshes tree on partial confirmTrash and keeps confirmTrashOpen true until finished", async () => {
    const diskmap = useDiskMapStore();
    const f1 = makeDiskNode("f1", 1024, { path: "/root/f1" });
    const f2 = makeDiskNode("f2", 2048, { path: "/root/f2" });
    const root = makeDiskNode("root", 3072, { path: "/root", isDir: true, children: [f1, f2] });

    await diskmap.startScan("/root");
    const gen1 = apiMock.diskmapScanStart.mock.calls[0][0].generationId;
    apiMock.emitDiskMapDone({
      generationId: gen1,
      root: "/root",
      cancelled: false,
      durationMs: 10,
      totalBytes: 3072,
      diskUsedBytes: 5000,
      diskTotalBytes: 10000,
      isLowerBound: false,
      rootNode: root,
      typeStats: [],
      growthDeltas: [],
    });

    let resolveTrash!: (val: {
      generationId: number;
      cancelled: boolean;
      reclaimedBytes: number;
      cleanedCount: number;
      skippedCount: number;
      failedCount: number;
      historyId: string;
    }) => void;
    apiMock.diskmapTrashItems.mockImplementationOnce(
      () =>
        new Promise((resolve) => {
          resolveTrash = resolve;
        }),
    );

    diskmap.toggleNodeSelected("f1");
    diskmap.toggleNodeSelected("f2");
    diskmap.requestTrash();
    expect(diskmap.confirmTrashOpen).toBe(true);

    const pending = diskmap.confirmTrash();
    expect(diskmap.trashing).toBe(true);
    expect(diskmap.confirmTrashOpen).toBe(true);

    resolveTrash({
      generationId: gen1,
      cancelled: false,
      reclaimedBytes: 1024,
      cleanedCount: 1,
      skippedCount: 1,
      failedCount: 0,
      historyId: "h-partial",
    });
    await pending;

    expect(diskmap.trashing).toBe(false);
    expect(diskmap.confirmTrashOpen).toBe(false);
    await vi.waitFor(() => {
      expect(apiMock.diskmapScanStart).toHaveBeenCalledTimes(2);
    });
    expect(apiMock.diskmapScanStart).toHaveBeenLastCalledWith(
      expect.objectContaining({ root: "/root" }),
    );
  });
});
