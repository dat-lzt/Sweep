# Sweep

纯本地、离线运行的跨平台双模式系统清理桌面应用（macOS Apple Silicon / Intel + Windows x64，平台适配层预留 Linux 扩展位）。无账号、无上传、无遥测、无常驻后台守护进程。

应用标识：`app.sweep.desktop` · 当前版本：`0.1.0`

## 双模式能力

- **一键清理（Quick Clean）**：极致克制，只扫描 `Safe` 级可安全重建缓存、过期日志与临时文件，强制移入废纸篓/回收站，一键完成扫描与清理。
- **深度清理（Deep Clean）**：7 个独立扫描模块工作台：
  1. `junk` 垃圾与缓存（系统/应用/浏览器缓存，严格排除书签、Cookie、密码、会话与历史）
  2. `trash` 废纸篓 / 回收站（单独确认后直接清空）
  3. `dev` 开发者产物与包管理器缓存（`node_modules`、`target`、`.gradle`、`build`、`DerivedData`、npm/pnpm/yarn/pip/cargo/go/Homebrew）
  4. `uninstall` 应用卸载与残留（区分 `exact` 精准匹配与默认不勾选的 `fuzzy` 模糊匹配）
  5. `large` 大文件与旧文件（按最小体积与未修改天数筛选）
  6. `duplicates` 重复文件（size → 64KB 头尾采样 → 全量 `BLAKE3`；前后端双重兜底每组至少保留 1 份）
  7. `hygiene` 系统卫生（空目录与失效符号链接）

## 仓库结构

```text
apps/desktop/       # Tauri 2 + Vue 3.5 + Pinia + Rust 单向分层桌面应用
packages/contracts/ # 共享 IPC 命令名、事件名、DTO、错误码与设置 schema
scripts/            # check.sh（全量质量门闩）/ make-dmg.sh（macOS DMG）
.github/workflows/  # ci.yml 与 release.yml（macOS + Windows 矩阵构建）
docs/contracts/     # IPC 契约单一事实源（随代码同提交演进）
docs/superpowers/   # 研发实施计划
.kb.json            # 知识库联动元信息（不含私有路径）
AGENTS.md           # 研发硬门闩与安全红线
```

## 研发与文档

- 研发硬门闩：[`AGENTS.md`](AGENTS.md)
- IPC 契约：[`docs/contracts/02-ipc-contract.md`](docs/contracts/02-ipc-contract.md)
- Stitch 项目：[Sweep Desktop](https://stitch.google.com/projects/2327654676151931483)（完整 PRD、`DESIGN.md` 与 Stitch 快照由维护者知识库 `sweep` 项目维护）

## 本地开发与检查

环境要求：Node 20+、pnpm 10+、Rust 1.90+。

```bash
pnpm install
pnpm dev              # 启动 Tauri 桌面开发窗口
bash scripts/check.sh # 契约/i18n 一致性 + clippy + cargo test + typecheck + lint + vitest + vite build
```
