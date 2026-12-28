import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { createPinia, setActivePinia } from "pinia";
import {
  defaultSettings,
  normalizeSettings,
  type DoctorReport,
  type OptimizeRunResult,
  type OptimizeTask,
  type ProcessEntry,
  type SettingsV1,
  type StatusSnapshot,
  type TrayConfig,
} from "@sweep/contracts";

const apiMock = vi.hoisted(() => {
  let statusTickHandler: ((p: StatusSnapshot) => void) | null = null;
  const unlistenSpy = vi.fn();

  return {
    inTauri: vi.fn(() => true),
    optimizeListTasks: vi.fn(async (): Promise<OptimizeTask[]> => []),
    optimizeRun: vi.fn(async (_taskIds: string[]): Promise<OptimizeRunResult> => ({
      timestampMs: 1_700_000_000_000,
      executedCount: 0,
      skippedCount: 0,
      failedCount: 0,
      results: [],
    })),
    statusSnapshot: vi.fn(async (): Promise<StatusSnapshot> => ({
      timestampMs: 1_700_000_000_000,
      uptimeSecs: 3600,
      chipName: "Apple M3",
      health: { score: 92, grade: "excellent", reasonKeys: ["status.reasonHealthy"] },
      cpu: {
        usagePercent: 18,
        coreUsages: [10, 26],
        pCoreCount: 4,
        loadAvg1m: 1.1,
        loadAvg5m: 1.0,
        loadAvg15m: 0.9,
        tempC: 45,
        brand: "Apple M3",
      },
      gpu: { usagePercent: 12, name: "M3 GPU", tempC: 42 },
      memory: {
        usedBytes: 8_000_000_000,
        totalBytes: 16_000_000_000,
        swapUsedBytes: 0,
        swapTotalBytes: 2_000_000_000,
        pressure: "normal",
      },
      battery: null,
      disks: [],
      network: {
        interfaceName: "en0",
        isWifi: true,
        rxBytesPerSec: 1024,
        txBytesPerSec: 512,
      },
      fans: null,
      processCount: 120,
    })),
    statusListProcesses: vi.fn(async (): Promise<ProcessEntry[]> => []),
    statusListStaleDevProcesses: vi.fn(async (): Promise<ProcessEntry[]> => []),
    statusKillProcess: vi.fn(async () => {}),
    doctorGenerateReport: vi.fn(async (): Promise<DoctorReport> => ({
      generatedAtMs: 1_700_000_000_000,
      os: "macos",
      arch: "aarch64",
      osVersion: "15.2",
      uptimeSecs: 3600,
      health: { score: 92, grade: "excellent", reasonKeys: ["status.reasonHealthy"] },
      fdaStatus: "granted",
      sipStatus: "enabled",
      checks: [{ key: "status.cpuTitle", status: "ok", value: "18%" }],
      recentLogs: ["ok"],
      markdown: "# Sweep Doctor Report\n",
    })),
    pickTextSavePath: vi.fn(async (): Promise<string | null> => "/tmp/sweep-doctor-report.md"),
    exportTextFile: vi.fn(async (_path: string, _content: string): Promise<void> => {}),
    resetSettings: vi.fn(async (): Promise<SettingsV1> => defaultSettings()),
    traySetConfig: vi.fn(async (config: TrayConfig): Promise<SettingsV1> =>
      normalizeSettings({
        ...defaultSettings(),
        ...config,
        trayHideDockIcon: config.trayEnabled ? config.trayHideDockIcon : false,
      }),
    ),
    onStatusTick: vi.fn(async (cb: (p: StatusSnapshot) => void) => {
      statusTickHandler = cb;
      return unlistenSpy;
    }),
    emitStatusTick: (payload: StatusSnapshot) => statusTickHandler?.(payload),
    unlistenSpy,
    resetHandlers: () => {
      statusTickHandler = null;
      unlistenSpy.mockClear();
    },
  };
});

vi.mock("../lib/api", () => apiMock);

import { useOptimizeStore } from "./optimize";
import { useStatusStore } from "./status";
import { useDoctorStore } from "./doctor";
import { useShellStore } from "./shell";
import { useSettingsStore } from "./settings";

