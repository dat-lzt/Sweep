# Sweep Phase 1 Implementation Plan: Cleaner Deepening, AI Cleanup & Dev Enhancements

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Deliver Sweep Phase 1 (100% local, offline, no daemon, no privilege escalation): allocated/hardlink-deduped size calculation, active process & UNIX socket lock detection, cloud-sync exclusion & wildcard whitelist, refined `junk` safety rules, new `ai` scan module (`ModuleId::Ai`), enhanced `dev` module, and Markdown report export.

**Architecture:** Extends the existing unidirectional Rust backend (`commands/ → services/ → domain/ ← infra/`) and Vue 3.5 frontend (`features/ → components/ → composables/ → stores/ → lib/ → i18n/ + styles/`). All domain rules remain pure and I/O-free; IPC contracts are synchronized across all four contract locations before implementation. Task 8 (UI components) is gated behind Sweep Stitch project (`2327654676151931483`) design approval.

**Tech Stack:** Tauri 2, Vue 3.5, Pinia, TypeScript, Rust 2021 (`blake3`, `dirs`, `serde`, `serde_json`, `sysinfo` 0.33, `trash` 5, `walkdir` 2, `libc` 0.2 on Unix, `windows-sys` 0.59 on Windows), Vitest, `bash scripts/check.sh`.

## Global Constraints

- Keep application name `Sweep`, identifier `app.sweep.desktop`, events `sweep://*`, packages `@sweep/*`.
- Phase 1 stays **100% offline, no background daemon, no privilege escalation**.
- Rust layering: `commands/ → services/ → domain/ ← infra/` (`domain/` never imports `tauri` or performs filesystem I/O).
- Vue layering: `features/ → components/ → composables/ → stores/ → lib/ → i18n/ + styles/`.
- Backend never returns hardcoded Chinese error strings; all user-facing strings go through `zh-CN.json` and `en.json` with identical key sets.
- All filesystem traversal uses `follow_links(false)` and Rust `std::path::Path` / `Command::arg()` (never shell string interpolation).
- `Mode::Quick` strictly scans only `ModuleId::Junk` + `RiskLevel::Safe`, forces `DeleteStrategy::Trash`, and never includes `ModuleId::Ai`.
- `readOnly: true` items must be rejected by `clean_start` with `ErrorCode::ProtectedPath`.
- `export_report` (JSON) stays backward-compatible; `export_markdown_report` is added alongside it.
- UI updates in Task 8 require prior confirmation inside Sweep's Stitch project (`https://stitch.google.com/projects/2327654676151931483`).
- Gate command: `bash scripts/check.sh` must exit 0.

---

### File Structure Map

| File | Responsibility | Action |
| --- | --- | --- |
| `packages/contracts/src/index.ts` | Add `"ai"`, `"export_markdown_report"`, optional fields on `ScanItem` / `CleanDonePayload`, `SkippedAppSummary` | Modify |
| `apps/desktop/src-tauri/permissions/app.toml` | Allow `export_markdown_report` | Modify |
| `apps/desktop/src-tauri/src/lib.rs` | Register `commands::system::export_markdown_report` | Modify |
| `docs/contracts/02-ipc-contract.md` | Document 16 commands, `ai` module, optional DTO fields | Modify |
| `apps/desktop/src-tauri/src/domain/types.rs` | Add `ModuleId::Ai`, `SkippedAppSummary`, optional `ScanItem` & `CleanDonePayload` fields | Modify |
| `apps/desktop/src-tauri/src/domain/path_guard.rs` | Add `is_cloud_sync_path`, `validate_whitelist_pattern`, wildcard `is_whitelisted`, new OS protected paths | Modify |
| `apps/desktop/src-tauri/src/domain/rules/junk.rs` | Split `Service Worker/CacheStorage` to `BROWSER_CAUTION_CACHE_DIRS`, add `browser_service_worker` & `app_updater_cache` rules | Modify |
| `apps/desktop/src-tauri/src/domain/rules/process_locks.rs` | Pure `AppLockRule` & `match_locked_apps` (segment/name boundary matching) | Create |
| `apps/desktop/src-tauri/src/domain/rules/ai.rs` | Pure AI rule definitions, `AiRule`, orphan config exe checker helper (pure path/string logic) | Create |
| `apps/desktop/src-tauri/src/domain/rules/dev.rs` | Add `uv`/`mise`/`SwiftPM`/`Gradle`/non-default `rustup` toolchain & simulator cache rules | Modify |
| `apps/desktop/src-tauri/src/domain/rules/mod.rs` | Export `ai` and `process_locks` | Modify |
| `apps/desktop/src-tauri/src/domain/settings.rs` | Validate whitelist patterns (`validate_settings`) rejecting bare wildcards | Modify |
| `apps/desktop/src-tauri/src/infra/settings_store.rs` | Call `validate_settings` before atomic save | Modify |
| `apps/desktop/src-tauri/src/infra/fs_safe.rs` | Add `dir_has_active_socket` (Unix shallow scan `N <= 2000`, depth <= 2) | Modify |
| `apps/desktop/src-tauri/src/infra/scanner.rs` | Add `SizeStats { allocated_bytes, logical_bytes }`, `dir_size_stats_no_follow` with hardlink dedup (`HashSet<(u64, u64)>` on Unix) & Windows `GetCompressedFileSizeW` | Modify |
| `apps/desktop/src-tauri/src/infra/platform/mod.rs` | Add `RunningProcess`, `running_processes()`, `ai_locations()`, `dev_toolchain_locations()` with defaults | Modify |
| `apps/desktop/src-tauri/src/infra/platform/{macos,windows,linux}.rs` | Implement AI locations, extra junk updater caches, extra dev caches, rustup/simulator discovery | Modify |
| `apps/desktop/src-tauri/src/infra/modules/mod.rs` | Export `ai`, add `running_procs: Vec<RunningProcess>` to `ScanContext` | Modify |
| `apps/desktop/src-tauri/src/infra/modules/junk.rs` | Scan `BROWSER_CAUTION_CACHE_DIRS`, updater caches, lock detection, allocated/logical sizes | Modify |
| `apps/desktop/src-tauri/src/infra/modules/dev.rs` | `MAX_DEV_DEPTH = 7`, cloud-sync prune, `rustup` non-default `readOnly`, lock detection, allocated/logical sizes | Modify |
| `apps/desktop/src-tauri/src/infra/modules/ai.rs` | Scan `ai_temp`, `ai_session_archive`, guarded `ai_worktree` (3s timeout, `GIT_OPTIONAL_LOCKS=0`), read-only `ai_orphan_config` | Create |
| `apps/desktop/src-tauri/src/services/scan_service.rs` | Pass `running_procs`, wire `ModuleId::Ai`, keep Quick strictly `Junk`+`Safe` | Modify |
| `apps/desktop/src-tauri/src/services/clean_service.rs` | Block `readOnly: true`, detect running process & socket locks, aggregate `skipped_by_app` by primary `locked_by[0]` | Modify |
| `apps/desktop/src-tauri/src/services/report_service.rs` | Add pure `format_markdown_report(&ScanReport) -> String` and `export_markdown_report(path, report)` | Modify |
| `apps/desktop/src-tauri/src/commands/data.rs` | Reject invalid wildcard whitelist in `add_whitelist` with `SETTINGS_INVALID` | Modify |
| `apps/desktop/src-tauri/src/commands/system.rs` | Add `export_markdown_report` command | Modify |
| `apps/desktop/src-tauri/Cargo.toml` | Add `Win32_Storage_FileSystem` feature under Windows `windows-sys` | Modify |
| `apps/desktop/src/i18n/messages/{zh-CN,en}.json` | Add aligned keys for `ai`, locks, updater/SW, dev toolchains, Markdown, wildcard whitelist | Modify |
| `apps/desktop/src/lib/api.ts` | Add `exportMarkdownReport` and `pickMarkdownReportSavePath` | Modify |
| `apps/desktop/src/lib/markdown.ts` | Pure client-side Markdown report formatter (mirrors backend for copy-to-clipboard) | Create |
| `apps/desktop/src/stores/sweep.ts` | Handle `ai` module, `skippedByApp`, Markdown export/copy actions | Modify |
| `apps/desktop/src/features/deep/{ModuleTabs,ResultTable,ActionBar,DeepWorkbench}.vue` | UI (Stitch-gated in Task 8) | Modify |
| `apps/desktop/src/features/settings/SettingsDialog.vue` | Wildcard whitelist hint & inline error (Stitch-gated in Task 8) | Modify |

