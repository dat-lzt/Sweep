# Sweep 研发约束与安全红线（AGENTS.md）

本文件固化 **Sweep**（本地跨平台双模式系统清理桌面应用，`app.sweep.desktop`）的架构、安全与质量门闩约束。

## 一、核心原则

1. **纯本地离线**：无账号、无登录、无云同步、无统计埋点、无自动更新、无常驻后台守护进程。
2. **严格单向分层**：
   - Rust：`commands/ → services/ → domain/ ← infra/`（`domain/` 严禁依赖 `tauri` 或任何文件系统 I/O）
   - Vue：`features/ → components/ → composables/ → stores/ → lib/ → i18n/ + styles/`
3. **契约先行**：所有新增/修改 Tauri 命令、DTO、错误码必须同步更新：
   - `packages/contracts/src/index.ts`
   - `apps/desktop/src-tauri/permissions/app.toml`
   - `apps/desktop/src-tauri/src/lib.rs`（`generate_handler![]`）
   - `docs/prd/core/02-ipc-contract.md`
4. **结构化错误与双语**：后端禁止硬编码中文错误文案，统一返回 `SweepError { code, module, detail, retryable }`；`zh-CN.json` 与 `en.json` 键集合必须完全一致。

## 二、安全红线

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
