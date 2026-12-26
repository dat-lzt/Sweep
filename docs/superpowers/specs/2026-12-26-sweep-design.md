# Sweep 设计规范（v0.1.0）

> 日期：2026-12-26  
> 应用标识：`app.sweep.desktop`  
> 目标仓库：`git@github.com:dat-lzt/Sweep.git`（私有）  
> 参考架构与设计基线：`/Users/lzt/Desktop/Pare`（只读借鉴，不修改、不依赖）

---

## 1. 背景、定位与边界

### 1.1 产品定位

**Sweep** 是一款纯本地离线的跨平台系统清理桌面应用（macOS Apple Silicon / Intel + Windows x64，平台适配层预留 Linux 扩展位）。核心目标是用零心理负担与高安全性替代收费且臃肿的商业清理软件，围绕**双模式**展开：

- **一键清理（Quick Clean）**：极致克制，只处理 100% 可安全重建的 `Safe` 级项目，默认且强制移入废纸篓/回收站，点一次完成扫描与清理。
- **深度清理（Deep Clean）**：完整自主可控的精密工作台，覆盖 7 个独立扫描模块，支持风险分层筛选、自定义目录、白名单排除、定位文件、报告导出与可选永久删除。

### 1.2 核心原则（红线）

- **纯本地离线**：无账号、无登录、无云同步、无统计埋点、无自动更新、无常驻后台守护进程（按需启动，关窗退出）。
- **安全与可控优先**：默认只扫描预览；`Caution` 与 `Advanced` 级项默认不勾选；一键清理只允许 `Safe` 级且强制走废纸篓/回收站；永久删除必须弹出明确二次确认（列出数量与总体积）。
- **严禁越界与误删**：所有清理动作在后端执行前强制二次经过 `domain/path_guard.rs` 校验；绝不跟随符号链接递归删除；重复文件每组前后端双重兜底至少保留 1 份。
- **结构化错误与双语**：后端 IPC 禁止硬编码中文错误文案，统一返回 `SweepError { code, module, detail, retryable }`，前端通过 `zh-CN` / `en` 词典映射。

### 1.3 明确不做项

- 内存加速/“一键释放 RAM”、杀毒防护、驱动更新、Windows 注册表批量清理等低收益或高风险伪需求。
- 托盘常驻监控、定时弹窗提醒或开机自启。
- 本期不产出 Linux 安装包（仅在 `infra/platform/linux.rs` 预留适配接口与编译兜底）。
- 不修改、不移动、不引用 `/Users/lzt/Desktop/Pare` 中的任何源码或构建产物。

---

## 2. Monorepo 目录与单向分层架构

完整借鉴 Pare 的 Monorepo 组织方式与单向依赖纪律：

```text
Sweep/
├── apps/
│   └── desktop/                  # Tauri 2 + Vue 3.5 + Pinia + Rust
│       ├── package.json          # @sweep/desktop
│       ├── index.html
│       ├── vite.config.ts
│       ├── vitest.config.ts
│       ├── eslint.config.js
│       ├── tsconfig.json
│       ├── src/                  # 前端单向分层
│       └── src-tauri/            # Rust 单向分层 + capabilities + permissions + icons
├── packages/
│   └── contracts/                # @sweep/contracts：IPC 命令名、DTO、错误码、枚举、默认设置
├── scripts/
│   ├── check.sh                  # 一键全量质量门闩
│   └── make-dmg.sh               # macOS DMG 生成脚本
├── .github/
│   └── workflows/
│       ├── ci.yml                # PR / push main：契约、i18n、clippy、cargo test、前端门闩
│       └── release.yml           # v* 标签矩阵构建：macOS arm64/x64 .dmg + Windows x64 .exe/.msi
├── docs/
│   ├── prd/                      # 单一事实源 PRD 与 IPC 契约
│   └── superpowers/
│       ├── specs/                # 本设计文档
│       └── plans/                # 实施计划
├── DESIGN.md                     # Obsidian Slate / Crisp Paper Tool 双主题 token
├── AGENTS.md                     # 研发门闩与安全红线
├── package.json                  # pnpm workspace root
├── pnpm-workspace.yaml
└── README.md
```

