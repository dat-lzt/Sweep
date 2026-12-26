# Sweep v0.1.0 Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Build **Sweep** (`app.sweep.desktop`), a local-only, offline, cross-platform (macOS arm64/x64 + Windows x64, Linux stub) dual-mode system cleaner desktop app modeled after Pare's Monorepo, layered architecture, and Precision Dark/Light Utility design system.

**Architecture:** `pnpm` Monorepo with `@sweep/contracts` (shared IPC command names, event names, DTOs, error codes, and settings schema) and `@sweep/desktop` (Tauri 2 + Vue 3.5 + Pinia + Rust). Rust strictly enforces `commands -> services -> domain <- infra` with zero I/O and zero `tauri` dependencies in `domain/`. Vue strictly enforces `features -> components -> composables -> stores -> lib -> i18n + styles`. Quick Clean only scans and trashes `Safe` items; Deep Clean exposes 7 independent scan modules with server-side snapshot re-validation on clean execution.

**Tech Stack:** Node 20+, pnpm 10.5.2, TypeScript ~5.6.3, Vue 3.5, Pinia 2, Vite 6, Vitest 3, ESLint 9, Tauri 2, Rust 1.99+, `blake3`, `trash`, `sysinfo`, `walkdir`, `dirs`, `serde`, `serde_json`.

## Global Constraints

- App identifier: `app.sweep.desktop`, version: `0.1.0`, productName: `Sweep`.
- Pure local & offline: zero accounts, cloud sync, telemetry, auto-update, or background daemon processes.
- Window: `1080x720` default, `860x580` min, `acceptFirstMouse: true` on macOS, `title: "Sweep"`.
- Safety red lines:
  - Quick mode only allows `RiskLevel::Safe` and forces `DeleteStrategy::Trash`.
  - `Caution` and `Advanced` items are unchecked by default.
  - Permanent deletion requires explicit confirmation modal showing count and total bytes.
  - Trash module items are already in Trash/Recycle Bin; cleaning them calls permanent removal only after explicit confirmation.
  - `clean_start` never trusts frontend paths/risks/categories — it accepts only `{ generationId, scanGenerationId, mode, strategy, itemIds }` and re-validates every item from the server-side scan snapshot against `path_guard`, latest whitelist, `mode == Quick -> Safe only`, `sysinfo` running-process check, and `dedupe::validate_group_selection`.
  - Symlinks are never followed during recursive traversal or recursive deletion (`follow_links(false)`). Broken symlinks in `hygiene` use `remove_file` only.
  - Duplicate files enforce at least 1 kept copy per group in both frontend and backend.
  - Never attempt privilege escalation; return `PERMISSION_DENIED` so the user can reveal the path.
- Backend errors: structured `SweepError { code, module, detail, retryable }` with zero hardcoded Chinese strings.
- Bilingual parity: `zh-CN.json` and `en.json` keys must match exactly.
- IPC parity: `COMMANDS` in `packages/contracts/src/index.ts`, `commands.allow` in `apps/desktop/src-tauri/permissions/app.toml`, and `generate_handler![]` in `apps/desktop/src-tauri/src/lib.rs` must match identically (15 commands).
- WKWebView / WebView2 hygiene: `plain()` strips Vue proxies before `invoke()`; custom controls use `-webkit-appearance: none; appearance: none;`; every `<button>` has `type="button"`; `tabular-nums` for numbers; respect `prefers-reduced-motion: reduce`.
- Process priority: Unix `setpriority` (`nice +10`) via `#[cfg(unix)]`, Windows `BELOW_NORMAL_PRIORITY_CLASS` via `#[cfg(windows)]`.
- Do not modify, move, or depend on `/Users/lzt/Desktop/Pare`.

---

## File Structure Map

### Root & Governance
- `package.json`, `pnpm-workspace.yaml`, `.cargo/config.toml` (mirror for local dev, removed on CI runners like Pare)
- `AGENTS.md`, `DESIGN.md`, `README.md`
- `docs/prd/README.md`, `docs/prd/core/01-product-and-architecture.md`, `docs/prd/core/02-ipc-contract.md`
- `scripts/check.sh`, `scripts/make-dmg.sh`
- `.github/workflows/ci.yml`, `.github/workflows/release.yml`