---

### Task 1: Synchronize Contracts, Rust DTOs, Command Stubs & i18n Keys

**Files:**
- Modify: `packages/contracts/src/index.ts`
- Modify: `apps/desktop/src-tauri/permissions/app.toml`
- Modify: `apps/desktop/src-tauri/src/lib.rs`
- Modify: `docs/contracts/02-ipc-contract.md`
- Modify: `apps/desktop/src-tauri/src/domain/types.rs`
- Modify: `apps/desktop/src-tauri/src/domain/rules/mod.rs`
- Modify: `apps/desktop/src-tauri/src/services/report_service.rs`
- Modify: `apps/desktop/src-tauri/src/commands/system.rs`
- Modify: `apps/desktop/src/i18n/messages/zh-CN.json`
- Modify: `apps/desktop/src/i18n/messages/en.json`
- Modify: `apps/desktop/src/stores/sweep.ts` (minimal record update only if TypeScript requires `ai` in `Record<ModuleId, ...>`)

**Interfaces:**
- Produces:
  - `ModuleId::Ai` (`"ai"` in TS `ALL_MODULES`)
  - `COMMANDS` includes `"export_markdown_report"`
  - `ScanItem` optional fields: `logical_size_bytes: Option<u64>`, `locked_by: Vec<String>` (skip_serializing_if empty), `has_active_socket: Option<bool>`, `read_only: Option<bool>`, `skip_reason_key: Option<String>`
  - `SkippedAppSummary { app_name: String, item_count: usize, total_bytes: u64 }`
  - `CleanDonePayload.skipped_by_app: Vec<SkippedAppSummary>` (skip_serializing_if empty)
  - `commands::system::export_markdown_report(path: String, report: ScanReport) -> Result<(), SweepError>`
  - `report_service::export_markdown_report(path: &str, report: &ScanReport) -> Result<(), SweepError>` (stubbed to full implementation in Task 7)

- [ ] **Step 1: Update TypeScript contract (`packages/contracts/src/index.ts`)**

Add `"export_markdown_report"` to `COMMANDS`, add `"ai"` to `ALL_MODULES`, add `SkippedAppSummary`, extend `ScanItem` and `CleanDonePayload`:

```ts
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
  "system_info",
] as const;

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

export interface SkippedAppSummary {
  appName: string;
  itemCount: number;
  totalBytes: number;
}
```

And append to `ScanItem`:
```ts
  logicalSizeBytes?: number | null;
  lockedBy?: string[];
  hasActiveSocket?: boolean;
  readOnly?: boolean;
  skipReasonKey?: string | null;
```

And append to `CleanDonePayload`:
```ts
  skippedByApp?: SkippedAppSummary[];
```

- [ ] **Step 2: Update `apps/desktop/src-tauri/src/domain/types.rs`**

Add `Ai` to `ModuleId` (`ModuleId::ALL: [ModuleId; 8]`, `as_str() => "ai"`), add `SkippedAppSummary`, extend `ScanItem` and `CleanDonePayload`:

```rust
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SkippedAppSummary {
    pub app_name: String,
    pub item_count: usize,
    pub total_bytes: u64,
}
```

