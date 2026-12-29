# Phase 4: Software & CLI Updates (`软件 → 更新`) Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Implement Phase 4 opt-in networked software & CLI updates (`软件 → 更新`) across macOS and Windows with default-offline consent gating (`W12b`), anti-downgrade checks, running-app exit protection, bounded concurrency (≤ 3 with per-source serialization), and full Dark/Light UI parity (`W12`).

**Architecture:** Zero new heavy Rust crates (`reqwest`/`rustls` forbidden). Add pure domain types/validators/parsers in `domain/updates.rs`, extend `SettingsV1` with `#[serde(default)]` offline-first fields, extend `PlatformAdapter` with timeout-enforced CLI wrappers (`brew`, `mas`, `npm`, `winget`, `scoop`, local Sparkle `Info.plist` metadata), add snapshot-validated `UpdatesService` + 5 IPC commands/2 events (4-way synced `38 → 43`), and replace `ComingSoonView` in `AppsWorkbench.vue` with `UpdatesView.vue` backed by Pinia store `stores/updates.ts`.

**Tech Stack:** Tauri 2, Rust (2021 edition, `serde`, `serde_json`, `blake3`, `std::thread` + `std::sync`), Vue 3.5, Pinia, TypeScript, Vitest.

## Global Constraints

- Default offline: `updatesNetworkEnabled: false` and `selfUpdateCheckEnabled: false`; zero network/CLI calls until user enables the setting or clicks one-time consent (`oneTimeConsent: true`).
- Zero accounts, login, cloud sync, telemetry, or privilege escalation (`sudo` / UAC); helper stays Phase 5.
- Zero arbitrary shell execution: `Command::new(bin).args([...])` only; never `sh -c` / `cmd /C`; Windows commands set `CREATE_NO_WINDOW`.
- Zero new third-party Rust dependencies; read timeout `30s`, upgrade timeout `180s`, stdout capture capped at `1 MiB`.
- Anti-downgrade enforced twice (scan + pre-run) via `is_newer_version(current, candidate)`.
- Server snapshot integrity: `updates_run` accepts only `{ generationId, checkGenerationId, itemIds, oneTimeConsent? }`, never client-supplied package IDs, sources, or versions.
- Bounded queue: `MAX_CONCURRENT_UPDATES = 3`, strictly serialized per `UpdateSource`.
- `sparkle`/`direct` entries are read-only manual hints (`canAutoUpdate: false`, `reasonKey: "updates.manualUpdateHint"`), using existing `reveal_path` (no new arbitrary app-launch IPC).
- `selfUpdateCheckEnabled` honestly reports `reasonKey: "updates.selfUpdateNotConfigured"` when no release endpoint is configured (no HTTP client, no silent self-install).
- 4-way IPC sync (`packages/contracts/src/index.ts`, `apps/desktop/src-tauri/permissions/app.toml`, `apps/desktop/src-tauri/src/lib.rs`, `docs/contracts/02-ipc-contract.md`); `zh-CN.json` and `en.json` key parity; `plain()` on all IPC writes; explicit `type="button"`; `-webkit-appearance: none; appearance: none;`; `tabular-nums`; `prefers-reduced-motion: reduce`.
- Spec reference: `lzt-knowledge/projects/sweep/specs/2026-12-28-phase-4-software-updates-design.md`.

---

### Task 1: Contracts, SettingsV1 Extension & Capabilities Matrix

**Files:**
- Create: `apps/desktop/src-tauri/src/domain/updates.rs`
- Modify: `apps/desktop/src-tauri/src/domain/mod.rs`
- Modify: `apps/desktop/src-tauri/src/domain/settings.rs`
- Modify: `apps/desktop/src-tauri/src/domain/capabilities.rs`
- Modify: `packages/contracts/src/index.ts`

