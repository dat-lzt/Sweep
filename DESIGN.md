---
name: Sweep Design System
version: 0.1.0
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
tokens:
  colors:
    dark:
      bg: "#090a0d"
      surface: "#101217"
      surface_raised: "#161920"
      surface_sunken: "#060709"
      hover: "#1c2029"
      border: "rgba(255, 255, 255, 0.08)"
      border_strong: "rgba(255, 255, 255, 0.16)"
      text_primary: "#f2f4f7"
      text_secondary: "#98a2b3"
      text_muted: "#667085"
      accent: "#5e6ad2"
      accent_hover: "#717ce0"
      accent_soft: "rgba(94, 106, 210, 0.16)"
      on_accent: "#ffffff"
      success: "#3dd68c"
      success_soft: "rgba(61, 214, 140, 0.12)"
      warning: "#f5a524"
      warning_soft: "rgba(245, 165, 36, 0.12)"
      danger: "#f05a5b"
      danger_soft: "rgba(240, 90, 91, 0.12)"
      info: "#58a6ff"
    light:
      bg: "#f7f8fa"
      surface: "#ffffff"
      surface_raised: "#f2f4f7"
      surface_sunken: "#eef0f4"
      hover: "#ebedf2"
      border: "rgba(15, 23, 42, 0.08)"
      border_strong: "rgba(15, 23, 42, 0.16)"
      text_primary: "#101319"
      text_secondary: "#4b5565"
      text_muted: "#7c8696"
      accent: "#4f46e5"
      accent_hover: "#4338ca"
      accent_soft: "rgba(79, 70, 229, 0.10)"
      on_accent: "#ffffff"
      success: "#12805c"
      success_soft: "rgba(18, 128, 92, 0.10)"
      warning: "#b45309"
      warning_soft: "rgba(180, 83, 9, 0.10)"
      danger: "#c92a2a"
      danger_soft: "rgba(201, 42, 42, 0.10)"
      info: "#0b69c7"
  typography:
    sans: '"Inter", -apple-system, BlinkMacSystemFont, "Segoe UI", "PingFang SC", "Microsoft YaHei UI", sans-serif'
    mono: '"JetBrains Mono", ui-monospace, "SF Mono", Menlo, Consolas, monospace'
    tabular_nums: true
  radius:
    xs: "6px"
    sm: "8px"
    md: "10px"
    lg: "14px"
    pill: "9999px"
---

# Sweep Design System

Precision Dark / Light Utility workbench aligned with Pare's visual language:

- **Shell (`1080×720`, min `860×580`)**:
  - `48px` topbar: left brand mark + `Local · Offline` pill, center segmented mode toggle (`Quick Clean | Deep Clean`), right icon triggers (`History`, `Settings`, `About`).
  - **Quick Clean**: centered single-column card with 4 quiet states (`idle`, `scanning`, `ready`, `done`). Zero checkboxes, zero risk dropdowns, zero permanent-delete options.
  - **Deep Clean**: `1fr` module tabs + hairline result table | `304px` filter/control rail | `56px` bottom action bar.
- **Hierarchy**: flat hairline borders, zero glow effects, indigo accent reserved strictly for primary CTAs, active tabs, and focus rings.
- **Motion**: `120ms–160ms ease-out` transitions only; honor `prefers-reduced-motion: reduce`.