Add optional serde fields on `ScanItem` (`#[serde(default, skip_serializing_if = "Option::is_none")]` and `#[serde(default, skip_serializing_if = "Vec::is_empty")]` for `locked_by`), and `#[serde(default, skip_serializing_if = "Vec::is_empty")] pub skipped_by_app: Vec<SkippedAppSummary>` on `CleanDonePayload`. Update every existing `ScanItem { ... }` and `CleanDonePayload { ... }` literal to populate defaults (`logical_size_bytes: None`, `locked_by: Vec::new()`, `has_active_socket: None`, `read_only: None`, `skip_reason_key: None`, `skipped_by_app: Vec::new()`).

- [ ] **Step 3: Sync `permissions/app.toml`, `lib.rs`, `commands/system.rs`, `services/report_service.rs`, `docs/contracts/02-ipc-contract.md`**

Add `"export_markdown_report"` to `app.toml`, register `commands::system::export_markdown_report` in `lib.rs`, add command wrapper in `commands/system.rs`:

```rust
#[tauri::command]
pub fn export_markdown_report(path: String, report: ScanReport) -> Result<(), SweepError> {
    report_service::export_markdown_report(&path, &report)
}
```

In `services/report_service.rs`, add `format_markdown_report` and `export_markdown_report` (can implement cleanly right away or fill full formatting in Task 7 — implement minimally now with header/summary/items so there are zero stubs).

Update `docs/contracts/02-ipc-contract.md` to document 16 commands (including `export_markdown_report`), `ai` module, and the new optional fields.

- [ ] **Step 4: Add aligned i18n keys to `zh-CN.json` and `en.json`**

Add matching keys in both files:
- `deep.modules.ai` (`"AI 工具"` / `"AI Tools"`)
- `deep.moduleDesc.ai`
- `deep.actions.exportMarkdown`, `deep.actions.copyMarkdown`
- `deep.table.lockedBadge`, `deep.table.activeSocketBadge`, `deep.table.readOnlyBadge`, `deep.table.logicalSizeHint`
- `deep.toast.markdownCopied`, `deep.toast.markdownExported`, `deep.toast.skippedByApp`
- `quick.cat.browser_service_worker`, `quick.cat.app_updater_cache`
- `desc.browserServiceWorker`, `desc.appUpdaterCache`, `desc.devUvCache`, `desc.devMiseCache`, `desc.devSwiftPm`, `desc.devGradleCache`, `desc.devRustupToolchain`, `desc.devSimulatorCache`, `desc.aiTemp`, `desc.aiSessionArchive`, `desc.aiWorktree`, `desc.aiOrphanConfig`
- `settings.whitelistWildcardHint`, `settings.whitelistInvalid`
- `skip.cloudSyncExcluded`, `skip.defaultToolchain`, `skip.activeSocket`

- [ ] **Step 5: Run `bash scripts/check.sh`**

Expected: PASS (16 IPC commands aligned, i18n parity green, clippy & tests pass, frontend typecheck/build pass).

- [ ] **Step 6: Commit**

```bash
git add packages/contracts/src/index.ts apps/desktop/src-tauri/permissions/app.toml apps/desktop/src-tauri/src/lib.rs docs/contracts/02-ipc-contract.md apps/desktop/src-tauri/src/domain/types.rs apps/desktop/src-tauri/src/commands/system.rs apps/desktop/src-tauri/src/services/report_service.rs apps/desktop/src/i18n/messages/zh-CN.json apps/desktop/src/i18n/messages/en.json
git commit -m "feat(contracts): add ai module, lock metadata, and markdown report IPC contract"
```

---

### Task 2: Cloud-Sync Guard, Wildcard Whitelist & Refined `junk` Rules

**Files:**
- Modify: `apps/desktop/src-tauri/src/domain/path_guard.rs`
- Modify: `apps/desktop/src-tauri/src/domain/settings.rs`
- Modify: `apps/desktop/src-tauri/src/domain/rules/junk.rs`
- Modify: `apps/desktop/src-tauri/src/infra/settings_store.rs`
- Modify: `apps/desktop/src-tauri/src/commands/data.rs`

**Interfaces:**
- Consumes: `OsKind`, `ModuleId`, `RiskLevel`, `ErrorCode::SettingsInvalid`
- Produces:
  - `path_guard::is_cloud_sync_path(ctx: &PathContext, path: &str) -> bool`
  - `path_guard::validate_whitelist_pattern(raw: &str, is_windows: bool) -> Result<String, SweepError>`
  - `path_guard::is_whitelisted(whitelist: &[String], path: &str, is_windows: bool) -> bool` (exact segment prefix OR safe glob `*`, `?`, `**`)
  - `settings::validate_settings(settings: &SettingsV1, is_windows: bool) -> Result<(), SweepError>`
  - `rules::junk::BROWSER_CAUTION_CACHE_DIRS: &[&str]` (contains `"Service Worker/CacheStorage"`)

- [ ] **Step 1: Write failing unit tests in `domain/path_guard.rs` and `domain/rules/junk.rs`**

Add tests verifying:
1. `validate_whitelist_pattern` rejects `"*"`, `"**"`, `"/*"`, `"C:\\*"`, `"C:\\**"`, `""`, and accepts `"/Users/alice/Projects/*/target"`, `"/Users/alice/Work/**/fixtures"`, `"C:\\Users\\Alice\\Work\\*\\build"`.
2. `is_whitelisted` matches segment-aware `*`, `?`, `**` and still matches children of a matched directory, while rejecting prefix-substring false positives (`keep` vs `keep-other`) and normalizing `..` traversal before matching.
3. `is_cloud_sync_path` detects macOS (`Library/Mobile Documents`, `Dropbox`, `Library/CloudStorage/OneDrive-Personal`) and Windows (`Dropbox`, `OneDrive`, `OneDrive - Corp`, `Google Drive`, `Box`) without matching `~/Projects/dropbox-clone`.
4. `is_protected_path` blocks Apple Intelligence/Siri/Passwords/TCC/Accounts/Cookies on macOS and `CloudExperienceHost`/Crypto/Vault on Windows, and handles bracket paths like `/Users/alice/Projects/[id]/cache`.
5. `rules::junk`: `BROWSER_CACHE_DIRS` no longer contains `"Service Worker/CacheStorage"`; `BROWSER_CAUTION_CACHE_DIRS` contains it; `rule_for_category("browser_service_worker").risk == RiskLevel::Caution`; `rule_for_category("app_updater_cache").risk == RiskLevel::Caution`.

