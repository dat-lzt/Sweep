import { convertFileSrc, invoke } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import { open, save } from "@tauri-apps/plugin-dialog";
import {
  EVENTS,
  defaultSettings,
  normalizeSettings,
  type AppResidual,
  type CapabilityReport,
  type CleanDonePayload,
  type CleanHistoryEntry,
  type CleanProgressPayload,
  type CleanStartRequest,
  type CleanStartResponse,
  type DiskMapDonePayload,
  type DiskMapProgressPayload,
  type DiskMapScanRequest,
  type DiskMapScanStartResponse,
  type DiskNode,
  type DoctorReport,
  type InstalledAppEntry,
  type OptimizeRunResult,
  type OptimizeTask,
  type PrivacyPane,
  type ProcessEntry,
  type ProcessSortKey,
  type ScanDonePayload,
  type ScanItemBatchPayload,
  type ScanProgressPayload,
  type ScanReport,
  type ScanStartRequest,
  type ScanStartResponse,
  type SettingsV1,
  type StartupEntry,
  type StatusSnapshot,
  type SystemInfo,
  type ExternalVolume,
  type KeepAwakeMode,
  type KeepAwakeStatus,
  type PrivacyStatus,
  type TrayConfig,
  type UninstallRequest,
  type UninstallResult,
  type UpdateCheckResult,
  type UpdateRunDonePayload,
  type UpdateRunProgressPayload,
  type UpdateRunRequest,
  type UpdateRunResponse,
} from "@sweep/contracts";

export function inTauri(): boolean {
  return typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;
}

export function fileAssetUrl(path: string): string {
  if (!path || !inTauri()) return "";
  return convertFileSrc(path);
}

/** Strip Vue reactive proxies before passing payloads over Tauri IPC (WKWebView safety). */
function plain<T>(value: T): T {
  return JSON.parse(JSON.stringify(value)) as T;
}

export async function scanStart(request: ScanStartRequest): Promise<ScanStartResponse> {
  return invoke<ScanStartResponse>("scan_start", { request: plain(request) });
}

export async function scanCancel(generationId: number): Promise<void> {
  await invoke("scan_cancel", { generationId });
}

export async function cleanStart(request: CleanStartRequest): Promise<CleanStartResponse> {
  return invoke<CleanStartResponse>("clean_start", { request: plain(request) });
}

export async function cleanCancel(generationId: number): Promise<void> {
  await invoke("clean_cancel", { generationId });
}

export async function loadSettings(): Promise<SettingsV1> {
  if (!inTauri()) return defaultSettings();
  return invoke<SettingsV1>("load_settings");
}

export async function saveSettings(settings: SettingsV1): Promise<SettingsV1> {
  if (!inTauri()) return plain(settings);
  return invoke<SettingsV1>("save_settings", { settings: plain(settings) });
}

export async function resetSettings(): Promise<SettingsV1> {
  if (!inTauri()) return defaultSettings();
  return invoke<SettingsV1>("reset_settings");
}

export async function loadHistory(): Promise<CleanHistoryEntry[]> {
  if (!inTauri()) return [];
  return invoke<CleanHistoryEntry[]>("load_history");
}

export async function clearHistory(): Promise<void> {
  if (!inTauri()) return;
  await invoke("clear_history");
}

export async function addWhitelist(path: string): Promise<SettingsV1> {
  return invoke<SettingsV1>("add_whitelist", { path });
}

export async function removeWhitelist(path: string): Promise<SettingsV1> {
  return invoke<SettingsV1>("remove_whitelist", { path });
}

export async function revealPath(path: string): Promise<void> {
  await invoke("reveal_path", { path });
}

export async function openTrash(): Promise<void> {
  await invoke("open_trash");
}

export async function exportReport(path: string, report: ScanReport): Promise<void> {
  await invoke("export_report", { path, report: plain(report) });
}

export async function exportMarkdownReport(path: string, report: ScanReport): Promise<void> {
  await invoke("export_markdown_report", { path, report: plain(report) });
}

export async function exportTextFile(path: string, content: string): Promise<void> {
  if (!inTauri()) return;
  await invoke("export_text_file", { path, content });
}

export async function systemInfo(): Promise<SystemInfo> {
  if (!inTauri()) {
    return {
      version: "0.1.0",
      os: "browser",
      arch: "wasm",
      homeDir: "~",
      defaultScanRoots: [],
      defaultDevRoots: [],
      protectedSummary: [],
    };
  }
  return invoke<SystemInfo>("system_info");
}

