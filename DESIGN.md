---
name: Sweep Design System
version: 0.2.0
product: Sweep (Local Dual-Mode System Cleaner)
platforms:
  - macos-desktop
  - windows-desktop
default_theme: system
supports_light_theme: true
supports_dark_theme: true
languages:
  - zh-CN
  - en
---

# Sweep Design System v0.2 — Studio Precision Utility

Inspired by native flagship macOS maintenance tools (CleanMyMac, DaisyDisk, Linear, Raycast):

- **Typography**: Native system UI stack (`"SF Pro Text"`, `"SF Pro Display"`, `-apple-system`, `"PingFang SC"`, `"Microsoft YaHei UI"`) paired with `"SF Mono"` / `"JetBrains Mono"` + `tabular-nums` for 100% offline sharpness.
- **Layered Depth & Atmosphere**:
  - **Dark ("Midnight Studio")**: `#0b0c10` canvas with whisper-soft radial cobalt/emerald corner glow, `#12141b` elevated cards with `inset 0 1px 0 rgba(255,255,255,0.055)` inner specular edge, `#171a23` raised controls, luminous `#6366f1` cobalt-indigo accent & `#2fd492` emerald safe/reclaimed accent.
  - **Light ("Alabaster Studio")**: `#f3f5f9` canvas with subtle daylight gradient, crisp `#ffffff` surfaces with layered micro-elevation shadows, delicate `rgba(15,23,42,0.07)` hairlines, `#4f46e5` accent & `#0f9d6c` emerald.
- **Shell (`1080×720`, min `860×580`)**:
  - `52px` frosted topbar (`backdrop-filter: blur(18px)`): brand lockup + subtle `Local` pill | tactile icon-paired mode switcher (`Quick Clean | Deep Clean`) | quiet icon toolbar (Theme quick cycle, History, Settings, About).
  - **Quick Clean**: Signature `OrbitalGauge` radial centerpiece with rotating radar sweep while scanning, bold `tabular-nums` reclaim readout, calm scope pills (`idle`), and elevated category breakdown cards with proportional fill bars (`ready`), plus emerald spotless/complete state.
  - **Deep Clean (3-pane macOS Workbench)**:
    - Left grouped sidebar (`216px`): `CLEAN`, `OPTIMIZE`, `ANALYZE` module navigation with icons, live count/byte badges, mini proportional fill bars, and anchored `Full Deep Scan` button.
    - Center stage (`1fr`): Module hero header with inline KPI chips & search bar + crisp hairline table with inline proportional size bars, risk dot pills, duplicate keep emerald stripe, and hover action buttons.
    - Right inspector rail (`268px`): Risk filter, size/age thresholds, duplicate keep-strategy visual cards, scan roots list, and removal mode choice cards (`Trash` vs `Permanent`).
    - Bottom action bar (`60px`): Selection summary with proportional progress track, `Export JSON`, `Rescan`, and high-contrast primary/danger CTA.
- **Dialogs**: Grouped macOS System Settings inset cards, soft backdrop blur, balanced spacing.
- **Motion**: `140ms–260ms cubic-bezier(0.22, 1, 0.36, 1)` transitions, subtle press scale (`0.985`), orbital sweep & staggered card entry; disabled under `prefers-reduced-motion: reduce`.
