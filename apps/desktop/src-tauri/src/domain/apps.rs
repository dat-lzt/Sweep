use std::cmp::Ordering;
use std::collections::HashSet;

use serde::{Deserialize, Serialize};

use crate::domain::path_guard::{is_same_or_child, normalize_path_str};
use crate::domain::types::{CleanItemResult, MatchConfidence};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum AppArch {
    #[serde(rename = "arm64")]
    Arm64,
    #[allow(non_camel_case_types)]
    #[serde(rename = "x86_64")]
    X86_64,
    #[serde(rename = "universal")]
    Universal,
    #[serde(rename = "x64")]
    X64,
    #[serde(rename = "unknown")]
    Unknown,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum AppSource {
    System,
    User,
    ExternalVolume,
    Homebrew,
    Winget,
    Store,
    Portable,
    Unknown,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum AppSortKey {
    Name,
    Size,
    LastUsed,
    Installed,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum UninstallMode {
    Full,
    DataOnly,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AppResidual {
    pub id: String,
    pub app_id: String,
    pub name: String,
    pub path: String,
    pub category: String,
    pub size_bytes: u64,
    pub confidence: MatchConfidence,
    pub is_preference: bool,
    pub selected: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub protected_reason_key: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct InstalledAppEntry {
    pub id: String,
    pub name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bundle_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub version: Option<String>,
    pub install_path: String,
    pub size_bytes: u64,
    pub is_lower_bound: bool,
    pub arch: AppArch,
    pub source: AppSource,
    pub is_cli: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub installed_ms: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_used_ms: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub icon_path: Option<String>,
    pub residuals: Vec<AppResidual>,
    pub related_startup_ids: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub protected_reason_key: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UninstallRequest {
    pub app_id: String,
    pub mode: UninstallMode,
    pub keep_preferences: bool,
    pub residual_ids: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UninstallResult {
    pub app_id: String,
    pub mode: UninstallMode,
    pub app_removed: bool,
    pub reclaimed_bytes: u64,
    pub removed_count: usize,
    pub skipped_count: usize,
    pub failed_count: usize,
    pub items: Vec<CleanItemResult>,
}

const PROTECTED_SECURITY_BUNDLE_PREFIXES: &[&str] = &[
    "com.crowdstrike.",
    "com.malwarebytes.",
    "com.sentinelone.",
    "com.objective-see.",
];

const WINDOWS_DEFENDER_PATHS: &[&str] = &[
    "c:\\program files\\windows defender",
    "c:\\program files (x86)\\windows defender",
    "c:\\program files\\windows defender advanced threat protection",
    "c:\\programdata\\microsoft\\windows defender",
];

fn compare_optional_i64(a: Option<i64>, b: Option<i64>, ascending: bool) -> Ordering {
    match (a, b) {
        (Some(x), Some(y)) => {
            let ord = x.cmp(&y);
            if ascending {
                ord
            } else {
                ord.reverse()
            }
        }
        (Some(_), None) => Ordering::Less,
        (None, Some(_)) => Ordering::Greater,
        (None, None) => Ordering::Equal,
    }
}

pub fn sort_apps(apps: &mut [InstalledAppEntry], key: AppSortKey, ascending: bool) {
    apps.sort_by(|a, b| match key {
        AppSortKey::Name => {
            let ord = a
                .name
                .to_lowercase()
                .cmp(&b.name.to_lowercase())
                .then_with(|| a.id.cmp(&b.id));
            if ascending {
                ord
            } else {
                ord.reverse()
            }
        }
        AppSortKey::Size => {
            let ord = a.size_bytes.cmp(&b.size_bytes);
            let ord = if ascending { ord } else { ord.reverse() };
            ord.then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
                .then_with(|| a.id.cmp(&b.id))
        }
        AppSortKey::LastUsed => compare_optional_i64(a.last_used_ms, b.last_used_ms, ascending)
            .then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
            .then_with(|| a.id.cmp(&b.id)),
        AppSortKey::Installed => compare_optional_i64(a.installed_ms, b.installed_ms, ascending)
            .then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
            .then_with(|| a.id.cmp(&b.id)),
    });
}

pub fn protected_app_reason_key(
    bundle_id: Option<&str>,
    install_path: &str,
    name: &str,
    is_windows: bool,
) -> Option<&'static str> {
    let bid = bundle_id
        .map(|s| s.trim().to_ascii_lowercase())
        .unwrap_or_default();
    if bid == "app.sweep.desktop" || bid.starts_with("app.sweep.desktop.") {
        return Some("apps.protectedApp");
    }
    if PROTECTED_SECURITY_BUNDLE_PREFIXES
        .iter()
        .any(|prefix| bid.starts_with(prefix))
    {
        return Some("apps.protectedApp");
    }

    let norm = normalize_path_str(install_path, is_windows);
    if is_windows {
        if is_same_or_child("c:\\windows", &norm, true) {
            return Some("apps.protectedApp");
        }
        if WINDOWS_DEFENDER_PATHS
            .iter()
            .any(|p| is_same_or_child(p, &norm, true))
        {
            return Some("apps.protectedApp");
        }
        let name_lower = name.trim().to_ascii_lowercase();
        if name_lower.contains("windows defender") || name_lower.contains("microsoft defender") {
            return Some("apps.protectedApp");
        }
    } else {
        let norm_lower = norm.to_ascii_lowercase();
        if is_same_or_child("/system", &norm_lower, false) {
            return Some("apps.protectedApp");
        }
    }

    None
}

fn bundle_prefix_match_len(leaf_lower: &str, bundle_id: &str) -> Option<usize> {
    let bid = bundle_id.trim().to_ascii_lowercase();
    if bid.is_empty() {
        return None;
    }
    if leaf_lower == bid
        || leaf_lower.starts_with(&format!("{bid}."))
        || leaf_lower.starts_with(&format!("{bid}-"))
    {
        Some(bid.len())
    } else {
        None
    }
}

pub fn is_sibling_protected_residual(
    candidate_path: &str,
    target_app_id: &str,
    target_bundle_id: Option<&str>,
    other_installed_apps: &[(&str, Option<&str>, &str)],
) -> bool {
    let leaf_lower = candidate_path
        .trim_end_matches(['/', '\\'])
        .rsplit(['/', '\\'])
        .next()
        .unwrap_or("")
        .trim()
        .to_ascii_lowercase();
    if leaf_lower.is_empty() {
        return false;
    }

    let target_match_len = target_bundle_id.and_then(|bid| bundle_prefix_match_len(&leaf_lower, bid));

    other_installed_apps.iter().any(|(other_id, other_bid, _)| {
        if *other_id == target_app_id {
            return false;
        }
        let Some(other_len) = other_bid.and_then(|bid| bundle_prefix_match_len(&leaf_lower, bid))
        else {
            return false;
        };
        match target_match_len {
            Some(target_len) => other_len >= target_len,
            None => true,
        }
    })
}

pub fn allowed_residual_paths(
    app: &InstalledAppEntry,
    keep_preferences: bool,
    requested_ids: &[String],
    is_windows: bool,
) -> Vec<String> {
    let requested: HashSet<&str> = requested_ids.iter().map(String::as_str).collect();
    let app_norm = normalize_path_str(&app.install_path, is_windows);
    let mut seen: HashSet<String> = HashSet::new();
    let mut out = Vec::new();

    for res in &app.residuals {
        if !requested.contains(res.id.as_str()) {
            continue;
        }
        if res.protected_reason_key.is_some() {
            continue;
        }
        if keep_preferences && res.is_preference {
            continue;
        }
        let res_norm = normalize_path_str(&res.path, is_windows);
        if res_norm.is_empty() {
            continue;
        }
        if !app_norm.is_empty()
            && (res_norm == app_norm
                || is_same_or_child(&res_norm, &app_norm, is_windows)
                || is_same_or_child(&app_norm, &res_norm, is_windows))
        {
            continue;
        }
        if seen.insert(res_norm) {
            out.push(res.path.clone());
        }
    }

    out
}

pub fn is_app_removal_allowed(app: &InstalledAppEntry, mode: UninstallMode) -> bool {
    mode == UninstallMode::Full && app.protected_reason_key.is_none()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::types::{CleanItemStatus, DeleteStrategy, ModuleId};

    #[test]
    fn app_enums_serialize_expected_strings() {
        assert_eq!(serde_json::to_string(&AppArch::Arm64).unwrap(), "\"arm64\"");
        assert_eq!(
            serde_json::to_string(&AppArch::X86_64).unwrap(),
            "\"x86_64\""
        );
        assert_eq!(
            serde_json::to_string(&AppArch::Universal).unwrap(),
            "\"universal\""
        );
        assert_eq!(serde_json::to_string(&AppArch::X64).unwrap(), "\"x64\"");
        assert_eq!(
            serde_json::to_string(&AppArch::Unknown).unwrap(),
            "\"unknown\""
        );
        assert_eq!(
            serde_json::to_string(&AppSource::ExternalVolume).unwrap(),
            "\"externalVolume\""
        );
        assert_eq!(
            serde_json::to_string(&AppSortKey::LastUsed).unwrap(),
            "\"lastUsed\""
        );
        assert_eq!(
            serde_json::to_string(&UninstallMode::DataOnly).unwrap(),
            "\"dataOnly\""
        );
    }

    #[test]
    fn app_entry_and_uninstall_dtos_roundtrip() {
        let entry = InstalledAppEntry {
            id: "app-1".into(),
            name: "Example".into(),
            bundle_id: Some("com.example.app".into()),
            version: Some("1.2.3".into()),
            install_path: "/Applications/Example.app".into(),
            size_bytes: 2048,
            is_lower_bound: true,
            arch: AppArch::Universal,
            source: AppSource::User,
            is_cli: false,
            installed_ms: Some(1_700_000_000_000),
            last_used_ms: None,
            icon_path: None,
            residuals: vec![AppResidual {
                id: "res-1".into(),
                app_id: "app-1".into(),
                name: "Caches".into(),
                path: "/Users/test/Library/Caches/com.example.app".into(),
                category: "cache".into(),
                size_bytes: 512,
                confidence: MatchConfidence::Exact,
                is_preference: false,
                selected: true,
                protected_reason_key: None,
            }],
            related_startup_ids: vec!["st-1".into()],
            protected_reason_key: None,
        };

        let val = serde_json::to_value(&entry).unwrap();
        assert_eq!(val["bundleId"], "com.example.app");
        assert_eq!(val["installPath"], "/Applications/Example.app");
        assert_eq!(val["isLowerBound"], true);
        assert!(val.get("lastUsedMs").is_none());
        assert!(val.get("protectedReasonKey").is_none());
        assert!(val["residuals"][0].get("protectedReasonKey").is_none());
        assert_eq!(val["residuals"][0]["confidence"], "exact");
        assert_eq!(val["residuals"][0]["isPreference"], false);

        let decoded: InstalledAppEntry = serde_json::from_value(val).unwrap();
        assert_eq!(decoded, entry);

        let req = UninstallRequest {
            app_id: "app-1".into(),
            mode: UninstallMode::DataOnly,
            keep_preferences: true,
            residual_ids: vec!["res-1".into()],
        };
        let req_val = serde_json::to_value(&req).unwrap();
        assert_eq!(req_val["appId"], "app-1");
        assert_eq!(req_val["mode"], "dataOnly");
        assert_eq!(req_val["keepPreferences"], true);
        let decoded_req: UninstallRequest = serde_json::from_value(req_val).unwrap();
        assert_eq!(decoded_req, req);

        let res = UninstallResult {
            app_id: "app-1".into(),
            mode: UninstallMode::DataOnly,
            app_removed: false,
            reclaimed_bytes: 512,
            removed_count: 1,
            skipped_count: 0,
            failed_count: 0,
            items: vec![CleanItemResult {
                id: "res-1".into(),
                module: ModuleId::Uninstall,
                path: "/Users/test/Library/Caches/com.example.app".into(),
                name: "Caches".into(),
                status: CleanItemStatus::Cleaned,
                strategy_used: DeleteStrategy::Trash,
                reclaimed_bytes: 512,
                error: None,
            }],
        };
        let res_val = serde_json::to_value(&res).unwrap();
        assert_eq!(res_val["appRemoved"], false);
        assert_eq!(res_val["reclaimedBytes"], 512);
        let decoded_res: UninstallResult = serde_json::from_value(res_val).unwrap();
        assert_eq!(decoded_res.app_id, "app-1");
        assert_eq!(decoded_res.items.len(), 1);
    }

    fn sample_entry(
        id: &str,
        name: &str,
        size_bytes: u64,
        installed_ms: Option<i64>,
        last_used_ms: Option<i64>,
    ) -> InstalledAppEntry {
        InstalledAppEntry {
            id: id.into(),
            name: name.into(),
            bundle_id: Some(format!("com.example.{id}")),
            version: None,
            install_path: format!("/Applications/{name}.app"),
            size_bytes,
            is_lower_bound: false,
            arch: AppArch::Arm64,
            source: AppSource::User,
            is_cli: false,
            installed_ms,
            last_used_ms,
            icon_path: None,
            residuals: Vec::new(),
            related_startup_ids: Vec::new(),
            protected_reason_key: None,
        }
    }

    #[test]
    fn sort_apps_puts_none_last_in_both_directions() {
        let mut apps = vec![
            sample_entry("1", "beta", 200, Some(20), None),
            sample_entry("2", "Alpha", 100, None, Some(500)),
            sample_entry("3", "gamma", 100, Some(10), Some(100)),
        ];

        sort_apps(&mut apps, AppSortKey::Name, true);
        assert_eq!(
            apps.iter().map(|a| a.id.as_str()).collect::<Vec<_>>(),
            vec!["2", "1", "3"]
        );

        sort_apps(&mut apps, AppSortKey::Size, false);
        assert_eq!(
            apps.iter().map(|a| a.id.as_str()).collect::<Vec<_>>(),
            vec!["1", "2", "3"]
        );

        sort_apps(&mut apps, AppSortKey::LastUsed, false);
        assert_eq!(
            apps.iter().map(|a| a.id.as_str()).collect::<Vec<_>>(),
            vec!["2", "3", "1"]
        );

        sort_apps(&mut apps, AppSortKey::LastUsed, true);
        assert_eq!(
            apps.iter().map(|a| a.id.as_str()).collect::<Vec<_>>(),
            vec!["3", "2", "1"]
        );

        sort_apps(&mut apps, AppSortKey::Installed, false);
        assert_eq!(
            apps.iter().map(|a| a.id.as_str()).collect::<Vec<_>>(),
            vec!["1", "3", "2"]
        );

        sort_apps(&mut apps, AppSortKey::Installed, true);
        assert_eq!(
            apps.iter().map(|a| a.id.as_str()).collect::<Vec<_>>(),
            vec!["3", "1", "2"]
        );
    }

    #[test]
    fn protected_app_reason_key_guards_system_security_and_self() {
        assert_eq!(
            protected_app_reason_key(
                Some("com.apple.Safari"),
                "/System/Applications/Safari.app",
                "Safari",
                false
            ),
            Some("apps.protectedApp")
        );
        assert_eq!(
            protected_app_reason_key(
                Some("app.sweep.desktop"),
                "/Applications/Sweep.app",
                "Sweep",
                false
            ),
            Some("apps.protectedApp")
        );
        assert_eq!(
            protected_app_reason_key(
                Some("com.crowdstrike.falcon.App"),
                "/Applications/Falcon.app",
                "Falcon",
                false
            ),
            Some("apps.protectedApp")
        );
        assert_eq!(
            protected_app_reason_key(
                None,
                "C:\\Windows\\System32\\notepad.exe",
                "Notepad",
                true
            ),
            Some("apps.protectedApp")
        );
        assert_eq!(
            protected_app_reason_key(
                Some("app.sweep.desktop"),
                "C:\\Program Files\\Sweep\\Sweep.exe",
                "Sweep",
                true
            ),
            Some("apps.protectedApp")
        );
        assert_eq!(
            protected_app_reason_key(
                None,
                "C:\\Program Files\\Windows Defender\\MsMpEng.exe",
                "Windows Defender",
                true
            ),
            Some("apps.protectedApp")
        );
        assert_eq!(
            protected_app_reason_key(
                Some("com.example.notes"),
                "/Applications/NotesApp.app",
                "NotesApp",
                false
            ),
            None
        );
    }

    #[test]
    fn is_sibling_protected_residual_protects_other_installed_sibling() {
        let others = [
            ("kiro-ide", Some("dev.kiro.ide"), "Kiro IDE"),
            ("kiro-cli", Some("dev.kiro.cli"), "Kiro CLI"),
            ("ms-word", Some("com.microsoft.Word"), "Microsoft Word"),
        ];

        assert!(is_sibling_protected_residual(
            "/Users/alice/Library/Caches/dev.kiro.cli",
            "kiro-ide",
            Some("dev.kiro.ide"),
            &others
        ));
        assert!(!is_sibling_protected_residual(
            "/Users/alice/Library/Caches/dev.kiro.ide.savedState",
            "kiro-ide",
            Some("dev.kiro.ide"),
            &others
        ));
        // Prefix parent vs more specific sibling
        assert!(is_sibling_protected_residual(
            "/Users/alice/Library/Caches/dev.kiro.cli.plist",
            "kiro-root",
            Some("dev.kiro"),
            &others
        ));
        assert!(!is_sibling_protected_residual(
            "/Users/alice/Library/Caches/dev.kiro.cli.plist",
            "kiro-cli",
            Some("dev.kiro.cli"),
            &[("kiro-root", Some("dev.kiro"), "Kiro")],
        ));
        assert!(is_sibling_protected_residual(
            "/Users/alice/Library/Containers/com.microsoft.Word",
            "ms-excel",
            Some("com.microsoft.Excel"),
            &others
        ));
    }

    #[test]
    fn allowed_residual_paths_and_app_removal_guards() {
        let mut entry = sample_entry("app-1", "Example", 500, None, None);
        entry.residuals = vec![
            AppResidual {
                id: "r-cache".into(),
                app_id: "app-1".into(),
                name: "Caches".into(),
                path: "/Users/alice/Library/Caches/com.example.app".into(),
                category: "cache".into(),
                size_bytes: 100,
                confidence: MatchConfidence::Exact,
                is_preference: false,
                selected: true,
                protected_reason_key: None,
            },
            AppResidual {
                id: "r-dup".into(),
                app_id: "app-1".into(),
                name: "Caches dup".into(),
                path: "/Users/alice/Library/Caches/com.example.app/".into(),
                category: "cache".into(),
                size_bytes: 100,
                confidence: MatchConfidence::Exact,
                is_preference: false,
                selected: true,
                protected_reason_key: None,
            },
            AppResidual {
                id: "r-pref".into(),
                app_id: "app-1".into(),
                name: "Prefs".into(),
                path: "/Users/alice/Library/Preferences/com.example.app.plist".into(),
                category: "preferences".into(),
                size_bytes: 10,
                confidence: MatchConfidence::Exact,
                is_preference: true,
                selected: true,
                protected_reason_key: None,
            },
            AppResidual {
                id: "r-prot".into(),
                app_id: "app-1".into(),
                name: "Shared".into(),
                path: "/Users/alice/Library/Caches/com.example.sibling".into(),
                category: "cache".into(),
                size_bytes: 50,
                confidence: MatchConfidence::Exact,
                is_preference: false,
                selected: false,
                protected_reason_key: Some("apps.siblingProtected".into()),
            },
            AppResidual {
                id: "r-self".into(),
                app_id: "app-1".into(),
                name: "App".into(),
                path: "/Applications/Example.app".into(),
                category: "app".into(),
                size_bytes: 500,
                confidence: MatchConfidence::Exact,
                is_preference: false,
                selected: true,
                protected_reason_key: None,
            },
            AppResidual {
                id: "r-parent".into(),
                app_id: "app-1".into(),
                name: "Parent".into(),
                path: "/Applications".into(),
                category: "app".into(),
                size_bytes: 500,
                confidence: MatchConfidence::Exact,
                is_preference: false,
                selected: true,
                protected_reason_key: None,
            },
            AppResidual {
                id: "r-inside".into(),
                app_id: "app-1".into(),
                name: "Inside Bundle".into(),
                path: "/Applications/Example.app/Contents/Resources/cache".into(),
                category: "cache".into(),
                size_bytes: 40,
                confidence: MatchConfidence::Exact,
                is_preference: false,
                selected: true,
                protected_reason_key: None,
            },
        ];

        let all_ids: Vec<String> = entry.residuals.iter().map(|r| r.id.clone()).collect();
        let kept = allowed_residual_paths(&entry, true, &all_ids, false);
        assert_eq!(kept, vec!["/Users/alice/Library/Caches/com.example.app"]);

        let with_prefs = allowed_residual_paths(&entry, false, &all_ids, false);
        assert_eq!(
            with_prefs,
            vec![
                "/Users/alice/Library/Caches/com.example.app",
                "/Users/alice/Library/Preferences/com.example.app.plist",
            ]
        );

        assert!(is_app_removal_allowed(&entry, UninstallMode::Full));
        assert!(!is_app_removal_allowed(&entry, UninstallMode::DataOnly));

        entry.protected_reason_key = Some("apps.protectedApp".into());
        assert!(!is_app_removal_allowed(&entry, UninstallMode::Full));
    }
}