### 2.1 Rust 后端分层（`apps/desktop/src-tauri/src/`）

严格单向依赖：**`commands/ → services/ → domain/ ← infra/`**

```text
src/
├── main.rs                       # 二进制入口
├── lib.rs                        # Tauri Builder、状态注入、命令注册、窗口图标
├── commands/                     # 薄入口层：参数校验 + 调用 service + Result<T, SweepError>
│   ├── mod.rs
│   ├── scan.rs                   # scan_start / scan_cancel
│   ├── clean.rs                  # clean_start / clean_cancel
│   ├── data.rs                   # load_settings / save_settings / reset_settings / load_history / clear_history / add_whitelist / remove_whitelist
│   └── system.rs                 # system_info / reveal_path / open_trash / export_report
├── services/                     # 用例编排层：独立取消令牌、generation_id、二次校验、事件节流
│   ├── mod.rs
│   ├── scan_service.rs           # 按模式与模块调度扫描器，节流推送结果
│   ├── clean_service.rs          # 清理前强制二次校验（path_guard + 白名单 + 进程 + 去重保留）
│   ├── history_service.rs        # 清理历史记录读取、追加、清空
│   └── report_service.rs         # JSON 扫描报告导出
├── domain/                       # 纯领域层：零 I/O、零 tauri 依赖、独立单测
│   ├── mod.rs
│   ├── error.rs                  # ErrorCode + SweepError
│   ├── types.rs                  # Mode / ModuleId / RiskLevel / DeleteStrategy / MatchConfidence / ScanItem / CleanItemResult
│   ├── settings.rs               # SettingsV1 默认值与校验规范化
│   ├── history.rs                # CleanHistoryEntry / CleanHistoryItem
│   ├── path_guard.rs             # 受保护路径黑名单、symlink 规则、白名单前缀匹配、路径规范化
│   ├── dedupe.rs                 # 重复文件智能保留策略与“每组至少留 1 份”校验
│   └── rules/                    # 声明式规则定义（零 I/O）
│       ├── mod.rs
│       ├── junk.rs               # 系统/应用/浏览器缓存、日志、崩溃报告、临时文件
│       ├── dev.rs                # 开发者构建产物名与包管理器缓存目录规则
│       └── uninstall.rs          # 应用标识到残留目录的匹配评分规则
└── infra/                        # 外部 I/O 与平台差异层（#[cfg(target_os)]）
    ├── mod.rs
    ├── scanner.rs                # 可中断并行目录遍历（不跟随 symlink）与大小聚合
    ├── hasher.rs                 # 三阶段重复文件哈希（size → 64KB 头尾采样 → full BLAKE3）
    ├── trash_ops.rs              # trash crate 移入废纸篓/回收站 + 安全永久删除
    ├── fs_safe.rs                # 原子写（.sweeptmp + rename）、符号链接本身识别与解除
    ├── logger.rs                 # 可选调试日志
    ├── settings_store.rs         # settings.json 持久化
    ├── history_store.rs          # history.json 持久化（自动上限裁剪，如最近 200 次）
    ├── modules/                  # 7 个独立扫描适配器（互不耦合）
    │   ├── mod.rs
    │   ├── junk.rs
    │   ├── trash.rs
    │   ├── dev.rs
    │   ├── uninstall.rs
    │   ├── large.rs
    │   ├── duplicates.rs
    │   └── hygiene.rs
    └── platform/
        ├── mod.rs                # PlatformAdapter trait/函数边界
        ├── macos.rs              # ~/Library/*、废纸篓、.app Bundle、sysinfo 进程名
        ├── windows.rs            # AppData/Local/Temp、回收站、安装项、sysinfo 进程名
        └── linux.rs              # 编译占位实现
```

### 2.2 Vue 前端分层（`apps/desktop/src/`）

严格单向依赖：**`features/ → components/ → composables/ → stores/ → lib/ → i18n/ + styles/`**