### Shared Contracts (`packages/contracts/`)
- `package.json`, `tsconfig.json`, `src/index.ts`

### Rust Backend (`apps/desktop/src-tauri/`)
- `Cargo.toml`, `build.rs`, `tauri.conf.json`, `capabilities/default.json`, `permissions/app.toml`
- `icons/{32x32.png,128x128.png,128x128@2x.png,icon.png,icon.ico,icon.icns}`
- `src/main.rs`, `src/lib.rs`
- `src/domain/{mod.rs,error.rs,types.rs,settings.rs,history.rs,path_guard.rs,dedupe.rs}`
- `src/domain/rules/{mod.rs,junk.rs,dev.rs,uninstall.rs}`
- `src/infra/{mod.rs,fs_safe.rs,logger.rs,settings_store.rs,history_store.rs,scanner.rs,hasher.rs,trash_ops.rs}`
- `src/infra/platform/{mod.rs,macos.rs,windows.rs,linux.rs}`
- `src/infra/modules/{mod.rs,junk.rs,trash.rs,dev.rs,uninstall.rs,large.rs,duplicates.rs,hygiene.rs}`
- `src/services/{mod.rs,scan_service.rs,clean_service.rs,history_service.rs,report_service.rs}`
- `src/commands/{mod.rs,scan.rs,clean.rs,data.rs,system.rs}`
- `tests/integration_sweep.rs`

### Vue Frontend (`apps/desktop/`)
- `package.json`, `index.html`, `vite.config.ts`, `vitest.config.ts`, `eslint.config.js`, `tsconfig.json`
- `src/main.ts`, `src/App.vue`, `src/assets/mark.png`
- `src/styles/{tokens.css,base.css,components.css}`
- `src/i18n/{index.ts,messages/zh-CN.json,messages/en.json}`
- `src/lib/{api.ts,format.ts,errors.ts}`
- `src/stores/{settings.ts,sweep.ts}`
- `src/composables/{useThemeAndLocale.ts,useShortcuts.ts}`
- `src/components/{Icon.vue,Segmented.vue,Toggle.vue,DialogSheet.vue,ProgressBar.vue,EmptyState.vue,ConfirmPermanentModal.vue}`
- `src/features/quick/QuickWorkbench.vue`
- `src/features/deep/{DeepWorkbench.vue,ModuleTabs.vue,ResultTable.vue,FilterRail.vue,ActionBar.vue}`
- `src/features/history/HistoryDialog.vue`
- `src/features/settings/SettingsDialog.vue`
- `src/features/about/AboutDialog.vue`
- `src/lib/format.test.ts`, `src/lib/errors.test.ts`, `src/stores/sweep.test.ts`, `src/i18n/parity.test.ts`

---

### Task 1: Monorepo Scaffold, Shared Contracts, Docs, Scripts & Icons

**Files:**
- Create: `pnpm-workspace.yaml`, `package.json`, `.cargo/config.toml`
- Create: `AGENTS.md`, `DESIGN.md`, `README.md`, `docs/prd/README.md`, `docs/prd/core/01-product-and-architecture.md`, `docs/prd/core/02-ipc-contract.md`
- Create: `packages/contracts/{package.json,tsconfig.json,src/index.ts}`
- Create: `scripts/{check.sh,make-dmg.sh}`, `.github/workflows/{ci.yml,release.yml}`
- Create: `apps/desktop/{package.json,index.html,vite.config.ts,vitest.config.ts,eslint.config.js,tsconfig.json}`
- Create: `apps/desktop/src-tauri/{Cargo.toml,build.rs,tauri.conf.json,capabilities/default.json,permissions/app.toml}`
- Create: `apps/desktop/src-tauri/icons/*` and `apps/desktop/src/assets/mark.png`

**Interfaces:**
- Produces: `@sweep/contracts` exporting `COMMANDS` (15 commands), `EVENTS` (5 events), `Mode`, `ModuleId`, `RiskLevel`, `DeleteStrategy`, `MatchConfidence`, `KeepStrategy`, `Appearance`, `Language`, `ErrorCode`, `SweepError`, `SettingsV1`, `ScanItem`, `ModuleSummary`, `CleanItemResult`, `CleanHistoryEntry`, `CleanHistoryItem`, `SystemInfo`, `ScanReport`, `defaultSettings()`, `normalizeSettings()`, `isSweepError()`.

