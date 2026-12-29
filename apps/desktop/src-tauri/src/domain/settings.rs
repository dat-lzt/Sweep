use std::collections::HashSet;

use serde::{Deserialize, Serialize};

use crate::domain::error::SweepError;
use crate::domain::path_guard::validate_whitelist_pattern;
use crate::domain::types::{DeleteStrategy, KeepStrategy, Mode};
use crate::domain::updates::IgnoredUpdateRule;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Appearance {
    System,
    Light,
    Dark,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Language {
    #[serde(rename = "system")]
    System,
    #[serde(rename = "zh-CN")]
    ZhCn,
    #[serde(rename = "en")]
    En,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SettingsV1 {
    pub schema_version: u32,
    pub last_mode: Mode,
    pub appearance: Appearance,
    pub language: Language,
    pub default_delete_strategy: DeleteStrategy,
    pub default_keep_strategy: KeepStrategy,
    pub large_file_min_mb: u64,
    pub old_file_min_days: u64,
    pub dev_roots: Vec<String>,
    pub scan_roots: Vec<String>,
    pub custom_junk_dirs: Vec<String>,
    pub whitelist: Vec<String>,
    pub debug_log: bool,
    #[serde(default)]
    pub tray_enabled: bool,
    #[serde(default)]
    pub tray_show_metrics: bool,
    #[serde(default)]
    pub tray_hide_dock_icon: bool,
    #[serde(default)]
    pub traffic_tracking_enabled: bool,
    #[serde(default)]
    pub updates_network_enabled: bool,
    #[serde(default)]
    pub self_update_check_enabled: bool,
    #[serde(default)]
    pub ignored_updates: Vec<IgnoredUpdateRule>,
}

impl Default for SettingsV1 {
    fn default() -> Self {
        Self {
            schema_version: 1,
            last_mode: Mode::Quick,
            appearance: Appearance::System,
            language: Language::System,
            default_delete_strategy: DeleteStrategy::Trash,
            default_keep_strategy: KeepStrategy::Oldest,
            large_file_min_mb: 100,
            old_file_min_days: 90,
            dev_roots: Vec::new(),
            scan_roots: Vec::new(),
            custom_junk_dirs: Vec::new(),
            whitelist: Vec::new(),
            debug_log: false,
            tray_enabled: false,
            tray_show_metrics: false,
            tray_hide_dock_icon: false,
            traffic_tracking_enabled: false,
            updates_network_enabled: false,
            self_update_check_enabled: false,
            ignored_updates: Vec::new(),
        }
    }
}

fn dedupe_trim(values: Vec<String>) -> Vec<String> {
    let mut seen = HashSet::new();
    let mut out = Vec::new();
    for item in values {
        let trimmed = item.trim();
        if trimmed.is_empty() {
            continue;
        }
        if seen.insert(trimmed.to_string()) {
            out.push(trimmed.to_string());
        }
    }
    out
}

fn dedupe_ignored_updates(rules: Vec<IgnoredUpdateRule>) -> Vec<IgnoredUpdateRule> {
    let mut seen = HashSet::new();
    let mut out = Vec::new();
    for rule in rules {
        let id = rule.id.trim().to_string();
        if id.is_empty() {
            continue;
        }
        let version = rule
            .version
            .map(|v| v.trim().to_string())
            .filter(|v| !v.is_empty());
        let key = (id.clone(), version.clone());
        if seen.insert(key) {
            out.push(IgnoredUpdateRule { id, version });
        }
    }
    out
}

pub fn normalize_settings(mut raw: SettingsV1) -> SettingsV1 {
    raw.schema_version = 1;
    raw.large_file_min_mb = raw.large_file_min_mb.clamp(1, 102_400);
    raw.old_file_min_days = raw.old_file_min_days.min(3_650);
    raw.dev_roots = dedupe_trim(raw.dev_roots);
    raw.scan_roots = dedupe_trim(raw.scan_roots);
    raw.custom_junk_dirs = dedupe_trim(raw.custom_junk_dirs);
    raw.whitelist = dedupe_trim(raw.whitelist);
    raw.ignored_updates = dedupe_ignored_updates(raw.ignored_updates);
    if !raw.tray_enabled {
        raw.tray_hide_dock_icon = false;
    }
    raw
}

pub fn validate_settings(settings: &SettingsV1, is_windows: bool) -> Result<(), SweepError> {
    for entry in &settings.whitelist {
        validate_whitelist_pattern(entry, is_windows)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::error::ErrorCode;

    #[test]
    fn default_settings_matches_spec() {
        let s = SettingsV1::default();
        assert_eq!(s.schema_version, 1);
        assert_eq!(s.last_mode, Mode::Quick);
        assert_eq!(s.default_delete_strategy, DeleteStrategy::Trash);
        assert_eq!(s.default_keep_strategy, KeepStrategy::Oldest);
        assert_eq!(s.large_file_min_mb, 100);
        assert_eq!(s.old_file_min_days, 90);
        assert!(!s.debug_log);
        assert!(!s.tray_enabled);
        assert!(!s.tray_show_metrics);
        assert!(!s.tray_hide_dock_icon);
        assert!(!s.traffic_tracking_enabled);
        assert!(!s.updates_network_enabled);
        assert!(!s.self_update_check_enabled);
        assert!(s.ignored_updates.is_empty());
    }

    #[test]
    fn deserializes_phase3_settings_without_update_fields() {
        let legacy_json = serde_json::json!({
            "schemaVersion": 1,
            "lastMode": "quick",
            "appearance": "system",
            "language": "zh-CN",
            "defaultDeleteStrategy": "trash",
            "defaultKeepStrategy": "oldest",
            "largeFileMinMb": 100,
            "oldFileMinDays": 90,
            "devRoots": [],
            "scanRoots": [],
            "customJunkDirs": [],
            "whitelist": [],
            "debugLog": false,
            "trayEnabled": false,
            "trayShowMetrics": false,
            "trayHideDockIcon": false,
            "trafficTrackingEnabled": false
        });
        let parsed: SettingsV1 = serde_json::from_value(legacy_json).unwrap();
        assert!(!parsed.updates_network_enabled);
        assert!(!parsed.self_update_check_enabled);
        assert!(parsed.ignored_updates.is_empty());
    }

    #[test]
    fn deserializes_phase2_settings_without_tray_fields() {
        let legacy_json = serde_json::json!({
            "schemaVersion": 1,
            "lastMode": "quick",
            "appearance": "system",
            "language": "zh-CN",
            "defaultDeleteStrategy": "trash",
            "defaultKeepStrategy": "oldest",
            "largeFileMinMb": 100,
            "oldFileMinDays": 90,
            "devRoots": [],
            "scanRoots": [],
            "customJunkDirs": [],
            "whitelist": [],
            "debugLog": false
        });
        let parsed: SettingsV1 = serde_json::from_value(legacy_json).unwrap();
        assert_eq!(parsed.schema_version, 1);
        assert!(!parsed.tray_enabled);
        assert!(!parsed.tray_show_metrics);
        assert!(!parsed.tray_hide_dock_icon);
        assert!(!parsed.traffic_tracking_enabled);
    }

    #[test]
    fn normalize_clamps_and_dedupes() {
        let raw = SettingsV1 {
            schema_version: 99,
            large_file_min_mb: 0,
            old_file_min_days: 99_999,
            whitelist: vec![
                "  /tmp/a  ".into(),
                "".into(),
                "/tmp/a".into(),
                "/tmp/b".into(),
            ],
            tray_enabled: false,
            tray_hide_dock_icon: true,
            ignored_updates: vec![
                IgnoredUpdateRule {
                    id: "  homebrew:jq ".into(),
                    version: Some(" 1.7.1 ".into()),
                },
                IgnoredUpdateRule {
                    id: "homebrew:jq".into(),
                    version: Some("1.7.1".into()),
                },
                IgnoredUpdateRule {
                    id: "   ".into(),
                    version: None,
                },
                IgnoredUpdateRule {
                    id: "mas:123".into(),
                    version: Some("  ".into()),
                },
            ],
            ..SettingsV1::default()
        };
        let norm = normalize_settings(raw);
        assert_eq!(norm.schema_version, 1);
        assert_eq!(norm.large_file_min_mb, 1);
        assert_eq!(norm.old_file_min_days, 3_650);
        assert_eq!(norm.whitelist, vec!["/tmp/a", "/tmp/b"]);
        assert!(!norm.tray_hide_dock_icon);
        assert_eq!(
            norm.ignored_updates,
            vec![
                IgnoredUpdateRule {
                    id: "homebrew:jq".into(),
                    version: Some("1.7.1".into()),
                },
                IgnoredUpdateRule {
                    id: "mas:123".into(),
                    version: None,
                },
            ]
        );
    }

    #[test]
    fn language_serializes_exact_bcp47() {
        let s = SettingsV1 {
            language: Language::ZhCn,
            ..SettingsV1::default()
        };
        let v = serde_json::to_value(&s).unwrap();
        assert_eq!(v["language"], "zh-CN");
    }

    #[test]
    fn validate_settings_rejects_bare_wildcard_and_accepts_valid() {
        let invalid = SettingsV1 {
            whitelist: vec!["/Users/alice/Projects/*/target".into(), "/*".into()],
            ..SettingsV1::default()
        };
        let err = validate_settings(&invalid, false).unwrap_err();
        assert_eq!(err.code, ErrorCode::SettingsInvalid);
        assert_eq!(err.detail.as_deref(), Some("wildcard_too_broad"));

        let valid = SettingsV1 {
            whitelist: vec![
                "/Users/alice/Projects/*/target".into(),
                "/Users/alice/Work/**/fixtures".into(),
            ],
            ..SettingsV1::default()
        };
        assert!(validate_settings(&valid, false).is_ok());
    }
}
