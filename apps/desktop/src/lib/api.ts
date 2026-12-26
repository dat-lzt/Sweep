import { invoke } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import { open, save } from "@tauri-apps/plugin-dialog";
import {
  EVENTS,
  defaultSettings,
  type CleanDonePayload,
  type CleanHistoryEntry,
  type CleanProgressPayload,
  type CleanStartRequest,
  type CleanStartResponse,
  type ScanDonePayload,
  type ScanItemBatchPayload,
  type ScanProgressPayload,
  type ScanReport,
  type ScanStartRequest,
  type ScanStartResponse,
  type SettingsV1,
  type SystemInfo,
} from "@sweep/contracts";

export function inTauri(): boolean {
  return typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;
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