- [ ] **Step 2: Run tests to verify failure**

Run: `cargo test --manifest-path apps/desktop/src-tauri/Cargo.toml path_guard rules::junk`
Expected: FAIL (missing functions / constants).

- [ ] **Step 3: Implement minimal pure-Rust matching in `path_guard.rs`, `rules/junk.rs`, `settings.rs`, `settings_store.rs`, `commands/data.rs`**

Key wildcard matcher logic (segment-based recursive/DP matcher with zero external crates and no backtracking blowup):
```rust
fn match_segment_glob(pattern: &str, text: &str) -> bool {
    let p: Vec<char> = pattern.chars().collect();
    let t: Vec<char> = text.chars().collect();
    let mut dp = vec![vec![false; t.len() + 1]; p.len() + 1];
    dp[0][0] = true;
    for i in 1..=p.len() {
        if p[i - 1] == '*' {
            dp[i][0] = dp[i - 1][0];
        }
        for j in 1..=t.len() {
            dp[i][j] = match p[i - 1] {
                '*' => dp[i - 1][j] || dp[i][j - 1],
                '?' => dp[i - 1][j - 1],
                ch => dp[i - 1][j - 1] && ch == t[j - 1],
            };
        }
    }
    dp[p.len()][t.len()]
}

fn match_path_segments(pat: &[&str], target: &[&str]) -> bool {
    let mut dp = vec![vec![false; target.len() + 1]; pat.len() + 1];
    dp[0][0] = true;
    for i in 1..=pat.len() {
        if pat[i - 1] == "**" {
            dp[i][0] = dp[i - 1][0];
        }
        for j in 1..=target.len() {
            dp[i][j] = if pat[i - 1] == "**" {
                dp[i - 1][j] || dp[i][j - 1]
            } else {
                dp[i - 1][j - 1] && match_segment_glob(pat[i - 1], target[j - 1])
            };
        }
    }
    // Match pattern against target itself OR any ancestor prefix of target.
    (0..=target.len()).any(|j| dp[pat.len()][j])
}
```

Reject bare wildcard rules in `validate_whitelist_pattern`: after `normalize_path_str`, strip leading `/` or `X:\` or `\\`; if empty OR every remaining segment consists solely of `*` / `?` / `**`, return `Err(SweepError::new(ErrorCode::SettingsInvalid, None, Some("wildcard_too_broad".into()), false))`. Also ensure `is_whitelisted` skips invalid bare-wildcard entries defensively even if hand-edited in `settings.json`.

Note on `path_guard::is_whitelisted`: when matching pattern segments against target segments, compare the normalized root prefix (Unix leading `/` or Windows drive letter `c:\` / UNC `\\`) first so Windows `c:\work\*\keep` does not accidentally match `d:\work\foo\keep`.

Also update `is_protected_path` with:
- macOS: `Library/IntelligencePlatform`, `Library/Passwords`, `Library/Application Support/com.apple.TCC`, `Library/Accounts`, `Library/Cookies`, plus prefix match for `Library/Group Containers/group.com.apple.siri` (with segment/dot boundary).
- Windows: `AppData\Roaming\Microsoft\Crypto`, `AppData\Local\Microsoft\Vault`, plus `AppData\Local\Packages\microsoft.windows.cloudexperiencehost`.

Update `settings_store::save` (and pass `is_windows` from `PlatformAdapter::os_kind()` in `commands/data.rs`) to call `validate_settings`, and update `add_whitelist` to call `validate_whitelist_pattern`.

- [ ] **Step 4: Run tests**

Run: `cargo test --manifest-path apps/desktop/src-tauri/Cargo.toml path_guard rules::junk settings`
Expected: PASS.

- [ ] **Step 5: Commit**

```bash
git add apps/desktop/src-tauri/src/domain/path_guard.rs apps/desktop/src-tauri/src/domain/settings.rs apps/desktop/src-tauri/src/domain/rules/junk.rs apps/desktop/src-tauri/src/infra/settings_store.rs apps/desktop/src-tauri/src/commands/data.rs
git commit -m "feat(guard): add cloud-sync exclusion, wildcard whitelist validation, and stricter junk protection"
```

---

### Task 3: Active Process Lock Rules & UNIX Socket Detection

**Files:**
- Create: `apps/desktop/src-tauri/src/domain/rules/process_locks.rs`
- Modify: `apps/desktop/src-tauri/src/domain/rules/mod.rs`
- Modify: `apps/desktop/src-tauri/src/infra/fs_safe.rs`
- Modify: `apps/desktop/src-tauri/src/infra/platform/mod.rs`
- Modify: `apps/desktop/src-tauri/src/infra/platform/macos.rs`
- Modify: `apps/desktop/src-tauri/src/infra/platform/windows.rs`
- Modify: `apps/desktop/src-tauri/src/infra/platform/linux.rs`

**Interfaces:**
- Produces:
  - `process_locks::RunningProcessInfo { name: String, exe_path: String }` (or keep `RunningProcess` in `domain/types.rs` / `process_locks.rs` so `domain` owns the struct!)
  - `process_locks::match_locked_apps(path: &str, procs: &[RunningProcessInfo], module: ModuleId, is_windows: bool) -> Vec<&'static str>`
  - `fs_safe::dir_has_active_socket(path: &Path) -> bool`
  - `PlatformAdapter::running_processes(&self) -> Vec<RunningProcessInfo>` (default calls `collect_running_processes()`)

- [ ] **Step 1: Write failing tests for `process_locks` and `dir_has_active_socket`**

