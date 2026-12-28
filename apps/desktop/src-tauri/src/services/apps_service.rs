use std::collections::{HashMap, HashSet};
use std::path::Path;
use std::sync::{Arc, Mutex};

use crate::domain::apps::{
    allowed_residual_paths, is_app_removal_allowed, AppResidual, InstalledAppEntry, UninstallMode,
    UninstallRequest, UninstallResult,
};
use crate::domain::error::{ErrorCode, SweepError};
use crate::domain::history::{CleanHistoryEntry, CleanHistoryItem};
use crate::domain::path_guard::{
    check_path, is_same_or_child, normalize_path_str, GuardDecision, PathContext,
};
use crate::domain::settings::SettingsV1;
use crate::domain::startup::StartupEntry;
use crate::domain::types::{CleanItemResult, CleanItemStatus, DeleteStrategy, Mode, ModuleId};
use crate::infra::fs_safe::{is_symlink, symlink_target_exists};
use crate::infra::history_store::{self, DEFAULT_MAX_HISTORY};
use crate::infra::logger;
use crate::infra::platform::PlatformAdapter;
use crate::infra::scanner::now_epoch_ms;
use crate::infra::trash_ops::move_to_trash;

type TrashOp = Arc<dyn Fn(&Path, ModuleId) -> Result<(), SweepError> + Send + Sync>;

pub struct AppsService {
    snapshot: Mutex<HashMap<String, InstalledAppEntry>>,
    trash_op: TrashOp,
}

impl Default for AppsService {
    fn default() -> Self {
        Self::new()
    }
}

impl AppsService {
    pub fn new() -> Self {
        Self {
            snapshot: Mutex::new(HashMap::new()),
            trash_op: Arc::new(move_to_trash),
        }
    }

    #[doc(hidden)]
    pub fn with_trash_op(trash_op: TrashOp) -> Self {
        Self {
            snapshot: Mutex::new(HashMap::new()),
            trash_op,
        }
    }

    pub fn list_apps(
        &self,
        adapter: &dyn PlatformAdapter,
        include_cli: bool,
        settings: &SettingsV1,
    ) -> Vec<InstalledAppEntry> {
        let data_dir = adapter.data_dir();
        let mut apps = adapter.list_installed_app_entries(include_cli, &data_dir);
        let startup_entries = adapter.list_startup_entries();
        let guard = PathContext {
            os_kind: adapter.os_kind(),
            home_dir: adapter.home_dir().to_string_lossy().to_string(),
            whitelist: settings.whitelist.clone(),
        };
        let is_win = guard.is_windows();

        for app in &mut apps {
            app.related_startup_ids = match_related_startup_ids(app, &startup_entries, is_win);
            if !app.residuals.is_empty() {
                app.residuals = filter_residuals(&guard, std::mem::take(&mut app.residuals));
            }
        }

        if let Ok(mut map) = self.snapshot.lock() {
            // Replace snapshot on full enumeration so uninstalled apps disappear.
            map.clear();
            for app in &apps {
                map.insert(app.id.clone(), app.clone());
            }
        }

        apps
    }

    pub fn inspect_dropped_apps(
        &self,
        adapter: &dyn PlatformAdapter,
        paths: &[String],
    ) -> Vec<InstalledAppEntry> {
        let entries = adapter.inspect_dropped_apps(paths, &adapter.data_dir());
        if let Ok(mut map) = self.snapshot.lock() {
            for entry in &entries {
                map.insert(entry.id.clone(), entry.clone());
            }
        }
        entries
    }

    pub fn list_residuals(
        &self,
        adapter: &dyn PlatformAdapter,
        app_id: &str,
        settings: &SettingsV1,
    ) -> Result<Vec<AppResidual>, SweepError> {
        let (app, other_apps) = self.lookup_app_and_others(app_id)?;
        let raw = adapter.list_app_residuals(&app, &other_apps);
        let guard = PathContext {
            os_kind: adapter.os_kind(),
            home_dir: adapter.home_dir().to_string_lossy().to_string(),
            whitelist: settings.whitelist.clone(),
        };
        let filtered = filter_residuals(&guard, raw);

        if let Ok(mut map) = self.snapshot.lock() {
            if let Some(entry) = map.get_mut(app_id) {
                entry.residuals = filtered.clone();
            }
        }

        Ok(filtered)
    }

