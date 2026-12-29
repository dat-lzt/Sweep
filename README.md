# Sweep

默认离线、纯本地运行的跨平台系统清理与效率桌面应用（macOS Apple Silicon / Intel + Windows x64，平台适配层预留 Linux 扩展位）。无账号、无登录、无云同步、无统计埋点；软件更新检查与系统托盘默认关闭，仅在用户显式开启时运行。

应用标识：`app.sweep.desktop` · 当前版本：`0.1.0`

## 界面预览

> 以下截图由 `pnpm ui-smoke` 渲染当前构建产物生成（示例数据，深浅双主题对齐）。

| 一键清理（深色） | 深度清理 · 垃圾与缓存（深色） |
| :---: | :---: |
| ![一键清理深色模式](docs/assets/screenshots/quick-idle-dark.png) | ![深度清理深色模式](docs/assets/screenshots/deep-clean-dark.png) |

| 深度清理 · 垃圾与缓存（浅色） | 深度清理 · 应用残留（孤儿数据） |
| :---: | :---: |
| ![深度清理浅色模式](docs/assets/screenshots/deep-clean-light.png) | ![应用残留深色模式](docs/assets/screenshots/deep-orphans-dark.png) |

| 软件管理 | 磁盘空间分析（Treemap） |
| :---: | :---: |
| ![软件管理](docs/assets/screenshots/apps-dark.png) | ![磁盘分析 Treemap](docs/assets/screenshots/diskmap-dark.png) |

| 系统状态与进程 | 效率工具弹窗 |
| :---: | :---: |
| ![系统状态与进程](docs/assets/screenshots/status-dark.png) | ![效率工具弹窗](docs/assets/screenshots/utilities-dark.png) |

<p align="center">
  <img src="docs/assets/screenshots/tray-popover-dark.png" alt="状态栏下拉监控面板" width="320" />
</p>

## 核心能力（五入口工作台）

- **清理（`一键 / 深度` 双模式）**
  - **一键清理（Quick Clean）**：只扫描 `Safe` 级可安全重建缓存、过期日志与临时文件，强制移入废纸篓 / 回收站。
  - **深度清理（Deep Clean）**：8 个独立模块工作台：
    1. `junk` 垃圾与缓存（严格排除书签、Cookie、密码、会话与历史）
    2. `trash` 废纸篓 / 回收站（单独确认后直接清空）
    3. `dev` 开发者产物与包管理器缓存（`node_modules`、`target`、`.gradle`、`build`、`DerivedData`、npm/pnpm/yarn/pip/cargo/go/Homebrew）
    4. `uninstall` 应用残留（仅扫描已卸载应用留下的孤儿数据目录与 `.savedState`/`.plist`，排除已安装应用本体、`Caches` 与 `Logs`；区分 `exact` 反向域名与 `fuzzy` 模糊目录名，全部默认不勾选）
    5. `large` 大文件与旧文件（按最小体积与未修改天数筛选）
    6. `duplicates` 重复文件（size → 64KB 头尾采样 → 全量 `BLAKE3`；前后端双重兜底每组至少保留 1 份）
    7. `hygiene` 系统卫生（空目录与失效符号链接）
    8. `ai` AI 工具缓存与会话产物（跳过云盘同步目录与敏感凭证，会话/worktree/失效配置默认不勾选）
- **软件（`卸载 / 启动项 / 更新`）**
  - **卸载**：支持拖入 `.app` 识别残留、仅清理数据、CLI 清单以及多选批量卸载（系统保护与 CLI 项自动禁用）。
  - **启动项**：查看用户 / 系统登录项与启动项，支持受控开关与清理孤立项。
  - **更新（Phase 4，默认离线授权门）**：显式授权后调用本机包管理器（macOS `brew` / `mas` / `npm` 全局 + Sparkle 只读提示；Windows `winget` / `scoop` / `npm` 全局），含双重防降级、等待应用退出保护、≤3 路同源串行并发队列与忽略版本管理。