```text
src/
├── main.ts                       # 挂载 Vue / Pinia / i18n
├── App.vue                       # 单窗口壳层：48px 顶栏 + 双模式视图切换 + 弹窗挂载
├── features/
│   ├── quick/                    # QuickWorkbench（idle / scanning / ready / done）
│   ├── deep/                     # DeepWorkbench（ModuleTabs / ResultTable / FilterRail / ActionBar）
│   ├── history/                  # HistoryDialog
│   ├── settings/                 # SettingsDialog（外观语言 / 扫描规则 / 阈值与目录 / 白名单 / 调试）
│   └── about/                    # AboutDialog（动态版本 / 离线声明 / 平台信息 / 保护范围说明）
├── components/                   # 无业务副作用原子控件（Icon / Segmented / Toggle / DialogSheet / ProgressBar / EmptyState / ConfirmPermanentModal）
├── composables/                  # useThemeAndLocale / useShortcuts / useSelection
├── stores/
│   ├── sweep.ts                  # 模式、扫描状态机、7 模块结果、勾选集合、清理状态、IPC 事件绑定
│   └── settings.ts               # 设置持久化、白名单快捷操作
├── lib/
│   ├── api.ts                    # Tauri invoke/listen 封装 + plain() 去响应式代理
│   ├── format.ts                 # 字节、百分比、相对时间、路径缩写
│   └── errors.ts                 # SweepError → i18n 文案映射
├── i18n/
│   ├── index.ts
│   └── messages/
│       ├── zh-CN.json
│       └── en.json
└── styles/
    ├── tokens.css                # 严格对齐 Pare 的深/浅双主题语义 token
    ├── base.css                  # Reset、滚动条、tabular-nums、focus ring
    └── components.css            # 原子控件与 WKWebView/WebView2 -webkit-appearance 重置
```

---

## 3. 视觉设计与双模式交互

沿用 Pare 的 **Precision Dark Utility** 风格（`Obsidian Slate` `#090a0d` 深色 / `Crisp Paper Tool` `#f7f8fa` 浅色，默认 `system` 跟随系统，indigo `#5e6ad2` / `#4f46e5` 强调色仅用于主操作按钮、激活态与焦点环）：

- **窗口**：默认 `1080×720`，最小 `860×580`，macOS 开启 `acceptFirstMouse: true`。
- **顶栏（`48px`）**：左侧品牌徽章 `Sweep` + `Local · Offline` 状态徽标；中间分段开关 **`一键清理 | 深度清理`**（记住上次选择，首次默认「一键清理」）；右侧安静图标按钮：`历史`、`设置`、`关于`。
- **数字纪律**：字节大小、项目数、耗时、百分比统一使用等宽字体与 `font-variant-numeric: tabular-nums`。
- **原生控件规范**：所有自定义开关、分段按钮、复选框、滑杆显式 `-webkit-appearance: none; appearance: none;`；所有 `<button>` 显式 `type="button"`；遵守 `prefers-reduced-motion: reduce`。

### 3.1 一键清理模式（Quick Clean）

单栏居中低噪工作台，仅包含以下 4 个状态：

1. **未扫描（`idle`）**：大号主按钮「开始扫描」+ 一句话范围说明（“仅扫描可安全重建的系统/浏览器缓存、临时文件与过期日志，不影响账号、聊天记录与个人文档”）。
2. **扫描中（`scanning`）**：细进度条 + 当前正在扫描的子类别 + 实时累计可释放体积 + `取消` 按钮。
3. **就绪（`ready`）**：醒目总可释放体积（若为 0 显示“系统很干净”）+ 3~4 行可折叠类别摘要（可点击跳转深度模式查看明细）+ 单个高对比主按钮 **`一键清理 (XX GB)`**；**无勾选树、无风险下拉、无永久删除选项**。
4. **完成（`done`）**：实际释放空间、移入废纸篓项数、跳过项数量及原因分类（如“被运行中应用占用”），并提供 `打开废纸篓 / 回收站` 与 `重新扫描`。

### 3.2 深度清理模式（Deep Clean）

复用 Pare 的 **`1fr` 主工作区 + `304px` 右侧控制栏 + `56px` 底部操作栏**：