function makeSnapshot(cpu: number, gpu: number | null, rx: number, tx: number): StatusSnapshot {
  return {
    timestampMs: 1_700_000_000_000,
    uptimeSecs: 3600,
    chipName: "Apple M3",
    health: { score: 90, grade: "excellent", reasonKeys: ["status.reasonHealthy"] },
    cpu: {
      usagePercent: cpu,
      coreUsages: [cpu],
      pCoreCount: 4,
      loadAvg1m: 1.0,
      loadAvg5m: 1.0,
      loadAvg15m: 1.0,
      tempC: null,
      brand: "Apple M3",
    },
    gpu: gpu === null ? null : { usagePercent: gpu, name: "M3 GPU", tempC: null },
    memory: {
      usedBytes: 8_000,
      totalBytes: 16_000,
      swapUsedBytes: 0,
      swapTotalBytes: 0,
      pressure: "normal",
    },
    battery: null,
    disks: [],
    network: {
      interfaceName: "en0",
      isWifi: true,
      rxBytesPerSec: rx,
      txBytesPerSec: tx,
    },
    fans: null,
    processCount: 42,
  };
}

function makeTask(id: string, overrides: Partial<OptimizeTask> = {}): OptimizeTask {
  return {
    id,
    titleKey: `optimize.${id}`,
    descKey: `optimize.${id}Desc`,
    category: "system",
    requiresPrivilege: false,
    skipReasonKey: null,
    selected: true,
    ...overrides,
  };
}

function makeProc(pid: number, overrides: Partial<ProcessEntry> = {}): ProcessEntry {
  return {
    pid,
    name: `proc-${pid}`,
    exePath: `/usr/bin/proc-${pid}`,
    memoryBytes: 1024 * pid,
    cpuPercent: 1.5,
    energyImpact: 2,
    protected: false,
    isStaleDev: false,
    origin: null,
    ...overrides,
  };
}

describe("normalizeSettings legacy Phase 2 tray defaults", () => {
  it("defaults all 4 tray/traffic flags to false when missing or stringified", () => {
    const missing = normalizeSettings({
      schemaVersion: 1,
      lastMode: "quick",
    } as Partial<SettingsV1>);
    expect(missing.trayEnabled).toBe(false);
    expect(missing.trayShowMetrics).toBe(false);
    expect(missing.trayHideDockIcon).toBe(false);
    expect(missing.trafficTrackingEnabled).toBe(false);

    const stringified = normalizeSettings({
      schemaVersion: 1,
      trayEnabled: "false" as unknown as boolean,
      trayShowMetrics: "true" as unknown as boolean,
      trayHideDockIcon: "false" as unknown as boolean,
      trafficTrackingEnabled: "true" as unknown as boolean,
    });
    expect(stringified.trayEnabled).toBe(false);
    expect(stringified.trayShowMetrics).toBe(false);
    expect(stringified.trayHideDockIcon).toBe(false);
    expect(stringified.trafficTrackingEnabled).toBe(false);
  });
});

describe("optimize store", () => {
  beforeEach(() => {
    setActivePinia(createPinia());
    vi.clearAllMocks();
    apiMock.resetHandlers();
  });

  it("blocks toggling privileged or skipped tasks and tracks selected/skipped counts accurately", async () => {
    const store = useOptimizeStore();
    apiMock.optimizeListTasks.mockResolvedValueOnce([
      makeTask("dock", { selected: true }),
      makeTask("font", { selected: false }),
      makeTask("spotlight", { requiresPrivilege: true, selected: true }),
      makeTask("dns", { skipReasonKey: "optimize.skipVpn", selected: true }),
    ]);

    await store.loadTasks();
    expect(store.selectedCount).toBe(1);
    expect(store.skippedCount).toBe(2);

    store.toggleTask("spotlight");
    store.toggleTask("dns");
    expect(store.tasks.find((task) => task.id === "spotlight")?.selected).toBe(false);
    expect(store.tasks.find((task) => task.id === "dns")?.selected).toBe(false);

    store.toggleTask("font");
    expect(store.selectedCount).toBe(2);

    apiMock.optimizeRun.mockResolvedValueOnce({
      timestampMs: 1_700_000_000_500,
      executedCount: 2,
      skippedCount: 0,
      failedCount: 0,
      results: [
        { id: "dock", status: "executed" },
        { id: "font", status: "executed" },
      ],
    });
    await store.runSelected();
    expect(apiMock.optimizeRun).toHaveBeenCalledWith(["dock", "font"]);
    expect(store.lastResult?.executedCount).toBe(2);

    store.resetResult();
    expect(store.lastResult).toBeNull();
  });
});

