# Sweep Phase 2 Implementation Plan: Unified 5-Tab Shell, Apps Workbench, Startup Manager & DiskMap Treemap

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Upgrade Sweep's shell to the unified 5-pillar navigation (`清理 | 软件 | 优化 | 分析 | 状态`) and ship Phase 2 end-to-end across macOS and Windows: `CapabilitySupport` + FDA permission guidance, Software Uninstall workbench (icons, architecture badge, size, last-used/install dates, drag-to-uninstall, `full`/`dataOnly`, `keepPreferences`), Startup/Background items manager (3-state control + orphan cleanup), and interactive Squarified Treemap Disk Analyzer (lower-bound `≥` notation, `Current Folder / Largest Files`, type breakdown, >1 GB growth delta, multi-select move to Trash).

**Architecture:** Extends the existing Rust unidirectional backend (`commands/ → services/ → domain/ ← infra/`) and Vue 3.5 frontend (`features/ → components/ → composables/ → stores/ → lib/ → i18n/ + styles/`). Adds 4 pure domain modules (`capabilities`, `apps`, `startup`, `diskmap`), platform trait extensions, 3 snapshot-validated services (`apps_service`, `startup_service`, `diskmap_service`), and new Vue views aligned with Stitch `W8` (`node_12338281807154839691`) and `W10` (`node_16041069385392675599`).

**Tech Stack:** Tauri 2, Vue 3.5, Pinia, TypeScript, Rust 2021 (`blake3`, `dirs`, `serde`, `serde_json`, `sysinfo` 0.33, `trash` 5, `walkdir` 2, `libc` 0.2 Unix, `windows-sys` 0.59 Windows), Vitest, `bash scripts/check.sh`.

## Global Constraints

- Keep application name `Sweep`, identifier `app.sweep.desktop`, events `sweep://*`, packages `@sweep/*`.
- Phase 2 stays **100% offline, default zero background daemon, zero privilege escalation**.
- All deletions default to Trash; `dataOnly` uninstall MUST assert `app.install_path` is never deleted; Treemap Trash MUST run through `path_guard::check_path` and server snapshot IDs.
- Protected system/security startup items stay `readOnly`; never touch `/Library/LaunchDaemons` or HKLM system keys without privilege.
- Honest degradation via `CapabilitySupport` and `PermissionStatus`; macOS missing FDA reports `isLowerBound: true` (`≥`) with non-blocking bottom banner.
- Rust layering: `commands/ → services/ → domain/ ← infra/` (`domain/` zero `tauri` / I/O).
- Vue layering: `features/ → components/ → composables/ → stores/ → lib/ → i18n/ + styles/`.
- `zh-CN.json` and `en.json` key sets strictly identical; zero hardcoded Chinese error strings in Rust.
- All `<button>` elements explicit `type="button"`; custom controls `-webkit-appearance: none; appearance: none;`; numbers use `tabular-nums`; `prefers-reduced-motion: reduce`; IPC payloads via `plain()`.
- Gate: `bash scripts/check.sh` must exit 0.

---

### Task Decomposition

- **Task 1: Contracts, Domain Types & Four-Way IPC Sync**
  - Files: `packages/contracts/src/index.ts`, `apps/desktop/src-tauri/permissions/app.toml`, `apps/desktop/src-tauri/src/lib.rs`, `docs/contracts/02-ipc-contract.md`, `apps/desktop/src-tauri/src/domain/{mod,capabilities,apps,startup,diskmap}.rs`, `apps/desktop/src/i18n/messages/{zh-CN,en}.json`.
  - Add 13 IPC commands (`get_capabilities`, `open_system_settings`, `apps_list`, `apps_inspect_drop`, `apps_residuals`, `apps_uninstall`, `startup_list`, `startup_set_enabled`, `startup_remove_orphan`, `diskmap_scan_start`, `diskmap_scan_cancel`, `diskmap_trash_items`, `diskmap_largest_files`), 2 events (`sweep://diskmap-progress`, `sweep://diskmap-done`), and aligned i18n keys (total 29 IPC commands).
  - Verify `bash scripts/check.sh` passes with temporary empty command handlers.

