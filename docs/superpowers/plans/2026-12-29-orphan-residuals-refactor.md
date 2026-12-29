# Orphan Residuals Refactor Implementation Plan

> Scope: Refactor `ModuleId::Uninstall` inside Deep Clean (`W4`) from listing installed apps + live data dirs to scanning **orphaned leftovers of uninstalled apps only** (zero overlap with `junk` `Caches`/`Logs` and zero overlap with `W8` AppsWorkbench). No IPC command changes.

## Tasks
1. **Pure Domain Rules (`domain/rules/uninstall.rs`)**:
   - Add `ORPHAN_MIN_IDLE_DAYS = 7`, `is_third_party_bundle_id`, `strip_residual_suffix`, `is_protected_orphan_name`, and `classify_orphan_residual`.
   - Keep `InstalledApp` and `match_residual_confidence` intact for `W8`.
   - Add unit tests covering Apple/group/vendor protection, bundle IDs, `.savedState`, `.plist`, installed app matching, running process matching, and fuzzy plain folder names.
2. **Platform Adapters (`infra/platform/{mod,macos,windows}.rs`)**:
   - Add `PlatformAdapter::orphan_residual_dirs` (macOS excludes `Caches`/`Logs`; Windows uses `AppData\Local`/`Roaming`).
   - Add `PlatformAdapter::known_apps_for_orphan_check` (macOS covers `/Applications` depth-2, `~/Applications` depth-2, `Utilities`, `/System/Applications`, `/System/Library/CoreServices`).
3. **Orphan Scanner (`infra/modules/uninstall.rs` + `services/scan_service.rs`)**:
   - Replace `scan_uninstall` with `scan_orphan_residuals` (never emits `installed_app`, skips symlinks, enforces `ORPHAN_MIN_IDLE_DAYS`, always `selected: false`, `Caution` for reverse-DNS / `Advanced` for fuzzy names).
   - Add unit tests verifying zero installed apps emitted, `< 7d` skipped, running app skipped, and reverse-DNS vs fuzzy risk grading.
4. **Frontend Copy, Summary & UI Smoke**:
   - Update `zh-CN.json` / `en.json` (`应用残留` / `App Residuals`, `desc.orphanResidualExact`, `desc.orphanResidualFuzzy`, `deep.rail.uninstallNotice`).
   - Re-include `"uninstall"` in `ModuleTabs.vue` `totalReviewBytes` (no longer inflated by installed apps).
   - Update `scripts/ui-smoke.mjs` fixture & assertions.
5. **Verification & KB Closeout**:
   - Run `bash scripts/check.sh` and `node scripts/ui-smoke.mjs`, inspect `W4` Dark/Light screenshots.
   - Flip KB spec `status` to `implemented` and run `./bin/kb check`.
