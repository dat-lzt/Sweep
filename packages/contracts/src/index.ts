export const COMMANDS = [
  "scan_start",
  "scan_cancel",
  "clean_start",
  "clean_cancel",
  "load_settings",
  "save_settings",
  "reset_settings",
  "load_history",
  "clear_history",
  "add_whitelist",
  "remove_whitelist",
  "reveal_path",
  "open_trash",
  "export_report",
  "system_info",
] as const;

export type CommandName = (typeof COMMANDS)[number];

export const EVENTS = {
  scanProgress: "sweep://scan-progress",
  scanItemBatch: "sweep://scan-item-batch",
  scanDone: "sweep://scan-done",
  cleanProgress: "sweep://clean-progress",
  cleanDone: "sweep://clean-done",
} as const;

export type Mode = "quick" | "deep";

export const ALL_MODULES = [
  "junk",
  "trash",
  "dev",
  "uninstall",
  "large",
  "duplicates",
  "hygiene",
] as const;

export type ModuleId = (typeof ALL_MODULES)[number];

export type RiskLevel = "safe" | "caution" | "advanced";
export type DeleteStrategy = "trash" | "permanent";
export type MatchConfidence = "exact" | "fuzzy";
export type KeepStrategy = "oldest" | "newest" | "shallowest";
export type Appearance = "system" | "light" | "dark";
export type Language = "system" | "zh-CN" | "en";
export type CleanItemStatus = "cleaned" | "skipped" | "failed";

export type ErrorCode =
  | "INVALID_PATH"
  | "PROTECTED_PATH"
  | "WHITELISTED_PATH"
  | "SYMLINK_BLOCKED"
  | "NOT_FOUND"
  | "PERMISSION_DENIED"
  | "IN_USE"
  | "TRASH_FAILED"
  | "IO_ERROR"
  | "CANCELLED"
  | "DUPLICATE_KEEP_REQUIRED"
  | "SETTINGS_INVALID"
  | "EXPORT_FAILED";

export interface SweepError {
  code: ErrorCode;
  module?: ModuleId | null;
  detail?: string | null;
  retryable: boolean;
}

export interface SettingsV1 {
  schemaVersion: 1;
  lastMode: Mode;
  appearance: Appearance;
  language: Language;
  defaultDeleteStrategy: DeleteStrategy;
  defaultKeepStrategy: KeepStrategy;
  largeFileMinMb: number;
  oldFileMinDays: number;
  devRoots: string[];
  scanRoots: string[];
  customJunkDirs: string[];
  whitelist: string[];
  debugLog: boolean;
}

export interface ScanItem {
  id: string;
  module: ModuleId;
  category: string;
  name: string;
  path: string;
  sizeBytes: number;
  modifiedMs: number;
  risk: RiskLevel;
  selected: boolean;
  isDir: boolean;
  isSymlink: boolean;
  descriptionKey: string;
  appName?: string | null;
  bundleId?: string | null;
  confidence?: MatchConfidence | null;
  groupId?: string | null;
  isKeepCandidate?: boolean;
  projectRoot?: string | null;
  idleDays?: number | null;
}

export interface ModuleSummary {
  module: ModuleId;
  itemCount: number;
  totalBytes: number;
  selectedCount: number;
  selectedBytes: number;
  error?: SweepError | null;
}

export interface ScanStartRequest {
  generationId: number;
  mode: Mode;
  modules: ModuleId[];
  roots?: string[];
}

export interface ScanStartResponse {
  generationId: number;
}

export interface ScanProgressPayload {
  generationId: number;
  module: ModuleId;
  phase: string;
  scannedPaths: number;
  foundItems: number;
  totalBytes: number;
  currentPath: string;
}

export interface ScanItemBatchPayload {
  generationId: number;
  module: ModuleId;
  items: ScanItem[];
}

export interface ScanDonePayload {
  generationId: number;
  mode: Mode;
  cancelled: boolean;
  durationMs: number;
  summaries: ModuleSummary[];
  error?: SweepError | null;
}

export interface CleanStartRequest {
  generationId: number;
  scanGenerationId: number;
  mode: Mode;
  strategy: DeleteStrategy;
  itemIds: string[];
}

export interface CleanStartResponse {
  generationId: number;
}