- **优化**：普通用户态可逆系统优化（刷新 Dock / Finder、字体与图标缓存等；Windows 对应 Explorer / 缩略图），高权限项诚实标注待可选 Helper（Phase 5）。
- **分析**：全盘扫描、Squarified Treemap 可视化、目录 / 最大文件双视图、多选移至废纸篓与空间增长对比。
- **状态**：8 张硬件与健康度遥测卡、实时进程表（搜索 / 排序 / 结束 / 强杀、系统进程保护锁）、疑似残留开发进程、本地只读系统诊断报告（Doctor）。
- **效率工具与托盘（免特权）**
  - **效率工具弹窗**：保持屏幕常亮（macOS `caffeinate`：`15 分钟 / 1 小时 / 一直`）、清洁屏幕（全屏纯黑锁 + 长按 `Esc` 2 秒解锁）、外置磁盘安全弹出（白名单校验设备 ID）、只读隐私状态检测（不支持时如实上报）。
  - **状态栏下拉监控面板**：默认关闭，开启系统托盘后左键点击状态栏图标弹出紧凑监控与快捷工具小窗（支持唤起主窗、跨窗触发清洁屏幕、退出）。
- **外观与安全体验**：深色 / 浅色双主题完整对齐（跟随系统或手动切换）、macOS Overlay 透明悬浮标题栏、中英双语、通配符白名单、清理历史记录与 JSON / Markdown 报告导出。

## 尚未包含的能力（Phase 5 / 外部依赖）

以下能力需独立签名特权 `sweep-helper` 或外部硬件/证书，目前如实降级未启用：风扇档位调节、电池限充、Wi-Fi 低延迟模式、高权限系统优化、外接屏 DDC 控制、macOS 访达剪切（`⌘X / ⌘V`）；正式外发需 Apple Developer ID 签名公证与 Windows 真机验证。

## 仓库结构

```text
apps/desktop/       # Tauri 2 + Vue 3.5 + Pinia + Rust 单向分层桌面应用
packages/contracts/ # 共享 IPC 命令名（49）、事件名（11）、DTO、错误码与设置 schema
scripts/            # check.sh（L0–L1 门闩）/ ui-smoke.mjs（L2 截图烟雾）/ make-dmg.sh（macOS DMG）
.github/workflows/  # ci.yml（契约/前端 + macOS/Windows clippy+test）与 release.yml（三端打包草稿 Release）
docs/assets/        # README 界面预览截图
docs/contracts/     # IPC 契约单一事实源（随代码同提交演进）
docs/superpowers/   # 研发实施计划
.kb.json            # 知识库联动元信息（不含私有路径）
AGENTS.md           # 研发硬门闩与安全红线
```

## 研发与文档

- 研发硬门闩：[`AGENTS.md`](AGENTS.md)
- IPC 契约：[`docs/contracts/02-ipc-contract.md`](docs/contracts/02-ipc-contract.md)
- Stitch 项目：[Sweep Desktop](https://stitch.google.com/projects/2327654676151931483)（完整 PRD、`DESIGN.md`、Specs 与 Stitch 快照由维护者知识库 `sweep` 项目维护）

## 本地开发、检查与打包

环境要求：Node 20+、pnpm 10+、Rust 1.90+。

```bash
pnpm install
pnpm dev                                              # 启动 Tauri 桌面开发窗口
bash scripts/check.sh                                 # 49 IPC / 13 ErrorCode / 626 i18n 一致性 + clippy + cargo test + typecheck + lint + vitest + vite build
pnpm ui-smoke                                         # Playwright L2 布局断言与深浅色截图回归（输出至 tmp/ui-smoke/）
pnpm --filter @sweep/desktop tauri build --bundles app
bash scripts/make-dmg.sh                              # 生成并 ad-hoc 签名 macOS DMG
```

### GitHub 自动构建与发布

- **CI（`.github/workflows/ci.yml`）**：每次 push / PR 到 `main` 自动运行契约与双语一致性、前端校验，并在 `macos-15` 与 `windows-latest` 执行 `cargo clippy -- -D warnings` 与 `cargo test`。
- **Release（`.github/workflows/release.yml`）**：推送 `v*` 标签或手动触发 `workflow_dispatch`，自动构建 `macos-arm64`（DMG）、`macos-x64`（DMG）与 `windows-x64`（NSIS / MSI），生成 `SHA256SUMS.txt` 并创建 **Draft GitHub Release**。未配置签名 Secrets 时自动跳过正式公证并回退至本地签名。
