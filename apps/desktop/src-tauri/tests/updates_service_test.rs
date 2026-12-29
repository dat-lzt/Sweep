use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{mpsc, Arc, Mutex};
use std::thread;
use std::time::Duration;

use sweep_lib::domain::error::{ErrorCode, SweepError};
use sweep_lib::domain::rules::process_locks::RunningProcessInfo;
use sweep_lib::domain::rules::uninstall::InstalledApp;
use sweep_lib::domain::settings::SettingsV1;
use sweep_lib::domain::types::OsKind;
use sweep_lib::domain::updates::{
    UpdateEntry, UpdateItemStatus, UpdateRunDonePayload, UpdateRunProgressPayload,
    UpdateRunRequest, UpdateSource, UpdateSourceError,
};
use sweep_lib::infra::platform::{NamedLocation, PlatformAdapter};
use sweep_lib::infra::settings_store;
use sweep_lib::services::updates_service::UpdatesService;
use tempfile::TempDir;

struct FakeUpdatesAdapter {
    entries: Vec<UpdateEntry>,
    running: Vec<RunningProcessInfo>,
    check_calls: AtomicUsize,
    run_calls: Arc<Mutex<Vec<String>>>,
    active_total: AtomicUsize,
    peak_total: AtomicUsize,
    active_brew: AtomicUsize,
    peak_brew: AtomicUsize,
    delay: Duration,
}

impl FakeUpdatesAdapter {
    fn new(entries: Vec<UpdateEntry>, running: Vec<RunningProcessInfo>, delay: Duration) -> Self {
        Self {
            entries,
            running,
            check_calls: AtomicUsize::new(0),
            run_calls: Arc::new(Mutex::new(Vec::new())),
            active_total: AtomicUsize::new(0),
            peak_total: AtomicUsize::new(0),
            active_brew: AtomicUsize::new(0),
            peak_brew: AtomicUsize::new(0),
            delay,
        }
    }
}

impl PlatformAdapter for FakeUpdatesAdapter {
    fn os_kind(&self) -> OsKind {
        OsKind::MacOs
    }
    fn home_dir(&self) -> PathBuf {
        PathBuf::from("/tmp")
    }
    fn data_dir(&self) -> PathBuf {
        PathBuf::from("/tmp")
    }
    fn default_scan_roots(&self) -> Vec<PathBuf> {
        Vec::new()
    }
    fn default_dev_roots(&self) -> Vec<PathBuf> {
        Vec::new()
    }
    fn trash_dirs(&self) -> Vec<PathBuf> {
        Vec::new()
    }
    fn junk_locations(&self) -> Vec<NamedLocation> {
        Vec::new()
    }
    fn dev_cache_locations(&self) -> Vec<NamedLocation> {
        Vec::new()
    }
    fn installed_apps(&self) -> Vec<InstalledApp> {
        Vec::new()
    }
    fn residual_dirs(&self) -> Vec<PathBuf> {
        Vec::new()
    }
    fn running_exe_paths(&self) -> Vec<String> {
        self.running.iter().map(|r| r.exe_path.clone()).collect()
    }
    fn running_processes(&self) -> Vec<RunningProcessInfo> {
        self.running.clone()
    }
    fn reveal_path(&self, _path: &str) -> Result<(), SweepError> {
        Ok(())
    }
    fn open_trash(&self) -> Result<(), SweepError> {
        Ok(())
    }
    fn check_updates(&self, _include_ai_cli: bool) -> (Vec<UpdateEntry>, Vec<UpdateSourceError>) {
        self.check_calls.fetch_add(1, Ordering::SeqCst);
        (self.entries.clone(), Vec::new())
    }
    fn run_update(&self, entry: &UpdateEntry) -> Result<(), SweepError> {
        let cur = self.active_total.fetch_add(1, Ordering::SeqCst) + 1;
        self.peak_total.fetch_max(cur, Ordering::SeqCst);
        if entry.source == UpdateSource::Homebrew {
            let bcur = self.active_brew.fetch_add(1, Ordering::SeqCst) + 1;
            self.peak_brew.fetch_max(bcur, Ordering::SeqCst);
        }
        self.run_calls.lock().unwrap().push(entry.id.clone());
        if !self.delay.is_zero() {
            thread::sleep(self.delay);
        }
        if entry.source == UpdateSource::Homebrew {
            self.active_brew.fetch_sub(1, Ordering::SeqCst);
        }
        self.active_total.fetch_sub(1, Ordering::SeqCst);
        Ok(())
    }
}