- [ ] **Step 1: Create root workspace configs, governance docs, PRD, CI workflows, and scripts**
  Define exact 15 IPC commands in `packages/contracts/src/index.ts`: `scan_start`, `scan_cancel`, `clean_start`, `clean_cancel`, `load_settings`, `save_settings`, `reset_settings`, `load_history`, `clear_history`, `add_whitelist`, `remove_whitelist`, `reveal_path`, `open_trash`, `export_report`, `system_info`.
- [ ] **Step 2: Generate crisp Sweep geometric icons (32, 128, 256, 512, ICO, ICNS) using Python stdlib/zlib (no external deps needed)**
  Ensure dark obsidian rounded-square icon with crisp indigo/cyan sweeping diagonal bars. Copy 128px PNG to `apps/desktop/src/assets/mark.png`.
- [ ] **Step 3: Create `apps/desktop` configs and `src-tauri` manifest/capabilities/permissions**
  Verify `Cargo.toml` dependencies compile cleanly on macOS and remain cross-platform (`#[cfg(target_os = "macos")]` for `objc2*`, `#[cfg(unix)]` for `libc`, `#[cfg(windows)]` for `windows-sys`).
- [ ] **Step 4: Run `pnpm install` (with network if needed) and `pnpm --filter @sweep/contracts typecheck`**
  Expected: PASS (exit 0).
- [ ] **Step 5: Commit Task 1**
  `git commit -m "chore: scaffold Sweep monorepo, contracts, docs, and CI"`

---

### Task 2: Rust Pure Domain Layer (`domain/`) & Unit Tests

**Files:**
- Create: `apps/desktop/src-tauri/src/domain/{mod.rs,error.rs,types.rs,settings.rs,history.rs,path_guard.rs,dedupe.rs}`
- Create: `apps/desktop/src-tauri/src/domain/rules/{mod.rs,junk.rs,dev.rs,uninstall.rs}`

**Interfaces:**
- Produces:
  - `SweepError::new(code, module, detail, retryable)`, `ErrorCode` (13 variants matching `contracts`).
  - `Mode`, `ModuleId`, `RiskLevel`, `DeleteStrategy`, `MatchConfidence`, `KeepStrategy`, `ScanItem`, `ModuleSummary`, `CleanItemStatus`, `CleanItemResult`, `CleanHistoryEntry`, `CleanHistoryItem`, `SystemInfo`, `ScanReport`.
  - `SettingsV1`, `normalize_settings(raw: SettingsV1) -> SettingsV1`.
  - `path_guard::PathContext`, `GuardDecision { Allowed, Blocked(ErrorCode, String) }`, `normalize_path_str(raw: &str, is_windows: bool) -> String`, `check_path(ctx: &PathContext, path: &str, module: ModuleId, is_symlink: bool, target_exists: bool) -> GuardDecision`, `is_sensitive_browser_relpath(rel: &str) -> bool`, `is_protected_path(ctx: &PathContext, path: &str, module: ModuleId) -> bool`, `is_whitelisted(whitelist: &[String], path: &str, is_windows: bool) -> bool`.
  - `dedupe::select_keep_index(items: &[&ScanItem], strategy: KeepStrategy) -> Option<usize>`, `dedupe::validate_group_selection(group_items: &[&ScanItem], selected_ids: &HashSet<String>) -> Result<(), SweepError>`.
  - `rules::junk::browser_sensitive_names()`, `rules::junk::junk_rules_for(os_kind) -> Vec<JunkRule>`.
  - `rules::dev::is_dev_artifact_dir(name: &str, has_project_marker: bool) -> Option<DevArtifactRule>`, `rules::dev::project_markers_for(artifact: &str) -> &'static [&'static str]`.
  - `rules::uninstall::match_residual_score(app: &InstalledApp, candidate_name: &str) -> Option<MatchConfidence>`.