**Interfaces:**
- Produces (Rust `domain::updates`):
  - `pub enum UpdateSource { Homebrew, Mas, Winget, Scoop, AiCli, Sparkle, Direct }` (`ALL_UPDATE_SOURCES: [UpdateSource; 7]`, `as_str(&self) -> &'static str`)
  - `pub enum UpdateItemStatus { Available, UpToDate, Queued, Updating, WaitingForExit, Updated, Ignored, ManualOnly, Failed, Cancelled }`
  - `pub struct IgnoredUpdateRule { pub id: String, pub version: Option<String> }`
  - `pub struct UpdateEntry { pub id, pub package_id, pub name, pub source, pub is_cask: Option<bool>, pub current_version, pub latest_version, pub can_auto_update: bool, pub status: UpdateItemStatus, pub install_path: Option<String>, pub reason_key: Option<String>, pub detail: Option<String> }`
  - `pub struct UpdateSourceError { pub source: UpdateSource, pub reason_key: String, pub detail: Option<String> }`
  - `pub struct SelfUpdateStatus { pub enabled: bool, pub checked: bool, pub current_version: String, pub latest_version: Option<String>, pub has_update: bool, pub reason_key: Option<String> }`
  - `pub struct UpdateCheckResult { pub generation_id: u64, pub checked_at_ms: i64, pub entries: Vec<UpdateEntry>, pub source_errors: Vec<UpdateSourceError>, pub self_update: SelfUpdateStatus }`
  - `pub struct UpdateRunRequest { pub generation_id: u64, pub check_generation_id: u64, pub item_ids: Vec<String>, pub one_time_consent: Option<bool> }`
  - `pub struct UpdateRunResponse { pub generation_id: u64 }`
  - `pub struct UpdateRunProgressPayload { pub generation_id: u64, pub item_id: String, pub status: UpdateItemStatus, pub completed: usize, pub total: usize, pub detail: Option<String>, pub reason_key: Option<String> }`
  - `pub struct UpdateRunDonePayload { pub generation_id: u64, pub cancelled: bool, pub updated_count: usize, pub waiting_count: usize, pub failed_count: usize, pub skipped_count: usize }`
  - Pure functions: `make_update_id`, `is_valid_package_id`, `is_newer_version`, `is_ignored_update`, `is_entry_running`, `apply_update_filters`, `parse_brew_outdated_json`, `parse_mas_outdated`, `parse_npm_outdated_json`, `parse_winget_upgrade_table`, `parse_scoop_status`
- Produces (Rust `domain::settings::SettingsV1` + TS `SettingsV1`):
  - `updates_network_enabled: bool` (`false`), `self_update_check_enabled: bool` (`false`), `ignored_updates: Vec<IgnoredUpdateRule>` (`[]`)
- Produces (Rust `domain::capabilities`):
  - `CapabilityId::AppUpdates` flipped to `supported: true, requires_privilege: false, requires_network: true, reason_key: None` on macOS & Windows (Linux stays `supported: false`).
  - Note: `TrayMonitor` and `OptimizeBasic` are already `supported: true` on macOS & Windows.

- [ ] **Step 1: Write failing domain unit tests in `domain/updates.rs`, `domain/settings.rs`, `domain/capabilities.rs`**
  - Cover `is_valid_package_id` (reject `-flag`, `; rm`, `../`, whitespace, empty, leading `.`, `Sparkle`/`Direct`, overlong >128; accept `jq`, `homebrew/cask/raycast`, `1password`, `497799835`, `@openai/codex`, `typescript`, `Microsoft.VisualStudioCode`, `extras/fzf`).
  - Cover `is_newer_version` (`1.0.0` → `1.0.1` `Some(true)`, `1.2.0` → `1.1.9` `Some(false)`, `v2.0` → `2.0.0` `Some(false)`, `1.0.0-beta.1` → `1.0.0` `Some(true)`, `1.0.0-alpha.2` → `1.0.0-alpha.10` `Some(true)`, `unknown` → `1.0` `None`, `1.2` → `latest` `None`).
  - Cover `is_ignored_update` (exact version match, `version: None` wildcard mute, different newer version not ignored).
  - Cover `apply_update_filters` (`Sparkle`/`Direct` → `ManualOnly`, invalid id → `ManualOnly`, uncomparable version → `ManualOnly`, downgrade/equal → `UpToDate`, ignored → `Ignored`, running app → `WaitingForExit`).
  - Cover all 5 parsers (`parse_brew_outdated_json` formulae + casks array/string `installed_versions`, `parse_mas_outdated`, `parse_npm_outdated_json` including `{}` & malformed JSON, `parse_winget_upgrade_table` with spinner/separator/header/truncated columns, `parse_scoop_status` table + empty output).
  - Cover `SettingsV1` deserialization of legacy Phase 3 JSON without new update fields (`updatesNetworkEnabled == false`, `selfUpdateCheckEnabled == false`, `ignoredUpdates == []`) and `normalize_settings` trimming/deduping `ignored_updates`.
  - Update `capabilities.rs` test expecting `AppUpdates` `supported: true, requires_network: true, reason_key: None` on macOS & Windows and `supported: false` on Linux.
