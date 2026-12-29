use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicBool;
use std::sync::Arc;

use std::sync::Mutex;

use sweep_lib::domain::apps::{
    AppArch, AppResidual, AppSource, InstalledAppEntry, UninstallMode, UninstallRequest,
};
use sweep_lib::domain::capabilities::PermissionStatus;
use sweep_lib::domain::diskmap::{DiskMapScanRequest, DiskSnapshot};
use sweep_lib::domain::error::{ErrorCode, SweepError};
use sweep_lib::domain::history::{CleanHistoryEntry, CleanHistoryItem};
use sweep_lib::domain::optimize::{OptimizePreflight, OptimizeTaskResult, OptimizeTaskStatus};
use sweep_lib::domain::rules::process_locks::RunningProcessInfo;
use sweep_lib::domain::rules::uninstall::InstalledApp;
use sweep_lib::domain::settings::SettingsV1;
use sweep_lib::domain::startup::{StartupControl, StartupEntry, StartupKind, StartupScope};
use sweep_lib::domain::status::{BatteryMetrics, ProcessSortKey};
use sweep_lib::domain::types::{
    CleanItemStatus, CleanStartRequest, DeleteStrategy, MatchConfidence, Mode, ModuleId, OsKind,
    RiskLevel, ScanItem, ScanStartRequest, SkippedAppSummary,
};
use sweep_lib::infra::diskmap_store;
use sweep_lib::infra::history_store;
use sweep_lib::infra::platform::{NamedLocation, PlatformAdapter};
use sweep_lib::infra::settings_store;
#[cfg(unix)]
use sweep_lib::infra::trash_ops::remove_permanent_no_follow;
use sweep_lib::services::apps_service::AppsService;
use sweep_lib::services::clean_service::CleanService;
use sweep_lib::services::diskmap_service::DiskMapService;
use sweep_lib::services::doctor_service::DoctorService;
use sweep_lib::services::optimize_service::OptimizeService;
use sweep_lib::services::scan_service::{ScanService, ScanSnapshot};
use sweep_lib::services::startup_service::StartupService;
use sweep_lib::services::status_service::StatusService;
use tempfile::TempDir;

struct FakeAdapter {
    home: PathBuf,
    data: PathBuf,
    scan_roots: Vec<PathBuf>,
    dev_roots: Vec<PathBuf>,
    trash_dirs: Vec<PathBuf>,
    junk_locs: Vec<NamedLocation>,
}

impl PlatformAdapter for FakeAdapter {
    fn os_kind(&self) -> OsKind {
        OsKind::MacOs
    }
    fn home_dir(&self) -> PathBuf {
        self.home.clone()
    }
    fn data_dir(&self) -> PathBuf {
        self.data.clone()
    }
    fn default_scan_roots(&self) -> Vec<PathBuf> {
        self.scan_roots.clone()
    }
    fn default_dev_roots(&self) -> Vec<PathBuf> {
        self.dev_roots.clone()
    }
    fn trash_dirs(&self) -> Vec<PathBuf> {
        self.trash_dirs.clone()
    }
    fn junk_locations(&self) -> Vec<NamedLocation> {
        self.junk_locs.clone()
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
        Vec::new()
    }
    fn running_processes(&self) -> Vec<RunningProcessInfo> {
        Vec::new()
    }
    fn reveal_path(&self, _path: &str) -> Result<(), SweepError> {
        Ok(())
    }
    fn open_trash(&self) -> Result<(), SweepError> {
        Ok(())
    }
}

fn write_file(path: &Path, bytes: &[u8]) {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).unwrap();
    }
    fs::write(path, bytes).unwrap();
}

#[test]
fn junk_scan_excludes_sensitive_browser_files_and_keeps_cache() {
    let tmp = TempDir::new().unwrap();
    let home = tmp.path().join("home");
    let data = tmp.path().join("data");
    let profile = home.join("BrowserProfile/Default");

    write_file(&profile.join("Cache/entry.bin"), b"cache-bytes-12345");
    write_file(&profile.join("Bookmarks"), b"my-bookmarks");
    write_file(&profile.join("Cookies"), b"my-cookies");
    write_file(&profile.join("Login Data"), b"my-passwords");
    write_file(&profile.join("History"), b"my-history");
    write_file(&profile.join("key4.db"), b"my-key");
    write_file(&profile.join("logins.json"), b"my-logins");

    let adapter = FakeAdapter {
        home: home.clone(),
        data,
        scan_roots: Vec::new(),
        dev_roots: Vec::new(),
        trash_dirs: Vec::new(),
        junk_locs: vec![NamedLocation {
            category: "browser_cache",
            label: "TestBrowser".into(),
            path: home.join("BrowserProfile"),
            is_browser_profile_root: true,
        }],
    };

    let svc = ScanService::new();
    let cancel = Arc::new(AtomicBool::new(false));
    let mut items = Vec::new();
    let done = svc.run_scan_blocking(
        ScanStartRequest {
            generation_id: 1,
            mode: Mode::Quick,
            modules: vec![ModuleId::Junk],
            roots: None,
        },
        cancel,
        &adapter,
        SettingsV1::default(),
        |_| {},
        |batch| items.extend(batch.items),
    );

    assert!(!done.cancelled);
    assert_eq!(items.len(), 1);
    assert!(items[0].path.replace('\\', "/").ends_with("Default/Cache"));
    assert_eq!(items[0].risk, RiskLevel::Safe);
    assert!(items[0].selected);
}

#[test]
fn dev_scan_requires_markers_and_skips_nested_artifacts() {
    let tmp = TempDir::new().unwrap();
    let home = tmp.path().join("home");
    let dev_root = tmp.path().join("dev");

    // Valid JS project
    write_file(&dev_root.join("web/package.json"), b"{}");
    write_file(&dev_root.join("web/node_modules/pkg/index.js"), b"console.log(1)");
    // Valid Rust project
    write_file(&dev_root.join("api/Cargo.toml"), b"[package]\nname = \"api\"");
    write_file(&dev_root.join("api/target/debug/bin"), b"0123456789");
    // Unmarked build dir should NOT match
    write_file(&dev_root.join("docs/build/out.html"), b"<html></html>");
    // Marked gradle build dir SHOULD match
    write_file(&dev_root.join("android/build.gradle.kts"), b"// gradle");
    write_file(&dev_root.join("android/build/app.apk"), b"apk-bytes");

    let adapter = FakeAdapter {
        home,
        data: tmp.path().join("data"),
        scan_roots: Vec::new(),
        dev_roots: vec![dev_root],
        trash_dirs: Vec::new(),
        junk_locs: Vec::new(),
    };

    let svc = ScanService::new();
    let mut items = Vec::new();
    svc.run_scan_blocking(
        ScanStartRequest {
            generation_id: 2,
            mode: Mode::Deep,
            modules: vec![ModuleId::Dev],
            roots: None,
        },
        Arc::new(AtomicBool::new(false)),
        &adapter,
        SettingsV1::default(),
        |_| {},
        |batch| items.extend(batch.items),
    );

    let names: Vec<String> = items.iter().map(|i| i.name.clone()).collect();
    assert!(names.iter().any(|n| n.contains("web / node_modules")), "{names:?}");
    assert!(names.iter().any(|n| n.contains("api / target")), "{names:?}");
    assert!(names.iter().any(|n| n.contains("android / build")), "{names:?}");
    assert!(!names.iter().any(|n| n.contains("docs / build")), "{names:?}");
    assert!(items.iter().all(|i| !i.selected));
}

#[test]
fn duplicates_three_stage_hash_and_backend_prevents_deleting_all_copies() {
    let tmp = TempDir::new().unwrap();
    let scan_root = tmp.path().join("files");

    // Identical 64KB head and tail, DIFFERENT middle byte -> must NOT be duplicates
    let mut mid_a = vec![0x41u8; 200_000];
    let mut mid_b = vec![0x41u8; 200_000];
    mid_a[100_000] = 0xAA;
    mid_b[100_000] = 0xBB;
    write_file(&scan_root.join("almost1.bin"), &mid_a);
    write_file(&scan_root.join("almost2.bin"), &mid_b);

    // True duplicates
    let dup_bytes = vec![0x5Au8; 150_000];
    let dup1 = scan_root.join("dup_a.bin");
    let dup2 = scan_root.join("dup_b.bin");
    write_file(&dup1, &dup_bytes);
    write_file(&dup2, &dup_bytes);

    let adapter = FakeAdapter {
        home: tmp.path().join("home"),
        data: tmp.path().join("data"),
        scan_roots: vec![scan_root],
        dev_roots: Vec::new(),
        trash_dirs: Vec::new(),
        junk_locs: Vec::new(),
    };

    let scan_svc = ScanService::new();
    let mut items = Vec::new();
    scan_svc.run_scan_blocking(
        ScanStartRequest {
            generation_id: 10,
            mode: Mode::Deep,
            modules: vec![ModuleId::Duplicates],
            roots: None,
        },
        Arc::new(AtomicBool::new(false)),
        &adapter,
        SettingsV1::default(),
        |_| {},
        |batch| items.extend(batch.items),
    );

    assert_eq!(items.len(), 2);
    let snap = scan_svc.get_snapshot(10).unwrap();
    let both_ids: Vec<String> = items.iter().map(|i| i.id.clone()).collect();

    // Attempting to delete BOTH copies must be blocked by CleanService
    let clean_svc = CleanService::new();
    let mut results = Vec::new();
    let done = clean_svc.run_clean_blocking(
        CleanStartRequest {
            generation_id: 11,
            scan_generation_id: 10,
            mode: Mode::Deep,
            strategy: DeleteStrategy::Permanent,
            item_ids: both_ids,
        },
        Some(snap.clone()),
        Arc::new(AtomicBool::new(false)),
        &adapter,
        &SettingsV1::default(),
        &[],
        |p| results.push(p.result),
    );
    assert_eq!(done.cleaned_count, 0);
    assert_eq!(done.skipped_count, 2);
    assert!(results.iter().all(|r| {
        r.error.as_ref().map(|e| e.code) == Some(ErrorCode::DuplicateKeepRequired)
    }));
    assert!(dup1.exists() && dup2.exists());

    // Deleting ONLY ONE copy succeeds and leaves the other untouched
    let done_one = clean_svc.run_clean_blocking(
        CleanStartRequest {
            generation_id: 12,
            scan_generation_id: 10,
            mode: Mode::Deep,
            strategy: DeleteStrategy::Permanent,
            item_ids: vec![items[0].id.clone()],
        },
        Some(snap),
        Arc::new(AtomicBool::new(false)),
        &adapter,
        &SettingsV1::default(),
        &[],
        |_| {},
    );
    assert_eq!(done_one.cleaned_count, 1);
    let kept_count = [dup1.exists(), dup2.exists()].into_iter().filter(|x| *x).count();
    assert_eq!(kept_count, 1);
}

