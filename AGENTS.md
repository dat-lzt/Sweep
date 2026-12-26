# Sweep 研发约束与安全红线（AGENTS.md）

本文件固化 **Sweep**（本地跨平台双模式系统清理桌面应用，`app.sweep.desktop`）的需求、设计、契约、研发、测试与发布全流程。**任何新增功能、规则调整、UI 迭代或打包改动，都必须按以下顺序推进，严禁跳过门闩直接写代码。**

## 一、标准研发流程（不可跳步）

1. **PRD 先行（`docs/prd/`）**：新增/更新需求与验收标准，并同步更新 `docs/prd/README.md`。
2. **设计对齐（`DESIGN.md` + Stitch）**：
   - 动 UI 前必须先读根目录 [`DESIGN.md`](DESIGN.md)。
   - **所有重要页面、弹窗、状态与 App Logo 设计/重设计必须先在 Sweep 专属 Stitch 项目中由 Stitch 设计代理完成设计并经确认，再同步落地代码。**
   - 同步维护 `.stitch/`（元数据与 HTML 快照）和 [`docs/stitch/01-inventory.md`](docs/stitch/01-inventory.md)（与 `Pare`、`fairline` 保持一致）。
3. **契约先行**：所有新增/修改 Tauri 命令、DTO、错误码必须同步更新：
   - `packages/contracts/src/index.ts`
   - `apps/desktop/src-tauri/permissions/app.toml`
   - `apps/desktop/src-tauri/src/lib.rs`（`generate_handler![]`）
   - `docs/prd/core/02-ipc-contract.md`
4. **分层实现与双语**：
   - Rust 严格单向依赖：`commands/ → services/ → domain/ ← infra/`（`domain/` 严禁依赖 `tauri` 或任何文件系统 I/O）。
   - Vue 严格单向依赖：`features/ → components/ → composables/ → stores/ → lib/ → i18n/ + styles/`。
   - 后端禁止硬编码中文错误文案，统一返回 `SweepError { code, module, detail, retryable }`；`zh-CN.json` 与 `en.json` 键集合必须完全一致。
5. **验收与打包回测**：
   - 提交前执行 `bash scripts/check.sh`。
   - 改动 UI 或打包后必须做实图检查与安装包校验（`codesign --verify --deep --strict`、`hdiutil verify`）。

## 二、安全红线

- **纯本地离线**：无账号、无登录、无云同步、无统计埋点、无自动更新、无常驻后台守护进程。
- **一键模式**：只扫描 `RiskLevel::Safe`，强制 `DeleteStrategy::Trash`，后端二次校验。
- **深度模式**：`Caution` / `Advanced` 默认不勾选；模糊卸载残留（`fuzzy`）默认不勾选；重复文件前后端双重兜底每组至少保留 1 份。
- **服务端快照校验**：`clean_start` 仅接受 `scanGenerationId + itemIds`，不信任前端提交的路径、风险或类别。
- **符号链接安全**：遍历统一 `follow_links(false)`；严禁跟随符号链接递归删除；`hygiene` 中失效软链仅 `remove_file` 解除自身。
- **权限边界**：不尝试提权或绕过系统权限，返回 `PERMISSION_DENIED` 引导用户自行在访达/资源管理器中定位处理。
- **废纸篓处理**：`trash` 模块条目已在回收站/废纸篓中，仅执行直接移除且必须经明确确认弹窗。

## 三、WKWebView / WebView2 纪律

- 传给 `invoke` 的数据必须经 `lib/api.ts` 的 `plain()` 去响应式代理。
- 自定义分段按钮、开关、复选框与滑杆统一 `-webkit-appearance: none; appearance: none;`，所有 `<button>` 显式 `type="button"`。
- macOS 保留 `acceptFirstMouse: true`。
- 数字统一使用等宽字体与 `font-variant-numeric: tabular-nums`。
- 尊重 `prefers-reduced-motion: reduce`。

## 四、质量门闩

```bash
bash scripts/check.sh
```