describe("status store", () => {
  beforeEach(() => {
    setActivePinia(createPinia());
    vi.useFakeTimers();
    vi.clearAllMocks();
    apiMock.resetHandlers();
  });

  afterEach(() => {
    useStatusStore().stopPolling();
    vi.useRealTimers();
  });

  it("caps cpu/gpu/rx/tx ring buffers at 30 entries and omits null GPU samples", async () => {
    const store = useStatusStore();
    for (let i = 1; i <= 35; i += 1) {
      apiMock.statusSnapshot.mockResolvedValueOnce(makeSnapshot(i, i % 2 === 0 ? i : null, i * 10, i * 5));
      await store.refreshSnapshot();
    }

    expect(store.cpuHistory).toHaveLength(30);
    expect(store.cpuHistory[0]).toBe(6);
    expect(store.cpuHistory[29]).toBe(35);
    expect(store.rxHistory).toHaveLength(30);
    expect(store.rxHistory[0]).toBe(60);
    expect(store.txHistory).toHaveLength(30);
    expect(store.txHistory[29]).toBe(175);
    expect(store.gpuHistory).toHaveLength(17);
    expect(store.gpuHistory[0]).toBe(2);
    expect(store.gpuHistory[16]).toBe(34);

    for (let i = 36; i <= 70; i += 1) {
      apiMock.statusSnapshot.mockResolvedValueOnce(makeSnapshot(i, i, i * 10, i * 5));
      await store.refreshSnapshot();
    }

    expect(store.gpuHistory).toHaveLength(30);
    expect(store.gpuHistory[0]).toBe(41);
    expect(store.gpuHistory[29]).toBe(70);
  });

  it("guards confirmKill against duplicate clicks and coalesces dirty process refreshes", async () => {
    const store = useStatusStore();
    let resolveKill!: () => void;
    apiMock.statusKillProcess.mockImplementationOnce(
      () =>
        new Promise<void>((resolve) => {
          resolveKill = resolve;
        }),
    );

    const proc = makeProc(500, { name: "vite" });
    store.processes = [proc];
    store.requestKill(proc, false);
    const firstKill = store.confirmKill();
    const secondKill = store.confirmKill();
    expect(store.killing).toBe(true);
    expect(apiMock.statusKillProcess).toHaveBeenCalledTimes(1);
    resolveKill();
    await Promise.all([firstKill, secondKill]);
    expect(store.killing).toBe(false);

    vi.clearAllMocks();
    let resolveFirstFetch!: (rows: ProcessEntry[]) => void;
    apiMock.statusListProcesses
      .mockImplementationOnce(
        () =>
          new Promise<ProcessEntry[]>((resolve) => {
            resolveFirstFetch = resolve;
          }),
      )
      .mockResolvedValueOnce([makeProc(10, { name: "sorted" })]);

    const fetch1 = store.refreshProcesses();
    store.setSort("name");
    resolveFirstFetch([makeProc(1, { name: "stale" })]);
    await fetch1;

    expect(apiMock.statusListProcesses).toHaveBeenCalledTimes(2);
    expect(apiMock.statusListProcesses).toHaveBeenLastCalledWith("name", true, "");
    expect(store.processes.map((p) => p.name)).toEqual(["sorted"]);
  });

  it("toggles sort direction, guards protected kills, and loads stale dev processes", async () => {
    const store = useStatusStore();
    expect(store.sortKey).toBe("memory");
    expect(store.sortAsc).toBe(false);

    store.setSort("memory");
    expect(store.sortAsc).toBe(true);
    expect(apiMock.statusListProcesses).toHaveBeenCalledWith("memory", true, "");

    store.setSort("name");
    expect(store.sortKey).toBe("name");
    expect(store.sortAsc).toBe(true);

    const protectedProc = makeProc(1, { name: "launchd", protected: true });
    store.requestKill(protectedProc, true);
    expect(store.killModal.open).toBe(false);

    const userProc = makeProc(999, { name: "node" });
    store.processes = [userProc];
    store.requestKill(userProc, false);
    expect(store.killModal).toEqual({ open: true, process: userProc, force: false });

    store.cancelKill();
    expect(store.killModal.open).toBe(false);

    store.requestKill(userProc, true);
    await store.confirmKill();
    expect(apiMock.statusKillProcess).toHaveBeenCalledWith(999, true);
    expect(store.killModal.open).toBe(false);

    const stale = makeProc(777, { isStaleDev: true });
    apiMock.statusListStaleDevProcesses.mockResolvedValueOnce([stale]);
    await store.openStaleDev();
    expect(store.staleModalOpen).toBe(true);
    expect(store.staleDevProcesses).toEqual([stale]);
    store.closeStaleDev();
    expect(store.staleModalOpen).toBe(false);
  });

  it("polls every 2000ms while active and stops cleanly on stopPolling", async () => {
    const store = useStatusStore();
    store.startPolling();
    expect(store.refreshTimer).not.toBeNull();
    expect(apiMock.statusSnapshot).toHaveBeenCalledTimes(1);
    expect(apiMock.statusListProcesses).toHaveBeenCalledTimes(1);

    await vi.advanceTimersByTimeAsync(2000);
    expect(apiMock.statusSnapshot).toHaveBeenCalledTimes(2);
    expect(apiMock.statusListProcesses).toHaveBeenCalledTimes(2);

    store.startPolling();
    expect(apiMock.statusSnapshot).toHaveBeenCalledTimes(2);

    store.stopPolling();
    expect(store.refreshTimer).toBeNull();
    await vi.advanceTimersByTimeAsync(6000);
    expect(apiMock.statusSnapshot).toHaveBeenCalledTimes(2);
    expect(apiMock.unlistenSpy).toHaveBeenCalledTimes(1);
  });
});