In `domain/rules/process_locks.rs`:
- Chrome process (`"Google Chrome"` / `"chrome.exe"`) locks `.../Google/Chrome/Default/Cache` in `ModuleId::Junk`, returns `vec!["Chrome"]`.
- `"code"` does NOT match `"xcode"` executable name, and `"Code"` executable DOES lock `.../Code/Cache` and `.../Application Support/Code/...`.
- `"cargo"` / `"rustc"` locks `~/.cargo/registry/cache` and project `target` in `ModuleId::Dev`.
- `"pnpm"` / `"yarn"` / `"mise"` / `"uv"` lock their respective caches in `ModuleId::Dev`.
- `"claude"` / `"codex"` / `"gemini"` lock their matching `ModuleId::Ai` paths.

In `infra/fs_safe.rs` (Unix `#[cfg(unix)]` test using `std::os::unix::net::UnixListener::bind`):
- Creates temp dir with a bound socket file -> `dir_has_active_socket(dir.path()) == true`.
- Temp dir with regular files only -> `dir_has_active_socket(dir.path()) == false`.

- [ ] **Step 2: Run tests to verify failure**

Run: `cargo test --manifest-path apps/desktop/src-tauri/Cargo.toml process_locks dir_has_active_socket`
Expected: FAIL.

- [ ] **Step 3: Implement `process_locks.rs`, `dir_has_active_socket`, and `collect_running_processes`**

Keep `match_locked_apps` pure and deduplicated (preserving deterministic rule order).
In `dir_has_active_socket(path: &Path) -> bool`:
- On `#[cfg(unix)]`, walk `path` with `WalkDir::new(path).follow_links(false).max_depth(2)`, inspecting at most `2000` entries; return `true` on first entry where `entry.file_type().is_socket()`.
- On `#[cfg(not(unix))]`, return `false`.

- [ ] **Step 4: Run tests**

Run: `cargo test --manifest-path apps/desktop/src-tauri/Cargo.toml process_locks dir_has_active_socket`
Expected: PASS.

- [ ] **Step 5: Commit**

```bash
git add apps/desktop/src-tauri/src/domain/rules/process_locks.rs apps/desktop/src-tauri/src/domain/rules/mod.rs apps/desktop/src-tauri/src/infra/fs_safe.rs apps/desktop/src-tauri/src/infra/platform/
git commit -m "feat(locks): add process lock matching and shallow UNIX socket detection"
```

---

### Task 4: Allocated Disk Size & Hardlink Deduplication

**Files:**
- Modify: `apps/desktop/src-tauri/Cargo.toml`
- Modify: `apps/desktop/src-tauri/src/infra/scanner.rs`

**Interfaces:**
- Produces:
  - `SizeStats { pub allocated_bytes: u64, pub logical_bytes: u64 }`
  - `dir_size_stats_no_follow(path: &Path, cancel: &AtomicBool, visited: &mut u64, seen_inodes: &mut HashSet<(u64, u64)>) -> SizeStats`
  - `file_size_stats(path: &Path, meta: &std::fs::Metadata, seen_inodes: &mut HashSet<(u64, u64)>) -> SizeStats`
  - Preserves `dir_size_no_follow` delegating to `dir_size_stats_no_follow` with a local `HashSet` for backward compatibility with existing callers (`large`, `trash`, `uninstall`, etc.).

- [ ] **Step 1: Write failing Unix tests in `infra/scanner.rs`**

1. **Hardlink deduplication**: create `file_a` (4096 bytes of data) and `std::fs::hard_link(&file_a, &file_b)` inside a temp dir; assert `dir_size_stats_no_follow` counts `allocated_bytes` once (not twice) across both files while `logical_bytes` equals `8192` (or both tracked cleanly — specifically `allocated_bytes` must be strictly `< logical_bytes` and equal to single-file allocated size).
2. **Sparse file**: create a temp file, `set_len(10 * 1024 * 1024)` without writing blocks; assert `logical_bytes == 10 * 1024 * 1024` and `allocated_bytes < logical_bytes` (on APFS/ext4/tmpfs where sparse files are supported; guard assertion with `meta.blocks() * 512 < meta.len()` check).

- [ ] **Step 2: Run tests to verify failure**

Run: `cargo test --manifest-path apps/desktop/src-tauri/Cargo.toml scanner::tests`
Expected: FAIL.

- [ ] **Step 3: Implement `SizeStats`, Unix `blocks()*512` + `(dev, ino)` dedup, and Windows `GetCompressedFileSizeW`**

In `Cargo.toml`, add `"Win32_Storage_FileSystem"` to Windows `windows-sys` features.
In `infra/scanner.rs`:
```rust
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct SizeStats {
    pub allocated_bytes: u64,
    pub logical_bytes: u64,
}

pub fn file_size_stats(
    path: &Path,
    meta: &std::fs::Metadata,
    seen_inodes: &mut HashSet<(u64, u64)>,
) -> SizeStats {
    let logical = meta.len();
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        let alloc = {
            let b = meta.blocks().saturating_mul(512);
            if b == 0 && logical > 0 { logical } else { b }
        };
        if meta.nlink() > 1 {
            let key = (meta.dev(), meta.ino());
            if !seen_inodes.insert(key) {
                return SizeStats { allocated_bytes: 0, logical_bytes: logical };
            }
        }
        SizeStats { allocated_bytes: alloc, logical_bytes: logical }
    }
    #[cfg(windows)]
    {
        let _ = seen_inodes;
        let alloc = windows_compressed_size(path).unwrap_or(logical);
        SizeStats { allocated_bytes: alloc, logical_bytes: logical }
    }
    #[cfg(not(any(unix, windows)))]
    {
        let _ = (path, seen_inodes);
        SizeStats { allocated_bytes: logical, logical_bytes: logical }
    }
}
```
Note: on Unix, note the sparse edge case where a completely empty sparse file has `blocks() == 0 && logical > 0` — if we want real allocated bytes of `0` vs special virtual files, check `meta.blocks() == 0`: wait, on APFS a `set_len(10MB)` file literally has `blocks() == 0`! Better: return `meta.blocks().saturating_mul(512)` directly on Unix regular files (`meta.is_file()`), and only fall back to `logical` if `blocks()` is unsupported (which never happens on macOS/Linux local disks). That ensures sparse files accurately report `0` (or tiny header) rather than `10MB`!