- **左侧主工作区**：顶部 7 模块 Tab（带条目数与体积角标）+ 按模块定制的简洁 hairline 表格（勾选框 | 名称与路径/来源提示 | 风险/置信标签 | 最后修改时间 | 大小 | 行操作：定位 / 加入白名单）。
  - **1. `junk` 垃圾与缓存**：系统缓存、用户应用缓存、浏览器缓存（Chrome / Safari / Edge / Firefox / Arc 等，严格排除书签、Cookie、密码、会话、历史）、日志、崩溃报告、临时文件、以及用户自定义的额外缓存目录。
  - **2. `trash` 废纸篓 / 回收站**：预览顶层条目与体积，单独控制清理。
  - **3. `dev` 开发者产物**：扫描用户配置的 `devRoots`（默认自动探测常见目录如 `~/Projects`、`~/Developer`、`~/Code`、`~/Desktop` 中含工程标记文件的子目录，但严格不跨越非用户目录），识别 `node_modules`、`target`、`.gradle`、`build`（需确认存在 `build.gradle*` 等工程标记）、`DerivedData`、以及 npm/pnpm/yarn/pip/cargo/go/Homebrew 缓存；默认按「未修改天数」降序显示活跃度提示。
  - **4. `uninstall` 应用卸载与残留**：枚举已安装应用（macOS `/Applications` 与 `~/Applications` 下 `.app`；Windows 注册表 Uninstall 项及安装路径），基于 bundle ID / 应用名匹配关联数据目录（macOS `Application Support`、`Caches`、`Preferences`、`Logs`、`Containers`、`Saved Application State`；Windows `AppData\Local`、`AppData\Roaming`）；明确区分 `exact`（高置信，bundle ID 精准匹配）与 `fuzzy`（模糊名称匹配，**默认不勾选**）。
  - **5. `large` 大文件与旧文件**：扫描用户选定根目录（默认 `~/Downloads` 与可自定义目录），按最小体积阈值（默认 `100 MB`）和未修改天数筛选。
  - **6. `duplicates` 重复文件**：对选定根目录执行三阶段去重（文件大小分组 → 头尾各 `64 KB` 采样哈希 → 全文件 `BLAKE3` 哈希）；提供一键保留策略（`keep_oldest` / `keep_newest` / `keep_shallowest`），每组禁用全选删除并高亮保留副本。
  - **7. `hygiene` 系统卫生**：扫描选定根目录下的空目录（不含 `.git` 等隐藏元数据目录）与失效符号链接（仅删链接本身）。
- **右侧控制栏（`304px`）**：当前模块快捷操作（扫描当前模块 / 全量深度扫描）、筛选器（风险等级 `Safe | Caution | Advanced`、最小体积、未修改天数、关键词搜索、重复保留策略）、扫描根目录管理、删除策略（**`移到废纸篓`（默认） | `永久删除`（警告态）**）、风险与白名单提示卡。
- **底部操作栏（`56px`）**：当前已选 `N 项 · XX GB`、`排除白名单` 快捷入口、`导出报告 (JSON)`、`重新扫描`、主按钮 **`清理已选 (N)` / `取消`**。

---

## 4. 核心契约与数据流（`packages/contracts`）

### 4.1 枚举与错误模型

- `Mode`: `'quick' | 'deep'`
- `ModuleId`: `'junk' | 'trash' | 'dev' | 'uninstall' | 'large' | 'duplicates' | 'hygiene'`
- `RiskLevel`: `'safe' | 'caution' | 'advanced'`
- `DeleteStrategy`: `'trash' | 'permanent'`
- `MatchConfidence`: `'exact' | 'fuzzy'`（用于应用残留关联）
- `KeepStrategy`: `'oldest' | 'newest' | 'shallowest'`（用于重复文件）
- `SweepError`: `{ code: ErrorCode; module?: ModuleId; detail?: string; retryable: boolean }`
  - `ErrorCode`: `'INVALID_PATH' | 'PROTECTED_PATH' | 'WHITELISTED_PATH' | 'SYMLINK_BLOCKED' | 'NOT_FOUND' | 'PERMISSION_DENIED' | 'IN_USE' | 'TRASH_FAILED' | 'IO_ERROR' | 'CANCELLED' | 'DUPLICATE_KEEP_REQUIRED' | 'SETTINGS_INVALID' | 'EXPORT_FAILED'`

