import { beforeEach, describe, expect, it, vi } from "vitest";
import { createPinia, setActivePinia } from "pinia";
import * as api from "../lib/api";
import { useAppsStore } from "./apps";
import { useUtilitiesStore } from "./utilities";

vi.mock("../lib/api", async () => {
  const actual = await vi.importActual<typeof import("../lib/api")>("../lib/api");
  return {
    ...actual,
    utilitiesSetKeepAwake: vi.fn(),
    utilitiesListVolumes: vi.fn(),
    utilitiesEjectVolume: vi.fn(),
    utilitiesPrivacyStatus: vi.fn(),
    appsResiduals: vi.fn(async () => []),
    appsUninstall: vi.fn(async (req) => ({
      appId: req.appId,
      mode: req.mode,
      appRemoved: true,
      reclaimedBytes: 100,
      removedCount: 1,
      skippedCount: 0,
      failedCount: 0,
      items: [],
    })),
  };
});

describe("utilities store & batch uninstall", () => {
  beforeEach(() => {
    setActivePinia(createPinia());
    vi.clearAllMocks();
  });

  it("toggles keep awake, ejects volumes, and tracks clean screen", async () => {
    const store = useUtilitiesStore();
    vi.mocked(api.utilitiesSetKeepAwake).mockResolvedValueOnce({
      active: true,
      mode: "h1",
      expiresAtMs: Date.now() + 3600_000,
      supported: true,
    });
    await store.setKeepAwake("h1");
    expect(store.keepAwake.active).toBe(true);
    expect(store.keepAwake.mode).toBe("h1");

    vi.mocked(api.utilitiesListVolumes).mockResolvedValueOnce([
      {
        id: "mac:disk4",
        name: "Backup SSD",
        deviceId: "disk4",
        mountPoint: "/Volumes/Backup SSD",
        totalBytes: 1000,
        ejectable: true,
      },
    ]);
    await store.loadVolumes();
    expect(store.volumes).toHaveLength(1);

    vi.mocked(api.utilitiesEjectVolume).mockResolvedValueOnce(undefined);
    expect(await store.ejectVolume("disk4")).toBe(true);
    expect(store.volumes).toHaveLength(0);

    store.startCleanScreen();
    expect(store.cleanScreenActive).toBe(true);
    store.stopCleanScreen();
    expect(store.cleanScreenActive).toBe(false);
  });

  it("batch uninstall skips protected apps and uninstalls selected items", async () => {
    const apps = useAppsStore();
    apps.entries = [
      {
        id: "a1",
        name: "App One",
        source: "user",
        arch: "arm64",
        installPath: "/Applications/AppOne.app",
        sizeBytes: 100,
        isLowerBound: false,
        isCli: false,
        relatedStartupIds: [],
        residuals: [
          {
            id: "r1",
            appId: "a1",
            name: "exact-cache",
            path: "/tmp/exact",
            category: "cache",
            sizeBytes: 10,
            confidence: "exact",
            selected: true,
            isPreference: false,
          },
          {
            id: "r2",
            appId: "a1",
            name: "fuzzy-data",
            path: "/tmp/fuzzy",
            category: "support",
            sizeBytes: 20,
            confidence: "fuzzy",
            selected: false,
            isPreference: false,
          },
        ],
      },
      {
        id: "protected",
        name: "Finder",
        source: "system",
        arch: "arm64",
        installPath: "/System/Library/CoreServices/Finder.app",
        sizeBytes: 50,
        isLowerBound: false,
        isCli: false,
        protectedReasonKey: "apps.protectedSystem",
        relatedStartupIds: [],
        residuals: [],
      },
    ];

    apps.toggleBatchSelect("protected");
    expect(apps.batchSelectedCount).toBe(0);

    apps.toggleBatchSelect("a1");
    expect(apps.batchSelectedCount).toBe(1);

    await apps.openBatchUninstall();
    expect(apps.batchModalOpen).toBe(true);
    expect(apps.batchItems[0].residuals.filter((r) => r.selected).map((r) => r.id)).toEqual(["r1"]);

    await apps.confirmBatchUninstall();
    expect(api.appsUninstall).toHaveBeenCalledWith({
      appId: "a1",
      mode: "full",
      keepPreferences: false,
      residualIds: ["r1"],
    });
    expect(apps.entries.map((e) => e.id)).toEqual(["protected"]);
    expect(apps.batchSelectedCount).toBe(0);
  });
});
