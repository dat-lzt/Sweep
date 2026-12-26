# 01 · 产品定位与系统架构（v0.1.0）

## 一、定位与边界

- **Sweep**（`app.sweep.desktop`）是一款纯本地离线跨平台双模式系统清理桌面工具，支持 macOS（arm64 / x64）与 Windows（x64），预留 Linux 平台适配桩。
- 不做：内存加速/杀毒/驱动更新/注册表批量清理/常驻托盘监控/定时弹窗/云同步/账号体系/遥测统计。

## 二、分层架构

- **Rust 后端**（`apps/desktop/src-tauri/src/`）：`commands/ → services/ → domain/ ← infra/`
  - `domain/` 零 I/O、零 `tauri` 依赖，纯规则与单元测试。
  - `infra/` 封装平台差异、遍历、BLAKE3 三阶段哈希、废纸篓/永久删除、原子 JSON 存储与 7 个相互独立的扫描适配器。
  - `services/` 持有 `CancellationToken + generation_id` 与服务端权威 `ScanSnapshot`；清理前二次校验 `path_guard`、最新白名单、一键模式 `Safe` 限制、运行中进程占用及重复文件保留策略。
- **Vue 前端**（`apps/desktop/src/`）：`features/ → components/ → composables/ → stores/ → lib/ → i18n/ + styles/`

## 三、双模式设计

- **一键清理（Quick Clean）**：仅 `Safe` 级、强制 `trash`、无勾选树/风险下拉/永久删除；4 个状态：`idle | scanning | ready | done`。
- **深度清理（Deep Clean）**：7 个模块 Tab + hairline 表格 + `304px` 右侧控制栏 + `56px` 底部操作栏。