- [ ] **Step 2: Run targeted Rust tests to confirm failure**
  - Run: `cargo test --manifest-path apps/desktop/src-tauri/Cargo.toml domain::updates domain::settings domain::capabilities`
  - Expected: FAIL (module/fields not defined yet / capability assertion mismatch).
- [ ] **Step 3: Implement `domain/updates.rs`, wire `domain/mod.rs`, extend `domain/settings.rs`, flip `AppUpdates` in `domain/capabilities.rs`, and add matching TS types + `normalizeSettings` defaults in `packages/contracts/src/index.ts`**
  - Keep `packages/contracts/src/index.ts` `COMMANDS` update in Task 3 alongside `app.toml`/`lib.rs`/`02-ipc-contract.md` so `scripts/check.sh` stays strictly aligned on every commit boundary (or add types/events in Task 1 and the 5 command names in Task 3!).
- [ ] **Step 4: Verify Task 1**
  - Run: `cargo test --manifest-path apps/desktop/src-tauri/Cargo.toml domain::` and `pnpm --filter @sweep/contracts typecheck`
  - Expected: PASS.

---

### Task 2: Platform Adapter Timeout & Check/Upgrade Implementations

**Files:**
- Modify: `apps/desktop/src-tauri/src/infra/platform/mod.rs`
- Modify: `apps/desktop/src-tauri/src/infra/platform/macos.rs`
- Modify: `apps/desktop/src-tauri/src/infra/platform/windows.rs`
- Modify: `apps/desktop/src-tauri/src/infra/platform/linux.rs`

**Interfaces:**
- Consumes: `domain::updates::{UpdateEntry, UpdateSource, UpdateSourceError, is_valid_package_id, parse_*, make_update_id}`
- Produces:
  - Shared `pub(crate) fn run_cmd_output_with_status(cmd: &mut Command, timeout: Duration) -> Option<(bool, Vec<u8>)>` in `infra/platform/mod.rs` compiled under `#[cfg(any(target_os = "macos", target_os = "windows"))]`
  - Shared `pub(crate) fn run_cmd_output_with_stderr(cmd: &mut Command, timeout: Duration) -> Option<(bool, Vec<u8>, Vec<u8>)>` capped at `1 MiB` stdout / `64 KiB` stderr for concise upgrade diagnostics
  - `PlatformAdapter::check_updates(&self, include_ai_cli: bool) -> (Vec<UpdateEntry>, Vec<UpdateSourceError>)` (default returns `(Vec::new(), Vec::new())`)
  - `PlatformAdapter::run_update(&self, entry: &UpdateEntry) -> Result<(), SweepError>` (default returns `PermissionDenied` `unsupported_platform`)

- [ ] **Step 1: Write focused unit tests for command-arg builders and Sparkle `Info.plist` parsing**
  - Test `build_update_command_args(entry)` rejects invalid IDs, `Sparkle`/`Direct`, and produces exact allowlisted argv arrays for `Homebrew` (formula vs cask), `Mas`, `AiCli`, `Winget`, `Scoop`.
  - Test Sparkle `SUFeedURL` extraction helper on temp `Info.plist` JSON output (valid URL returns `Sparkle` entry with `can_auto_update: false`; missing URL returns `None`).
- [ ] **Step 2: Run targeted tests to confirm failure**
  - Run: `cargo test --manifest-path apps/desktop/src-tauri/Cargo.toml infra::platform`