- [ ] **Step 4: Run tests**

Run: `cargo test --manifest-path apps/desktop/src-tauri/Cargo.toml scanner::tests`
Expected: PASS.

- [ ] **Step 5: Commit**

```bash
git add apps/desktop/src-tauri/Cargo.toml apps/desktop/src-tauri/src/infra/scanner.rs
git commit -m "feat(scanner): compute allocated bytes with hardlink deduplication"
```

---

### Task 5: Upgrade `junk` and `dev` Modules with New Rules, Locks & SizeStats

**Files:**
- Modify: `apps/desktop/src-tauri/src/domain/rules/dev.rs`
- Modify: `apps/desktop/src-tauri/src/infra/platform/mod.rs`
- Modify: `apps/desktop/src-tauri/src/infra/platform/macos.rs`
- Modify: `apps/desktop/src-tauri/src/infra/platform/windows.rs`
- Modify: `apps/desktop/src-tauri/src/infra/modules/mod.rs`
- Modify: `apps/desktop/src-tauri/src/infra/modules/junk.rs`
- Modify: `apps/desktop/src-tauri/src/infra/modules/dev.rs`

**Interfaces:**
- Consumes: `SizeStats`, `dir_size_stats_no_follow`, `is_cloud_sync_path`, `match_locked_apps`, `dir_has_active_socket`, `BROWSER_CAUTION_CACHE_DIRS`
- Produces:
  - `ScanContext.running_procs: Vec<RunningProcessInfo>`
  - `PlatformAdapter::app_updater_cache_locations(&self) -> Vec<NamedLocation>`
  - `PlatformAdapter::rustup_toolchains(&self) -> Vec<(String, PathBuf, bool)>` (tuple: `(name, path, is_default)`)
  - Updated `junk::scan_locations` and `dev::scan_dev` emitting `logical_size_bytes`, `locked_by`, `has_active_socket`, `read_only` (for non-default `rustup` toolchains), and `skip_reason_key`.

- [ ] **Step 1: Write failing tests in `infra/modules/junk.rs` and `infra/modules/dev.rs`**

Tests with `tempfile::tempdir()`:
- `junk::scan_locations`:
  - `Service Worker/CacheStorage` is emitted with `category == "browser_service_worker"`, `risk == RiskLevel::Caution`, `selected == false`.
  - When `running_procs` includes `"Google Chrome"`, Chrome `Cache` is emitted with `locked_by == ["Chrome"]` and `selected == false` (even though `risk == Safe`).
  - `app_updater_cache` directory is emitted with `risk == RiskLevel::Caution`, `selected == false`.
- `dev::scan_dev`:
  - Depth 7 artifact (`root/a/b/c/d/e/f/node_modules` with `package.json`) is discovered; depth 8 is not.
  - Project inside `Dropbox/` is skipped via `is_cloud_sync_path`.
  - Non-default `rustup` toolchain is emitted with `risk == RiskLevel::Advanced`, `read_only == Some(true)`, `selected == false`; default toolchain is skipped.

- [ ] **Step 2: Run tests to verify failure**

Run: `cargo test --manifest-path apps/desktop/src-tauri/Cargo.toml modules::junk modules::dev`
Expected: FAIL.

- [ ] **Step 3: Implement upgrades**

- Add `running_procs: Vec<RunningProcessInfo>` to `ScanContext` (update `scan_service.rs` and any module unit tests constructing `ScanContext`).
- In `platform/macos.rs` & `platform/windows.rs`:
  - `dev_cache_locations`: add `uv cache`, `mise cache`, `SwiftPM` (macOS `Library/Caches/org.swift.swiftpm`), `Gradle caches` (`~/.gradle/caches`), `CoreSimulator Caches` (macOS `Library/Developer/CoreSimulator/Caches`).
  - `app_updater_cache_locations`: macOS `~/Library/Caches/*.ShipIt` & `~/Library/Application Support/*/pending` (depth 1); Windows `%LOCALAPPDATA%\*-updater\pending` (depth 1).
  - `rustup_toolchains`: parse `~/.rustup/toolchains/*` and detect default toolchain from `~/.rustup/settings.toml` (`default_toolchain = "..."`) — pure file read, no subprocess!
- In `modules/junk.rs`: maintain module-scoped `seen_inodes: HashSet<(u64, u64)>`, populate `logical_size_bytes`, run `match_locked_apps` + `dir_has_active_socket`, force `selected = false` when locked or socket present, scan `BROWSER_CAUTION_CACHE_DIRS` under `browser_service_worker` and `updater_locations` under `app_updater_cache`.
- In `modules/dev.rs`: bump `MAX_DEV_DEPTH` to `7`, prune `is_cloud_sync_path`, maintain module-scoped `seen_inodes`, populate `logical_size_bytes`, `locked_by`, `has_active_socket`, and emit non-default `rustup` toolchains as `read_only: Some(true)` + `RiskLevel::Advanced` + `skip_reason_key: Some("skip.defaultToolchain".into())`? (Use distinct `desc.devRustupToolchain` and leave `skip_reason_key: None` for non-default; skip default entirely.)

- [ ] **Step 4: Run tests**

Run: `cargo test --manifest-path apps/desktop/src-tauri/Cargo.toml modules::junk modules::dev`
Expected: PASS.

- [ ] **Step 5: Commit**

```bash
git add apps/desktop/src-tauri/src/domain/rules/dev.rs apps/desktop/src-tauri/src/infra/platform/ apps/desktop/src-tauri/src/infra/modules/ apps/desktop/src-tauri/src/services/scan_service.rs
git commit -m "feat(modules): deepen junk and dev scanners with locks, allocated sizes, and cloud-sync guard"
```