#[cfg(unix)]
#[test]
fn hygiene_and_permanent_delete_never_harm_external_symlink_target() {
    use std::os::unix::fs::symlink;

    let tmp = TempDir::new().unwrap();
    let external = TempDir::new().unwrap();
    let decoy = external.path().join("important.txt");
    write_file(&decoy, b"do-not-delete");

    let scan_root = tmp.path().join("root");
    let empty_dir = scan_root.join("empty_sub");
    fs::create_dir_all(&empty_dir).unwrap();

    let live_link = scan_root.join("live_link");
    symlink(external.path(), &live_link).unwrap();

    let broken_link = scan_root.join("broken_link");
    symlink(external.path().join("missing.txt"), &broken_link).unwrap();

    let adapter = FakeAdapter {
        home: tmp.path().join("home"),
        data: tmp.path().join("data"),
        scan_roots: vec![scan_root.clone()],
        dev_roots: Vec::new(),
        trash_dirs: Vec::new(),
        junk_locs: Vec::new(),
    };

    let scan_svc = ScanService::new();
    let mut items = Vec::new();
    scan_svc.run_scan_blocking(
        ScanStartRequest {
            generation_id: 20,
            mode: Mode::Deep,
            modules: vec![ModuleId::Hygiene],
            roots: None,
        },
        Arc::new(AtomicBool::new(false)),
        &adapter,
        SettingsV1::default(),
        |_| {},
        |batch| items.extend(batch.items),
    );

    assert!(items.iter().any(|i| i.path == empty_dir.to_string_lossy()));
    assert!(items.iter().any(|i| i.path == broken_link.to_string_lossy()));
    assert!(!items.iter().any(|i| i.path == live_link.to_string_lossy()));

    // Removing the directory holding a live symlink must NOT touch decoy file
    remove_permanent_no_follow(&scan_root, ModuleId::Hygiene).unwrap();
    assert!(decoy.exists());
    assert!(!scan_root.exists());
}

#[test]
fn quick_mode_rejects_caution_items_and_in_use_skips() {
    let tmp = TempDir::new().unwrap();
    let home = tmp.path().join("home");
    let caution_file = tmp.path().join("caution.tmp");
    let running_file = tmp.path().join("running.app");
    write_file(&caution_file, b"caution");
    write_file(&running_file, b"running");

    let items = vec![
        ScanItem {
            id: "c1".into(),
            module: ModuleId::Junk,
            category: "custom_junk".into(),
            name: "caution.tmp".into(),
            path: caution_file.to_string_lossy().to_string(),
            size_bytes: 7,
            modified_ms: 0,
            risk: RiskLevel::Caution,
            selected: true,
            is_dir: false,
            is_symlink: false,
            description_key: "desc.customJunk".into(),
            app_name: None,
            bundle_id: None,
            confidence: None,
            group_id: None,
            is_keep_candidate: None,
            project_root: None,
            idle_days: None,
            logical_size_bytes: None,
            locked_by: Vec::new(),
            has_active_socket: None,
            read_only: None,
            skip_reason_key: None,
        },
        ScanItem {
            id: "r1".into(),
            module: ModuleId::Uninstall,
            category: "installed_app".into(),
            name: "running.app".into(),
            path: running_file.to_string_lossy().to_string(),
            size_bytes: 7,
            modified_ms: 0,
            risk: RiskLevel::Advanced,
            selected: true,
            is_dir: false,
            is_symlink: false,
            description_key: "desc.installedApp".into(),
            app_name: None,
            bundle_id: None,
            confidence: None,
            group_id: None,
            is_keep_candidate: None,
            project_root: None,
            idle_days: None,
            logical_size_bytes: None,
            locked_by: Vec::new(),
            has_active_socket: None,
            read_only: None,
            skip_reason_key: None,
        },
    ];

    let adapter = FakeAdapter {
        home,
        data: tmp.path().join("data"),
        scan_roots: Vec::new(),
        dev_roots: Vec::new(),
        trash_dirs: Vec::new(),
        junk_locs: Vec::new(),
    };
    let clean_svc = CleanService::new();

    // Quick mode must block Caution item and lock strategy to Trash
    let mut quick_res = Vec::new();
    let quick_done = clean_svc.run_clean_blocking(
        CleanStartRequest {
            generation_id: 30,
            scan_generation_id: 99,
            mode: Mode::Quick,
            strategy: DeleteStrategy::Permanent,
            item_ids: vec!["c1".into()],
        },
        Some(ScanSnapshot::from_items(99, Mode::Quick, items.clone())),
        Arc::new(AtomicBool::new(false)),
        &adapter,
        &SettingsV1::default(),
        &[],
        |p| quick_res.push(p.result),
    );
    assert_eq!(quick_done.skipped_count, 1);
    assert_eq!(quick_res[0].strategy_used, DeleteStrategy::Trash);
    assert!(caution_file.exists());

    // Running executable match must skip with IN_USE
    let mut in_use_res = Vec::new();
    let in_use_done = clean_svc.run_clean_blocking(
        CleanStartRequest {
            generation_id: 31,
            scan_generation_id: 99,
            mode: Mode::Deep,
            strategy: DeleteStrategy::Permanent,
            item_ids: vec!["r1".into()],
        },
        Some(ScanSnapshot::from_items(99, Mode::Deep, items)),
        Arc::new(AtomicBool::new(false)),
        &adapter,
        &SettingsV1::default(),
        &[RunningProcessInfo {
            name: "running.app".into(),
            exe_path: running_file.to_string_lossy().to_string(),
        }],
        |p| in_use_res.push(p.result),
    );
    assert_eq!(in_use_done.skipped_count, 1);
    assert_eq!(
        in_use_res[0].error.as_ref().map(|e| e.code),
        Some(ErrorCode::InUse)
    );
    assert!(running_file.exists());
}

#[test]
fn cancel_token_and_atomic_stores_work() {
    let tmp = TempDir::new().unwrap();
    let data = tmp.path().join("data");
    let adapter = FakeAdapter {
        home: tmp.path().join("home"),
        data: data.clone(),
        scan_roots: Vec::new(),
        dev_roots: Vec::new(),
        trash_dirs: Vec::new(),
        junk_locs: Vec::new(),
    };

    let svc = ScanService::new();
    let cancel = Arc::new(AtomicBool::new(true));
    let done = svc.run_scan_blocking(
        ScanStartRequest {
            generation_id: 40,
            mode: Mode::Deep,
            modules: vec![ModuleId::Junk, ModuleId::Dev],
            roots: None,
        },
        cancel,
        &adapter,
        SettingsV1::default(),
        |_| {},
        |_| {},
    );
    assert!(done.cancelled);
    assert_eq!(done.error.as_ref().map(|e| e.code), Some(ErrorCode::Cancelled));

    // Settings round-trip
    let s = SettingsV1 {
        large_file_min_mb: 250,
        whitelist: vec!["/tmp/keep".into()],
        ..SettingsV1::default()
    };
    let saved = settings_store::save(&data, s, false).unwrap();
    let loaded = settings_store::load(&data);
    assert_eq!(saved, loaded);

    // History round-trip
    let entry = CleanHistoryEntry {
        id: "h-1".into(),
        timestamp_ms: 1_700_000_000_000,
        mode: Mode::Quick,
        strategy: DeleteStrategy::Trash,
        cancelled: false,
        reclaimed_bytes: 512,
        cleaned_count: 1,
        skipped_count: 0,
        failed_count: 0,
        items: vec![CleanHistoryItem {
            path: "/tmp/a".into(),
            module: ModuleId::Junk,
            status: CleanItemStatus::Cleaned,
            size_bytes: 512,
            error_code: None,
        }],
    };
    let hist = history_store::append(&data, entry, 200).unwrap();
    assert_eq!(hist.len(), 1);
    assert_eq!(history_store::load(&data).len(), 1);
    history_store::clear(&data).unwrap();
    assert!(history_store::load(&data).is_empty());
}