    pub fn uninstall(
        &self,
        adapter: &dyn PlatformAdapter,
        req: UninstallRequest,
        settings: &SettingsV1,
    ) -> Result<UninstallResult, SweepError> {
        let (mut app, other_apps) = self.lookup_app_and_others(&req.app_id)?;
        let guard = PathContext {
            os_kind: adapter.os_kind(),
            home_dir: adapter.home_dir().to_string_lossy().to_string(),
            whitelist: settings.whitelist.clone(),
        };
        let is_win = guard.is_windows();

        if req.mode == UninstallMode::Full {
            if !is_app_removal_allowed(&app, req.mode) || app.is_cli {
                return Err(SweepError::protected(
                    Some(ModuleId::Uninstall),
                    &app.install_path,
                ));
            }
            let app_path = Path::new(&app.install_path);
            let app_sym = is_symlink(app_path);
            if let GuardDecision::Blocked(code, detail) =
                check_path(&guard, &app.install_path, ModuleId::Uninstall, app_sym, true)
            {
                return Err(SweepError::new(
                    code,
                    Some(ModuleId::Uninstall),
                    Some(detail),
                    false,
                ));
            }
        }

        app.residuals = adapter.list_app_residuals(&app, &other_apps);
        let allowed_paths =
            allowed_residual_paths(&app, req.keep_preferences, &req.residual_ids, is_win);
        let requested_set: HashSet<&str> = req.residual_ids.iter().map(String::as_str).collect();

        let mut res_by_norm: HashMap<String, &AppResidual> = HashMap::new();
        for res in &app.residuals {
            if !requested_set.contains(res.id.as_str())
                || res.protected_reason_key.is_some()
                || (req.keep_preferences && res.is_preference)
            {
                continue;
            }
            let norm = normalize_path_str(&res.path, is_win);
            res_by_norm.entry(norm).or_insert(res);
        }

        let mut reclaimed_bytes = 0u64;
        let mut removed_count = 0usize;
        let mut skipped_count = 0usize;
        let mut failed_count = 0usize;
        let mut app_removed = false;
        let mut items: Vec<CleanItemResult> = Vec::new();

        for path_str in allowed_paths {
            let norm = normalize_path_str(&path_str, is_win);
            let meta = res_by_norm.get(&norm).copied();
            let item_id = meta.map(|m| m.id.clone()).unwrap_or_else(|| path_str.clone());
            let item_name = meta
                .map(|m| m.name.clone())
                .unwrap_or_else(|| path_str.clone());
            let item_size = meta.map(|m| m.size_bytes).unwrap_or(0);

            let res_item = self.trash_guarded_path(&guard, item_id, item_name, &path_str, item_size);
            match res_item.status {
                CleanItemStatus::Cleaned => {
                    removed_count += 1;
                    reclaimed_bytes = reclaimed_bytes.saturating_add(res_item.reclaimed_bytes);
                }
                CleanItemStatus::Skipped => skipped_count += 1,
                CleanItemStatus::Failed => failed_count += 1,
            }
            items.push(res_item);
        }

        if req.mode == UninstallMode::Full {
            let app_item = self.trash_guarded_path(
                &guard,
                app.id.clone(),
                app.name.clone(),
                &app.install_path,
                app.size_bytes,
            );
            match app_item.status {
                CleanItemStatus::Cleaned => {
                    app_removed = true;
                    removed_count += 1;
                    reclaimed_bytes = reclaimed_bytes.saturating_add(app_item.reclaimed_bytes);
                    if let Ok(mut map) = self.snapshot.lock() {
                        map.remove(&app.id);
                    }
                }
                CleanItemStatus::Skipped => skipped_count += 1,
                CleanItemStatus::Failed => failed_count += 1,
            }
            items.push(app_item);
        }

        let data_dir = adapter.data_dir();
        let history_items = items
            .iter()
            .map(|item| CleanHistoryItem {
                path: item.path.clone(),
                module: item.module,
                status: item.status,
                size_bytes: item.reclaimed_bytes,
                error_code: item.error.as_ref().map(|e| e.code),
            })
            .collect();
        let ts = now_epoch_ms();
        let _ = history_store::append(
            &data_dir,
            CleanHistoryEntry {
                id: format!("uninstall-{ts}-{}", req.app_id),
                timestamp_ms: ts,
                mode: Mode::Deep,
                strategy: DeleteStrategy::Trash,
                cancelled: false,
                reclaimed_bytes,
                cleaned_count: removed_count,
                skipped_count,
                failed_count,
                items: history_items,
            },
            DEFAULT_MAX_HISTORY,
        );

        logger::log_line(
            &data_dir,
            "INFO",
            &format!(
                "uninstall app={} mode={:?} app_removed={} removed={} skipped={} failed={} bytes={}",
                req.app_id,
                req.mode,
                app_removed,
                removed_count,
                skipped_count,
                failed_count,
                reclaimed_bytes
            ),
        );

        Ok(UninstallResult {
            app_id: req.app_id,
            mode: req.mode,
            app_removed,
            reclaimed_bytes,
            removed_count,
            skipped_count,
            failed_count,
            items,
        })
    }

