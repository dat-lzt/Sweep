---
name: "Sweep — 精密桌面系统清理设计系统"
description: "专为跨平台纯本地离线系统清理工具 Sweep（macOS / Windows，1080×720）打造的克制、现代、高质感双主题语义设计系统。"
---

## Overview

Sweep 是一款纯本地、完全离线运行的跨平台桌面系统清理工具（无账号、无云同步、无遥测、无后台常驻守护进程）。界面采用**曜石黑精密玻璃风格（Obsidian Frosted Glass）**：以极深邃的曜石黑（Deep Obsidian `#050608` / `#080A0E`）为暗色基底，搭配通透的**透明模糊玻璃层级（Frosted Translucent Blur）**与极细高光描边，聚焦**双主题色**——**冰钴蓝（Cobalt Ice `#7AA2FF`）**与**极光青（Aurora Teal `#3CE3CC`）**，浅色模式则呈现干净的冷白纸面（Cool Alabaster）。整体追求原生桌面工具的锋利、冷静与高级质感，严格杜绝任何黄色系色调、传统安全软件的大圆球、雷达光圈与冗余解释文案。

## Colors

色彩体系严格收敛为**双主题色**：**冰钴蓝（`#7AA2FF`）**与**极光青（`#3CE3CC`）**，彻底移除黄色/琥珀色系与多余竞争色相。区分深色（默认）与浅色两套独立校准的语义角色，确保所有前景与背景组合均满足 WCAG AA 对比度标准。

- **Primary（主主题色 · 冰钴蓝）：** 承载「开始扫描」「一键清理」「清理已选」等核心主按钮、焦点选中态与主占比条。
- **Secondary（副主题色 · 极光青）：** 承载「安全」风险标签、本地离线状态点、完成态释放指标与双色棱镜呼吸高光。
- **Tertiary（次级信息 · 雾钴灰）：** 收敛至冰钴蓝同色系低饱和度灰蓝，用于「谨慎」提示与重复文件「保留」标记，保持双主题色视觉纯净度。
- **Error（高危与永久删除）：** 承载「高级 / 高风险」警告标签与「永久删除」不可逆操作确认。

```yaml
colors:
  status-safe: "#008678"
  status-caution: "#3658A8"
  status-danger: "#DE3730"
  light:
    primary: "#0055C8"
    on-primary: "#FFFFFF"
    primary-container: "#296EEB"
    on-primary-container: "#FEFCFF"
    secondary: "#006B5F"
    on-secondary: "#FFFFFF"
    secondary-container: "#6DF5E1"
    on-secondary-container: "#006F64"
    tertiary: "#3658A8"
    on-tertiary: "#FFFFFF"
    tertiary-container: "#4F7DF3"
    on-tertiary-container: "#1C1C1C"
    error: "#BA1A1A"
    on-error: "#FFFFFF"
    error-container: "#FFDAD6"
    on-error-container: "#93000A"
    background: "#F9F9FF"
    on-background: "#1A1C20"
    surface: "#F9F9FF"
    surface-dim: "#D9D9DF"
    surface-bright: "#F9F9FF"
    surface-container-lowest: "#FFFFFF"
    surface-container-low: "#F3F3F9"
    surface-container: "#EDEDF3"
    surface-container-high: "#E8E8ED"
    surface-container-highest: "#E2E2E8"
    on-surface: "#1A1C20"
    surface-variant: "#DEE2F3"
    on-surface-variant: "#424654"
    outline: "#737786"
    outline-variant: "#C2C6D6"
    inverse-surface: "#2F3035"
    inverse-on-surface: "#F0F0F6"
    inverse-primary: "#7AA2FF"
  dark:
    primary: "#7AA2FF"
    on-primary: "#041638"
    primary-container: "#4F7DF3"
    on-primary-container: "#1C1C1E"
    secondary: "#3CE3CC"
    on-secondary: "#022621"
    secondary-container: "#0FA896"
    on-secondary-container: "#2B302F"
    tertiary: "#8FA8DF"
    on-tertiary: "#091B3D"
    tertiary-container: "#3B5284"
    on-tertiary-container: "#E6EEFF"
    error: "#FFB4AB"
    on-error: "#690005"
    error-container: "#93000A"
    on-error-container: "#FFDAD6"
    background: "#080A0E"
    on-background: "#EDF0F7"
    surface: "#080A0E"
    surface-dim: "#050608"
    surface-bright: "#1F2633"
    surface-container-lowest: "#050608"
    surface-container-low: "#0D1016"
    surface-container: "#12161E"
    surface-container-high: "#181D27"
    surface-container-highest: "#1F2633"
    on-surface: "#EDF0F7"
    surface-variant: "#262D3B"
    on-surface-variant: "#9AA3B8"
    outline: "#69738A"
    outline-variant: "#262D3B"
    inverse-surface: "#EDF0F7"
    inverse-on-surface: "#12161E"
    inverse-primary: "#0055C8"
```