#[test]
fn scan_service_wires_ai_module_and_quick_mode_excludes_ai() {
    struct AiFakeAdapter {
        home: PathBuf,
        data: PathBuf,
        ai_locs: Vec<NamedLocation>,
        ai_cfgs: Vec<PathBuf>,
    }

    impl PlatformAdapter for AiFakeAdapter {
        fn os_kind(&self) -> OsKind {
            OsKind::MacOs
        }
        fn home_dir(&self) -> PathBuf {
            self.home.clone()
        }
        fn data_dir(&self) -> PathBuf {
            self.data.clone()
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
        fn ai_locations(&self) -> Vec<NamedLocation> {
            self.ai_locs.clone()
        }
        fn ai_config_files(&self) -> Vec<PathBuf> {
            self.ai_cfgs.clone()
        }
        fn installed_apps(&self) -> Vec<InstalledApp> {
            Vec::new()
        }
        fn residual_dirs(&self) -> Vec<PathBuf> {
            Vec::new()
        }
        fn running_exe_paths(&self) -> Vec<String> {
            Vec::new()
        }
        fn running_processes(&self) -> Vec<RunningProcessInfo> {
            Vec::new()
        }
        fn reveal_path(&self, _path: &str) -> Result<(), SweepError> {
            Ok(())
        }
        fn open_trash(&self) -> Result<(), SweepError> {
            Ok(())
        }
    }

    let tmp = TempDir::new().unwrap();
    let home = tmp.path().join("home");
    let ai_tmp = home.join(".codex/tmp");
    write_file(&ai_tmp.join("session.log"), b"temp-log-data");
    let mcp_cfg = home.join(".cursor/mcp.json");
    write_file(
        &mcp_cfg,
        br#"{"mcpServers":{"missing":{"command":"/nonexistent/sweep-int-test-bin"}}}"#,
    );

    let adapter = AiFakeAdapter {
        home,
        data: tmp.path().join("data"),
        ai_locs: vec![NamedLocation {
            category: "ai_temp",
            label: "Codex tmp".into(),
            path: ai_tmp.clone(),
            is_browser_profile_root: false,
        }],
        ai_cfgs: vec![mcp_cfg.clone()],
    };

    let svc = ScanService::new();

    // Quick mode must never return ModuleId::Ai even if caller requests it.
    let mut quick_items = Vec::new();
    svc.run_scan_blocking(
        ScanStartRequest {
            generation_id: 50,
            mode: Mode::Quick,
            modules: vec![ModuleId::Ai],
            roots: None,
        },
        Arc::new(AtomicBool::new(false)),
        &adapter,
        SettingsV1::default(),
        |_| {},
        |batch| quick_items.extend(batch.items),
    );
    assert!(quick_items.is_empty());

    // Deep mode scans AI locations and orphan configs.
    let mut deep_items = Vec::new();
    svc.run_scan_blocking(
        ScanStartRequest {
            generation_id: 51,
            mode: Mode::Deep,
            modules: vec![ModuleId::Ai],
            roots: None,
        },
        Arc::new(AtomicBool::new(false)),
        &adapter,
        SettingsV1::default(),
        |_| {},
        |batch| deep_items.extend(batch.items),
    );
    assert!(deep_items.iter().any(|i| {
        i.module == ModuleId::Ai && i.path == ai_tmp.join("session.log").to_string_lossy()
    }));
    assert!(deep_items.iter().any(|i| {
        i.module == ModuleId::Ai && i.path == mcp_cfg.to_string_lossy() && i.read_only == Some(true)
    }));
}

fn make_scan_item(
    id: &str,
    module: ModuleId,
    path: &Path,
    size_bytes: u64,
    risk: RiskLevel,
    read_only: Option<bool>,
) -> ScanItem {
    ScanItem {
        id: id.into(),
        module,
        category: "test".into(),
        name: id.into(),
        path: path.to_string_lossy().to_string(),
        size_bytes,
        modified_ms: 0,
        risk,
        selected: true,
        is_dir: path.is_dir(),
        is_symlink: false,
        description_key: "desc.test".into(),
        app_name: None,
        bundle_id: None,
        confidence: None,
        group_id: None,
        is_keep_candidate: None,
        project_root: None,
        idle_days: None,
        logical_size_bytes: None,
        locked_by: Vec::new(),
        has_active_socket: None,
        read_only,
        skip_reason_key: None,
    }
}

#[test]
fn clean_rejects_read_only_and_quick_mode_rejects_safe_ai_item() {
    let tmp = TempDir::new().unwrap();
    let home = tmp.path().join("home");
    let readonly_file = home.join(".cursor/mcp.json");
    let ai_safe_file = home.join(".codex/tmp/safe.log");
    write_file(&readonly_file, b"{}");
    write_file(&ai_safe_file, b"ok");

    let items = vec![
        make_scan_item(
            "ro1",
            ModuleId::Ai,
            &readonly_file,
            2,
            RiskLevel::Advanced,
            Some(true),
        ),
        make_scan_item("ai-safe", ModuleId::Ai, &ai_safe_file, 2, RiskLevel::Safe, None),
    ];

    let adapter = FakeAdapter {
        home,
        data: tmp.path().join("data"),
        scan_roots: Vec::new(),
        dev_roots: Vec::new(),
        trash_dirs: Vec::new(),
        junk_locs: Vec::new(),
    };
    let clean_svc = CleanService::new();

    // read_only item must be skipped with ProtectedPath even in Deep mode.
    let mut ro_results = Vec::new();
    let ro_done = clean_svc.run_clean_blocking(
        CleanStartRequest {
            generation_id: 60,
            scan_generation_id: 100,
            mode: Mode::Deep,
            strategy: DeleteStrategy::Permanent,
            item_ids: vec!["ro1".into()],
        },
        Some(ScanSnapshot::from_items(100, Mode::Deep, items.clone())),
        Arc::new(AtomicBool::new(false)),
        &adapter,
        &SettingsV1::default(),
        &[],
        |p| ro_results.push(p.result),
    );
    assert_eq!(ro_done.cleaned_count, 0);
    assert_eq!(ro_done.skipped_count, 1);
    assert_eq!(ro_results[0].status, CleanItemStatus::Skipped);
    assert_eq!(
        ro_results[0].error.as_ref().map(|e| e.code),
        Some(ErrorCode::ProtectedPath)
    );
    assert!(readonly_file.exists());

    // Quick mode must reject ModuleId::Ai even if risk is RiskLevel::Safe.
    let mut quick_ai_results = Vec::new();
    let quick_ai_done = clean_svc.run_clean_blocking(
        CleanStartRequest {
            generation_id: 61,
            scan_generation_id: 100,
            mode: Mode::Quick,
            strategy: DeleteStrategy::Permanent,
            item_ids: vec!["ai-safe".into()],
        },
        Some(ScanSnapshot::from_items(100, Mode::Quick, items)),
        Arc::new(AtomicBool::new(false)),
        &adapter,
        &SettingsV1::default(),
        &[],
        |p| quick_ai_results.push(p.result),
    );
    assert_eq!(quick_ai_done.cleaned_count, 0);
    assert_eq!(quick_ai_done.skipped_count, 1);
    assert_eq!(quick_ai_results[0].status, CleanItemStatus::Skipped);
    assert_eq!(quick_ai_results[0].strategy_used, DeleteStrategy::Trash);
    assert_eq!(
        quick_ai_results[0].error.as_ref().map(|e| e.code),
        Some(ErrorCode::ProtectedPath)
    );
    assert!(ai_safe_file.exists());
}

#[test]
fn quick_mode_blocking_trash_item_reports_trash_strategy() {
    let tmp = TempDir::new().unwrap();
    let home = tmp.path().join("home");
    let trash_file = home.join(".Trash/old.log");
    write_file(&trash_file, b"trash-bytes");

    let items = vec![make_scan_item(
        "t1",
        ModuleId::Trash,
        &trash_file,
        11,
        RiskLevel::Safe,
        None,
    )];
    let adapter = FakeAdapter {
        home,
        data: tmp.path().join("data"),
        scan_roots: Vec::new(),
        dev_roots: Vec::new(),
        trash_dirs: Vec::new(),
        junk_locs: Vec::new(),
    };
    let clean_svc = CleanService::new();

    let mut results = Vec::new();
    let done = clean_svc.run_clean_blocking(
        CleanStartRequest {
            generation_id: 62,
            scan_generation_id: 103,
            mode: Mode::Quick,
            strategy: DeleteStrategy::Permanent,
            item_ids: vec!["t1".into()],
        },
        Some(ScanSnapshot::from_items(103, Mode::Quick, items)),
        Arc::new(AtomicBool::new(false)),
        &adapter,
        &SettingsV1::default(),
        &[],
        |p| results.push(p.result),
    );

    assert_eq!(done.cleaned_count, 0);
    assert_eq!(done.skipped_count, 1);
    assert_eq!(results[0].status, CleanItemStatus::Skipped);
    assert_eq!(results[0].strategy_used, DeleteStrategy::Trash);
    assert_eq!(
        results[0].error.as_ref().map(|e| e.code),
        Some(ErrorCode::ProtectedPath)
    );
    assert!(trash_file.exists());
}

#[test]
fn clean_skips_process_locked_items_and_aggregates_skipped_by_app() {
    let tmp = TempDir::new().unwrap();
    let home = tmp.path().join("home");
    let chrome_cache = home.join("Library/Caches/Google/Chrome/Default/Cache");
    let chrome_code = home.join("Library/Caches/Google/Chrome/Default/CodeCache");
    let claude_tmp = home.join(".claude/tmp/run.log");
    write_file(&chrome_cache.join("data"), b"123456");
    write_file(&chrome_code.join("data"), b"123456");
    write_file(&claude_tmp, b"1234567890");

    let items = vec![
        make_scan_item("ch1", ModuleId::Junk, &chrome_cache, 100, RiskLevel::Safe, None),
        make_scan_item("ch2", ModuleId::Junk, &chrome_code, 200, RiskLevel::Safe, None),
        make_scan_item("cl1", ModuleId::Ai, &claude_tmp, 500, RiskLevel::Caution, None),
    ];

    let adapter = FakeAdapter {
        home,
        data: tmp.path().join("data"),
        scan_roots: Vec::new(),
        dev_roots: Vec::new(),
        trash_dirs: Vec::new(),
        junk_locs: Vec::new(),
    };
    let clean_svc = CleanService::new();
    let procs = vec![
        RunningProcessInfo {
            name: "Google Chrome".into(),
            exe_path: "/Applications/Google Chrome.app/Contents/MacOS/Google Chrome".into(),
        },
        RunningProcessInfo {
            name: "claude".into(),
            exe_path: "/opt/homebrew/bin/claude".into(),
        },
    ];

    let mut results = Vec::new();
    let done = clean_svc.run_clean_blocking(
        CleanStartRequest {
            generation_id: 70,
            scan_generation_id: 101,
            mode: Mode::Deep,
            strategy: DeleteStrategy::Permanent,
            item_ids: vec!["ch1".into(), "ch2".into(), "cl1".into()],
        },
        Some(ScanSnapshot::from_items(101, Mode::Deep, items)),
        Arc::new(AtomicBool::new(false)),
        &adapter,
        &SettingsV1::default(),
        &procs,
        |p| results.push(p.result),
    );

    assert_eq!(done.cleaned_count, 0);
    assert_eq!(done.skipped_count, 3);
    assert_eq!(results.len(), 3);
    for res in &results {
        assert_eq!(res.status, CleanItemStatus::Skipped);
        assert_eq!(res.error.as_ref().map(|e| e.code), Some(ErrorCode::InUse));
        assert_eq!(res.error.as_ref().map(|e| e.retryable), Some(true));
    }
    assert_eq!(
        results[0].error.as_ref().and_then(|e| e.detail.as_deref()),
        Some("Chrome")
    );
    assert_eq!(
        results[2].error.as_ref().and_then(|e| e.detail.as_deref()),
        Some("Claude")
    );
    // Sorted by total_bytes descending, then app_name ascending.
    assert_eq!(
        done.skipped_by_app,
        vec![
            SkippedAppSummary {
                app_name: "Claude".into(),
                item_count: 1,
                total_bytes: 500,
            },
            SkippedAppSummary {
                app_name: "Chrome".into(),
                item_count: 2,
                total_bytes: 300,
            },
        ]
    );
    assert!(chrome_cache.exists() && chrome_code.exists() && claude_tmp.exists());
}

#[cfg(unix)]
#[test]
fn clean_skips_directory_with_active_unix_socket() {
    use std::os::unix::net::UnixListener;

    let tmp = TempDir::new().unwrap();
    let home = tmp.path().join("home");
    let sock_dir = home.join(".codex/ipc");
    fs::create_dir_all(&sock_dir).unwrap();
    let _listener = UnixListener::bind(sock_dir.join("active.sock")).unwrap();

    let items = vec![make_scan_item(
        "sock1",
        ModuleId::Ai,
        &sock_dir,
        128,
        RiskLevel::Caution,
        None,
    )];
    let adapter = FakeAdapter {
        home,
        data: tmp.path().join("data"),
        scan_roots: Vec::new(),
        dev_roots: Vec::new(),
        trash_dirs: Vec::new(),
        junk_locs: Vec::new(),
    };
    let clean_svc = CleanService::new();

    let mut results = Vec::new();
    let done = clean_svc.run_clean_blocking(
        CleanStartRequest {
            generation_id: 80,
            scan_generation_id: 102,
            mode: Mode::Deep,
            strategy: DeleteStrategy::Permanent,
            item_ids: vec!["sock1".into()],
        },
        Some(ScanSnapshot::from_items(102, Mode::Deep, items)),
        Arc::new(AtomicBool::new(false)),
        &adapter,
        &SettingsV1::default(),
        &[],
        |p| results.push(p.result),
    );

    assert_eq!(done.cleaned_count, 0);
    assert_eq!(done.skipped_count, 1);
    assert_eq!(results[0].status, CleanItemStatus::Skipped);
    assert_eq!(
        results[0].error.as_ref().map(|e| e.code),
        Some(ErrorCode::InUse)
    );
    assert_eq!(
        results[0].error.as_ref().and_then(|e| e.detail.as_deref()),
        Some("active_socket")
    );
    assert!(done.skipped_by_app.is_empty());
    assert!(sock_dir.exists());
}

struct Phase2FakeAdapter {
    home: PathBuf,
    data: PathBuf,
    apps: Mutex<Vec<InstalledAppEntry>>,
    dropped: Vec<InstalledAppEntry>,
    residuals: Vec<AppResidual>,
    startups: Vec<StartupEntry>,
    toggle_calls: Mutex<Vec<(String, bool)>>,
    remove_orphan_calls: Mutex<Vec<String>>,
    disk_usage: (u64, u64),
}

impl Phase2FakeAdapter {
    fn new(home: PathBuf, data: PathBuf) -> Self {
        Self {
            home,
            data,
            apps: Mutex::new(Vec::new()),
            dropped: Vec::new(),
            residuals: Vec::new(),
            startups: Vec::new(),
            toggle_calls: Mutex::new(Vec::new()),
            remove_orphan_calls: Mutex::new(Vec::new()),
            disk_usage: (4000, 10_000),
        }
    }
}

impl PlatformAdapter for Phase2FakeAdapter {
    fn os_kind(&self) -> OsKind {
        OsKind::MacOs
    }
    fn home_dir(&self) -> PathBuf {
        self.home.clone()
    }
    fn data_dir(&self) -> PathBuf {
        self.data.clone()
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
        Vec::new()
    }
    fn running_processes(&self) -> Vec<RunningProcessInfo> {
        Vec::new()
    }
    fn reveal_path(&self, _path: &str) -> Result<(), SweepError> {
        Ok(())
    }
    fn open_trash(&self) -> Result<(), SweepError> {
        Ok(())
    }
    fn list_installed_app_entries(
        &self,
        _include_cli: bool,
        _data_dir: &Path,
    ) -> Vec<InstalledAppEntry> {
        self.apps.lock().unwrap().clone()
    }
    fn inspect_dropped_apps(&self, _paths: &[String], _data_dir: &Path) -> Vec<InstalledAppEntry> {
        self.dropped.clone()
    }
    fn list_app_residuals(
        &self,
        app: &InstalledAppEntry,
        _other_apps: &[InstalledAppEntry],
    ) -> Vec<AppResidual> {
        self.residuals
            .iter()
            .filter(|r| r.app_id == app.id)
            .cloned()
            .collect()
    }
    fn list_startup_entries(&self) -> Vec<StartupEntry> {
        self.startups.clone()
    }
    fn set_startup_enabled(
        &self,
        entry: &StartupEntry,
        enabled: bool,
    ) -> Result<StartupEntry, SweepError> {
        self.toggle_calls
            .lock()
            .unwrap()
            .push((entry.id.clone(), enabled));
        Ok(StartupEntry {
            enabled,
            ..entry.clone()
        })
    }
    fn remove_orphan_startup(&self, entry: &StartupEntry) -> Result<(), SweepError> {
        self.remove_orphan_calls
            .lock()
            .unwrap()
            .push(entry.id.clone());
        Ok(())
    }
    fn disk_usage_bytes(&self, _path: &Path) -> (u64, u64) {
        self.disk_usage
    }
}

type TestTrashOp = Arc<dyn Fn(&Path, ModuleId) -> Result<(), SweepError> + Send + Sync>;

fn recording_trash_op(trashed: Arc<Mutex<Vec<PathBuf>>>) -> TestTrashOp {
    Arc::new(move |path: &Path, _module: ModuleId| {
        trashed.lock().unwrap().push(path.to_path_buf());
        Ok(())
    })
}

#[test]
fn apps_service_validates_snapshot_whitelist_data_only_and_preferences() {
    let tmp = TempDir::new().unwrap();
    let home = tmp.path().join("home");
    let data = tmp.path().join("data");
    let app_path = tmp.path().join("Applications/Demo.app");
    let protected_path = PathBuf::from("/System/Applications/Safari.app");
    let cache_dir = home.join("Library/Caches/com.example.demo");
    let pref_file = home.join("Library/Preferences/com.example.demo.plist");
    let wl_dir = home.join("Library/Application Support/com.example.demo.keep");
    let inside_bundle = app_path.join("Contents/Resources/cache");
    write_file(&app_path.join("Contents/Info.plist"), b"<plist/>");
    write_file(&cache_dir.join("a.bin"), b"cache");
    write_file(&pref_file, b"<plist/>");
    write_file(&wl_dir.join("keep.dat"), b"keep");
    write_file(&inside_bundle.join("x"), b"x");

    let mut adapter = Phase2FakeAdapter::new(home.clone(), data.clone());
    let demo_app = InstalledAppEntry {
        id: "app-demo".into(),
        name: "Demo".into(),
        bundle_id: Some("com.example.demo".into()),
        version: Some("1.0".into()),
        install_path: app_path.to_string_lossy().to_string(),
        size_bytes: 2048,
        is_lower_bound: false,
        arch: AppArch::Universal,
        source: AppSource::User,
        is_cli: false,
        installed_ms: None,
        last_used_ms: None,
        icon_path: None,
        residuals: Vec::new(),
        related_startup_ids: Vec::new(),
        protected_reason_key: None,
    };
    let protected_app = InstalledAppEntry {
        id: "app-safari".into(),
        name: "Safari".into(),
        bundle_id: Some("com.apple.Safari".into()),
        version: None,
        install_path: protected_path.to_string_lossy().to_string(),
        size_bytes: 1000,
        is_lower_bound: false,
        arch: AppArch::Arm64,
        source: AppSource::System,
        is_cli: false,
        installed_ms: None,
        last_used_ms: None,
        icon_path: None,
        residuals: Vec::new(),
        related_startup_ids: Vec::new(),
        protected_reason_key: Some("apps.protectedApp".into()),
    };
    *adapter.apps.lock().unwrap() = vec![demo_app.clone(), protected_app];
    adapter.residuals = vec![
        AppResidual {
            id: "r-cache".into(),
            app_id: "app-demo".into(),
            name: "Cache".into(),
            path: cache_dir.to_string_lossy().to_string(),
            category: "cache".into(),
            size_bytes: 500,
            confidence: MatchConfidence::Exact,
            is_preference: false,
            selected: true,
            protected_reason_key: None,
        },
        AppResidual {
            id: "r-pref".into(),
            app_id: "app-demo".into(),
            name: "Prefs".into(),
            path: pref_file.to_string_lossy().to_string(),
            category: "preferences".into(),
            size_bytes: 120,
            confidence: MatchConfidence::Exact,
            is_preference: true,
            selected: false,
            protected_reason_key: None,
        },
        AppResidual {
            id: "r-wl".into(),
            app_id: "app-demo".into(),
            name: "Whitelisted".into(),
            path: wl_dir.to_string_lossy().to_string(),
            category: "support".into(),
            size_bytes: 300,
            confidence: MatchConfidence::Exact,
            is_preference: false,
            selected: true,
            protected_reason_key: None,
        },
        AppResidual {
            id: "r-inside".into(),
            app_id: "app-demo".into(),
            name: "Inside".into(),
            path: inside_bundle.to_string_lossy().to_string(),
            category: "cache".into(),
            size_bytes: 40,
            confidence: MatchConfidence::Exact,
            is_preference: false,
            selected: true,
            protected_reason_key: None,
        },
    ];
    adapter.startups = vec![
        StartupEntry {
            id: "st-name".into(),
            name: "com.example.demo.helper".into(),
            app_name: Some("demo".into()),
            path: home
                .join("Library/LaunchAgents/com.example.demo.helper.plist")
                .to_string_lossy()
                .to_string(),
            scope: StartupScope::User,
            kind: StartupKind::LaunchAgent,
            control: StartupControl::Controllable,
            enabled: true,
            orphaned: false,
            program: None,
            reason_key: None,
        },
        StartupEntry {
            id: "st-prog".into(),
            name: "com.example.demo.login".into(),
            app_name: None,
            path: home
                .join("Library/LaunchAgents/com.example.demo.login.plist")
                .to_string_lossy()
                .to_string(),
            scope: StartupScope::User,
            kind: StartupKind::LaunchAgent,
            control: StartupControl::Controllable,
            enabled: true,
            orphaned: false,
            program: Some(app_path.join("Contents/MacOS/Demo").to_string_lossy().to_string()),
            reason_key: None,
        },
    ];

    let settings = SettingsV1 {
        whitelist: vec![wl_dir.to_string_lossy().to_string()],
        ..SettingsV1::default()
    };
    let trashed = Arc::new(Mutex::new(Vec::<PathBuf>::new()));
    let svc = AppsService::with_trash_op(recording_trash_op(trashed.clone()));

    // Unknown app returns NotFound
    assert_eq!(
        svc.list_residuals(&adapter, "missing", &settings)
            .unwrap_err()
            .code,
        ErrorCode::NotFound
    );
    assert_eq!(
        svc.uninstall(
            &adapter,
            UninstallRequest {
                app_id: "missing".into(),
                mode: UninstallMode::Full,
                keep_preferences: true,
                residual_ids: Vec::new(),
            },
            &settings,
        )
        .unwrap_err()
        .code,
        ErrorCode::NotFound
    );

    // Full listing populates related_startup_ids
    let listed = svc.list_apps(&adapter, false, &settings);
    let listed_demo = listed.iter().find(|a| a.id == "app-demo").unwrap();
    assert_eq!(
        listed_demo.related_startup_ids,
        vec!["st-name".to_string(), "st-prog".to_string()]
    );

    // Whitelisted residual is filtered out of list_residuals
    let residuals = svc.list_residuals(&adapter, "app-demo", &settings).unwrap();
    let res_ids: Vec<&str> = residuals.iter().map(|r| r.id.as_str()).collect();
    assert!(res_ids.contains(&"r-cache"));
    assert!(res_ids.contains(&"r-pref"));
    assert!(!res_ids.contains(&"r-wl"));

    // Protected app cannot be uninstalled in Full mode
    let prot_err = svc
        .uninstall(
            &adapter,
            UninstallRequest {
                app_id: "app-safari".into(),
                mode: UninstallMode::Full,
                keep_preferences: false,
                residual_ids: Vec::new(),
            },
            &settings,
        )
        .unwrap_err();
    assert_eq!(prot_err.code, ErrorCode::ProtectedPath);
    assert!(trashed.lock().unwrap().is_empty());

    // DataOnly keeps app bundle, respects keep_preferences, skips whitelisted and inside-bundle residuals
    let data_only = svc
        .uninstall(
            &adapter,
            UninstallRequest {
                app_id: "app-demo".into(),
                mode: UninstallMode::DataOnly,
                keep_preferences: true,
                residual_ids: vec![
                    "r-cache".into(),
                    "r-pref".into(),
                    "r-wl".into(),
                    "r-inside".into(),
                ],
            },
            &settings,
        )
        .unwrap();
    assert!(!data_only.app_removed);
    assert_eq!(data_only.removed_count, 1);
    assert_eq!(data_only.skipped_count, 1); // whitelisted residual blocked by check_path
    assert_eq!(data_only.failed_count, 0);
    assert_eq!(data_only.reclaimed_bytes, 500);
    assert_eq!(trashed.lock().unwrap().as_slice(), std::slice::from_ref(&cache_dir));
    assert!(app_path.exists());
    assert!(pref_file.exists());
    assert!(wl_dir.exists());

    // Full uninstall moves allowed residuals + app bundle and removes from snapshot
    trashed.lock().unwrap().clear();
    let full = svc
        .uninstall(
            &adapter,
            UninstallRequest {
                app_id: "app-demo".into(),
                mode: UninstallMode::Full,
                keep_preferences: false,
                residual_ids: vec!["r-cache".into(), "r-pref".into()],
            },
            &settings,
        )
        .unwrap();
    assert!(full.app_removed);
    assert_eq!(full.removed_count, 3);
    assert_eq!(full.reclaimed_bytes, 500 + 120 + 2048);
    assert_eq!(
        trashed.lock().unwrap().as_slice(),
        &[cache_dir, pref_file, app_path]
    );
    assert_eq!(
        svc.list_residuals(&adapter, "app-demo", &settings)
            .unwrap_err()
            .code,
        ErrorCode::NotFound
    );

    // Both uninstalls recorded in Clean History
    let hist = history_store::load(&data);
    assert_eq!(hist.len(), 2);

    // Dropped app inspection adds to snapshot
    let drop_path = tmp.path().join("Dropped.app");
    adapter.dropped = vec![InstalledAppEntry {
        id: "app-drop".into(),
        install_path: drop_path.to_string_lossy().to_string(),
        ..demo_app
    }];
    let inspected = svc.inspect_dropped_apps(&adapter, &[drop_path.to_string_lossy().to_string()]);
    assert_eq!(inspected.len(), 1);
    assert!(svc.list_residuals(&adapter, "app-drop", &settings).is_ok());
}

#[test]
fn apps_service_full_uninstall_prechecks_cli_and_whitelisted_install_path_before_residuals() {
    let tmp = TempDir::new().unwrap();
    let home = tmp.path().join("home");
    let data = tmp.path().join("data");
    let cli_path = tmp.path().join("Cellar/demo-cli/1.0");
    let cli_cache = home.join("Library/Caches/demo-cli");
    let wl_app_path = tmp.path().join("Applications/KeepMe.app");
    let wl_app_cache = home.join("Library/Caches/com.example.keepme");
    write_file(&cli_path.join("bin/demo-cli"), b"bin");
    write_file(&cli_cache.join("c.dat"), b"cache");
    write_file(&wl_app_path.join("Contents/Info.plist"), b"<plist/>");
    write_file(&wl_app_cache.join("c.dat"), b"cache");

    let mut adapter = Phase2FakeAdapter::new(home, data);
    *adapter.apps.lock().unwrap() = vec![
        InstalledAppEntry {
            id: "app-cli".into(),
            name: "demo-cli".into(),
            bundle_id: None,
            version: Some("1.0".into()),
            install_path: cli_path.to_string_lossy().to_string(),
            size_bytes: 1024,
            is_lower_bound: false,
            arch: AppArch::Arm64,
            source: AppSource::Homebrew,
            is_cli: true,
            installed_ms: None,
            last_used_ms: None,
            icon_path: None,
            residuals: Vec::new(),
            related_startup_ids: Vec::new(),
            protected_reason_key: None,
        },
        InstalledAppEntry {
            id: "app-wl".into(),
            name: "KeepMe".into(),
            bundle_id: Some("com.example.keepme".into()),
            version: Some("1.0".into()),
            install_path: wl_app_path.to_string_lossy().to_string(),
            size_bytes: 2048,
            is_lower_bound: false,
            arch: AppArch::Universal,
            source: AppSource::User,
            is_cli: false,
            installed_ms: None,
            last_used_ms: None,
            icon_path: None,
            residuals: Vec::new(),
            related_startup_ids: Vec::new(),
            protected_reason_key: None,
        },
    ];
    adapter.residuals = vec![
        AppResidual {
            id: "r-cli-cache".into(),
            app_id: "app-cli".into(),
            name: "CLI Cache".into(),
            path: cli_cache.to_string_lossy().to_string(),
            category: "cache".into(),
            size_bytes: 100,
            confidence: MatchConfidence::Exact,
            is_preference: false,
            selected: true,
            protected_reason_key: None,
        },
        AppResidual {
            id: "r-wl-app-cache".into(),
            app_id: "app-wl".into(),
            name: "KeepMe Cache".into(),
            path: wl_app_cache.to_string_lossy().to_string(),
            category: "cache".into(),
            size_bytes: 200,
            confidence: MatchConfidence::Exact,
            is_preference: false,
            selected: true,
            protected_reason_key: None,
        },
    ];

    let settings = SettingsV1 {
        whitelist: vec![wl_app_path.to_string_lossy().to_string()],
        ..SettingsV1::default()
    };
    let trashed = Arc::new(Mutex::new(Vec::<PathBuf>::new()));
    let svc = AppsService::with_trash_op(recording_trash_op(trashed.clone()));
    svc.list_apps(&adapter, true, &settings);

    // CLI entry must be rejected in Full mode before trashing any residual
    let cli_err = svc
        .uninstall(
            &adapter,
            UninstallRequest {
                app_id: "app-cli".into(),
                mode: UninstallMode::Full,
                keep_preferences: false,
                residual_ids: vec!["r-cli-cache".into()],
            },
            &settings,
        )
        .unwrap_err();
    assert_eq!(cli_err.code, ErrorCode::ProtectedPath);
    assert!(trashed.lock().unwrap().is_empty());
    assert!(cli_cache.exists());

    // Whitelisted install_path must be rejected in Full mode before trashing any residual
    let wl_err = svc
        .uninstall(
            &adapter,
            UninstallRequest {
                app_id: "app-wl".into(),
                mode: UninstallMode::Full,
                keep_preferences: false,
                residual_ids: vec!["r-wl-app-cache".into()],
            },
            &settings,
        )
        .unwrap_err();
    assert_eq!(wl_err.code, ErrorCode::WhitelistedPath);
    assert!(trashed.lock().unwrap().is_empty());
    assert!(wl_app_cache.exists());
}

#[test]
fn startup_service_enforces_snapshot_and_readonly_protection() {
    let tmp = TempDir::new().unwrap();
    let mut adapter = Phase2FakeAdapter::new(tmp.path().join("home"), tmp.path().join("data"));
    adapter.startups = vec![
        StartupEntry {
            id: "st-ro".into(),
            name: "com.apple.protected".into(),
            app_name: None,
            path: "/Library/LaunchDaemons/com.apple.protected.plist".into(),
            scope: StartupScope::System,
            kind: StartupKind::LaunchDaemon,
            control: StartupControl::ReadOnly,
            enabled: true,
            orphaned: false,
            program: None,
            reason_key: Some("startup.protectedSystem".into()),
        },
        StartupEntry {
            id: "st-ok".into(),
            name: "com.example.agent".into(),
            app_name: Some("Example".into()),
            path: "/Users/test/Library/LaunchAgents/com.example.agent.plist".into(),
            scope: StartupScope::User,
            kind: StartupKind::LaunchAgent,
            control: StartupControl::Controllable,
            enabled: true,
            orphaned: false,
            program: None,
            reason_key: None,
        },
        StartupEntry {
            id: "st-orphan".into(),
            name: "com.example.orphan".into(),
            app_name: None,
            path: "/Users/test/Library/LaunchAgents/com.example.orphan.plist".into(),
            scope: StartupScope::User,
            kind: StartupKind::LaunchAgent,
            control: StartupControl::Controllable,
            enabled: false,
            orphaned: true,
            program: None,
            reason_key: None,
        },
    ];

    let svc = StartupService::new();
    // Unknown IDs return NotFound before listing
    assert_eq!(
        svc.set_enabled(&adapter, "unknown", false).unwrap_err().code,
        ErrorCode::NotFound
    );
    assert_eq!(
        svc.remove_orphan(&adapter, "unknown").unwrap_err().code,
        ErrorCode::NotFound
    );

    let listed = svc.list_startup(&adapter);
    assert_eq!(listed.len(), 3);

    // ReadOnly rejects both toggle and orphan removal
    assert_eq!(
        svc.set_enabled(&adapter, "st-ro", false).unwrap_err().code,
        ErrorCode::ProtectedPath
    );
    assert_eq!(
        svc.remove_orphan(&adapter, "st-ro").unwrap_err().code,
        ErrorCode::ProtectedPath
    );
    assert!(adapter.toggle_calls.lock().unwrap().is_empty());
    assert!(adapter.remove_orphan_calls.lock().unwrap().is_empty());

    // Controllable toggle updates snapshot and calls adapter
    let updated = svc.set_enabled(&adapter, "st-ok", false).unwrap();
    assert!(!updated.enabled);
    assert_eq!(
        adapter.toggle_calls.lock().unwrap().as_slice(),
        &[("st-ok".to_string(), false)]
    );

    // Controllable orphan removal removes from snapshot
    svc.remove_orphan(&adapter, "st-orphan").unwrap();
    assert_eq!(
        adapter.remove_orphan_calls.lock().unwrap().as_slice(),
        &["st-orphan".to_string()]
    );
    assert_eq!(
        svc.remove_orphan(&adapter, "st-orphan").unwrap_err().code,
        ErrorCode::NotFound
    );
}

#[test]
fn diskmap_service_scans_snapshots_and_guards_trash_items() {
    let tmp = TempDir::new().unwrap();
    let home = tmp.path().join("home");
    let data = tmp.path().join("data");
    let small = home.join("docs/small.txt");
    let big = home.join("docs/big.bin");
    let wl_file = home.join("docs/keep.bin");
    let ssh_key = home.join(".ssh/id_rsa");
    write_file(&small, vec![1u8; 4096].as_slice());
    write_file(&big, vec![2u8; 65_536].as_slice());
    write_file(&wl_file, vec![3u8; 16_384].as_slice());
    write_file(&ssh_key, b"secret-key");

    // Seed 65 files inside docs/many so root/docs/many creates a synthetic "__other__" child.
    for i in 0..65 {
        write_file(&home.join(format!("many/f{i:02}.dat")), b"data");
    }

    let adapter = Phase2FakeAdapter::new(home.clone(), data.clone());
    let settings = SettingsV1 {
        whitelist: vec![wl_file.to_string_lossy().to_string()],
        ..SettingsV1::default()
    };
    let trashed = Arc::new(Mutex::new(Vec::<PathBuf>::new()));
    let svc = DiskMapService::with_trash_op(recording_trash_op(trashed.clone()));

    // Invalid root returns error payload
    let bad = svc.run_scan_blocking(
        DiskMapScanRequest {
            generation_id: 1,
            root: tmp.path().join("nonexistent").to_string_lossy().to_string(),
        },
        Arc::new(AtomicBool::new(false)),
        &adapter,
        |_| {},
    );
    assert!(bad.error.is_some());
    assert!(bad.root_node.is_none());

    // Cancelled scan must NOT save a snapshot
    let cancelled = svc.run_scan_blocking(
        DiskMapScanRequest {
            generation_id: 2,
            root: format!("{}/", home.to_string_lossy()),
        },
        Arc::new(AtomicBool::new(true)),
        &adapter,
        |_| {},
    );
    assert!(cancelled.cancelled);
    assert!(diskmap_store::load_snapshots(&data).is_empty());

    // Seed previous snapshot with trailing slash and normal scan with trailing slash
    let root_with_slash = format!("{}/", home.to_string_lossy());
    diskmap_store::save_snapshot(
        &data,
        DiskSnapshot {
            timestamp_ms: 1000,
            root: root_with_slash.clone(),
            dir_sizes: vec![(home.join("docs").to_string_lossy().to_string(), 0)],
        },
        10,
    )
    .unwrap();

    let done = svc.run_scan_blocking(
        DiskMapScanRequest {
            generation_id: 3,
            root: root_with_slash,
        },
        Arc::new(AtomicBool::new(false)),
        &adapter,
        |_| {},
    );
    assert!(!done.cancelled);
    assert!(done.error.is_none());
    assert_eq!(done.root.replace('\\', "/"), home.to_string_lossy().replace('\\', "/"));
    assert_eq!(done.disk_used_bytes, 4000);
    assert_eq!(done.disk_total_bytes, 10_000);
    assert!(done.root_node.is_some());
    let many_node = done
        .root_node
        .as_ref()
        .unwrap()
        .children
        .iter()
        .find(|c| c.name == "many")
        .unwrap();
    assert!(many_node.children.iter().any(|c| c.id == "__other__"));
    let snaps = diskmap_store::load_snapshots(&data);
    assert_eq!(snaps.len(), 2);
    assert_eq!(
        snaps[1].root.replace('\\', "/"),
        home.to_string_lossy().replace('\\', "/")
    );

    // largest_files returns descending and respects limit + generation check
    assert!(svc.largest_files(999, Some(10)).is_empty());
    let top2 = svc.largest_files(3, Some(2));
    assert_eq!(top2.len(), 2);
    assert_eq!(top2[0].name, "big.bin");
    assert_eq!(top2[1].name, "keep.bin");

    let all_files = svc.largest_files(3, Some(200));
    let big_id = all_files.iter().find(|f| f.name == "big.bin").unwrap().id.clone();
    let wl_id = all_files.iter().find(|f| f.name == "keep.bin").unwrap().id.clone();
    let ssh_id = all_files.iter().find(|f| f.name == "id_rsa").unwrap().id.clone();

    // Wrong generation_id fails cleanly
    let wrong_gen = svc.trash_items(&adapter, 999, std::slice::from_ref(&big_id), &settings);
    assert_eq!(wrong_gen.cleaned_count, 0);
    assert_eq!(wrong_gen.failed_count, 1);
    assert!(trashed.lock().unwrap().is_empty());

    // "__other__" is skipped as invalid, protected ~/.ssh and whitelisted file are skipped, valid file is trashed
    let trash_res = svc.trash_items(
        &adapter,
        3,
        &["__other__".into(), ssh_id, wl_id, big_id],
        &settings,
    );
    assert_eq!(trash_res.cleaned_count, 1);
    assert_eq!(trash_res.skipped_count, 3);
    assert_eq!(trash_res.failed_count, 0);
    assert_eq!(trash_res.reclaimed_bytes, top2[0].size_bytes);
    assert_eq!(trashed.lock().unwrap().as_slice(), &[big]);
    assert!(ssh_key.exists());
    assert!(wl_file.exists());

    // History captured error codes for blocked items
    let hist = history_store::load(&data);
    let last_items = &hist[0].items;
    assert_eq!(last_items[0].error_code, Some(ErrorCode::InvalidPath));
    assert_eq!(last_items[1].error_code, Some(ErrorCode::ProtectedPath));
    assert_eq!(last_items[2].error_code, Some(ErrorCode::WhitelistedPath));
    assert_eq!(last_items[3].status, CleanItemStatus::Cleaned);
}

#[test]
fn diskmap_service_prevents_stale_or_cancelled_scan_from_overwriting_newer_snapshot() {
    let tmp = TempDir::new().unwrap();
    let home = tmp.path().join("home");
    let data = tmp.path().join("data");
    let gen2_dir = home.join("gen2");
    let gen1_dir = home.join("gen1");
    write_file(&gen2_dir.join("newer.bin"), vec![1u8; 8192].as_slice());
    write_file(&gen1_dir.join("older.bin"), vec![2u8; 4096].as_slice());

    let adapter = Phase2FakeAdapter::new(home, data);
    let svc = DiskMapService::new();

    // Gen 2 completes first and establishes the active snapshot
    let done2 = svc.run_scan_blocking(
        DiskMapScanRequest {
            generation_id: 2,
            root: gen2_dir.to_string_lossy().to_string(),
        },
        Arc::new(AtomicBool::new(false)),
        &adapter,
        |_| {},
    );
    assert!(!done2.cancelled);
    assert!(done2.error.is_none());
    assert_eq!(svc.largest_files(2, Some(10))[0].name, "newer.bin");

    // Cancelled gen 3 unwinding after gen 2 must NOT overwrite gen 2
    let cancelled3 = svc.run_scan_blocking(
        DiskMapScanRequest {
            generation_id: 3,
            root: gen1_dir.to_string_lossy().to_string(),
        },
        Arc::new(AtomicBool::new(true)),
        &adapter,
        |_| {},
    );
    assert!(cancelled3.cancelled);
    assert!(svc.largest_files(3, Some(10)).is_empty());
    assert_eq!(svc.largest_files(2, Some(10))[0].name, "newer.bin");

    // Completed older gen 1 unwinding after gen 2 must NOT overwrite gen 2
    let done1 = svc.run_scan_blocking(
        DiskMapScanRequest {
            generation_id: 1,
            root: gen1_dir.to_string_lossy().to_string(),
        },
        Arc::new(AtomicBool::new(false)),
        &adapter,
        |_| {},
    );
    assert!(!done1.cancelled);
    assert!(svc.largest_files(1, Some(10)).is_empty());
    assert_eq!(svc.largest_files(2, Some(10))[0].name, "newer.bin");
}

struct Phase3FakeAdapter {
    home: PathBuf,
    data: PathBuf,
    os_kind: OsKind,
    preflight: OptimizePreflight,
    fail_task_id: Option<String>,
    executed_tasks: Arc<Mutex<Vec<String>>>,
    killed_pids: Arc<Mutex<Vec<(u32, bool)>>>,
    fda_status: PermissionStatus,
    sip_status: Option<String>,
    os_version: String,
    battery: Option<BatteryMetrics>,
}

impl Phase3FakeAdapter {
    fn new(home: PathBuf, data: PathBuf, os_kind: OsKind) -> Self {
        Self {
            home,
            data,
            os_kind,
            preflight: OptimizePreflight::default(),
            fail_task_id: None,
            executed_tasks: Arc::new(Mutex::new(Vec::new())),
            killed_pids: Arc::new(Mutex::new(Vec::new())),
            fda_status: PermissionStatus::Denied,
            sip_status: Some("System Integrity Protection status: enabled.".into()),
            os_version: "15.3".into(),
            battery: Some(BatteryMetrics {
                percent: 82.0,
                charging: false,
                power_watts: Some(5.5),
                cycle_count: Some(90),
                health_percent: Some(91.0),
                time_remaining_mins: None,
            }),
        }
    }
}

impl PlatformAdapter for Phase3FakeAdapter {
    fn os_kind(&self) -> OsKind {
        self.os_kind
    }
    fn home_dir(&self) -> PathBuf {
        self.home.clone()
    }
    fn data_dir(&self) -> PathBuf {
        self.data.clone()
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
        Vec::new()
    }
    fn running_processes(&self) -> Vec<RunningProcessInfo> {
        Vec::new()
    }
    fn reveal_path(&self, _path: &str) -> Result<(), SweepError> {
        Ok(())
    }
    fn open_trash(&self) -> Result<(), SweepError> {
        Ok(())
    }
    fn full_disk_access_status(&self) -> PermissionStatus {
        self.fda_status
    }
    fn sip_status(&self) -> Option<String> {
        self.sip_status.clone()
    }
    fn os_version_string(&self) -> String {
        self.os_version.clone()
    }
    fn battery_metrics(&self) -> Option<BatteryMetrics> {
        self.battery.clone()
    }
    fn optimize_preflight(&self) -> OptimizePreflight {
        self.preflight
    }
    fn run_optimize_task(&self, task_id: &str) -> OptimizeTaskResult {
        self.executed_tasks.lock().unwrap().push(task_id.to_string());
        if self.fail_task_id.as_deref() == Some(task_id) {
            OptimizeTaskResult {
                id: task_id.to_string(),
                status: OptimizeTaskStatus::Failed,
                reason_key: None,
                detail: Some("simulated_failure".into()),
            }
        } else {
            OptimizeTaskResult {
                id: task_id.to_string(),
                status: OptimizeTaskStatus::Executed,
                reason_key: None,
                detail: None,
            }
        }
    }
    fn kill_process(&self, pid: u32, force: bool) -> Result<(), SweepError> {
        self.killed_pids.lock().unwrap().push((pid, force));
        Ok(())
    }
}

#[test]
fn optimize_service_enforces_privilege_preflight_dedupe_and_unknown_tasks() {
    let tmp = TempDir::new().unwrap();
    let svc = OptimizeService::new();

    // Windows with VPN active: dns_flush skipped for VPN, duplicates deduped, unknown skipped.
    let mut win_adapter =
        Phase3FakeAdapter::new(tmp.path().join("home"), tmp.path().join("data"), OsKind::Windows);
    win_adapter.preflight = OptimizePreflight {
        vpn_active: true,
        ..OptimizePreflight::default()
    };
    let win_tasks = svc.list_tasks(&win_adapter);
    let win_dns = win_tasks.iter().find(|t| t.id == "dns_flush").unwrap();
    assert_eq!(win_dns.skip_reason_key.as_deref(), Some("optimize.skipVpn"));
    assert!(!win_dns.selected);

    let win_run = svc.run_tasks(
        &win_adapter,
        &[
            "dns_flush".into(),
            "icon_cache".into(),
            "icon_cache".into(),
            "nonexistent_task".into(),
        ],
    );
    assert!(win_run.timestamp_ms > 0);
    assert_eq!(win_run.executed_count, 1);
    assert_eq!(win_run.skipped_count, 2);
    assert_eq!(win_run.failed_count, 0);
    assert_eq!(win_run.results.len(), 3);
    assert_eq!(win_run.results[0].status, OptimizeTaskStatus::Skipped);
    assert_eq!(
        win_run.results[0].reason_key.as_deref(),
        Some("optimize.skipVpn")
    );
    assert_eq!(win_run.results[1].status, OptimizeTaskStatus::Executed);
    assert_eq!(win_run.results[2].status, OptimizeTaskStatus::Skipped);
    assert_eq!(
        win_run.results[2].reason_key.as_deref(),
        Some("cap.notSupported")
    );
    assert_eq!(
        win_adapter.executed_tasks.lock().unwrap().as_slice(),
        &["icon_cache".to_string()]
    );

    // macOS: privileged tasks never execute and return RequiresPrivilege.
    let mut mac_adapter =
        Phase3FakeAdapter::new(tmp.path().join("home"), tmp.path().join("data"), OsKind::MacOs);
    mac_adapter.preflight = OptimizePreflight {
        external_display: true,
        ..OptimizePreflight::default()
    };
    let mac_run = svc.run_tasks(
        &mac_adapter,
        &[
            "dns_flush".into(),
            "spotlight_user".into(),
            "dock_restart".into(),
            "font_cache".into(),
        ],
    );
    assert_eq!(mac_run.executed_count, 1);
    assert_eq!(mac_run.skipped_count, 3);
    assert_eq!(mac_run.failed_count, 0);
    assert_eq!(
        mac_run.results[0].status,
        OptimizeTaskStatus::RequiresPrivilege
    );
    assert_eq!(
        mac_run.results[0].reason_key.as_deref(),
        Some("optimize.skipPrivilege")
    );
    assert_eq!(
        mac_run.results[1].status,
        OptimizeTaskStatus::RequiresPrivilege
    );
    assert_eq!(mac_run.results[2].status, OptimizeTaskStatus::Skipped);
    assert_eq!(
        mac_run.results[2].reason_key.as_deref(),
        Some("optimize.skipDisplay")
    );
    assert_eq!(mac_run.results[3].status, OptimizeTaskStatus::Executed);
    assert_eq!(
        mac_adapter.executed_tasks.lock().unwrap().as_slice(),
        &["font_cache".to_string()]
    );

    // Failed task tally.
    mac_adapter.fail_task_id = Some("icon_cache".into());
    let fail_run = svc.run_tasks(&mac_adapter, &["icon_cache".into()]);
    assert_eq!(fail_run.executed_count, 0);
    assert_eq!(fail_run.skipped_count, 0);
    assert_eq!(fail_run.failed_count, 1);
    assert_eq!(fail_run.results[0].status, OptimizeTaskStatus::Failed);

    // Linux has no default tasks.
    let linux_adapter =
        Phase3FakeAdapter::new(tmp.path().join("home"), tmp.path().join("data"), OsKind::Linux);
    assert!(svc.list_tasks(&linux_adapter).is_empty());
    let linux_run = svc.run_tasks(&linux_adapter, &["icon_cache".into()]);
    assert_eq!(linux_run.skipped_count, 1);
    assert_eq!(
        linux_run.results[0].reason_key.as_deref(),
        Some("cap.notSupported")
    );
}

#[test]
fn status_service_blocks_protected_processes_without_calling_adapter() {
    let tmp = TempDir::new().unwrap();
    let adapter =
        Phase3FakeAdapter::new(tmp.path().join("home"), tmp.path().join("data"), OsKind::MacOs);
    let svc = StatusService::new();

    for pid in [0u32, 1u32, std::process::id()] {
        let err = svc.kill_process(&adapter, pid, false).unwrap_err();
        assert_eq!(err.code, ErrorCode::ProtectedPath);
    }
    let err_force = svc
        .kill_process(&adapter, std::process::id(), true)
        .unwrap_err();
    assert_eq!(err_force.code, ErrorCode::ProtectedPath);
    assert!(adapter.killed_pids.lock().unwrap().is_empty());

    // If a live protected process beyond PID 1 exists, verify name-based lookup blocks it too.
    let procs = svc.list_processes(&adapter, ProcessSortKey::Pid, true, "");
    if let Some(protected_proc) = procs
        .iter()
        .find(|p| p.protected && p.pid > 1 && p.pid != std::process::id())
    {
        let err = svc
            .kill_process(&adapter, protected_proc.pid, false)
            .unwrap_err();
        assert_eq!(err.code, ErrorCode::ProtectedPath);
        assert!(adapter.killed_pids.lock().unwrap().is_empty());
    }

    // Snapshot and stale-dev listing delegate cleanly.
    let snap_off = svc.snapshot(&adapter, false);
    assert!(snap_off.process_count > 0);
    assert_eq!(snap_off.network.tracked_7d_bytes, None);
    let snap_on = svc.snapshot(&adapter, true);
    assert!(snap_on.network.tracked_7d_bytes.is_some());
    let _stale = svc.list_stale_dev_processes(&adapter);

    // Non-protected synthetic PID delegates to adapter.
    svc.kill_process(&adapter, u32::MAX, true).unwrap();
    assert_eq!(
        adapter.killed_pids.lock().unwrap().as_slice(),
        &[(u32::MAX, true)]
    );
}

#[test]
fn doctor_service_generates_sanitized_report_and_redacts_logs() {
    let tmp = TempDir::new().unwrap();
    let data = tmp.path().join("data");
    let adapter = Phase3FakeAdapter::new(tmp.path().join("home"), data.clone(), OsKind::MacOs);
    let status_svc = StatusService::new();
    let doctor_svc = DoctorService::new();

    // Missing log file handled gracefully.
    let empty_log_report =
        doctor_svc.generate_report(&adapter, &status_svc, &SettingsV1::default());
    assert!(empty_log_report.recent_logs.is_empty());
    assert!(!empty_log_report.markdown.is_empty());

    // Populate 35 log lines where the final line carries secrets and home path.
    let mut lines: Vec<String> = (1..=35).map(|i| format!("log-entry-{i}")).collect();
    lines[34] = "auth Bearer secretTok999 key=sk-test_123456 home=/Users/alice/private/key.pem".into();
    write_file(&data.join("sweep-debug.log"), lines.join("\n").as_bytes());

    let report = doctor_svc.generate_report(&adapter, &status_svc, &SettingsV1::default());
    assert_eq!(report.os_version, "15.3");
    assert_eq!(report.fda_status, PermissionStatus::Denied);
    assert_eq!(
        report.sip_status.as_deref(),
        Some("System Integrity Protection status: enabled.")
    );
    assert!(!report.markdown.is_empty());
    assert!(report.markdown.contains("# Sweep Doctor Report"));

    let check_keys: Vec<&str> = report.checks.iter().map(|c| c.key.as_str()).collect();
    assert!(check_keys.contains(&"status.cpuTitle"));
    assert!(check_keys.contains(&"status.memoryTitle"));
    assert!(check_keys.contains(&"doctor.fdaLabel"));
    assert!(check_keys.contains(&"doctor.sipLabel"));
    assert!(check_keys.contains(&"status.batteryTitle"));

    let fda_check = report
        .checks
        .iter()
        .find(|c| c.key == "doctor.fdaLabel")
        .unwrap();
    assert_eq!(fda_check.status, "warn");
    assert_eq!(fda_check.value, "denied");

    assert_eq!(report.recent_logs.len(), 30);
    assert!(!report.recent_logs.iter().any(|l| l == "log-entry-5"));
    assert!(report.recent_logs.iter().any(|l| l == "log-entry-6"));
    let joined_logs = report.recent_logs.join("\n");
    for secret in ["secretTok999", "sk-test_123456", "/Users/alice/"] {
        assert!(!joined_logs.contains(secret));
        assert!(!report.markdown.contains(secret));
    }
    assert!(joined_logs.contains("Bearer [REDACTED]"));
    assert!(joined_logs.contains("sk-[REDACTED]"));
    assert!(joined_logs.contains("/Users/[REDACTED]/private/key.pem"));
    assert!(report.markdown.contains("Bearer [REDACTED]"));
    assert!(report.markdown.contains("sk-[REDACTED]"));
    assert!(report.markdown.contains("/Users/[REDACTED]/private/key.pem"));
    assert!(!report.markdown.contains("[REDACTED]]"));

    // NotApplicable FDA status formats consistently in camelCase.
    let mut win_adapter = Phase3FakeAdapter::new(tmp.path().join("home"), data, OsKind::Windows);
    win_adapter.fda_status = PermissionStatus::NotApplicable;
    let win_report = doctor_svc.generate_report(&win_adapter, &status_svc, &SettingsV1::default());
    let win_fda = win_report
        .checks
        .iter()
        .find(|c| c.key == "doctor.fdaLabel")
        .unwrap();
    assert_eq!(win_fda.value, "notApplicable");
}
