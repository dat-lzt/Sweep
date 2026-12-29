# 02 · IPC 契约与错误码（Phase 4）

与 `packages/contracts/src/index.ts`、`apps/desktop/src-tauri/permissions/app.toml`、`apps/desktop/src-tauri/src/lib.rs` 保持严格一致。

## 命令清单（49 个）

| 命令 | 入参 | 返回 | 说明 |
| --- | --- | --- | --- |
| `scan_start` | `{ generationId, mode, modules, roots? }` | `{ generationId }` | 启动异步扫描 |
| `scan_cancel` | `{ generationId }` | `void` | 取消指定代际扫描 |
| `clean_start` | `{ generationId, scanGenerationId, mode, strategy, itemIds }` | `{ generationId }` | 基于服务端快照二次校验并清理 |
| `clean_cancel` | `{ generationId }` | `void` | 停止后续条目清理 |
| `load_settings` | `void` | `SettingsV1` | 读取并归一化设置 |
| `save_settings` | `{ settings }` | `SettingsV1` | 校验并原子保存设置 |
| `reset_settings` | `void` | `SettingsV1` | 恢复默认设置 |
| `load_history` | `void` | `CleanHistoryEntry[]` | 读取清理历史（最多 200 条） |
| `clear_history` | `void` | `void` | 清空历史记录 |
| `add_whitelist` | `{ path }` | `SettingsV1` | 规范化并加入白名单 |
| `remove_whitelist` | `{ path }` | `SettingsV1` | 移除白名单路径 |
| `reveal_path` | `{ path }` | `void` | 在访达 / 资源管理器中定位 |
| `open_trash` | `void` | `void` | 打开系统废纸篓 / 回收站 |
| `export_report` | `{ path, report }` | `void` | 原子导出 JSON 扫描报告 |
| `export_markdown_report` | `{ path, report }` | `void` | 原子导出 Markdown 扫描报告 |
| `export_text_file` | `{ path, content }` | `void` | 原子导出纯文本/Markdown 内容（如诊断报告） |
| `system_info` | `void` | `SystemInfo` | 应用版本、平台与默认路径概要 |
| `get_capabilities` | `void` | `CapabilityReport` | 权限状态与跨平台能力支持矩阵 |
| `open_system_settings` | `{ pane }` | `void` | 打开系统隐私或登录项设置面板 |
| `apps_list` | `{ includeCli? }` | `InstalledAppEntry[]` | 枚举已安装应用（可选含 CLI） |
| `apps_inspect_drop` | `{ paths }` | `InstalledAppEntry[]` | 解析拖入的应用路径及关联残留 |
| `apps_residuals` | `{ appId }` | `AppResidual[]` | 获取指定应用的关联残留项 |
| `apps_uninstall` | `{ request }` | `UninstallResult` | 执行应用卸载或仅清理数据 |
| `startup_list` | `void` | `StartupEntry[]` | 枚举登录项与启动项 |
| `startup_set_enabled` | `{ id, enabled }` | `StartupEntry` | 启用或禁用可控启动项 |
| `startup_remove_orphan` | `{ id }` | `void` | 移除孤立启动项 |
| `diskmap_scan_start` | `{ request }` | `DiskMapScanStartResponse` | 启动磁盘空间分析异步扫描 |
| `diskmap_scan_cancel` | `{ generationId }` | `void` | 取消指定代际磁盘空间扫描 |
| `diskmap_trash_items` | `{ scanGenerationId, nodeIds }` | `CleanDonePayload` | 将选中节点移至废纸篓并校验快照 |
| `diskmap_largest_files` | `{ scanGenerationId, limit? }` | `DiskNode[]` | 查询扫描代际下的大文件列表 |
| `optimize_list_tasks` | `void` | `OptimizeTask[]` | 列出当前平台可用的优化任务及前置检查状态 |
| `optimize_run` | `{ taskIds }` | `OptimizeRunResult` | 执行所选优化任务并返回结果 |
| `status_snapshot` | `void` | `StatusSnapshot` | 读取当前系统状态与健康评分快照 |
| `status_list_processes` | `{ sort, ascending, query }` | `ProcessEntry[]` | 列出并排序/筛选当前进程 |
| `status_list_stale_dev_processes` | `void` | `ProcessEntry[]` | 列出疑似残留的开发进程 |
| `status_kill_process` | `{ pid, force }` | `void` | 结束指定进程（受保护进程强制拦截） |
| `tray_set_config` | `{ config }` | `SettingsV1` | 更新托盘与流量统计配置（默认全关闭） |
| `doctor_generate_report` | `void` | `DoctorReport` | 生成本地只读诊断报告与 Markdown 文本 |
| `updates_check` | `{ oneTimeConsent? }` | `UpdateCheckResult` | 显式授权后检查本机软件与 CLI 更新 |
| `updates_run` | `{ request }` | `UpdateRunResponse` | 基于快照校验并发执行受控更新队列（≤3，同源串行） |
| `updates_cancel` | `{ generationId }` | `void` | 取消指定更新代际的排队项 |
| `updates_ignore` | `{ id, version? }` | `SettingsV1` | 持久化忽略指定更新条目或版本 |
| `updates_unignore` | `{ id }` | `SettingsV1` | 移除指定更新条目的忽略规则 |
| `utilities_get_keep_awake` | `void` | `KeepAwakeStatus` | 读取保持常亮运行状态 |
| `utilities_set_keep_awake` | `{ mode }` | `KeepAwakeStatus` | 切换保持常亮预设（`off` / `m15` / `h1` / `indefinite`） |
| `utilities_list_volumes` | `void` | `ExternalVolume[]` | 枚举可弹出的外置物理磁盘 |
| `utilities_eject_volume` | `{ deviceId }` | `void` | 白名单校验后安全弹出外置磁盘 |
| `utilities_privacy_status` | `void` | `PrivacyStatus` | 只读检测摄像头 / 麦克风状态（不支持时如实上报） |
| `utilities_toggle_tray_popover` | `{ action? }` | `void` | 切换下拉监控小面板、唤起主窗口或退出应用 |

