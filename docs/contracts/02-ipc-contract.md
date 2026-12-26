# 02 · IPC 契约与错误码（v0.1.0）

与 `packages/contracts/src/index.ts`、`apps/desktop/src-tauri/permissions/app.toml`、`apps/desktop/src-tauri/src/lib.rs` 保持严格一致。

## 命令清单（15 个）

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
| `system_info` | `void` | `SystemInfo` | 应用版本、平台与默认路径概要 |

## 事件清单（5 个）

- `sweep://scan-progress`（节流 ≤ 15 msg/s）
- `sweep://scan-item-batch`（≤ 100 条或 150ms）
- `sweep://scan-done`
- `sweep://clean-progress`
- `sweep://clean-done`

## 结构化错误码（13 个）

`INVALID_PATH` | `PROTECTED_PATH` | `WHITELISTED_PATH` | `SYMLINK_BLOCKED` | `NOT_FOUND` | `PERMISSION_DENIED` | `IN_USE` | `TRASH_FAILED` | `IO_ERROR` | `CANCELLED` | `DUPLICATE_KEEP_REQUIRED` | `SETTINGS_INVALID` | `EXPORT_FAILED`