- **Task 2: Pure Domain Logic (Treemap Layout, Delta, App Protection & Startup Rules)**
  - Files: `domain/diskmap.rs`, `domain/apps.rs`, `domain/startup.rs`, `domain/capabilities.rs`.
  - Squarified Treemap layout (area conservation, zero overlap, small-node tail aggregation `otherCount`), `classify_file_kind(ext)`, `compute_growth_deltas(prev, curr, 1 GiB)`.
  - App sorting (`name | size | lastUsed | installed`), architecture enum (`arm64 | x86_64 | universal | x64 | unknown`), sibling-product & security-app protection predicates, `dataOnly` exclusion guard.
  - Startup 3-state classification (`controllable | systemManaged | readOnly`) and orphan predicate.
  - TDD unit tests covering all edge cases (empty inputs, single node, zero-size nodes, protected sibling/AV apps, >1 GiB delta threshold).

- **Task 3: Platform Inspectors (`CapabilityInspector`, `AppInventory`, `StartupManager`)**
  - Files: `infra/platform/{mod,macos,windows,linux}.rs`, `infra/app_icon_cache.rs` (local PNG cache keyed by path+mtime+size, safe fallback to `None`).
  - macOS: FDA probe (non-prompting read check on protected path), `open x-apple.systempreferences:com.apple.preference.security?Privacy_AllFiles`, `/Applications` + `~/Applications` + `/Volumes/*/Applications` + optional `Info.plist` arch detection (`lipo`/Mach-O header reader — pure Rust, zero shell) + `kMDItemLastUsedDate` (optional `mdls` read-only with timeout) + Homebrew cask receipt metadata + `~/Library/LaunchAgents` / `/Library/LaunchAgents` / `/Library/LaunchDaemons` (read-only).
  - Windows: Registry uninstall enumeration (read-only), `Program Files` / `%LOCALAPPDATA%\Programs`, `HKCU\...\Run` / `Startup` folder / read-only `schtasks` or system-managed items.
  - Unit tests using synthetic temp `.app` bundles, Mach-O magic bytes, mock plists, and fake LaunchAgent directories.

- **Task 4: Concurrent Disk Analyzer (`infra/diskmap_scanner.rs` & `infra/diskmap_store.rs`)**
  - Controlled concurrency (`min(available_parallelism, 4)`), `follow_links(false)` + `.follow_root_links(false)`, shared `(dev, ino)` hardlink dedup, allocated block sizes, `EPERM` → `is_lower_bound = true`, throttled progress (≤15 msg/s), cancellation token, atomic JSON snapshot store (`diskmap-snapshots.json`, max 10 entries).
  - Unit + `tempfile` integration tests for hardlinks, symlink exclusion, cancellation, and delta persistence.

- **Task 5: Snapshot-Validated Services & Commands**
  - Files: `services/{apps_service,startup_service,diskmap_service}.rs`, `commands/{capabilities,apps,startup,diskmap}.rs`.
  - Enforce server-side snapshot IDs on `apps_uninstall`, `startup_set_enabled`, `startup_remove_orphan`, and `diskmap_trash_items`.
  - Enforce `dataOnly` never deletes `install_path`; protected system/security startup items return `PROTECTED_PATH`; Treemap Trash routes through `path_guard::check_path` + `move_to_trash`.
  - Integration tests covering tampered IDs, `dataOnly` protection, `readOnly` startup rejection, and protected path rejection in `diskmap_trash_items`.

- **Task 6: Unified 5-Tab Shell, FDA Banner & Frontend Stores**
  - Files: `apps/desktop/src/App.vue`, `apps/desktop/src/stores/{shell,apps,startup,diskmap}.ts`, `apps/desktop/src/lib/api.ts`, `apps/desktop/src/components/{FdaBanner,ComingSoonView}.vue`.
  - Upgrade topbar to `清理 | 软件 | 优化 | 分析 | 状态` (`清理` keeps `一键 / 深度` toggle neatly inside its view; `优化` & `状态` show clean placeholder pointing to Phase 3 until Phase 3 ships).
  - Non-blocking bottom `FdaBanner` with dismiss state + `open_system_settings`.
  - Vitest tests for stores (navigation, sorting, multi-select, FDA dismiss).

- **Task 7: Software Workbench (`W8`) & DiskMap Treemap (`W10`) Views + Verification**
  - Files: `features/apps/{AppsWorkbench,AppListView,StartupListView,UninstallModal}.vue`, `features/diskmap/{DiskMapWorkbench,TreemapCanvas,DiskSidebar}.vue`, `styles/components.css`.
  - Build pure SVG/HTML Squarified Treemap with hover tooltip, click drill-down, breadcrumb trail, `当前目录 / 最大文件` toggle, `多选` Trash flow (with confirmation dialog), drag-and-drop `.app` inspection on `AppsWorkbench`.
  - Run `bash scripts/check.sh`, perform whole-branch independent review, and verify screenshots on macOS (`1080×720` & `860×580`, dark/light, `zh-CN`/`en`).