- [ ] **Step 3: Implement timeout helpers and macOS/Windows adapters**
  - **macOS (`macos.rs`)**:
    - Resolve binaries checking `/opt/homebrew/bin/<bin>`, `/usr/local/bin/<bin>`, then bare `<bin>` on `PATH`.
    - `brew outdated --formula --json=v2`, `brew outdated --cask --json=v2` (`30s` timeout).
    - `mas outdated` (`30s` timeout).
    - `npm outdated -g --json` (`30s` timeout; treat exit code `0` or `1` with valid JSON stdout as success).
    - Local `/Applications` & `~/Applications` `.app/Contents/Info.plist` via `plutil -convert json -o -` (bounded, no network) to surface `SUFeedURL` apps as `UpdateSource::Sparkle` (`canAutoUpdate: false`, `status: ManualOnly`, `reasonKey: "updates.manualUpdateHint"`).
    - `run_update`: re-check `is_valid_package_id(entry.source, &entry.package_id)`, `180s` timeout; stderr containing `sudo` / `permission denied` / `Operation not permitted` maps to `ErrorCode::PermissionDenied`.
  - **Windows (`windows.rs`)**:
    - Attach `.creation_flags(CREATE_NO_WINDOW)` on every `Command`.
    - `winget upgrade --include-unknown --accept-source-agreements`, `scoop status`, `npm.cmd outdated -g --json` (`30s` timeout).
    - `run_update`: `winget upgrade --id <id> --exact --silent --accept-package-agreements --accept-source-agreements`, `scoop update <name>`, `npm.cmd install -g <pkg>@latest` (`180s` timeout).
  - **Linux (`linux.rs`)**: rely on default trait methods returning empty / `unsupported_platform`.
- [ ] **Step 4: Run tests & clippy**
  - Run: `cargo clippy --manifest-path apps/desktop/src-tauri/Cargo.toml --all-targets -- -D warnings && cargo test --manifest-path apps/desktop/src-tauri/Cargo.toml infra::platform`
  - Expected: PASS.

---

### Task 3: `UpdatesService`, Tauri Commands & 4-Way IPC Sync

**Files:**
- Create: `apps/desktop/src-tauri/src/services/updates_service.rs`
- Modify: `apps/desktop/src-tauri/src/services/mod.rs`
- Create: `apps/desktop/src-tauri/src/commands/updates.rs`
- Modify: `apps/desktop/src-tauri/src/commands/mod.rs`
- Modify: `apps/desktop/src-tauri/src/lib.rs`
- Modify: `apps/desktop/src-tauri/permissions/app.toml`
- Modify: `packages/contracts/src/index.ts` (`COMMANDS` 38 → 43, `EVENTS` 8 → 10)
- Modify: `docs/contracts/02-ipc-contract.md`
- Create: `apps/desktop/src-tauri/tests/updates_service_test.rs`

**Interfaces:**
- Produces (`UpdatesService`):
  - `pub fn new() -> Self`
  - `pub fn check_updates(&self, adapter: &dyn PlatformAdapter, settings: &SettingsV1, one_time_consent: bool) -> Result<UpdateCheckResult, SweepError>`
  - `pub fn run_updates<FProg, FDone>(&self, adapter: Arc<dyn PlatformAdapter>, settings: SettingsV1, request: UpdateRunRequest, on_progress: FProg, on_done: FDone) -> Result<UpdateRunResponse, SweepError>`
  - `pub fn cancel(&self, generation_id: u64)`
  - `pub fn ignore_update(&self, settings: SettingsV1, id: String, version: Option<String>, data_dir: &Path, is_win: bool) -> Result<SettingsV1, SweepError>`
  - `pub fn unignore_update(&self, settings: SettingsV1, id: String, data_dir: &Path, is_win: bool) -> Result<SettingsV1, SweepError>`
- IPC Commands (`43` total):
  - `updates_check` `{ oneTimeConsent?: boolean }` → `UpdateCheckResult`
  - `updates_run` `{ request: UpdateRunRequest }` → `UpdateRunResponse`
  - `updates_cancel` `{ generationId: number }` → `void`
  - `updates_ignore` `{ id: string, version?: string | null }` → `SettingsV1`
  - `updates_unignore` `{ id: string }` → `SettingsV1`