export async function pickDirectory(): Promise<string | null> {
  if (!inTauri()) return null;
  const selected = await open({ directory: true, multiple: false });
  if (!selected || Array.isArray(selected)) return null;
  return selected;
}

export async function pickReportSavePath(): Promise<string | null> {
  if (!inTauri()) return null;
  const selected = await save({
    defaultPath: `sweep-report-${Date.now()}.json`,
    filters: [{ name: "JSON", extensions: ["json"] }],
  });
  return selected ?? null;
}

export async function pickMarkdownReportSavePath(): Promise<string | null> {
  if (!inTauri()) return null;
  const selected = await save({
    defaultPath: `sweep-report-${Date.now()}.md`,
    filters: [{ name: "Markdown", extensions: ["md"] }],
  });
  return selected ?? null;
}

export async function pickTextSavePath(
  defaultName: string,
  filterName: string,
  extensions: string[],
): Promise<string | null> {
  if (!inTauri()) return null;
  const selected = await save({
    defaultPath: defaultName,
    filters: [{ name: filterName, extensions: plain(extensions) }],
  });
  return selected ?? null;
}

export async function getCapabilities(): Promise<CapabilityReport> {
  if (!inTauri()) {
    return {
      permissions: { fullDiskAccess: "notApplicable" },
      capabilities: [],
    };
  }
  return invoke<CapabilityReport>("get_capabilities");
}

export async function openSystemSettings(pane: PrivacyPane): Promise<void> {
  if (!inTauri()) return;
  await invoke("open_system_settings", { pane });
}

export async function appsList(includeCli = false): Promise<InstalledAppEntry[]> {
  if (!inTauri()) return [];
  return invoke<InstalledAppEntry[]>("apps_list", { includeCli });
}

export async function appsInspectDrop(paths: string[]): Promise<InstalledAppEntry[]> {
  if (!inTauri()) return [];
  return invoke<InstalledAppEntry[]>("apps_inspect_drop", { paths: plain(paths) });
}

export async function appsResiduals(appId: string): Promise<AppResidual[]> {
  if (!inTauri()) return [];
  return invoke<AppResidual[]>("apps_residuals", { appId });
}

export async function appsUninstall(request: UninstallRequest): Promise<UninstallResult> {
  if (!inTauri()) {
    return {
      appId: request.appId,
      mode: request.mode,
      appRemoved: false,
      reclaimedBytes: 0,
      removedCount: 0,
      skippedCount: 0,
      failedCount: 0,
      items: [],
    };
  }
  return invoke<UninstallResult>("apps_uninstall", { request: plain(request) });
}

export async function startupList(): Promise<StartupEntry[]> {
  if (!inTauri()) return [];
  return invoke<StartupEntry[]>("startup_list");
}

export async function startupSetEnabled(id: string, enabled: boolean): Promise<StartupEntry> {
  if (!inTauri()) {
    throw {
      code: "IO_ERROR",
      detail: `startupSetEnabled(${id}, ${String(enabled)}) unavailable in browser preview`,
      retryable: false,
    };
  }
  return invoke<StartupEntry>("startup_set_enabled", { id, enabled });
}

export async function startupRemoveOrphan(id: string): Promise<void> {
  if (!inTauri()) return;
  await invoke("startup_remove_orphan", { id });
}

export async function diskmapScanStart(
  request: DiskMapScanRequest,
): Promise<DiskMapScanStartResponse> {
  if (!inTauri()) return { generationId: request.generationId };
  return invoke<DiskMapScanStartResponse>("diskmap_scan_start", { request: plain(request) });
}

export async function diskmapScanCancel(generationId: number): Promise<void> {
  if (!inTauri()) return;
  await invoke("diskmap_scan_cancel", { generationId });
}

export async function diskmapTrashItems(
  scanGenerationId: number,
  nodeIds: string[],
): Promise<CleanDonePayload> {
  if (!inTauri()) {
    return {
      generationId: scanGenerationId,
      cancelled: false,
      reclaimedBytes: 0,
      cleanedCount: 0,
      skippedCount: 0,
      failedCount: 0,
      historyId: "",
    };
  }
  return invoke<CleanDonePayload>("diskmap_trash_items", {
    scanGenerationId,
    nodeIds: plain(nodeIds),
  });
}

export async function diskmapLargestFiles(
  scanGenerationId: number,
  limit?: number,
): Promise<DiskNode[]> {
  if (!inTauri()) return [];
  return invoke<DiskNode[]>("diskmap_largest_files", {
    scanGenerationId,
    ...(limit !== undefined ? { limit } : {}),
  });
}