- [ ] **Step 1: Write domain modules with full unit tests inside `#[cfg(test)] mod tests`**
  Cover: macOS & Windows protected paths, root/home/ssh/gnupg/aws/kube/Desktop/Documents/Pictures direct protection, browser Bookmarks/Cookies/Login Data/History/key4.db/logins.json blocking, parent/child path boundary safety (e.g. `/Users/alice/foo` must NOT match `/Users/alice/foobar`), whitelist matching, symlink blocking outside `hygiene`, duplicate keep-oldest/newest/shallowest & rejecting full-group deletion, `uninstall` exact vs fuzzy scoring, `dev` `build` marker check, `settings` normalization clamping, `SweepError` camelCase JSON serialization.
- [ ] **Step 2: Create minimal `src/main.rs` and `src/lib.rs` stubs (or wire domain module only in `lib.rs` temporarily) and run `cargo test --lib domain`**
  Expected: PASS (0 failures).
- [ ] **Step 3: Commit Task 2**
  `git commit -m "feat(domain): add pure Sweep rules, path guard, dedupe, and unit tests"`

---

### Task 3: Rust Infrastructure Layer (`infra/`) & 7 Independent Scan Modules

**Files:**
- Create: `apps/desktop/src-tauri/src/infra/{mod.rs,fs_safe.rs,logger.rs,settings_store.rs,history_store.rs,scanner.rs,hasher.rs,trash_ops.rs}`
- Create: `apps/desktop/src-tauri/src/infra/platform/{mod.rs,macos.rs,windows.rs,linux.rs}`
- Create: `apps/desktop/src-tauri/src/infra/modules/{mod.rs,junk.rs,trash.rs,dev.rs,uninstall.rs,large.rs,duplicates.rs,hygiene.rs}`

**Interfaces:**
- Consumes: `domain::*`.
- Produces:
  - `fs_safe::atomic_write_json<T: Serialize>(path: &Path, value: &T) -> Result<(), SweepError>`, `fs_safe::remove_symlink_only(path: &Path) -> Result<(), SweepError>`, `fs_safe::is_symlink(path: &Path) -> bool`, `fs_safe::set_low_priority()`.
  - `settings_store::{load, save, reset}(data_dir: &Path) -> Result<SettingsV1, SweepError>`.
  - `history_store::{load, append, clear}(data_dir: &Path, max_entries: usize) -> Result<Vec<CleanHistoryEntry>, SweepError>`.
  - `platform::PlatformAdapter` + `platform::current_adapter() -> Box<dyn PlatformAdapter>` providing `os_kind()`, `home_dir()`, `data_dir()`, `default_scan_roots()`, `default_dev_roots()`, `trash_dirs()`, `junk_locations()`, `dev_cache_locations()`, `installed_apps()`, `residual_dirs()`, `running_exe_paths()`, `reveal_path()`, `open_trash()`.
  - `scanner::{dir_size_no_follow, walk_files_no_follow, now_epoch_ms, file_mtime_ms}`.
  - `hasher::{partial_hash_blake3, full_hash_blake3, find_duplicate_groups}` (size -> 64KB head+tail -> full BLAKE3).
  - `trash_ops::{move_to_trash, remove_permanent_no_follow}`.
  - 7 adapters under `infra/modules/*` each exposing `scan(ctx: &ScanContext, ...) -> Result<Vec<ScanItem>, SweepError>` where `ScanContext` carries `cancel: Arc<AtomicBool>`, `guard: PathContext`, `settings: SettingsV1`, `roots: Vec<PathBuf>`, `on_progress`, and `on_items`.

- [ ] **Step 1: Implement `fs_safe`, `logger`, `settings_store`, `history_store`, `platform/*`**
  Use `sysinfo` to collect running executable paths; implement `macos.rs` (`~/Library/*`, `/Applications`, `~/Applications`, `Info.plist` bundle ID parsing without external plist dep — minimal XML regex/tag parser for `CFBundleIdentifier` / `CFBundleName` / `CFBundleShortVersionString`, `open -R` / `open ~/.Trash`), `windows.rs` (`AppData/Local/Temp`, PowerShell/reg uninstall query fallback, `explorer /select,`), and `linux.rs` stub.