- Events (`10` total):
  - `sweep://updates-progress` (`UpdateRunProgressPayload`)
  - `sweep://updates-done` (`UpdateRunDonePayload`)

- [ ] **Step 1: Write failing integration tests in `apps/desktop/src-tauri/tests/updates_service_test.rs`**
  - Default offline rejection (`settings.updates_network_enabled == false`, `one_time_consent == false`) → `ErrorCode::PermissionDenied`, `detail: Some("updates_network_disabled")` and fake adapter call count == 0.
  - `one_time_consent == true` allows `check_updates` and `run_updates` without mutating settings.
  - Snapshot validation: mismatched `check_generation_id` or forged unknown `itemId` skipped/rejected without invoking `adapter.run_update`.
  - Anti-downgrade guard: entry with `latest <= current` never reaches `adapter.run_update`.
  - `waitingForExit`: simulated running process matching `install_path` marks entry `WaitingForExit` and skips execution.
  - Concurrency invariant: 6 distinct sources run with peak concurrent calls `<= 3` (verified via `AtomicUsize` high-water mark), and 3 `Homebrew` entries strictly serialize (`homebrew_peak == 1`).
  - Cancellation stops queued items and emits `cancelled: true` in `UpdateRunDonePayload`.
  - `ignore_update` / `unignore_update` persist via `settings_store` into `TempDir`.
- [ ] **Step 2: Run integration test to verify failure**
  - Run: `cargo test --manifest-path apps/desktop/src-tauri/Cargo.toml --test updates_service_test`
- [ ] **Step 3: Implement `updates_service.rs`, `commands/updates.rs`, register state/handlers in `lib.rs`, and update `app.toml`, `packages/contracts/src/index.ts`, `docs/contracts/02-ipc-contract.md`**
  - Use `std::thread::spawn` + shared `VecDeque<UpdateEntry>` protected by `Mutex` + up to `MAX_CONCURRENT_UPDATES` (`3`) worker threads + per-`UpdateSource` `Arc<Mutex<()>>` map (zero new dependencies).
  - Double-check `commands/updates.rs` uses `State<'_, Arc<UpdatesService>>` and emits `sweep://updates-progress` / `sweep://updates-done` on `AppHandle`.
- [ ] **Step 4: Run integration tests + contract parity + clippy**
  - Run: `cargo clippy --manifest-path apps/desktop/src-tauri/Cargo.toml --all-targets -- -D warnings && cargo test --manifest-path apps/desktop/src-tauri/Cargo.toml --test updates_service_test`
  - Expected: PASS.

---

### Task 4: Frontend API, Pinia Store, i18n & Vitest Tests

**Files:**
- Modify: `apps/desktop/src/lib/api.ts`
- Create: `apps/desktop/src/stores/updates.ts`
- Modify: `apps/desktop/src/i18n/messages/zh-CN.json`
- Modify: `apps/desktop/src/i18n/messages/en.json`
- Create: `apps/desktop/src/stores/updates.test.ts`

**Interfaces:**
- Produces (`lib/api.ts`):
  - `updatesCheck(oneTimeConsent?: boolean): Promise<UpdateCheckResult>`
  - `updatesRun(request: UpdateRunRequest): Promise<UpdateRunResponse>`
  - `updatesCancel(generationId: number): Promise<void>`
  - `updatesIgnore(id: string, version?: string | null): Promise<SettingsV1>`
  - `updatesUnignore(id: string): Promise<SettingsV1>`
  - `onUpdatesProgress(cb): Promise<UnlistenFn>`
  - `onUpdatesDone(cb): Promise<UnlistenFn>`
- Produces (`stores/updates.ts`):
  - State: `entries`, `sourceErrors`, `selfUpdate`, `checkGenerationId`, `checkedAtMs`, `checking`, `running`, `activeRunGenerationId`, `sourceFilter` (`"all" | UpdateSource | "manual"`), `showIgnored`, `sessionConsented`, `runProgress` (`completed`, `total`, `inFlightIds`), `error`
  - Getters: `isAuthorized` (`settings.updatesNetworkEnabled || sessionConsented`), `filteredEntries`, `updatableCount`, `ignoredCount`, `waitingCount`, `activeConcurrency` (`Math.min(3, inFlightIds.size)`)
  - Actions: `enableNetworkAndCheck`, `checkOnce`, `checkUpdates`, `runItems`, `runAll`, `cancelRun`, `ignoreItem`, `unignoreItem`, `clearAllIgnored`, `initListeners`, `disposeListeners`

