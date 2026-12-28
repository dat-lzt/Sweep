import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { createPinia, setActivePinia } from "pinia";
import type {
  CleanDonePayload,
  ScanDonePayload,
  ScanItem,
  ScanItemBatchPayload,
} from "@sweep/contracts";

const apiMock = vi.hoisted(() => {
  let batchHandler: ((p: ScanItemBatchPayload) => void) | null = null;
  let scanDoneHandler: ((p: ScanDonePayload) => void) | null = null;
  let cleanDoneHandler: ((p: CleanDonePayload) => void) | null = null;

  return {
    inTauri: vi.fn(() => true),
    onScanProgress: vi.fn(async () => () => {}),
    onScanItemBatch: vi.fn(async (cb: (p: ScanItemBatchPayload) => void) => {
      batchHandler = cb;
      return () => {};
    }),
    onScanDone: vi.fn(async (cb: (p: ScanDonePayload) => void) => {
      scanDoneHandler = cb;
      return () => {};
    }),
    onCleanProgress: vi.fn(async () => () => {}),
    onCleanDone: vi.fn(async (cb: (p: CleanDonePayload) => void) => {
      cleanDoneHandler = cb;
      return () => {};
    }),
    scanStart: vi.fn(async ({ generationId }: { generationId: number }) => ({ generationId })),
    scanCancel: vi.fn(async () => {}),
    cleanStart: vi.fn(async ({ generationId }: { generationId: number }) => ({ generationId })),
    cleanCancel: vi.fn(async () => {}),
    loadHistory: vi.fn(async () => []),
    clearHistory: vi.fn(async () => {}),
    pickReportSavePath: vi.fn(async () => null),
    pickMarkdownReportSavePath: vi.fn(async () => null),
    exportReport: vi.fn(async () => {}),
    exportMarkdownReport: vi.fn(async () => {}),
    emitScanItemBatch: (payload: ScanItemBatchPayload) => batchHandler?.(payload),
    emitScanDone: (payload: ScanDonePayload) => scanDoneHandler?.(payload),
    emitCleanDone: (payload: CleanDonePayload) => cleanDoneHandler?.(payload),
    resetHandlers: () => {
      batchHandler = null;
      scanDoneHandler = null;
      cleanDoneHandler = null;
    },
  };
});

vi.mock("../lib/api", () => apiMock);

import { useSweepStore } from "./sweep";

function makeDup(id: string, path: string, modifiedMs: number): ScanItem {
  return {
    id,
    module: "duplicates",
    category: "duplicate_file",
    name: id,
    path,
    sizeBytes: 2048,
    modifiedMs,
    risk: "caution",
    selected: false,
    isDir: false,
    isSymlink: false,
    descriptionKey: "desc.duplicate",
    groupId: "g1",
    isKeepCandidate: false,
  };
}

function makeAiItem(id: string, overrides: Partial<ScanItem> = {}): ScanItem {
  return {
    id,
    module: "ai",
    category: "ai_temp",
    name: id,
    path: `/Users/a/.cache/ai/${id}`,
    sizeBytes: 1024,
    modifiedMs: 100,
    risk: "safe",
    selected: false,
    isDir: true,
    isSymlink: false,
    descriptionKey: "desc.aiTemp",
    ...overrides,
  };
}