export async function optimizeListTasks(): Promise<OptimizeTask[]> {
  if (!inTauri()) return [];
  return invoke<OptimizeTask[]>("optimize_list_tasks");
}

export async function optimizeRun(taskIds: string[]): Promise<OptimizeRunResult> {
  if (!inTauri()) {
    return {
      timestampMs: Date.now(),
      executedCount: 0,
      skippedCount: 0,
      failedCount: 0,
      results: [],
    };
  }
  return invoke<OptimizeRunResult>("optimize_run", { taskIds: plain(taskIds) });
}

export async function statusSnapshot(): Promise<StatusSnapshot> {
  if (!inTauri()) {
    return {
      timestampMs: Date.now(),
      uptimeSecs: 0,
      chipName: "Browser",
      health: { score: 100, grade: "excellent", reasonKeys: [] },
      cpu: {
        usagePercent: 0,
        coreUsages: [],
        pCoreCount: null,
        loadAvg1m: 0,
        loadAvg5m: 0,
        loadAvg15m: 0,
        tempC: null,
        brand: "Browser",
      },
      gpu: null,
      memory: {
        usedBytes: 0,
        totalBytes: 0,
        swapUsedBytes: 0,
        swapTotalBytes: 0,
        pressure: "normal",
      },
      battery: null,
      disks: [],
      network: {
        interfaceName: "",
        isWifi: false,
        rxBytesPerSec: 0,
        txBytesPerSec: 0,
        tracked7dBytes: null,
        tracked30dBytes: null,
      },
      fans: null,
      processCount: 0,
    };
  }
  return invoke<StatusSnapshot>("status_snapshot");
}

export async function statusListProcesses(
  sort: ProcessSortKey,
  ascending: boolean,
  query: string,
): Promise<ProcessEntry[]> {
  if (!inTauri()) return [];
  return invoke<ProcessEntry[]>("status_list_processes", { sort, ascending, query });
}

export async function statusListStaleDevProcesses(): Promise<ProcessEntry[]> {
  if (!inTauri()) return [];
  return invoke<ProcessEntry[]>("status_list_stale_dev_processes");
}

export async function statusKillProcess(pid: number, force: boolean): Promise<void> {
  if (!inTauri()) {
    throw {
      code: "IO_ERROR",
      detail: `statusKillProcess(${pid}, ${String(force)}) unavailable in browser preview`,
      retryable: false,
    };
  }
  await invoke("status_kill_process", { pid, force });
}

export async function traySetConfig(config: TrayConfig): Promise<SettingsV1> {
  const payload = plain(config);
  if (!inTauri()) {
    return normalizeSettings({
      ...defaultSettings(),
      ...payload,
      trayHideDockIcon: payload.trayEnabled ? payload.trayHideDockIcon : false,
    });
  }
  return invoke<SettingsV1>("tray_set_config", { config: payload });
}

export async function doctorGenerateReport(): Promise<DoctorReport> {
  if (!inTauri()) {
    return {
      generatedAtMs: Date.now(),
      os: "browser",
      arch: "wasm",
      osVersion: "",
      uptimeSecs: 0,
      health: { score: 100, grade: "excellent", reasonKeys: [] },
      fdaStatus: "notApplicable",
      sipStatus: null,
      checks: [],
      recentLogs: [],
      markdown: "# Sweep Doctor Report\n\nUnavailable in browser preview.\n",
    };
  }
  return invoke<DoctorReport>("doctor_generate_report");
}

export function onScanProgress(cb: (p: ScanProgressPayload) => void): Promise<UnlistenFn> {
  return listen<ScanProgressPayload>(EVENTS.scanProgress, (e) => cb(e.payload));
}

export function onScanItemBatch(cb: (p: ScanItemBatchPayload) => void): Promise<UnlistenFn> {
  return listen<ScanItemBatchPayload>(EVENTS.scanItemBatch, (e) => cb(e.payload));
}

export function onScanDone(cb: (p: ScanDonePayload) => void): Promise<UnlistenFn> {
  return listen<ScanDonePayload>(EVENTS.scanDone, (e) => cb(e.payload));
}

export function onCleanProgress(cb: (p: CleanProgressPayload) => void): Promise<UnlistenFn> {
  return listen<CleanProgressPayload>(EVENTS.cleanProgress, (e) => cb(e.payload));
}

export function onCleanDone(cb: (p: CleanDonePayload) => void): Promise<UnlistenFn> {
  return listen<CleanDonePayload>(EVENTS.cleanDone, (e) => cb(e.payload));
}