- [ ] **Step 1: Write failing Vitest tests in `apps/desktop/src/stores/updates.test.ts`**
  - Verify `normalizeSettings` treats legacy/non-boolean `updatesNetworkEnabled`/`selfUpdateCheckEnabled` conservatively as `false` and strips blank/duplicate `ignoredUpdates`.
  - Verify `isAuthorized` is `false` by default and `checkUpdates()` does not invoke IPC when unauthorized.
  - Verify `checkOnce()` passes `oneTimeConsent: true` without calling `saveSettings`.
  - Verify `sourceFilter` (`all`, `homebrew`, `aiCli`, `manual`) and `showIgnored` filtering.
  - Verify `updates-progress` and `updates-done` event handlers merge item statuses, track `activeConcurrency` capped visually at 3, and ignore stale `generationId` events.
  - Verify `ignoreItem`/`unignoreItem` update `settingsStore.settings` and mark matching entries `ignored`/`available`.
- [ ] **Step 2: Run Vitest to confirm failure**
  - Run: `pnpm --filter @sweep/desktop test src/stores/updates.test.ts`
- [ ] **Step 3: Implement `lib/api.ts`, `stores/updates.ts`, and identical `updates.*` key sets in `zh-CN.json` & `en.json`**
  - Ensure all labels/error reasons referenced by Rust (`updates.manualUpdateHint`, `updates.invalidPackageId`, `updates.versionUncomparable`, `updates.waitingForExit`, `updates.selfUpdateNotConfigured`, `updates.sourceNotInstalled`, `updates.sourceFailed`, `updates.sourceTimeout`, `updates.permissionDenied`) exist in both locales.
- [ ] **Step 4: Run Vitest + i18n parity**
  - Run: `pnpm --filter @sweep/desktop test`
  - Expected: PASS (including `i18n/parity.test.ts`).

---

### Task 5: `W12` / `W12b` UI (`UpdatesView.vue`), `AppsWorkbench.vue` & `SettingsDialog.vue`

**Files:**
- Create: `apps/desktop/src/features/apps/UpdatesView.vue`
- Modify: `apps/desktop/src/features/apps/AppsWorkbench.vue`
- Modify: `apps/desktop/src/features/settings/SettingsDialog.vue`
- Modify: `apps/desktop/src/styles/components.css`

**Interfaces:**
- Consumes: `useUpdatesStore`, `useSettingsStore`, `useSweepStore`, `api.revealPath`
- Follows Stitch `W12` (`w12-software-update.html` / `-light.html`) and `W12b` (`w12b-software-update-gate.html` / `-light.html`) with existing Dark & Light Vibrancy tokens (`--pill-contrast-*`, `--glass-pill-*`, `--surface-panel`, `--w4-row-selected-bg`, `tabular-nums`, borderless rows).

- [ ] **Step 1: Implement `UpdatesView.vue`**
  - **Gate state (`!updatesStore.isAuthorized`, `W12b`)**: centered borderless vibrancy card (`max-width: 540px`) with shield/globe icon, headline `默认离线 · 按需联网检查更新`, concise offline guarantee copy (no accounts / no sync / no telemetry), source & self-update status rows (`默认关闭`), primary pill `开启联网检查更新` (`enableNetworkAndCheck()`), secondary pill `仅本次检查` (`checkOnce()`), and quiet bottom offline indicator strip.
  - **Workbench state (`W12`)**:
    - Sub-toolbar controls rendered cleanly in `AppsWorkbench.vue`'s `.apps-subbar` when `activeSubTab === 'updates'`: source filter pills (`全部 | Homebrew | App Store | AI CLI | 手动` on macOS; `全部 | WinGet | Scoop | AI CLI | 手动` on Windows), borderless `显示已忽略` switch, `检查更新` pill, and high-contrast `全部更新` CTA. (When unauthorized, show quiet `联网权限：未开启` status pill instead.)
    - Summary row (`发现 N 项可处理更新 · M 项可自动安装`, last checked time, ignored/running counts).
    - Source error strip if any optional source failed (honest degradation, never fake data).
    - Borderless card rows (`role="list"` / `role="listitem"`): source badge, monospace `current → latest` version diff (`tabular-nums`), status badge (`可更新` / `排队中` / `更新中` / `等待退出` / `已更新` / `已忽略` / `仅手动` / `失败` / `已取消`), single-line actions (`更新` / `忽略此版本` / `恢复` / `定位` for manual Sparkle/direct).
    - Bottom queue strip (`40px`, matching `W12`): active queue indicator `并发更新队列 X / 3`, thin progress bar + `取消` button when running, and honest `Sweep 自身更新检查：默认关闭` / `未配置发布源` text on the right.