describe("sweep store", () => {
  beforeEach(() => {
    setActivePinia(createPinia());
    vi.clearAllMocks();
    apiMock.resetHandlers();
    apiMock.inTauri.mockReturnValue(true);
  });

  afterEach(() => {
    vi.unstubAllGlobals();
  });

  it("switches between quick and deep modes cleanly", () => {
    const store = useSweepStore();
    expect(store.mode).toBe("quick");
    store.setMode("deep");
    expect(store.mode).toBe("deep");
    store.jumpToDeepJunk();
    expect(store.activeModule).toBe("junk");
  });

  it("enforces keeping at least one copy per duplicate group", () => {
    const store = useSweepStore();
    store.activeModule = "duplicates";
    store.itemsByModule.duplicates = [
      makeDup("a", "/x/y/a.bin", 100),
      makeDup("b", "/x/b.bin", 200),
    ];

    store.applyKeepStrategy("oldest");
    expect(store.itemsByModule.duplicates[0].isKeepCandidate).toBe(true);
    expect(store.itemsByModule.duplicates[1].isKeepCandidate).toBe(false);

    // Select b succeeds; trying to also select a is blocked
    store.toggleItem("b");
    expect(store.itemsByModule.duplicates[1].selected).toBe(true);
    store.toggleItem("a");
    expect(store.itemsByModule.duplicates[0].selected).toBe(false);

    // Select all visible keeps candidate unchecked
    store.deselectAllVisible();
    store.applyKeepStrategy("shallowest");
    expect(store.itemsByModule.duplicates[1].isKeepCandidate).toBe(true);
    store.selectAllVisible();
    expect(store.itemsByModule.duplicates[0].selected).toBe(true);
    expect(store.itemsByModule.duplicates[1].selected).toBe(false);
  });

  it("opens trash confirmation modal for trash module", () => {
    const store = useSweepStore();
    store.activeModule = "trash";
    store.itemsByModule.trash = [
      {
        id: "t1",
        module: "trash",
        category: "trash_item",
        name: "old.zip",
        path: "/Users/a/.Trash/old.zip",
        sizeBytes: 4096,
        modifiedMs: 100,
        risk: "caution",
        selected: true,
        isDir: false,
        isSymlink: false,
        descriptionKey: "desc.trashItem",
      },
    ];
    store.requestDeepClean();
    expect(store.confirmModal.open).toBe(true);
    expect(store.confirmModal.kind).toBe("trash");
    expect(store.confirmModal.count).toBe(1);
    store.cancelPendingConfirm();
    expect(store.confirmModal.open).toBe(false);
  });

  it("identifies readOnly, lockedBy, and hasActiveSocket items as unselectable", () => {
    const store = useSweepStore();
    expect(store.isItemUnselectable(makeAiItem("normal"))).toBe(false);
    expect(store.isItemUnselectable(makeAiItem("ro", { readOnly: true }))).toBe(true);
    expect(store.isItemUnselectable(makeAiItem("locked", { lockedBy: ["Chrome"] }))).toBe(true);
    expect(store.isItemUnselectable(makeAiItem("sock", { hasActiveSocket: true }))).toBe(true);
    expect(store.isItemUnselectable(makeAiItem("empty-lock", { lockedBy: [] }))).toBe(false);
  });

  it("blocks toggling and selectAllVisible on unselectable ai items while allowing normal ai_temp items", () => {
    const store = useSweepStore();
    store.activeModule = "ai";
    store.itemsByModule.ai = [
      makeAiItem("ok", { sizeBytes: 1500 }),
      makeAiItem("ro", { readOnly: true, sizeBytes: 2500 }),
      makeAiItem("locked", { lockedBy: ["Cursor"], sizeBytes: 3500 }),
      makeAiItem("sock", { hasActiveSocket: true, sizeBytes: 4500 }),
    ];

    expect(store.moduleStats.ai).toEqual({ count: 4, bytes: 12000 });

    store.toggleItem("ro");
    store.toggleItem("locked");
    store.toggleItem("sock");
    expect(store.itemsByModule.ai.every((i) => !i.selected)).toBe(true);

    store.toggleItem("ok");
    expect(store.itemsByModule.ai[0].selected).toBe(true);

    store.deselectAllVisible();
    store.selectAllVisible();
    expect(store.itemsByModule.ai.map((i) => i.selected)).toEqual([true, false, false, false]);
  });

  it("keeps ai and unselectable items unchecked on scan batch and manages skipped summary dismissal", async () => {
    const store = useSweepStore();
    store.setMode("deep");
    await store.startDeepScan(["ai"]);
    const scanGen = apiMock.scanStart.mock.calls[0][0].generationId;

    apiMock.emitScanItemBatch({
      generationId: scanGen,
      module: "ai",
      items: [
        makeAiItem("ai-1", { selected: true }),
        makeAiItem("ai-2", { selected: true, lockedBy: ["Claude"] }),
      ],
    });
    apiMock.emitScanItemBatch({
      generationId: scanGen,
      module: "junk",
      items: [
        {
          id: "j-sock",
          module: "junk",
          category: "temp",
          name: "sock",
          path: "/tmp/sock",
          sizeBytes: 512,
          modifiedMs: 100,
          risk: "safe",
          selected: true,
          isDir: false,
          isSymlink: false,
          descriptionKey: "desc.temp",
          hasActiveSocket: true,
        },
        {
          id: "j-ok",
          module: "junk",
          category: "temp",
          name: "ok",
          path: "/tmp/ok",
          sizeBytes: 512,
          modifiedMs: 100,
          risk: "safe",
          selected: true,
          isDir: false,
          isSymlink: false,
          descriptionKey: "desc.temp",
        },
      ],
    });

    expect(store.itemsByModule.ai.every((i) => i.selected === false)).toBe(true);
    expect(store.moduleStats.ai).toEqual({ count: 2, bytes: 2048 });
    expect(store.itemsByModule.junk.map((i) => i.selected)).toEqual([false, true]);

    apiMock.emitScanDone({
      generationId: scanGen,
      mode: "deep",
      cancelled: false,
      durationMs: 12,
      summaries: [],
    });

    store.activeModule = "ai";
    store.toggleItem("ai-1");
    expect(store.itemsByModule.ai[0].selected).toBe(true);
    store.requestDeepClean();
    await vi.waitFor(() => {
      expect(apiMock.cleanStart).toHaveBeenCalledTimes(1);
    });
    const cleanGen = apiMock.cleanStart.mock.calls[0][0].generationId;

    apiMock.emitCleanDone({
      generationId: cleanGen,
      cancelled: false,
      reclaimedBytes: 1024,
      cleanedCount: 1,
      skippedCount: 1,
      failedCount: 0,
      historyId: "h1",
      skippedByApp: [{ appName: "Claude", itemCount: 1, totalBytes: 1024 }],
    });
    expect(store.lastCleanDone?.skippedByApp).toEqual([
      { appName: "Claude", itemCount: 1, totalBytes: 1024 },
    ]);
    expect(store.skippedSummaryDismissed).toBe(false);
    store.dismissSkippedSummary();
    expect(store.skippedSummaryDismissed).toBe(true);

    await store.startDeepScan(["ai"]);
    expect(store.skippedSummaryDismissed).toBe(false);
    expect(store.lastCleanDone).toBeNull();
  });

  it("never selects unselectable items via selectAllVisible in duplicates mode", () => {
    const store = useSweepStore();
    store.activeModule = "duplicates";
    store.itemsByModule.duplicates = [
      makeDup("a", "/x/a.bin", 100),
      { ...makeDup("b", "/x/b.bin", 200), readOnly: true },
      makeDup("c", "/x/c.bin", 300),
    ];

    store.applyKeepStrategy("oldest");
    store.selectAllVisible();
    expect(store.itemsByModule.duplicates.map((i) => i.selected)).toEqual([false, false, true]);
  });

  it("formats and copies markdown report with resolved descriptions", async () => {
    const writeText = vi.fn(async (_text: string) => {});
    vi.stubGlobal("navigator", { clipboard: { writeText } });

    const store = useSweepStore();
    store.mode = "deep";
    store.itemsByModule.ai = [
      makeAiItem("temp-cache", {
        path: "/Users/a/.cache/ai/temp-cache",
        sizeBytes: 2048,
        logicalSizeBytes: 4096,
        lockedBy: ["Chrome"],
        hasActiveSocket: true,
        descriptionKey: "desc.aiTemp",
      }),
    ];

    await store.copyCurrentMarkdownReport();
    expect(writeText).toHaveBeenCalledTimes(1);
    const md = writeText.mock.calls[0][0];
    expect(md).toContain("# Sweep Scan Report");
    expect(md).toContain("### ai");
    expect(md).toContain("Chrome, active_socket");
    expect(md).toContain("AI 工具可安全重建的临时缓存");
    expect(md).not.toContain("desc.aiTemp");
  });
});