    fn lookup_app_and_others(
        &self,
        app_id: &str,
    ) -> Result<(InstalledAppEntry, Vec<InstalledAppEntry>), SweepError> {
        let map = self
            .snapshot
            .lock()
            .map_err(|e| SweepError::io(Some(ModuleId::Uninstall), e.to_string()))?;
        let Some(app) = map.get(app_id).cloned() else {
            return Err(SweepError::new(
                ErrorCode::NotFound,
                Some(ModuleId::Uninstall),
                Some(app_id.to_string()),
                false,
            ));
        };
        let others = map
            .values()
            .filter(|entry| entry.id != app_id)
            .cloned()
            .collect();
        Ok((app, others))
    }

    fn trash_guarded_path(
        &self,
        guard: &PathContext,
        id: String,
        name: String,
        path_str: &str,
        size_bytes: u64,
    ) -> CleanItemResult {
        let path = Path::new(path_str);
        let sym = is_symlink(path);
        let target_ok = symlink_target_exists(path);
        match check_path(guard, path_str, ModuleId::Uninstall, sym, target_ok) {
            GuardDecision::Blocked(code, detail) => CleanItemResult {
                id,
                module: ModuleId::Uninstall,
                path: path_str.to_string(),
                name,
                status: CleanItemStatus::Skipped,
                strategy_used: DeleteStrategy::Trash,
                reclaimed_bytes: 0,
                error: Some(SweepError::new(
                    code,
                    Some(ModuleId::Uninstall),
                    Some(detail),
                    false,
                )),
            },
            GuardDecision::Allowed => match (self.trash_op)(path, ModuleId::Uninstall) {
                Ok(()) => CleanItemResult {
                    id,
                    module: ModuleId::Uninstall,
                    path: path_str.to_string(),
                    name,
                    status: CleanItemStatus::Cleaned,
                    strategy_used: DeleteStrategy::Trash,
                    reclaimed_bytes: size_bytes,
                    error: None,
                },
                Err(err) => {
                    let status =
                        if matches!(err.code, ErrorCode::NotFound | ErrorCode::SymlinkBlocked) {
                            CleanItemStatus::Skipped
                        } else {
                            CleanItemStatus::Failed
                        };
                    CleanItemResult {
                        id,
                        module: ModuleId::Uninstall,
                        path: path_str.to_string(),
                        name,
                        status,
                        strategy_used: DeleteStrategy::Trash,
                        reclaimed_bytes: 0,
                        error: Some(err),
                    }
                }
            },
        }
    }
}

fn is_root_path(norm: &str, is_win: bool) -> bool {
    if is_win {
        norm == "\\\\" || (norm.len() == 3 && norm.ends_with(":\\"))
    } else {
        norm == "/"
    }
}

fn match_related_startup_ids(
    app: &InstalledAppEntry,
    startup_entries: &[StartupEntry],
    is_win: bool,
) -> Vec<String> {
    let app_name_lower = app.name.trim().to_lowercase();
    let app_norm = normalize_path_str(&app.install_path, is_win);
    let has_valid_app_path = !app_norm.is_empty() && !is_root_path(&app_norm, is_win);

    let mut matched = Vec::new();
    let mut seen = HashSet::new();
    for st in startup_entries {
        let name_match = !app_name_lower.is_empty()
            && st
                .app_name
                .as_deref()
                .is_some_and(|n| n.trim().to_lowercase() == app_name_lower);
        let prog_match = has_valid_app_path
            && st.program.as_deref().is_some_and(|prog| {
                let prog_norm = normalize_path_str(prog, is_win);
                !prog_norm.is_empty() && is_same_or_child(&app_norm, &prog_norm, is_win)
            });
        if (name_match || prog_match) && seen.insert(st.id.clone()) {
            matched.push(st.id.clone());
        }
    }
    matched
}

fn filter_residuals(guard: &PathContext, residuals: Vec<AppResidual>) -> Vec<AppResidual> {
    residuals
        .into_iter()
        .filter(|res| {
            let p = Path::new(&res.path);
            let sym = is_symlink(p);
            let target_ok = symlink_target_exists(p);
            check_path(guard, &res.path, ModuleId::Uninstall, sym, target_ok)
                == GuardDecision::Allowed
        })
        .collect()
}