fn entry(id: &str, pkg: &str, source: UpdateSource, cur: &str, lat: &str) -> UpdateEntry {
    UpdateEntry {
        id: id.into(),
        package_id: pkg.into(),
        name: pkg.into(),
        source,
        is_cask: (source == UpdateSource::Homebrew).then_some(false),
        current_version: cur.into(),
        latest_version: lat.into(),
        can_auto_update: true,
        status: UpdateItemStatus::Available,
        install_path: None,
        reason_key: None,
        detail: None,
    }
}

#[test]
fn offline_default_blocks_check_and_run_until_consent() {
    let service = UpdatesService::new();
    let adapter = Arc::new(FakeUpdatesAdapter::new(
        vec![entry("homebrew:jq", "jq", UpdateSource::Homebrew, "1.7.0", "1.7.1")],
        Vec::new(),
        Duration::ZERO,
    ));
    let settings = SettingsV1::default();

    let err = service.check_updates(adapter.as_ref(), &settings, false).unwrap_err();
    assert_eq!(err.code, ErrorCode::PermissionDenied);
    assert_eq!(err.detail.as_deref(), Some("updates_network_disabled"));
    assert_eq!(adapter.check_calls.load(Ordering::SeqCst), 0);

    let ok = service.check_updates(adapter.as_ref(), &settings, true).unwrap();
    assert_eq!(ok.entries.len(), 1);
    assert_eq!(adapter.check_calls.load(Ordering::SeqCst), 1);
    assert_eq!(
        ok.self_update.reason_key.as_deref(),
        Some("updates.selfUpdateNotConfigured")
    );

    let run_err = service
        .run_updates(
            adapter.clone(),
            settings,
            UpdateRunRequest {
                generation_id: 1,
                check_generation_id: ok.generation_id,
                item_ids: vec!["homebrew:jq".into()],
                one_time_consent: Some(false),
            },
            |_| {},
            |_| {},
        )
        .unwrap_err();
    assert_eq!(run_err.code, ErrorCode::PermissionDenied);
    assert!(adapter.run_calls.lock().unwrap().is_empty());
}

#[test]
fn guards_snapshot_downgrade_running_app_and_unknown_ids() {
    let mut running_app = entry("homebrew:raycast", "raycast", UpdateSource::Homebrew, "1.0.0", "1.1.0");
    running_app.is_cask = Some(true);
    running_app.install_path = Some("/Applications/Raycast.app".into());

    let downgrade = entry("homebrew:old", "old", UpdateSource::Homebrew, "2.0.0", "1.9.0");
    let adapter = Arc::new(FakeUpdatesAdapter::new(
        vec![running_app, downgrade],
        vec![RunningProcessInfo {
            name: "Raycast".into(),
            exe_path: "/Applications/Raycast.app/Contents/MacOS/Raycast".into(),
        }],
        Duration::ZERO,
    ));
    let settings = SettingsV1 {
        updates_network_enabled: true,
        ..Default::default()
    };
    let service = UpdatesService::new();
    let checked = service.check_updates(adapter.as_ref(), &settings, false).unwrap();

    let stale = service.run_updates(
        adapter.clone(),
        settings.clone(),
        UpdateRunRequest {
            generation_id: 1,
            check_generation_id: checked.generation_id + 99,
            item_ids: vec!["homebrew:raycast".into()],
            one_time_consent: None,
        },
        |_| {},
        |_| {},
    );
    assert_eq!(stale.unwrap_err().code, ErrorCode::NotFound);

    let progress = Arc::new(Mutex::new(Vec::<UpdateRunProgressPayload>::new()));
    let prog_clone = progress.clone();
    let (tx, rx) = mpsc::channel::<UpdateRunDonePayload>();
    service
        .run_updates(
            adapter.clone(),
            settings,
            UpdateRunRequest {
                generation_id: 2,
                check_generation_id: checked.generation_id,
                item_ids: vec![
                    "homebrew:raycast".into(),
                    "homebrew:old".into(),
                    "forged:evil".into(),
                ],
                one_time_consent: None,
            },
            move |p| prog_clone.lock().unwrap().push(p),
            move |d| {
                let _ = tx.send(d);
            },
        )
        .unwrap();

    let done = rx.recv_timeout(Duration::from_secs(5)).unwrap();
    assert_eq!(done.updated_count, 0);
    assert_eq!(done.waiting_count, 1);
    assert_eq!(done.skipped_count, 2);
    assert!(adapter.run_calls.lock().unwrap().is_empty());
    let statuses: Vec<UpdateItemStatus> = progress.lock().unwrap().iter().map(|p| p.status).collect();
    assert!(statuses.contains(&UpdateItemStatus::WaitingForExit));
    assert!(statuses.contains(&UpdateItemStatus::UpToDate));
}

