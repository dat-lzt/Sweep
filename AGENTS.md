# Sweep 研发约束与安全红线（AGENTS.md）

本文件固化 **Sweep**（本地跨平台双模式系统清理桌面应用，`app.sweep.desktop`）的研发契约、分层实现、测试与发布全流程。**任何新增功能、规则调整、UI 迭代或打包改动，都必须按以下顺序推进，严禁跳过门闩直接写代码。**

## 零、知识库联动协议（可选本地增强）

本仓是 **Sweep** 的研发仓，接口契约与代码实现以本仓为准（见 [`.kb.json`](.kb.json) 与 [`docs/contracts/`](docs/contracts/)）。产品 PRD、视觉规范 `DESIGN.md` 与 Stitch 原型快照由维护者知识库（项目 ID：`sweep`）统一管理。

- **定位方式**：按 `KB_ROOT` 环境变量 → `~/.config/lzt-kb/config.json` → 同级目录 `../lzt-knowledge` 顺序查找；命中后，涉及产品规则、新页面、交互或视觉改动时，先运行 `kb context sweep` 或读取对应 `projects/sweep/` 目录。
- **降级规则**：若当前环境未配置本地知识库，仅依据本仓 [`docs/contracts/`](docs/contracts/)、现有 `apps/desktop/src/styles/tokens.css`、组件与公开文档链接（如有）继续研发，并在交付说明中注明「未读取私有知识库，涉及 PRD/视觉变动请人工核对」。
- **回写闭环**：当已合入的改动变更了需求状态、交互口径或 Stitch 页面且本地存在知识库时，同步更新知识库 `projects/sweep/` 中对应文档的 `status` / `updated` 字段（不再在本仓重建 `.stitch/`）。

## 一、标准研发流程（不可跳步）

1. **PRD 与设计对齐（知识库 `projects/sweep/`）**：
   - 先核对知识库中的 `prd/`、`design/DESIGN.md` 与 `stitch/`（未配置本地知识库时按降级规则先查本仓契约与 `tokens.css`）。
   - **所有重要页面、弹窗、状态与 App Logo 设计/重设计必须先在 Sweep 专属 Stitch 项目中由 Stitch 设计代理完成设计并经确认，再同步落地代码。**
2. **契约先行**：所有新增/修改 Tauri 命令、DTO、错误码必须同步更新：
   - `packages/contracts/src/index.ts`
   - `apps/desktop/src-tauri/permissions/app.toml`
   - `apps/desktop/src-tauri/src/lib.rs`（`generate_handler![]`）
   - [`docs/contracts/02-ipc-contract.md`](docs/contracts/02-ipc-contract.md)
3. **分层实现与双语**：
   - Rust 严格单向依赖：`commands/ → services/ → domain/ ← infra/`（`domain/` 严禁依赖 `tauri` 或任何文件系统 I/O）。
   - Vue 严格单向依赖：`features/ → components/ → composables/ → stores/ → lib/ → i18n/ + styles/`。
   - 后端禁止硬编码中文错误文案，统一返回 `SweepError { code, module, detail, retryable }`；`zh-CN.json` 与 `en.json` 键集合必须完全一致。
4. **验收与打包回测**：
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