- [ ] **Step 2: Implement `scanner`, `hasher`, `trash_ops` and all 7 module adapters**
  Ensure every module respects `cancel` flag, never follows symlinks, excludes protected/whitelisted paths via `path_guard`, sets `RiskLevel` and default `selected` (`Safe` -> true, `Caution`/`Advanced` -> false, `fuzzy` uninstall -> false, `duplicates` -> only non-kept copies selected using `settings.default_keep_strategy`).
- [ ] **Step 3: Check compilation with `cargo check --manifest-path apps/desktop/src-tauri/Cargo.toml`**
  Expected: PASS with zero errors.
- [ ] **Step 4: Commit Task 3**
  `git commit -m "feat(infra): add platform adapters, BLAKE3 hasher, trash ops, and 7 scan modules"`

---

### Task 4: Rust Services, Commands, Tauri Wiring & Integration Tests

**Files:**
- Create: `apps/desktop/src-tauri/src/services/{mod.rs,scan_service.rs,clean_service.rs,history_service.rs,report_service.rs}`
- Create: `apps/desktop/src-tauri/src/commands/{mod.rs,scan.rs,clean.rs,data.rs,system.rs}`
- Modify: `apps/desktop/src-tauri/src/lib.rs`, `apps/desktop/src-tauri/src/main.rs`
- Create: `apps/desktop/src-tauri/tests/integration_sweep.rs`

**Interfaces:**
- Consumes: `domain::*`, `infra::*`.
- Produces: 15 registered Tauri IPC commands matching `@sweep/contracts` and `permissions/app.toml`:
  `scan_start`, `scan_cancel`, `clean_start`, `clean_cancel`, `load_settings`, `save_settings`, `reset_settings`, `load_history`, `clear_history`, `add_whitelist`, `remove_whitelist`, `reveal_path`, `open_trash`, `export_report`, `system_info`.
- Events emitted (throttled `<= 15 msg/s` for progress, `<= 100 items` or `150ms` for batches):
  `sweep://scan-progress`, `sweep://scan-item-batch`, `sweep://scan-done`, `sweep://clean-progress`, `sweep://clean-done`.

- [ ] **Step 1: Implement `scan_service`, `clean_service`, `history_service`, `report_service`**
  `scan_service` stores authoritative `ScanSnapshot { generation_id, mode, items_by_id, duplicate_groups }` in memory.
  `clean_service` resolves `itemIds` exclusively from `ScanSnapshot`, enforces:
  1. `mode == Quick` rejects non-`Safe` items and forces `DeleteStrategy::Trash`.
  2. Latest settings whitelist & `path_guard::check_path` re-check.
  3. `duplicates` group check (`dedupe::validate_group_selection`) prevents deleting all copies in any group even if frontend sends all IDs.
  4. `trash` module items call `remove_permanent_no_follow` directly (not `move_to_trash`).
  5. Running process match marks item `skipped` with `code: IN_USE`.
  6. Single-item failure never aborts the batch; summary appended to `history_store`.
- [ ] **Step 2: Implement thin `commands/*` and wire `lib.rs` + macOS Dock icon + `main.rs`**
- [ ] **Step 3: Write `tests/integration_sweep.rs` covering all spec scenarios**
  - Mixed cache + browser sensitive files (`Bookmarks`, `Cookies`, `Login Data`, `History`, `key4.db`, `logins.json`) -> sensitive files excluded.
  - Developer artifacts (`node_modules`, `target`, `build` with/without `build.gradle`).
  - Three-stage `BLAKE3` duplicate detection + attempting to delete all copies in a group blocked by `clean_service`.
  - Empty dir & broken symlink detection; symlink pointing to an external decoy file/dir NEVER deletes external target.
  - Quick mode rejects `Caution`/`Advanced` items and enforces `Trash`.
  - Cancellation flag stops scan cleanly.
  - Atomic settings/history persistence round-trip.
- [ ] **Step 4: Run `cargo clippy --manifest-path apps/desktop/src-tauri/Cargo.toml --all-targets -- -D warnings && cargo test --manifest-path apps/desktop/src-tauri/Cargo.toml`**
  Expected: PASS (0 warnings, 0 failures).
- [ ] **Step 5: Commit Task 4**
  `git commit -m "feat(backend): add scan/clean services, IPC commands, and integration tests"`

