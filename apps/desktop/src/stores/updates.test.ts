import { beforeEach, describe, expect, it, vi } from "vitest";
import { createPinia, setActivePinia } from "pinia";
import { defaultSettings, normalizeSettings } from "@sweep/contracts";
import * as api from "../lib/api";
import { useSettingsStore } from "./settings";
import { useUpdatesStore } from "./updates";

vi.mock("../lib/api", async () => {
  const actual = await vi.importActual<typeof import("../lib/api")>("../lib/api");
  return {
    ...actual,
    updatesCheck: vi.fn(),
    updatesRun: vi.fn(),
    updatesCancel: vi.fn(),
    updatesIgnore: vi.fn(),
    updatesUnignore: vi.fn(),
    saveSettings: vi.fn(async (s) => s),
    onUpdatesProgress: vi.fn(async () => () => {}),
    onUpdatesDone: vi.fn(async () => () => {}),
  };
});

describe("updates store & settings normalization", () => {
  beforeEach(() => {
    setActivePinia(createPinia());
    vi.clearAllMocks();
  });

  it("normalizes update settings conservatively and dedupes ignored rules", () => {
    const norm = normalizeSettings({
      updatesNetworkEnabled: "yes" as unknown as boolean,
      selfUpdateCheckEnabled: 1 as unknown as boolean,
      ignoredUpdates: [
        { id: " homebrew:jq ", version: " 1.7.1 " },
        { id: "homebrew:jq", version: "1.7.1" },
        { id: "   ", version: null },
        { id: "mas:497799835", version: "   " },
      ],
    });
    expect(norm.updatesNetworkEnabled).toBe(false);
    expect(norm.selfUpdateCheckEnabled).toBe(false);
    expect(norm.ignoredUpdates).toEqual([
      { id: "homebrew:jq", version: "1.7.1" },
      { id: "mas:497799835" },
    ]);
  });

  it("stays offline by default and allows one-time check without saving settings", async () => {
    const updates = useUpdatesStore();
    expect(updates.isAuthorized).toBe(false);

    await updates.checkUpdates();
    expect(api.updatesCheck).not.toHaveBeenCalled();

    vi.mocked(api.updatesCheck).mockResolvedValueOnce({
      generationId: 7,
      checkedAtMs: 123,
      entries: [
        {
          id: "homebrew:jq",
          packageId: "jq",
          name: "jq",
          source: "homebrew",
          currentVersion: "1.7.0",
          latestVersion: "1.7.1",
          canAutoUpdate: true,
          status: "available",
        },
        {
          id: "sparkle:foo",
          packageId: "com.example.foo",
          name: "Foo",
          source: "sparkle",
          currentVersion: "1.0.0",
          latestVersion: "",
          canAutoUpdate: false,
          status: "manualOnly",
        },
        {
          id: "aiCli:codex",
          packageId: "codex",
          name: "codex",
          source: "aiCli",
          currentVersion: "0.1.0",
          latestVersion: "0.2.0",
          canAutoUpdate: true,
          status: "ignored",
        },
      ],
      sourceErrors: [],
      selfUpdate: {
        enabled: false,
        checked: false,
        currentVersion: "0.1.0",
        hasUpdate: false,
        reasonKey: "updates.selfUpdateNotConfigured",
      },
    });

    await updates.checkOnce();
    expect(api.updatesCheck).toHaveBeenCalledWith(true);
    expect(api.saveSettings).not.toHaveBeenCalled();
    expect(updates.isAuthorized).toBe(true);
    expect(updates.filteredEntries.map((e) => e.id)).toEqual([
      "homebrew:jq",
      "sparkle:foo",
    ]);

    updates.showIgnored = true;
    expect(updates.filteredEntries.length).toBe(3);

    updates.sourceFilter = "manual";
    expect(updates.filteredEntries.map((e) => e.id)).toEqual(["sparkle:foo"]);

    updates.sourceFilter = "homebrew";
    expect(updates.filteredEntries.map((e) => e.id)).toEqual(["homebrew:jq"]);
  });

  it("tracks progress events by generationId and persists ignore/unignore", async () => {
    const settings = useSettingsStore();
    const updates = useUpdatesStore();
    settings.settings = { ...defaultSettings(), updatesNetworkEnabled: true };
    updates.checkGenerationId = 3;
    updates.entries = [
      {
        id: "homebrew:jq",
        packageId: "jq",
        name: "jq",
        source: "homebrew",
        currentVersion: "1.7.0",
        latestVersion: "1.7.1",
        canAutoUpdate: true,
        status: "available",
      },
    ];

    vi.mocked(api.updatesRun).mockResolvedValueOnce({ generationId: 1 });
    await updates.runAll();
    expect(updates.running).toBe(true);

    // Ignore stale generation events
    updates.handleProgress({
      generationId: 999,
      itemId: "homebrew:jq",
      status: "failed",
      completed: 1,
      total: 1,
    });
    expect(updates.entries[0].status).toBe("queued");

    updates.handleProgress({
      generationId: 1,
      itemId: "homebrew:jq",
      status: "updating",
      completed: 0,
      total: 1,
    });
    expect(updates.activeConcurrency).toBe(1);
    expect(updates.entries[0].status).toBe("updating");

    updates.handleProgress({
      generationId: 1,
      itemId: "homebrew:jq",
      status: "updated",
      completed: 1,
      total: 1,
    });
    updates.handleDone({
      generationId: 1,
      cancelled: false,
      updatedCount: 1,
      waitingCount: 0,
      failedCount: 0,
      skippedCount: 0,
    });
    expect(updates.running).toBe(false);
    expect(updates.activeConcurrency).toBe(0);
    expect(updates.entries[0].status).toBe("updated");

    vi.mocked(api.updatesIgnore).mockResolvedValueOnce({
      ...settings.settings,
      ignoredUpdates: [{ id: "homebrew:jq", version: "1.7.1" }],
    });
    await updates.ignoreItem("homebrew:jq", "1.7.1");
    expect(updates.entries[0].status).toBe("ignored");
    expect(settings.settings.ignoredUpdates).toHaveLength(1);

    vi.mocked(api.updatesUnignore).mockResolvedValueOnce({
      ...settings.settings,
      ignoredUpdates: [],
    });
    await updates.unignoreItem("homebrew:jq");
    expect(updates.entries[0].status).toBe("available");
  });
});