export function onDiskMapProgress(cb: (p: DiskMapProgressPayload) => void): Promise<UnlistenFn> {
  return listen<DiskMapProgressPayload>(EVENTS.diskmapProgress, (e) => cb(e.payload));
}

export function onDiskMapDone(cb: (p: DiskMapDonePayload) => void): Promise<UnlistenFn> {
  return listen<DiskMapDonePayload>(EVENTS.diskmapDone, (e) => cb(e.payload));
}

export async function updatesCheck(oneTimeConsent = false): Promise<UpdateCheckResult> {
  if (!inTauri()) {
    return {
      generationId: 1,
      checkedAtMs: Date.now(),
      entries: [],
      sourceErrors: [],
      selfUpdate: {
        enabled: false,
        checked: false,
        currentVersion: "0.1.0",
        latestVersion: null,
        hasUpdate: false,
        reasonKey: "updates.selfUpdateNotConfigured",
      },
    };
  }
  return invoke<UpdateCheckResult>("updates_check", { oneTimeConsent });
}

export async function updatesRun(request: UpdateRunRequest): Promise<UpdateRunResponse> {
  if (!inTauri()) {
    return { generationId: request.generationId };
  }
  return invoke<UpdateRunResponse>("updates_run", { request: plain(request) });
}

export async function updatesCancel(generationId: number): Promise<void> {
  if (!inTauri()) return;
  await invoke("updates_cancel", { generationId });
}

export async function updatesIgnore(
  id: string,
  version?: string | null,
): Promise<SettingsV1> {
  if (!inTauri()) {
    const base = defaultSettings();
    base.ignoredUpdates = [{ id, ...(version ? { version } : {}) }];
    return base;
  }
  return invoke<SettingsV1>("updates_ignore", {
    id,
    version: version ?? null,
  });
}

export async function updatesUnignore(id: string): Promise<SettingsV1> {
  if (!inTauri()) return defaultSettings();
  return invoke<SettingsV1>("updates_unignore", { id });
}

export async function utilitiesGetKeepAwake(): Promise<KeepAwakeStatus> {
  if (!inTauri()) {
    return { active: false, mode: "off", supported: false, reasonKey: "utilities.keepAwakeUnsupported" };
  }
  return invoke<KeepAwakeStatus>("utilities_get_keep_awake");
}

export async function utilitiesSetKeepAwake(mode: KeepAwakeMode): Promise<KeepAwakeStatus> {
  if (!inTauri()) {
    return { active: false, mode: "off", supported: false, reasonKey: "utilities.keepAwakeUnsupported" };
  }
  return invoke<KeepAwakeStatus>("utilities_set_keep_awake", { mode });
}

export async function utilitiesListVolumes(): Promise<ExternalVolume[]> {
  if (!inTauri()) return [];
  return invoke<ExternalVolume[]>("utilities_list_volumes");
}

export async function utilitiesEjectVolume(deviceId: string): Promise<void> {
  if (!inTauri()) return;
  await invoke("utilities_eject_volume", { deviceId });
}

export async function utilitiesPrivacyStatus(): Promise<PrivacyStatus> {
  if (!inTauri()) {
    return {
      cameraActive: false,
      microphoneActive: false,
      supported: false,
      reasonKey: "utilities.privacyUnsupported",
    };
  }
  return invoke<PrivacyStatus>("utilities_privacy_status");
}

export async function utilitiesToggleTrayPopover(
  action?: "toggle" | "openMain" | "openCleanScreen" | "quit",
): Promise<void> {
  if (!inTauri()) return;
  await invoke("utilities_toggle_tray_popover", { action: action ?? "toggle" });
}

export function onStatusTick(cb: (payload: StatusSnapshot) => void): Promise<UnlistenFn> {
  return listen<StatusSnapshot>(EVENTS.statusTick, (e) => cb(e.payload));
}

export function onUpdatesProgress(
  cb: (payload: UpdateRunProgressPayload) => void,
): Promise<UnlistenFn> {
  return listen<UpdateRunProgressPayload>(EVENTS.updatesProgress, (e) => cb(e.payload));
}

export function onUpdatesDone(
  cb: (payload: UpdateRunDonePayload) => void,
): Promise<UnlistenFn> {
  return listen<UpdateRunDonePayload>(EVENTS.updatesDone, (e) => cb(e.payload));
}

export function onOpenCleanScreen(cb: () => void): Promise<UnlistenFn> {
  return listen(EVENTS.openCleanScreen, () => cb());
}
