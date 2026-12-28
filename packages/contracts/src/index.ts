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
  "export_markdown_report",
  "export_text_file",
  "system_info",
  "get_capabilities",
  "open_system_settings",
  "apps_list",
  "apps_inspect_drop",
  "apps_residuals",
  "apps_uninstall",
  "startup_list",
  "startup_set_enabled",
  "startup_remove_orphan",
  "diskmap_scan_start",
  "diskmap_scan_cancel",
  "diskmap_trash_items",
  "diskmap_largest_files",
  "optimize_list_tasks",
  "optimize_run",
  "status_snapshot",
  "status_list_processes",
  "status_list_stale_dev_processes",
  "status_kill_process",
  "tray_set_config",
  "doctor_generate_report",
] as const;

export type CommandName = (typeof COMMANDS)[number];

export const EVENTS = {
  scanProgress: "sweep://scan-progress",
  scanItemBatch: "sweep://scan-item-batch",
  scanDone: "sweep://scan-done",
  cleanProgress: "sweep://clean-progress",
  cleanDone: "sweep://clean-done",
  diskmapProgress: "sweep://diskmap-progress",
  diskmapDone: "sweep://diskmap-done",
  statusTick: "sweep://status-tick",
} as const;

export type TopTab = "clean" | "apps" | "optimize" | "diskmap" | "status";

export type Mode = "quick" | "deep";

export const ALL_MODULES = [
  "junk",
  "trash",
  "dev",
  "uninstall",
  "large",
  "duplicates",
  "hygiene",
  "ai",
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
  trayEnabled: boolean;
  trayShowMetrics: boolean;
  trayHideDockIcon: boolean;
  trafficTrackingEnabled: boolean;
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
  logicalSizeBytes?: number | null;
  lockedBy?: string[];
  hasActiveSocket?: boolean;
  readOnly?: boolean;
  skipReasonKey?: string | null;
}