export interface CleanItemResult {
  id: string;
  module: ModuleId;
  path: string;
  name: string;
  status: CleanItemStatus;
  strategyUsed: DeleteStrategy;
  reclaimedBytes: number;
  error?: SweepError | null;
}

export interface CleanProgressPayload {
  generationId: number;
  completed: number;
  total: number;
  reclaimedBytes: number;
  currentPath: string;
  result: CleanItemResult;
}

export interface CleanDonePayload {
  generationId: number;
  cancelled: boolean;
  reclaimedBytes: number;
  cleanedCount: number;
  skippedCount: number;
  failedCount: number;
  historyId: string;
}

export interface CleanHistoryItem {
  path: string;
  module: ModuleId;
  status: CleanItemStatus;
  sizeBytes: number;
  errorCode?: ErrorCode | null;
}

export interface CleanHistoryEntry {
  id: string;
  timestampMs: number;
  mode: Mode;
  strategy: DeleteStrategy;
  cancelled: boolean;
  reclaimedBytes: number;
  cleanedCount: number;
  skippedCount: number;
  failedCount: number;
  items: CleanHistoryItem[];
}

export interface SystemInfo {
  version: string;
  os: string;
  arch: string;
  homeDir: string;
  defaultScanRoots: string[];
  defaultDevRoots: string[];
  protectedSummary: string[];
}

export interface ScanReport {
  generatedAtMs: number;
  mode: Mode;
  version: string;
  os: string;
  summaries: ModuleSummary[];
  items: ScanItem[];
}

export function defaultSettings(): SettingsV1 {
  return {
    schemaVersion: 1,
    lastMode: "quick",
    appearance: "system",
    language: "system",
    defaultDeleteStrategy: "trash",
    defaultKeepStrategy: "oldest",
    largeFileMinMb: 100,
    oldFileMinDays: 90,
    devRoots: [],
    scanRoots: [],
    customJunkDirs: [],
    whitelist: [],
    debugLog: false,
  };
}

export function normalizeSettings(raw: Partial<SettingsV1> | null | undefined): SettingsV1 {
  const base = defaultSettings();
  const next: SettingsV1 = {
    ...base,
    ...raw,
    schemaVersion: 1,
    devRoots: Array.isArray(raw?.devRoots) ? dedupeStrings(raw.devRoots) : [],
    scanRoots: Array.isArray(raw?.scanRoots) ? dedupeStrings(raw.scanRoots) : [],
    customJunkDirs: Array.isArray(raw?.customJunkDirs) ? dedupeStrings(raw.customJunkDirs) : [],
    whitelist: Array.isArray(raw?.whitelist) ? dedupeStrings(raw.whitelist) : [],
  };
  next.largeFileMinMb = Math.min(102400, Math.max(1, Math.round(next.largeFileMinMb || 100)));
  next.oldFileMinDays = Math.min(3650, Math.max(0, Math.round(next.oldFileMinDays ?? 90)));
  if (next.lastMode !== "quick" && next.lastMode !== "deep") {
    next.lastMode = "quick";
  }
  if (next.appearance !== "system" && next.appearance !== "light" && next.appearance !== "dark") {
    next.appearance = "system";
  }
  if (next.language !== "system" && next.language !== "zh-CN" && next.language !== "en") {
    next.language = "system";
  }
  if (next.defaultDeleteStrategy !== "trash" && next.defaultDeleteStrategy !== "permanent") {
    next.defaultDeleteStrategy = "trash";
  }
  if (
    next.defaultKeepStrategy !== "oldest" &&
    next.defaultKeepStrategy !== "newest" &&
    next.defaultKeepStrategy !== "shallowest"
  ) {
    next.defaultKeepStrategy = "oldest";
  }
  return next;
}

function dedupeStrings(values: string[]): string[] {
  const seen = new Set<string>();
  const out: string[] = [];
  for (const v of values) {
    const trimmed = v.trim();
    if (!trimmed || seen.has(trimmed)) continue;
    seen.add(trimmed);
    out.push(trimmed);
  }
  return out;
}

export function isSweepError(value: unknown): value is SweepError {
  return (
    typeof value === "object" &&
    value !== null &&
    "code" in value &&
    typeof (value as { code: unknown }).code === "string"
  );
}