describe("doctor store", () => {
  const writeTextSpy = vi.fn(async (_text: string) => {});

  beforeEach(() => {
    setActivePinia(createPinia());
    vi.clearAllMocks();
    apiMock.resetHandlers();
    writeTextSpy.mockClear();
    vi.stubGlobal("navigator", {
      clipboard: { writeText: writeTextSpy },
    });
  });

  afterEach(() => {
    vi.unstubAllGlobals();
  });

  it("generates report, copies markdown, exports via native save dialog, and closes cleanly", async () => {
    const store = useDoctorStore();
    const report = await store.generate();
    expect(store.open).toBe(true);
    expect(store.loading).toBe(false);
    expect(report?.markdown).toContain("Sweep Doctor Report");
    expect(store.report?.osVersion).toBe("15.2");

    const copied = await store.copyMarkdown();
    expect(copied).toBe(true);
    expect(writeTextSpy).toHaveBeenCalledWith("# Sweep Doctor Report\n");

    apiMock.pickTextSavePath.mockResolvedValueOnce(null);
    expect(await store.exportMarkdown()).toBe(false);
    expect(apiMock.exportTextFile).not.toHaveBeenCalled();

    apiMock.pickTextSavePath.mockResolvedValueOnce("/tmp/doctor.md");
    expect(await store.exportMarkdown()).toBe(true);
    expect(apiMock.pickTextSavePath).toHaveBeenLastCalledWith(
      "sweep-doctor-report.md",
      "Markdown",
      ["md"],
    );
    expect(apiMock.exportTextFile).toHaveBeenCalledWith(
      "/tmp/doctor.md",
      "# Sweep Doctor Report\n",
    );

    apiMock.inTauri.mockReturnValueOnce(false);
    expect(await store.exportMarkdown()).toBe(false);

    store.close();
    expect(store.open).toBe(false);
  });

  it("exposes capability readiness flags on shell store", () => {
    const shell = useShellStore();
    shell.capabilities = {
      permissions: { fullDiskAccess: "granted" },
      capabilities: [
        {
          id: "optimizeBasic",
          supported: true,
          requiresPrivilege: false,
          requiresNetwork: false,
          helperInstalled: false,
        },
        {
          id: "trayMonitor",
          supported: true,
          requiresPrivilege: false,
          requiresNetwork: false,
          helperInstalled: false,
        },
      ],
    };
    expect(shell.optimizeBasicSupported).toBe(true);
    expect(shell.trayMonitorSupported).toBe(true);
  });
});

describe("settings store tray sync", () => {
  beforeEach(() => {
    setActivePinia(createPinia());
    vi.clearAllMocks();
  });

  it("applies tray config through traySetConfig and syncs tray off on reset when active", async () => {
    const store = useSettingsStore();
    await store.applyTrayConfig({
      trayEnabled: true,
      trayShowMetrics: true,
      trayHideDockIcon: true,
      trafficTrackingEnabled: true,
    });
    expect(apiMock.traySetConfig).toHaveBeenCalledWith({
      trayEnabled: true,
      trayShowMetrics: true,
      trayHideDockIcon: true,
      trafficTrackingEnabled: true,
    });
    expect(store.settings.trayEnabled).toBe(true);
    expect(store.settings.trayHideDockIcon).toBe(true);
    expect(store.settings.trafficTrackingEnabled).toBe(true);

    apiMock.traySetConfig.mockClear();
    await store.reset();
    expect(apiMock.resetSettings).toHaveBeenCalledTimes(1);
    expect(apiMock.traySetConfig).toHaveBeenCalledWith({
      trayEnabled: false,
      trayShowMetrics: false,
      trayHideDockIcon: false,
      trafficTrackingEnabled: false,
    });
    expect(store.settings.trayEnabled).toBe(false);
    expect(store.settings.trafficTrackingEnabled).toBe(false);
  });
});