## Typography

排版采用 **Manrope**（几何感现代无衬线标题与大数字）、**Noto Sans SC**（清晰均衡的简体中文正文字体）与 **Fira Code**（文件路径、版本与系统技术标识）的组合。所有容量体积（如 `4.28 GB`）、项目计数、日期时间戳与表格数值必须启用 `tabular-nums`，确保纵列扫描绝对对齐。

```yaml
typography:
  display-lg:
    fontFamily: "Manrope"
    fontSize: 56px
    fontWeight: 700
    lineHeight: 62px
    letterSpacing: -1.2px
  display-lg-mobile:
    fontFamily: "Manrope"
    fontSize: 32px
    fontWeight: 700
    lineHeight: 38px
    letterSpacing: -0.5px
  headline-lg:
    fontFamily: "Manrope"
    fontSize: 28px
    fontWeight: 600
    lineHeight: 34px
    letterSpacing: -0.4px
  headline-md:
    fontFamily: "Noto Sans SC"
    fontSize: 20px
    fontWeight: 600
    lineHeight: 28px
    letterSpacing: -0.2px
  title-lg:
    fontFamily: "Noto Sans SC"
    fontSize: 16px
    fontWeight: 600
    lineHeight: 24px
    letterSpacing: 0px
  title-md:
    fontFamily: "Noto Sans SC"
    fontSize: 14px
    fontWeight: 600
    lineHeight: 20px
    letterSpacing: 0px
  body-lg:
    fontFamily: "Noto Sans SC"
    fontSize: 15px
    fontWeight: 400
    lineHeight: 22px
    letterSpacing: 0px
  body-md:
    fontFamily: "Noto Sans SC"
    fontSize: 13px
    fontWeight: 400
    lineHeight: 20px
    letterSpacing: 0px
  body-sm:
    fontFamily: "Noto Sans SC"
    fontSize: 12px
    fontWeight: 400
    lineHeight: 16px
    letterSpacing: 0px
  label-lg:
    fontFamily: "Noto Sans SC"
    fontSize: 13px
    fontWeight: 500
    lineHeight: 18px
    letterSpacing: 0.1px
  label-md:
    fontFamily: "Noto Sans SC"
    fontSize: 12px
    fontWeight: 500
    lineHeight: 16px
    letterSpacing: 0.1px
  label-sm:
    fontFamily: "Noto Sans SC"
    fontSize: 12px
    fontWeight: 500
    lineHeight: 14px
    letterSpacing: 0.2px
  mono-md:
    fontFamily: "Fira Code"
    fontSize: 12px
    fontWeight: 400
    lineHeight: 18px
    letterSpacing: 0px
  mono-sm:
    fontFamily: "Fira Code"
    fontSize: 12px
    fontWeight: 400
    lineHeight: 16px
    letterSpacing: 0px
```

## Layout & Spacing

所有桌面端画板严格遵循 **1080×720** 固定窗口尺寸，采用统一顶栏（52px 高，含窗口控制线索、居中双模式切换器与右侧离线标识及工具入口）。间距以 **4px** 为基础步进单位：
- **一键清理模式（W1–W3）：** 保持 45% 以上留白，聚焦单一核心数字与主操作按钮，禁止堆砌次级卡片。
- **深度清理工作台（W4）：** 左侧 204px 模块导航栏 + 右侧主数据区 + 底部 56px 固定汇总操作栏，表格行高与内边距保持高密度但呼吸均匀。

