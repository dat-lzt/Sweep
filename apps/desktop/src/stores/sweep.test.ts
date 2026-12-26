import { beforeEach, describe, expect, it } from "vitest";
import { createPinia, setActivePinia } from "pinia";
import type { ScanItem } from "@sweep/contracts";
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

describe("sweep store", () => {
  beforeEach(() => {
    setActivePinia(createPinia());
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
});