- [ ] **Step 2: Wire `UpdatesView.vue` into `AppsWorkbench.vue` replacing `ComingSoonView`**
  - Ensure all `<button>` elements have explicit `type="button"` and custom controls keep `-webkit-appearance: none; appearance: none;`.
- [ ] **Step 3: Add「软件更新（可选联网）」group to `SettingsDialog.vue`**
  - Toggles for `updatesNetworkEnabled` and `selfUpdateCheckEnabled` (default `false`), plus `清空已忽略更新` button (disabled when `ignoredUpdates.length === 0`).
- [ ] **Step 4: Add Dark/Light responsive styles in `apps/desktop/src/styles/components.css`**
  - Verify clean layout at `1080×720` and `860×580` in both Dark and Light themes.

---

### Task 6: Full Quality Gate & Knowledge Base Write-back

**Files:**
- Modify (KB): `/Users/lzt/Desktop/lzt-project/lzt-knowledge/projects/sweep/specs/2026-12-28-phase-4-software-updates-design.md` (`status: implemented`, `updated: 2026-12-29`)
- Modify (KB): `/Users/lzt/Desktop/lzt-project/lzt-knowledge/projects/sweep/design/stitch/01-inventory.md` (`W12` / `W12b` → `已落地`)
- Modify (KB): `/Users/lzt/Desktop/lzt-project/lzt-knowledge/projects/sweep/prd/README.md` (Phase 4 status → `implemented`)

- [ ] **Step 1: Run `bash scripts/check.sh`**
  - Expected: exit `0`; `OK: 43 IPC commands & <N> i18n keys aligned.`, clippy clean, all Rust unit + integration tests pass, contracts typecheck, ESLint, Vitest, `vue-tsc` + Vite build pass.
- [ ] **Step 2: Update `lzt-knowledge` status fields & run `kb check`**
  - Run: `/Users/lzt/Desktop/lzt-project/lzt-knowledge/bin/kb check`
  - Expected: `kb check PASSED: 31 doc(s) checked, 0 errors, 0 warning(s).`
- [ ] **Step 3: Smoke-check live app via `pnpm dev` and verify `W12b` gate, `W12` workbench (Dark & Light), `SettingsDialog` update toggles**
  - Confirm offline default makes zero CLI calls when switching to `软件 → 更新`.
  - Confirm `W12` renders real local package manager results or honest `未安装/失败` notices on clicking `仅本次检查`.

---

## Self-Review Checklist

1. **Spec coverage**: Every requirement in `2026-12-28-phase-4-software-updates-design.md` (§1.1 offline/no-shell/anti-downgrade/waiting-for-exit/bounded-concurrency/zero-heavy-deps, §2 platform matrix, §3.1 domain, §3.2 adapters & `AppUpdates` capability, §3.3 service & snapshot validation, §3.4 W12/W12b UI & settings, §4 5 IPC commands & 2 events, §5 tests) maps directly to Tasks 1–6.
2. **Placeholders**: Zero `TBD`/`TODO` placeholders.
3. **Type consistency**: `UpdateCheckResult.generation_id` matches `UpdateRunRequest.check_generation_id`; `UpdateSource`/`UpdateItemStatus` camelCase values match between Rust, TS, and i18n keys.
