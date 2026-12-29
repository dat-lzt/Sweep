# Sweep 研发约束与安全红线（AGENTS.md）

本文件固化 **Sweep**（本地跨平台双模式系统清理桌面应用，`app.sweep.desktop`）的研发契约、分层实现、测试与发布全流程。**任何新增功能、规则调整、UI 迭代或打包改动，都必须按以下顺序推进，严禁跳过门闩直接写代码。**

## 零、知识库联动协议（可选本地增强）

本仓是 **Sweep** 的研发仓，接口契约与代码实现以本仓为准（见 [`.kb.json`](.kb.json) 与 [`docs/contracts/`](docs/contracts/)）。产品 PRD、视觉规范 `DESIGN.md` 与 Stitch 原型快照由维护者知识库（项目 ID：`sweep`）统一管理。

- **定位方式**：按 `KB_ROOT` 环境变量 → `~/.config/lzt-kb/config.json` → 同级目录 `../lzt-knowledge` 顺序查找；命中后，涉及产品规则、新页面、交互或视觉改动时，先运行 `kb context sweep` 或读取对应 `projects/sweep/` 目录。
- **标准流程真源**：跨项目六阶段闭环、Stitch 双向同步铁律与 L0–L3 精细测试标准统一见本地知识库 `ai/sop-dev-and-testing-gates.md`；本文件仅固化 **Sweep** 本仓具体命令、分层与安全红线。
- **降级规则**：若当前环境未配置本地知识库，仅依据本仓 [`docs/contracts/`](docs/contracts/)、现有 `apps/desktop/src/styles/tokens.css`、组件与公开文档链接（如有）继续研发，并在交付说明中注明「未读取私有知识库，涉及 PRD/视觉变动请人工核对」。
- **回写闭环**：当已合入的改动变更了需求状态、交互口径或 Stitch 页面且本地存在知识库时，同步更新知识库 `projects/sweep/` 中对应文档的 `status` / `updated` 字段（不再在本仓重建 `.stitch/`）。

## 一、标准研发流程（不可跳步）

1. **PRD 与设计对齐（知识库 `projects/sweep/` + Stitch 双向同步）**：
   - 先核对知识库中的 `prd/`、`design/DESIGN.md` 与 `stitch/`（未配置本地知识库时按降级规则先查本仓契约与 `tokens.css`）；**修改 Stitch 前必须先读取最新 `DESIGN.md` 与相关 Spec，避免纯视觉改版与已落地功能脱节**。
   - **所有重要页面、弹窗、状态与 App Logo 设计/重设计必须先在 Sweep 专属 Stitch 项目中由 Stitch 设计代理完成设计并经确认，再同步落地代码；功能/文案/清单变动后同一轮同步文档、画板与快照。**
2. **契约先行**：所有新增/修改 Tauri 命令、DTO、错误码必须同步更新：
   - `packages/contracts/src/index.ts`
   - `apps/desktop/src-tauri/permissions/app.toml`
   - `apps/desktop/src-tauri/src/lib.rs`（`generate_handler![]`）
   - [`docs/contracts/02-ipc-contract.md`](docs/contracts/02-ipc-contract.md)
3. **Plan → 分层实现与双语**：
   - 较大改动先在 `docs/superpowers/plans/` 写实施计划，确认后再分步实现。
   - Rust 严格单向依赖：`commands/ → services/ → domain/ ← infra/`（`domain/` 严禁依赖 `tauri` 或任何文件系统 I/O）。
   - Vue 严格单向依赖：`features/ → components/ → composables/ → stores/ → lib/ → i18n/ + styles/`。
   - 后端禁止硬编码中文错误文案，统一返回 `SweepError { code, module, detail, retryable }`；`zh-CN.json` 与 `en.json` 键集合、占位符 `{param}` 与 `ErrorCode` 映射必须完全一致（严禁空值与繁体中文）。
4. **L0–L3 验收与打包回测**：
   - 提交前执行 `bash scripts/check.sh`（覆盖 IPC 命令三端对齐、`ErrorCode` 100% 双语映射、空值/占位符/繁体字扫描、`clippy -D warnings`、`cargo test`、类型检查、ESLint、Vitest、`vite build`）。
   - 改动 UI 布局、主题、弹窗或交互态后，必须执行 `pnpm build && pnpm ui-smoke`（Playwright 驱动本机 Chrome 校验核心页面 × 深浅双主题 × `1080×720` / `860×580` 无溢出、无重叠、不裁切、零控制台报错）并目视核对截图。
   - 改动窗口可见行为或打包后必须做 WKWebView / WebView2 实机检查与安装包校验（`codesign --verify --deep --strict`、`hdiutil verify`）。

## 二、安全红线（Sweep 2.0 修订版）

- **默认离线，显式授权联网**：软件/CLI 更新检查与可选自更新默认关闭，仅在用户主动启用或点击检查时发起最小化 HTTPS 请求；永久保持无账号、无登录、无云同步、无统计埋点。
- **默认无常驻，按需驻留托盘**：托盘监控、低电量/隐私提醒、分应用流量统计、保持常亮、访达剪切仅在用户显式开启对应开关时启动；未开启托盘时关闭主窗口即彻底退出。
- **最小权限可选 Helper**：核心清理、AI 清理、开发者清理、磁盘分析、卸载与只读状态监控均在普通用户态完成；高权限能力（Phase 5）收敛至独立签名、可一键卸载的 `sweep-helper`，只接受白名单结构化枚举指令，严禁透传任意 shell 或未校验路径。
- **跨平台诚实降级**：硬件与桌面专属能力通过 `CapabilitySupport` 如实上报支持状态（不支持即隐藏或说明原因，绝不静默失败或伪造数据）。
- **一键模式**：只扫描 `RiskLevel::Safe`，强制 `DeleteStrategy::Trash`，后端二次校验；严禁包含 `ai` 等非 `junk` 模块。
- **深度模式**：`Caution` / `Advanced` 默认不勾选；模糊卸载残留（`fuzzy`）与 `ai` 会话/worktree/失效配置默认不勾选；重复文件前后端双重兜底每组至少保留 1 份；`readOnly` 条目在清理时强制拦截。
- **服务端快照校验**：`clean_start` 仅接受 `scanGenerationId + itemIds`，不信任前端提交的路径、风险或类别。
- **符号链接与云盘安全**：遍历统一 `follow_links(false)`；严禁跟随符号链接递归删除；`hygiene` 中失效软链仅 `remove_file` 解除自身；`dev` / `ai` 扫描跳过云盘同步目录。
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
