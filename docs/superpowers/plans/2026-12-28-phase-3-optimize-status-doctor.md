# Sweep Phase 3 Implementation Plan: Optimize, Status Dashboard, Processes, Opt-in Tray & Local Doctor

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development to implement this plan task-by-task.

**Goal:** Ship Phase 3 end-to-end across macOS and Windows: `优化` (user-mode reversible maintenance with VPN/audio/display/BT pre-flight guards), `状态` (8-card telemetry dashboard, health score 0–100, searchable/sortable process manager, stale dev process review), opt-in system tray (`trayEnabled: false` by default), and local sanitized Doctor diagnostic report, matching Stitch `W9` (`node_15330002378116968541`) and `W11` (`node_12922103843451151551`).

**Architecture:** Extends the existing Rust unidirectional backend (`commands/ → services/ → domain/ ← infra/`) and Vue 3.5 frontend (`features/ → components/ → composables/ → stores/ → lib/ → i18n/ + styles/`). Adds 3 pure domain modules (`optimize`, `status`, `doctor`), platform adapters for telemetry/optimization/process control, 3 services (`optimize_service`, `status_service`, `doctor_service`), opt-in tray support, and `W9`/`W11` views.

**Tech Stack:** Tauri 2, Vue 3.5, Pinia, TypeScript, Rust 2021 (`sysinfo` 0.33, `dirs`, `serde`, `serde_json`, `libc` 0.2 Unix, `windows-sys` 0.59 Windows), Vitest, `bash scripts/check.sh`.

## Global Constraints

- Phase 3 stays **100% offline, zero privilege escalation, default `trayEnabled: false`** (closing main window exits completely unless user enables tray).
- `trafficTrackingEnabled` defaults to `false`.
- All unsupported hardware sensors (temp, GPU, SMART, energy, battery on desktops, fans) report `Option::None` / `CapabilitySupport { supported: false }` honestly — NEVER fabricate `0` or fake readings.
- Critical system processes (`launchd`, `WindowServer`, `kernel_task`, `System`, `csrss.exe`, `smss.exe`, `wininit.exe`, PID ≤ 1, Sweep itself) are hard-blocked server-side in `status_kill_process` (`PROTECTED_PATH`).
- Privileged maintenance / fan presets / battery charge limit / Wi-Fi low latency remain honestly marked `requiresPrivilege: true` (Phase 5 `sweep-helper`).
- Four-way IPC contract sync (`packages/contracts/src/index.ts`, `permissions/app.toml`, `lib.rs`, `docs/contracts/02-ipc-contract.md`) — 37 commands, 8 events.
- `zh-CN.json` and `en.json` key sets strictly identical; zero hardcoded Chinese error strings in Rust.
- WKWebView discipline: explicit `type="button"`, `-webkit-appearance: none; appearance: none;`, `tabular-nums`, `prefers-reduced-motion: reduce`, `plain()` on IPC.
- Gate: `bash scripts/check.sh` must exit 0.

## Tasks

1. **Task 1 — Contracts, Domain DTOs, Backward-Compatible Settings & i18n (37 commands, 8 events)**
   - Add `domain/{optimize,status,doctor}.rs`, extend `domain/settings.rs` with `#[serde(default)]` `tray_enabled`, `tray_show_metrics`, `tray_hide_dock_icon`, `traffic_tracking_enabled`, add `commands/{optimize,status,doctor}.rs` stubs, sync 4 contract files and i18n keys.
2. **Task 2 — Pure Domain Logic (`health_score`, pre-flight guards, stale dev & protected process rules, Doctor formatter)**
   - `compute_health_score`, `is_virtual_network_interface`, `is_protected_process`, `is_stale_dev_process`, `sort_processes`, `evaluate_optimize_preflight`, `format_doctor_markdown`, full TDD unit tests.
3. **Task 3 — Platform Telemetry, Optimize Tasks & Process Inspector (`infra/platform/{mod,macos,windows}.rs`)**
   - `sysinfo`-based CPU (P/E core metadata where available on macOS via `sysctl`), memory/swap/pressure, physical-NIC-only network delta (skipping `utun`/`tun`/`tap`/`wg`/`ppp`), battery (`ioreg` / `pmset` on macOS, `GetSystemPowerStatus` on Windows), disk usage & optional SMART/thermal read-only checks, user-mode reversible optimize tasks + VPN/audio/display/BT pre-flight probes, process list + protected kill (`SIGTERM`/`SIGKILL` on Unix, `TerminateProcess` on Windows).
4. **Task 4 — Services (`OptimizeService`, `StatusService`, `DoctorService`), Commands & Integration Tests**
   - Wire all 8 commands, emit throttled `sweep://status-tick` only while subscribed/visible (slowing down when hidden), enforce server-side protected process guard and `requiresPrivilege` rejection in `OptimizeService`, add integration tests covering kill protection, VPN skip, health score, and Doctor report generation.
5. **Task 5 — Opt-in Tray Lifecycle & `lib/api.ts` + Pinia Stores (`optimize`, `status`, `doctor`)**
   - Add conditional Tauri tray support (strictly `trayEnabled: false` by default; `hideDockIcon` macOS opt-in; close-to-tray only when `trayEnabled === true`), `lib/api.ts` wrappers + `statusTick` listener, Pinia stores + Vitest unit tests.
6. **Task 6 — `OptimizeWorkbench` (`W9`), `StatusWorkbench` (`W11`), `DoctorDialog` & Settings Tray Controls**
   - Build clean Obsidian Frosted Glass + Cool Alabaster views matching Stitch `W9` & `W11`, mount in `App.vue`, add tray/traffic opt-in toggles in `SettingsDialog.vue`, add Doctor report button in `AboutDialog.vue` / `StatusWorkbench.vue`.
7. **Task 7 — Whole-Branch Review & `bash scripts/check.sh` Gate**
   - Independent review + fix wave if needed + full `bash scripts/check.sh` verification.