#[test]
fn enforces_max_concurrency_and_per_source_serialization() {
    let entries = vec![
        entry("homebrew:a", "a", UpdateSource::Homebrew, "1.0.0", "1.1.0"),
        entry("homebrew:b", "b", UpdateSource::Homebrew, "1.0.0", "1.1.0"),
        entry("homebrew:c", "c", UpdateSource::Homebrew, "1.0.0", "1.1.0"),
        entry("mas:1", "1", UpdateSource::Mas, "1.0.0", "1.1.0"),
        entry("aiCli:pkg1", "pkg1", UpdateSource::AiCli, "1.0.0", "1.1.0"),
        entry("winget:pkg2", "pkg2", UpdateSource::Winget, "1.0.0", "1.1.0"),
    ];
    let item_ids: Vec<String> = entries.iter().map(|e| e.id.clone()).collect();
    let adapter = Arc::new(FakeUpdatesAdapter::new(entries, Vec::new(), Duration::from_millis(45)));
    let settings = SettingsV1 {
        updates_network_enabled: true,
        ..Default::default()
    };
    let service = UpdatesService::new();
    let checked = service.check_updates(adapter.as_ref(), &settings, false).unwrap();

    let (tx, rx) = mpsc::channel();
    service
        .run_updates(
            adapter.clone(),
            settings,
            UpdateRunRequest {
                generation_id: 3,
                check_generation_id: checked.generation_id,
                item_ids,
                one_time_consent: None,
            },
            |_| {},
            move |d| {
                let _ = tx.send(d);
            },
        )
        .unwrap();

    let done = rx.recv_timeout(Duration::from_secs(5)).unwrap();
    assert!(!done.cancelled);
    assert_eq!(done.updated_count, 6);
    assert!(adapter.peak_total.load(Ordering::SeqCst) <= 3);
    assert_eq!(adapter.peak_brew.load(Ordering::SeqCst), 1);
}

#[test]
fn cancel_stops_queued_items_and_ignore_persists() {
    let entries = vec![
        entry("homebrew:a", "a", UpdateSource::Homebrew, "1.0.0", "1.1.0"),
        entry("homebrew:b", "b", UpdateSource::Homebrew, "1.0.0", "1.1.0"),
        entry("homebrew:c", "c", UpdateSource::Homebrew, "1.0.0", "1.1.0"),
        entry("homebrew:d", "d", UpdateSource::Homebrew, "1.0.0", "1.1.0"),
    ];
    let item_ids: Vec<String> = entries.iter().map(|e| e.id.clone()).collect();
    let adapter = Arc::new(FakeUpdatesAdapter::new(entries, Vec::new(), Duration::from_millis(80)));
    let settings = SettingsV1 {
        updates_network_enabled: true,
        ..Default::default()
    };
    let service = UpdatesService::new();
    let checked = service.check_updates(adapter.as_ref(), &settings, false).unwrap();

    let (tx, rx) = mpsc::channel();
    service
        .run_updates(
            adapter.clone(),
            settings.clone(),
            UpdateRunRequest {
                generation_id: 4,
                check_generation_id: checked.generation_id,
                item_ids,
                one_time_consent: None,
            },
            |_| {},
            move |d| {
                let _ = tx.send(d);
            },
        )
        .unwrap();
    thread::sleep(Duration::from_millis(20));
    service.cancel(4);
    let done = rx.recv_timeout(Duration::from_secs(5)).unwrap();
    assert!(done.cancelled);
    assert!(done.updated_count < 4);

    let tmp = TempDir::new().unwrap();
    let saved = service
        .ignore_update(settings, "homebrew:a".into(), Some("1.1.0".into()), tmp.path(), false)
        .unwrap();
    assert_eq!(saved.ignored_updates.len(), 1);
    let loaded = settings_store::load(tmp.path());
    assert_eq!(loaded.ignored_updates[0].id, "homebrew:a");
    let unignored = service
        .unignore_update(loaded, "homebrew:a".into(), tmp.path(), false)
        .unwrap();
    assert!(unignored.ignored_updates.is_empty());
}