### 4.2 IPC 命令

| 命令 | 入参 | 返回值 | 说明 |
| --- | --- | --- | --- |
| `scan_start` | `{ generationId, mode, modules[], roots? }` | `{ generationId }` | 启动异步扫描（取消旧同代或使用独立令牌），通过事件回传 |
| `scan_cancel` | `{ generationId }` | `void` | 立即置位取消令牌，后台遍历尽快退出 |
| `clean_start` | `{ generationId, scanGenerationId, mode, strategy, itemIds[] }` | `{ generationId }` | 后端基于服务端缓存的扫描结果（按 `scanGenerationId` + `itemIds`）二次校验后执行清理，返回结果事件 |
| `clean_cancel` | `{ generationId }` | `void` | 停止后续条目清理（已原子完成的条目保留记录） |
| `load_settings` | `void` | `SettingsV1` | 读取并归一化配置 |
| `save_settings` | `{ settings }` | `SettingsV1` | 校验并原子写入 `settings.json` |
| `reset_settings` | `void` | `SettingsV1` | 恢复默认设置 |
| `load_history` | `void` | `CleanHistoryEntry[]` | 读取最近清理历史 |
| `clear_history` | `void` | `void` | 清空历史记录 |
| `add_whitelist` | `{ path }` | `SettingsV1` | 规范化路径并加入白名单 |
| `remove_whitelist` | `{ path }` | `SettingsV1` | 从白名单移除 |
| `reveal_path` | `{ path }` | `void` | 在访达 / 资源管理器中定位 |
| `open_trash` | `void` | `void` | 打开系统废纸篓 / 回收站 |
| `export_report` | `{ path, report }` | `void` | 原子写入 JSON 扫描报告 |
| `system_info` | `void` | `SystemInfo` | 应用版本、平台、架构、默认扫描根目录、受保护路径概要 |

### 4.3 节流事件

- `sweep://scan-progress`: `{ generationId, module, phase, scannedPaths, foundItems, totalBytes, currentPath }`（节流 `≤ 15 msg/s`）
- `sweep://scan-item-batch`: `{ generationId, module, items: ScanItem[] }`（按批最多 100 条或 150ms 推送）
- `sweep://scan-done`: `{ generationId, mode, cancelled, durationMs, summaries: ModuleSummary[], error? }`
- `sweep://clean-progress`: `{ generationId, completed, total, reclaimedBytes, currentPath, result: CleanItemResult }`
- `sweep://clean-done`: `{ generationId, cancelled, reclaimedBytes, cleanedCount, skippedCount, failedCount, historyId }`

---

## 5. 安全护栏细则（`domain/path_guard.rs` & `clean_service.rs`）