---

### Task 5: Vue 3.5 Frontend, Dual Modes, Dialogs, i18n & Vitest

**Files:**
- Create: `apps/desktop/src/styles/{tokens.css,base.css,components.css}`
- Create: `apps/desktop/src/i18n/{index.ts,messages/zh-CN.json,messages/en.json}`
- Create: `apps/desktop/src/lib/{api.ts,format.ts,errors.ts}`
- Create: `apps/desktop/src/stores/{settings.ts,sweep.ts}`
- Create: `apps/desktop/src/composables/{useThemeAndLocale.ts,useShortcuts.ts}`
- Create: `apps/desktop/src/components/{Icon.vue,Segmented.vue,Toggle.vue,DialogSheet.vue,ProgressBar.vue,EmptyState.vue,ConfirmPermanentModal.vue}`
- Create: `apps/desktop/src/features/quick/QuickWorkbench.vue`
- Create: `apps/desktop/src/features/deep/{DeepWorkbench.vue,ModuleTabs.vue,ResultTable.vue,FilterRail.vue,ActionBar.vue}`
- Create: `apps/desktop/src/features/{history/HistoryDialog.vue,settings/SettingsDialog.vue,about/AboutDialog.vue}`
- Create: `apps/desktop/src/{App.vue,main.ts}`
- Create: `apps/desktop/src/{lib/format.test.ts,lib/errors.test.ts,stores/sweep.test.ts,i18n/parity.test.ts}`

**Interfaces:**
- Consumes: `@sweep/contracts`.
- Produces: Complete dual-mode single-window UI with Obsidian Slate / Crisp Paper Tool dual themes, `zh-CN` / `en` parity, `plain()` IPC marshalling, keyboard shortcuts (`Esc` closes modals, `Cmd/Ctrl+R` triggers scan when idle), permanent-delete / trash-empty confirmation dialog.

- [ ] **Step 1: Write styles (`tokens.css` matching Pare exactly, `base.css`, `components.css`), i18n (`zh-CN.json`, `en.json`), and `lib/{api,format,errors}.ts`**
- [ ] **Step 2: Write `stores/{settings,sweep}.ts` and `composables/*`**
  Ensure duplicate selection enforces at least 1 kept copy per group in UI too; trash module cleaning triggers explicit confirmation modal; quick mode hides checkboxes, risk filters, and permanent delete.
- [ ] **Step 3: Write atomic `components/*`, `QuickWorkbench`, `DeepWorkbench` + subcomponents, `HistoryDialog`, `SettingsDialog`, `AboutDialog`, `App.vue`, `main.ts`**
- [ ] **Step 4: Write Vitest tests (`format.test.ts`, `errors.test.ts`, `sweep.test.ts`, `parity.test.ts`)**
  Test byte/percent/relative-time/path-truncation formatting, error code mapping, dual-mode state transitions & duplicate keep-one guard in `sweep` store, and exact `zh-CN`/`en` key parity.
- [ ] **Step 5: Run `pnpm --filter @sweep/desktop lint && pnpm --filter @sweep/desktop test && pnpm --filter @sweep/desktop build`**
  Expected: PASS (0 errors, 0 failures).
- [ ] **Step 6: Commit Task 5**
  `git commit -m "feat(frontend): add dual-mode Vue workbench, dialogs, dual theme, and tests"`

---

### Task 6: Full Quality Gate, Desktop Build Check & GitHub Sync

- [ ] **Step 1: Run `bash scripts/check.sh`**
  Expected: contract parity (15 IPC commands), i18n parity, `cargo clippy -D warnings`, `cargo test`, `@sweep/contracts typecheck`, `eslint`, `vitest`, `vite build` all PASS.
- [ ] **Step 2: Verify Tauri macOS debug binary compiles cleanly (`cargo build --manifest-path apps/desktop/src-tauri/Cargo.toml`)**
  Expected: exit 0.
- [ ] **Step 3: Commit any final fixes and push `main` to `origin`**
  Run `git status`, `git log --oneline`, and `git push origin main` (with user-approved sandbox bypass if needed).
- [ ] **Step 4: Update steps and report verified results to user**