export interface SkippedAppSummary {
  appName: string;
  itemCount: number;
  totalBytes: number;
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
  skippedByApp?: SkippedAppSummary[];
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

export type PermissionStatus = "granted" | "denied" | "notApplicable" | "unknown";
export type PrivacyPane = "fullDiskAccess" | "loginItems" | "privacy";

export type CapabilityId =
  | "appUninstall"
  | "cliInventory"
  | "startupControl"
  | "diskTreemap"
  | "fullDiskAccess"
  | "appUpdates"
  | "trayMonitor"
  | "optimizeBasic"
  | "optimizePrivileged"
  | "fanControl"
  | "batteryLimit"
  | "finderCut"
  | "wifiLowLatency";

export interface CapabilitySupport {
  id: CapabilityId;
  supported: boolean;
  requiresPrivilege: boolean;
  requiresNetwork: boolean;
  helperInstalled: boolean;
  reasonKey?: string | null;
}

export interface PermissionState {
  fullDiskAccess: PermissionStatus;
}

export interface CapabilityReport {
  permissions: PermissionState;
  capabilities: CapabilitySupport[];
}

export type AppArch = "arm64" | "x86_64" | "universal" | "x64" | "unknown";

export type AppSource =
  | "system"
  | "user"
  | "externalVolume"
  | "homebrew"
  | "winget"
  | "store"
  | "portable"
  | "unknown";

export type AppSortKey = "name" | "size" | "lastUsed" | "installed";
export type UninstallMode = "full" | "dataOnly";

export interface AppResidual {
  id: string;
  appId: string;
  name: string;
  path: string;
  category: string;
  sizeBytes: number;
  confidence: MatchConfidence;
  isPreference: boolean;
  selected: boolean;
  protectedReasonKey?: string | null;
}

export interface InstalledAppEntry {
  id: string;
  name: string;
  bundleId?: string | null;
  version?: string | null;
  installPath: string;
  sizeBytes: number;
  isLowerBound: boolean;
  arch: AppArch;
  source: AppSource;
  isCli: boolean;
  installedMs?: number | null;
  lastUsedMs?: number | null;
  iconPath?: string | null;
  residuals: AppResidual[];
  relatedStartupIds: string[];
  protectedReasonKey?: string | null;
}

export interface UninstallRequest {
  appId: string;
  mode: UninstallMode;
  keepPreferences: boolean;
  residualIds: string[];
}

export interface UninstallResult {
  appId: string;
  mode: UninstallMode;
  appRemoved: boolean;
  reclaimedBytes: number;
  removedCount: number;
  skippedCount: number;
  failedCount: number;
  items: CleanItemResult[];
}

export type StartupScope = "user" | "system";

export type StartupKind =
  | "loginItem"
  | "launchAgent"
  | "launchDaemon"
  | "runKey"
  | "startupFolder"
  | "scheduledTask";

export type StartupControl = "controllable" | "systemManaged" | "readOnly";

export interface StartupEntry {
  id: string;
  name: string;
  appName?: string | null;
  path: string;
  scope: StartupScope;
  kind: StartupKind;
  control: StartupControl;
  enabled: boolean;
  orphaned: boolean;
  program?: string | null;
  reasonKey?: string | null;
}

export type DiskFileKind =
  | "media"
  | "model"
  | "archive"
  | "devBuild"
  | "document"
  | "app"
  | "other";

export interface DiskNode {
  id: string;
  name: string;
  path: string;
  isDir: boolean;
  sizeBytes: number;
  isLowerBound: boolean;
  fileKind: DiskFileKind;
  itemCount: number;
  children: DiskNode[];
}

export interface DiskTypeStat {
  kind: DiskFileKind;
  bytes: number;
  count: number;
}

export interface DiskGrowthDelta {
  path: string;
  name: string;
  previousBytes: number;
  currentBytes: number;
  deltaBytes: number;
}

export interface DiskMapScanRequest {
  generationId: number;
  root: string;
}

export interface DiskMapScanStartResponse {
  generationId: number;
}

export interface DiskMapProgressPayload {
  generationId: number;
  currentPath: string;
  estimatedBytes: number;
  pendingDirs: number;
  isLowerBound: boolean;
}

export interface DiskMapDonePayload {
  generationId: number;
  root: string;
  cancelled: boolean;
  durationMs: number;
  totalBytes: number;
  diskUsedBytes: number;
  diskTotalBytes: number;
  isLowerBound: boolean;
  rootNode?: DiskNode | null;
  typeStats: DiskTypeStat[];
  growthDeltas: DiskGrowthDelta[];
  error?: SweepError | null;
}

export interface TrayConfig {
  trayEnabled: boolean;
  trayShowMetrics: boolean;
  trayHideDockIcon: boolean;
  trafficTrackingEnabled: boolean;
}

export interface OptimizePreflight {
  vpnActive: boolean;
  externalAudio: boolean;
  externalDisplay: boolean;
  bluetoothPeripherals: boolean;
}

export type OptimizeTaskStatus =
  | "ready"
  | "executed"
  | "skipped"
  | "failed"
  | "requiresPrivilege";

export interface OptimizeTask {
  id: string;
  titleKey: string;
  descKey: string;
  category: string;
  requiresPrivilege: boolean;
  skipReasonKey?: string | null;
  selected: boolean;
}

export interface OptimizeTaskResult {
  id: string;
  status: OptimizeTaskStatus;
  reasonKey?: string | null;
  detail?: string | null;
}

export interface OptimizeRunResult {
  timestampMs: number;
  executedCount: number;
  skippedCount: number;
  failedCount: number;
  results: OptimizeTaskResult[];
}

export type HealthGrade = "excellent" | "good" | "fair" | "attention";

export interface HealthScore {
  score: number;
  grade: HealthGrade;
  reasonKeys: string[];
}

export type MemoryPressure = "normal" | "warn" | "critical";
export type ProcessSortKey = "memory" | "cpu" | "name" | "pid";

export interface CpuMetrics {
  usagePercent: number;
  coreUsages: number[];
  pCoreCount?: number | null;
  loadAvg1m: number;
  loadAvg5m: number;
  loadAvg15m: number;
  tempC?: number | null;
  brand: string;
}

export interface GpuMetrics {
  usagePercent?: number | null;
  name?: string | null;
  tempC?: number | null;
}

export interface MemoryMetrics {
  usedBytes: number;
  totalBytes: number;
  swapUsedBytes: number;
  swapTotalBytes: number;
  pressure: MemoryPressure;
}

export interface BatteryMetrics {
  percent: number;
  charging: boolean;
  powerWatts?: number | null;
  cycleCount?: number | null;
  healthPercent?: number | null;
  timeRemainingMins?: number | null;
}

export interface DiskMetrics {
  mount: string;
  usedBytes: number;
  totalBytes: number;
  readBytesPerSec: number;
  writeBytesPerSec: number;
  smartStatus?: string | null;
  tempC?: number | null;
}

export interface NetworkMetrics {
  interfaceName: string;
  isWifi: boolean;
  rxBytesPerSec: number;
  txBytesPerSec: number;
  tracked7dBytes?: number | null;
  tracked30dBytes?: number | null;
}

export interface FanMetrics {
  rpm: number[];
  maxRpm?: number | null;
  percent?: number | null;
}

export interface StatusSnapshot {
  timestampMs: number;
  uptimeSecs: number;
  chipName: string;
  health: HealthScore;
  cpu: CpuMetrics;
  gpu?: GpuMetrics | null;
  memory: MemoryMetrics;
  battery?: BatteryMetrics | null;
  disks: DiskMetrics[];
  network: NetworkMetrics;
  fans?: FanMetrics | null;
  processCount: number;
}

export interface ProcessEntry {
  pid: number;
  name: string;
  exePath?: string | null;
  memoryBytes: number;
  cpuPercent: number;
  energyImpact?: number | null;
  protected: boolean;
  isStaleDev: boolean;
  origin?: string | null;
}

export interface DoctorCheckItem {
  key: string;
  status: string;
  value: string;
}

export interface DoctorReport {
  generatedAtMs: number;
  os: string;
  arch: string;
  osVersion: string;
  uptimeSecs: number;
  health: HealthScore;
  fdaStatus: PermissionStatus;
  sipStatus?: string | null;
  checks: DoctorCheckItem[];
  recentLogs: string[];
  markdown: string;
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
    trayEnabled: false,
    trayShowMetrics: false,
    trayHideDockIcon: false,
    trafficTrackingEnabled: false,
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
  next.trayEnabled = raw?.trayEnabled === true;
  next.trayShowMetrics = raw?.trayShowMetrics === true;
  next.trayHideDockIcon = raw?.trayHideDockIcon === true;
  next.trafficTrackingEnabled = raw?.trafficTrackingEnabled === true;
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