```yaml
spacing:
  xs: 4px
  sm: 8px
  md: 12px
  lg: 16px
  xl: 24px
  2xl: 32px
  3xl: 48px
```

## Elevation & Depth

采用 **曜石透明模糊（Obsidian Frosted Glass）与极细高光分割线（Specular Hairlines）** 传达高级层级深度：
- 深色模式下，应用主窗口、顶栏、侧边栏、数据卡片与模态弹窗均使用 `backdrop-filter: blur(18px–28px) saturate(140%)` 配合半透明曜石黑基底（`rgba(10–18, 12–22, 17–30, 0.56–0.78)`）与 `1px` 顶部内高光（`rgba(255, 255, 255, 0.06–0.08)`），在微弱双主题色环境漫射光衬托下呈现通透的磨砂玻璃质感。
- 浅色模式下保持纸面级清爽质感，仅在模态弹窗外层使用极微弱的环境贴合阴影。

## Shapes

秉持**建筑级锐利切角（Architectural Flat）**语言，拒绝过度圆润的胶囊化与气泡感：
- 小型徽章、标签与表格复选框使用 `4px`（`sm`）。
- 常规按钮、输入框与分段控制器使用 `6px`（`DEFAULT`）。
- 数据卡片与模块容器使用 `8px`（`md`）。
- 桌面应用主窗口外框与模态弹窗使用 `12px`（`lg`）。

```yaml
rounded:
  sm: 4px
  DEFAULT: 6px
  md: 8px
  lg: 12px
  full: 9999px
```

## Motion & Micro-interaction

动效克制而有呼吸感，遵循精密仪器的阻尼反馈：交互状态切换控制在 `100ms` 内完成，弹窗与视图切换控制在 `180ms` 内完成；核心主按钮（「开始扫描」「一键清理」）采用低对比度、缓慢柔和的边缘高光呼吸效果（`3200ms` 循环），营造克制的高级待命感，严禁廉价霓虹爆闪或雷达光圈。尊重系统 `prefers-reduced-motion` 设置。

```yaml
motion:
  state-change:
    duration: 100ms
    delay: 0ms
    timingFunction: ease-out
  surface-enter:
    duration: 180ms
    delay: 0ms
    timingFunction: cubic-bezier(0.2, 0, 0, 1)
  surface-exit:
    duration: 120ms
    delay: 0ms
    timingFunction: cubic-bezier(0.3, 0, 1, 1)
  button-breathe:
    duration: 3200ms
    delay: 0ms
    timingFunction: ease-in-out
```

## Voice & Content Strategy

- **语言规范：** 全部界面文案严格使用**简体中文（zh-CN）**，技术名词与体积单位保持标准英文缩写（`GB` / `MB` / `KB` / `macOS` / `Windows`）。
- **克制原则：** 「一键清理」界面极少文字，仅保留核心状态、关键数字与动词型主按钮（「开始扫描」「一键清理」「打开废纸篓」「重扫」），严禁长段落安全解释与营销话术。
- **确定性表达：** 所有高风险与不可逆操作（「永久删除」）必须明确区分于「移到废纸篓」，并在操作前给出清晰确认提示。

## Components

Component implementations live as individual HTML sticker sheet files in
`components/`. Each file contains the canonical, styled HTML components with
`<!-- COMPONENT: name -->` comment markers. Read each file before use.

- **Badge** → `@components/badge.html` — `badge-numeric`, `badge-dot`
- **Button** → `@components/button.html` — `button-primary`, `button-icon`, `button-with-icon`
- **Modal** → `@components/modal.html` — `modal-standard`, `modal-alert`, `modal-drawer`
- **Table** → `@components/table.html` — `table-standard`, `table-interactive`, `table-selectable`
- **Tabs** → `@components/tabs.html` — `tabs-horizontal`, `tabs-with-icon`
