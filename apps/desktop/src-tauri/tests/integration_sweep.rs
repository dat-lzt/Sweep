use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicBool;
use std::sync::Arc;

use sweep_lib::domain::error::{ErrorCode, SweepError};
use sweep_lib::domain::history::{CleanHistoryEntry, CleanHistoryItem};
use sweep_lib::domain::rules::uninstall::InstalledApp;
use sweep_lib::domain::settings::SettingsV1;
use sweep_lib::domain::types::{
    CleanItemStatus, CleanStartRequest, DeleteStrategy, Mode, ModuleId, OsKind, RiskLevel,
    ScanItem, ScanStartRequest,
};
use sweep_lib::infra::history_store;
use sweep_lib::infra::platform::{NamedLocation, PlatformAdapter};
use sweep_lib::infra::settings_store;
use sweep_lib::infra::trash_ops::remove_permanent_no_follow;
use sweep_lib::services::clean_service::CleanService;
use sweep_lib::services::scan_service::{ScanService, ScanSnapshot};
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
    assert!(items[0].path.ends_with("Default/Cache"));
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
        &[running_file.to_string_lossy().to_string()],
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
    let saved = settings_store::save(&data, s).unwrap();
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