1. **受保护路径黑名单**：
   - **通用禁止**：文件系统根目录（`/`、`C:\`）、用户主目录本身（`$HOME`、`%USERPROFILE%`）、`.ssh`、`.gnupg`、`.aws`、`.kube`、`Desktop`/`Documents`/`Pictures` 本身（非单条子文件分析时不允许作为垃圾规则目标）。
   - **macOS**：`/System`、`/usr`、`/bin`、`/sbin`、`/lib`、`/etc`、`/var/db`、`/Library/Keychains`、`~/Library/Keychains`、`~/Library/Mail`、`~/Library/Messages`、浏览器 `Bookmarks`/`Cookies`/`Login Data`/`History`/`key4.db`/`logins.json`。
   - **Windows**：`C:\Windows`、`C:\Program Files`、`C:\Program Files (x86)`（除 `uninstall` 显式选中且通过校验的单一安装项）、`AppData\Local\Microsoft\Credentials`、`AppData\Roaming\Microsoft\Protect`、同上浏览器敏感数据文件。
2. **符号链接防护**：
   - 遍历时 `follow_links(false)`，防止循环引用与跨边界逃逸。
   - 清理非 `hygiene` 模块条目时，若目标在执行前变成指向外部的符号链接，拒绝递归删除；若属于失效符号链接，仅执行 `remove_file` 解除链接本身。
3. **清理前二次校验**：
   - `clean_service` **不信任前端提交的路径、风险标签或类别**，而是凭 `scanGenerationId + itemIds` 读取服务端保存的当次扫描结果快照，并重新依据 `path_guard`、最新用户白名单、`mode == Quick → 仅允许 Safe`、以及重复文件 `dedupe::validate_group_selection`（基于服务端分组）做全量核验。
   - **废纸篓模块特殊处理**：`trash` 模块条目已在回收站/废纸篓中，仅执行直接移除而非再次调用移入废纸篓接口；前端需明确提示“清空废纸篓条目不可撤销”并经确认。
   - **卸载权限处理**：遇到需要管理员权限的应用目录（如受限 `/Applications` 或 Windows `Program Files`），不尝试提权或绕过权限，返回 `PERMISSION_DENIED` 并提供「在访达/资源管理器中定位」引导用户处理。
   - 检测目标是否与当前运行中进程相关（通过 `sysinfo` 对比可执行路径与安装目录）；命中时标为 `skipped`（`code: IN_USE`）。
4. **权限与原子写入**：
   - 配置文件与历史文件统一先写 `.sweeptmp` 再原子重命名；Unix 执行重任务降低优先级（`nice +10`），Windows 设置 `BELOW_NORMAL_PRIORITY_CLASS`。

---

## 6. 测试、门闩与跨平台发布

- **Rust 单元测试（`domain/`）**：覆盖路径护栏（macOS + Windows 规则字符串/边界/父子路径重叠）、白名单匹配、symlink 防护、重复文件保留策略（禁止全删）、规则映射、设置默认与归一化、错误序列化。
- **Rust 集成测试（`services/` + `infra/`）**：基于临时夹具目录验证：
  - 模拟缓存/日志/浏览器敏感文件混合目录（敏感文件必须被排除）
  - 开发者产物识别（`node_modules`、`target`）
  - 重复文件三阶段 `BLAKE3` 去重 + 尝试全删某组被后端拦截
  - 空目录与失效软链识别、symlink 指向夹具外部诱饵绝不误删外部文件
  - 扫描取消令牌生效
- **前端测试（`vitest`）**：`format.ts`、`errors.ts`、`sweep` store 双模式状态机、`zh-CN.json` 与 `en.json` 键完全一致校验。
- **一键门闩（`scripts/check.sh`）**：`@sweep/contracts` 类型检查 → i18n 键一致性检查 → `cargo clippy --all-targets -- -D warnings` → `cargo test` → `eslint` → `vue-tsc --noEmit` → `vitest run` → `vite build`。
- **GitHub Actions**：
  - `ci.yml`：Push `main` / PR 时在 `macos-latest` 与 `windows-latest` 上跑检查与构建。
  - `release.yml`：推送 `v*` 标签或手动触发，矩阵构建 macOS `aarch64` `.dmg`、macOS `x86_64` `.dmg` 与 Windows `x64` NSIS `.exe`/`.msi`（无签名 Secrets 时走 ad-hoc / unsigned 构建）。

---

## 7. 实施拆分顺序（供 `writing-plans` 使用）

按单向分层逐步交付，每步可独立编译验证：

1. **脚手架与文档契约**：Monorepo（`pnpm-workspace.yaml`、`packages/contracts`、`apps/desktop` 骨架）、`DESIGN.md`、`AGENTS.md`、`README.md`、`docs/prd/`。
2. **Rust 领域层（`domain/`）**：错误模型、类型、设置、历史、`path_guard`、`dedupe`、规则模块及单测。
3. **Rust 基础设施与服务层（`infra/` + `services/` + `commands/`）**：平台适配、遍历器、`BLAKE3` 哈希、废纸篓/永久删除、7 大扫描模块、双模式扫描与清理服务、集成测试。
4. **Vue 前端实现**：语义 token 与原子组件、`QuickWorkbench`、`DeepWorkbench`（7 模块 + 筛选栏 + 操作栏）、`HistoryDialog` / `SettingsDialog` / `AboutDialog`、`zh-CN` & `en` 词典、前端测试。
5. **门闩、CI 与桌面实测**：`scripts/check.sh`、`scripts/make-dmg.sh`、`.github/workflows/{ci,release}.yml`，在本地 macOS 跑通全量检查与桌面端启动验证。