## 事件清单（11 个）

- `sweep://scan-progress`（节流 ≤ 15 msg/s）
- `sweep://scan-item-batch`（≤ 100 条或 150ms）
- `sweep://scan-done`
- `sweep://clean-progress`
- `sweep://clean-done`
- `sweep://diskmap-progress`
- `sweep://diskmap-done`
- `sweep://status-tick`
- `sweep://updates-progress`
- `sweep://updates-done`
- `sweep://open-clean-screen`

## 模块与扩展字段（Phase 1 契约预留）

- `ModuleId` 新增 `"ai"`（共 8 个模块：`junk`、`trash`、`dev`、`uninstall`、`large`、`duplicates`、`hygiene`、`ai`）。一键模式仍仅扫描 `junk` + `RiskLevel::Safe`，严禁包含 `ai`。
- `ScanItem` 新增可选字段：`logicalSizeBytes?`、`lockedBy?`、`hasActiveSocket?`、`readOnly?`、`skipReasonKey?`（为空或 `None` 时序列化省略）。
- `CleanDonePayload` 新增可选字段：`skippedByApp?: SkippedAppSummary[]`（`{ appName, itemCount, totalBytes }`，为空时序列化省略）。

## 结构化错误码（13 个）

`INVALID_PATH` | `PROTECTED_PATH` | `WHITELISTED_PATH` | `SYMLINK_BLOCKED` | `NOT_FOUND` | `PERMISSION_DENIED` | `IN_USE` | `TRASH_FAILED` | `IO_ERROR` | `CANCELLED` | `DUPLICATE_KEEP_REQUIRED` | `SETTINGS_INVALID` | `EXPORT_FAILED`