---

### Task 6: Implement New `ai` Module (`ModuleId::Ai`)

**Files:**
- Create: `apps/desktop/src-tauri/src/domain/rules/ai.rs`
- Modify: `apps/desktop/src-tauri/src/domain/rules/mod.rs`
- Create: `apps/desktop/src-tauri/src/infra/modules/ai.rs`
- Modify: `apps/desktop/src-tauri/src/infra/modules/mod.rs`
- Modify: `apps/desktop/src-tauri/src/infra/platform/mod.rs`
- Modify: `apps/desktop/src-tauri/src/infra/platform/macos.rs`
- Modify: `apps/desktop/src-tauri/src/infra/platform/windows.rs`

**Interfaces:**
- Produces:
  - `domain::rules::ai::AiRule` (`category`, `description_key`, `risk`, `read_only`)
  - `domain::rules::ai::rule_for_ai_category(category: &str) -> AiRule`
  - `domain::rules::ai::is_protected_ai_name(name: &str) -> bool` (protects `auth.json`, `credentials`, `settings.json`, `mcp.json`, `*.db`, `*.sqlite`, `*.key`, `models`)
  - `PlatformAdapter::ai_locations(&self) -> Vec<NamedLocation>`
  - `PlatformAdapter::ai_config_files(&self) -> Vec<PathBuf>`
  - `infra::modules::ai::scan_ai(ctx: &ScanContext, locations: &[NamedLocation], config_files: &[PathBuf], reporter: &mut ProgressReporter<'_>) -> Vec<ScanItem>`

- [ ] **Step 1: Write failing tests for `domain::rules::ai` and `infra::modules::ai`**

1. Pure domain tests:
   - `is_protected_ai_name` blocks `auth.json`, `settings.json`, `mcp.json`, `history.db`, `state.sqlite`, `models`.
   - `rule_for_ai_category("ai_temp")` is `Caution`, `read_only == false`.
   - `rule_for_ai_category("ai_orphan_config")` is `Advanced`, `read_only == true`.
   - `rule_for_ai_category("ai_worktree")` is `Advanced`, `read_only == false`.
2. Integration tests (`tempfile::tempdir()`):
   - `ai_temp` dir emits `selected: false`, `risk: Caution`, skips protected filenames (`auth.json`).
   - `ai_orphan_config`: mock JSON containing an MCP server `command: "/nonexistent/sweep-test-bin-xyz"` emits a `read_only: Some(true)` item; existing command like `/bin/sh` emits nothing.
   - Git linked worktree (using real `git init`, commit, branch, `git worktree add`):
     - Clean & merged worktree aged >14 days (or with `ctx.now_ms` set `+20 days`) -> listed as `ai_worktree`, `selected: false`, `risk: Advanced`.
     - Dirty worktree (untracked/modified file) -> skipped.
     - Unmerged branch worktree -> skipped.
     - Worktree with initialized submodule (or `.gitmodules` + non-empty subdir) -> skipped.
     - Worktree inside cloud-sync dir -> skipped.

- [ ] **Step 2: Run tests to verify failure**

Run: `cargo test --manifest-path apps/desktop/src-tauri/Cargo.toml rules::ai modules::ai`
Expected: FAIL.

- [ ] **Step 3: Implement `domain/rules/ai.rs` and `infra/modules/ai.rs`**

Key safety rules in `infra/modules/ai.rs`:
- **Git helper** (`run_git_readonly(dir: &Path, args: &[&str]) -> Option<String>`): spawns `Command::new("git")` with `.env("GIT_OPTIONAL_LOCKS", "0")`, `.args(["-C", ...])`, stdout piped, polls `try_wait()` up to `3s` timeout (kills child & returns `None` on timeout), returns `None` on non-zero exit or missing `git`.
- Linked worktree detection: directory contains a `.git` *file* (not directory) starting with `"gitdir:"`, is NOT inside `is_cloud_sync_path`, `idle_days >= 14`, `status --porcelain` is empty, `submodule status` is empty (or no `.gitmodules`), and `git branch --merged HEAD` / `git merge-base --is-ancestor HEAD <default-branch>` succeeds. If ANY check returns `None` or fails -> skip conservatively.
- AI locations (macOS & Windows): only probe paths that exist on disk; cover temp/cache/crash/log directories for Claude Code, Codex, Gemini CLI, OpenCode, Copilot, Antigravity, Cursor, Zed. Never return main chat DB or auth/settings files.
- All returned `ScanItem`s enforce `selected: false`.

- [ ] **Step 4: Run tests**

Run: `cargo test --manifest-path apps/desktop/src-tauri/Cargo.toml rules::ai modules::ai`
Expected: PASS.

- [ ] **Step 5: Commit**

```bash
git add apps/desktop/src-tauri/src/domain/rules/ai.rs apps/desktop/src-tauri/src/domain/rules/mod.rs apps/desktop/src-tauri/src/infra/modules/ai.rs apps/desktop/src-tauri/src/infra/modules/mod.rs apps/desktop/src-tauri/src/infra/platform/
git commit -m "feat(ai): add read-safe AI tool cache, guarded worktree, and orphan config scanner"
```

---

### Task 7: Wire `ScanService`, `CleanService` & `report_service` Markdown Export

**Files:**
- Modify: `apps/desktop/src-tauri/src/services/scan_service.rs`
- Modify: `apps/desktop/src-tauri/src/services/clean_service.rs`
- Modify: `apps/desktop/src-tauri/src/services/report_service.rs`
- Modify: `apps/desktop/src/lib/api.ts`
- Create: `apps/desktop/src/lib/markdown.ts`

**Interfaces:**
- Consumes: `ai::scan_ai`, `match_locked_apps`, `dir_has_active_socket`, `SkippedAppSummary`
- Produces:
  - `ScanService::run_scan_blocking` fetches `running_procs = adapter.running_processes()` once, handles `ModuleId::Ai`, guarantees `Mode::Quick` never scans `ModuleId::Ai`.
  - `CleanService::run_clean_blocking` blocks `item.read_only == Some(true)` with `ErrorCode::ProtectedPath`, checks `match_locked_apps` + `dir_has_active_socket`, skips with `ErrorCode::InUse`, aggregates `skipped_by_app` using primary `locked_by[0]`.
  - `report_service::format_markdown_report(&ScanReport) -> String` & `export_markdown_report(path, report)`.
  - `lib/api.ts`: `exportMarkdownReport`, `pickMarkdownReportSavePath`.
  - `lib/markdown.ts`: `formatScanReportMarkdown(report: ScanReport): string`.

- [ ] **Step 1: Write failing tests**

In `services/clean_service.rs`:
- `clean_start` with an item marked `read_only: Some(true)` returns `CleanItemStatus::Skipped` and `ErrorCode::ProtectedPath`.
- `clean_start` with `Mode::Quick` and `ModuleId::Ai` item returns `Skipped` and `ProtectedPath`.
- `clean_start` with item locked by `["Chrome", "Chrome Canary"]` skips with `ErrorCode::InUse` (`detail == Some("Chrome")`) and records `skipped_by_app` with one entry `{ app_name: "Chrome", item_count: 1, total_bytes: item.size_bytes }` (no double-counting).
In `services/report_service.rs`:
- `export_markdown_report` writes valid Markdown atomically containing header, module section, item path, size, risk, and lock reason.

- [ ] **Step 2: Run tests to verify failure**

Run: `cargo test --manifest-path apps/desktop/src-tauri/Cargo.toml clean_service report_service`
Expected: FAIL.

- [ ] **Step 3: Implement wiring and Markdown formatting**

Implement `ScanService`, `CleanService`, `report_service`, `lib/api.ts`, and `lib/markdown.ts`.
Keep `CleanService` backward-compatible with existing tests (update `running_exes` signature cleanly or add `running_procs: &[RunningProcessInfo]` parameter and update callers in `commands/clean.rs` and tests).

- [ ] **Step 4: Run `bash scripts/check.sh`**

Expected: PASS across Rust clippy, cargo test, contracts typecheck, desktop lint, vitest, and vite build.

- [ ] **Step 5: Commit**

```bash
git add apps/desktop/src-tauri/src/services/ apps/desktop/src-tauri/src/commands/clean.rs apps/desktop/src/lib/api.ts apps/desktop/src/lib/markdown.ts
git commit -m "feat(services): integrate ai module, read-only guard, skippedByApp summary, and markdown export"
```

---

### Task 8: Stitch Design Gate & Phase 1 Frontend Integration

> **Gate:** Per `AGENTS.md` §一, do NOT edit Vue feature views until the incremental designs below are generated and approved in Sweep's Stitch project (`https://stitch.google.com/projects/2327654676151931483`).

**Files:**
- Modify: `apps/desktop/src/stores/sweep.ts`
- Modify: `apps/desktop/src/features/deep/ModuleTabs.vue`
- Modify: `apps/desktop/src/features/deep/ResultTable.vue`
- Modify: `apps/desktop/src/features/deep/ActionBar.vue`
- Modify: `apps/desktop/src/features/deep/DeepWorkbench.vue`
- Modify: `apps/desktop/src/features/settings/SettingsDialog.vue`
- Modify: `apps/desktop/src/stores/sweep.test.ts`

- [ ] **Step 1: Complete Stitch UI design confirmation**
  Design & confirm on Stitch project `2327654676151931483`:
  1. 8-tab `ModuleTabs` including `AI 工具`
  2. `ResultTable` locked badge, active-socket badge, `readOnly` badge, logical vs allocated size tooltip
  3. Post-clean `skippedByApp` summary banner/toast
  4. `ActionBar` copy Markdown + export JSON/Markdown controls
  5. `SettingsDialog` wildcard whitelist hint & inline `SETTINGS_INVALID` feedback

- [ ] **Step 2: Write failing store tests in `apps/desktop/src/stores/sweep.test.ts`**
  Verify `ai` items default unchecked, `readOnly` items cannot be selected via `selectAll`, `skippedByApp` is surfaced on `cleanDone`, and `formatScanReportMarkdown` outputs clean Markdown.

- [ ] **Step 3: Implement store & Vue updates matching Stitch designs**
  Follow WKWebView discipline (`type="button"`, `-webkit-appearance: none; appearance: none;`, `tabular-nums`, `prefers-reduced-motion: reduce`, `plain()` for IPC).

- [ ] **Step 4: Run `bash scripts/check.sh` and perform visual screenshot verification**
  Expected: EXIT 0 + visual sign-off on light/dark themes and `zh-CN`/`en` locales.

- [ ] **Step 5: Commit**

```bash
git add apps/desktop/src/
git commit -m "feat(ui): add Phase 1 AI tab, lock indicators, skipped-by-app summary, and markdown controls"
```

---

## Self-Review Check

- **Spec coverage**: Allocated/hardlink size (Task 4), process & UNIX socket locks (Task 3 + 5 + 7), cloud-sync & wildcard whitelist (Task 2), `junk` Service Worker / updater / protected paths (Task 2 + 5), `ai` module with guarded worktree & orphan configs (Task 6), `dev` depth 7 + extra caches + `rustup` read-only + simulator cache (Task 5), Markdown export + copy (Task 1 + 7 + 8), Stitch gate (Task 8). Zero gaps.
- **Type consistency**: `ModuleId::Ai`, `SkippedAppSummary`, `logicalSizeBytes`, `lockedBy`, `hasActiveSocket`, `readOnly`, `skipReasonKey`, `skippedByApp`, `export_markdown_report`, `SizeStats`, `RunningProcessInfo` match across every task.
- **Placeholder check**: No `TBD`/`TODO` items; every non-trivial matcher/signature/command is specified.
