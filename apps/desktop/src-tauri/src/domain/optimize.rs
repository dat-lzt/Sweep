use serde::{Deserialize, Serialize};

use crate::domain::types::OsKind;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OptimizePreflight {
    pub vpn_active: bool,
    pub external_audio: bool,
    pub external_display: bool,
    pub bluetooth_peripherals: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum OptimizeTaskStatus {
    Ready,
    Executed,
    Skipped,
    Failed,
    RequiresPrivilege,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OptimizeTask {
    pub id: String,
    pub title_key: String,
    pub desc_key: String,
    pub category: String,
    pub requires_privilege: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub skip_reason_key: Option<String>,
    pub selected: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OptimizeTaskResult {
    pub id: String,
    pub status: OptimizeTaskStatus,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reason_key: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub detail: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OptimizeRunResult {
    pub timestamp_ms: i64,
    pub executed_count: usize,
    pub skipped_count: usize,
    pub failed_count: usize,
    pub results: Vec<OptimizeTaskResult>,
}

pub fn evaluate_optimize_task(
    task_id: &str,
    requires_privilege: bool,
    preflight: &OptimizePreflight,
) -> Option<&'static str> {
    if requires_privilege {
        return Some("optimize.skipPrivilege");
    }
    if preflight.vpn_active && matches!(task_id, "dns_flush" | "network_reset") {
        return Some("optimize.skipVpn");
    }
    if preflight.external_audio && task_id == "audio_reset" {
        return Some("optimize.skipAudio");
    }
    if preflight.external_display && matches!(task_id, "dock_restart" | "display_refresh") {
        return Some("optimize.skipDisplay");
    }
    if preflight.bluetooth_peripherals && task_id == "bluetooth_reset" {
        return Some("optimize.skipBluetooth");
    }
    None
}

fn make_task(
    id: &str,
    title_key: &str,
    desc_key: &str,
    category: &str,
    requires_privilege: bool,
    preflight: &OptimizePreflight,
) -> OptimizeTask {
    let skip_reason_key = evaluate_optimize_task(id, requires_privilege, preflight);
    OptimizeTask {
        id: id.to_string(),
        title_key: title_key.to_string(),
        desc_key: desc_key.to_string(),
        category: category.to_string(),
        requires_privilege,
        skip_reason_key: skip_reason_key.map(str::to_string),
        selected: skip_reason_key.is_none(),
    }
}

pub fn build_default_optimize_tasks(
    os_kind: OsKind,
    preflight: &OptimizePreflight,
) -> Vec<OptimizeTask> {
    match os_kind {
        OsKind::MacOs => vec![
            make_task(
                "dock_restart",
                "optimize.taskDockRestart",
                "optimize.taskDescDockRestart",
                "ui",
                false,
                preflight,
            ),
            make_task(
                "finder_refresh",
                "optimize.taskFinderRefresh",
                "optimize.taskDescFinderRefresh",
                "ui",
                false,
                preflight,
            ),
            make_task(
                "font_cache",
                "optimize.taskFontCache",
                "optimize.taskDescFontCache",
                "cache",
                false,
                preflight,
            ),
            make_task(
                "icon_cache",
                "optimize.taskIconCache",
                "optimize.taskDescIconCache",
                "cache",
                false,
                preflight,
            ),
            make_task(
                "app_nap_audit",
                "optimize.taskAppNapAudit",
                "optimize.taskDescAppNapAudit",
                "system",
                false,
                preflight,
            ),
            make_task(
                "spotlight_user",
                "optimize.taskSpotlightUser",
                "optimize.taskDescSpotlightUser",
                "system",
                true,
                preflight,
            ),
            make_task(
                "dns_flush",
                "optimize.taskDnsFlush",
                "optimize.taskDescDnsFlush",
                "network",
                true,
                preflight,
            ),
        ],
        OsKind::Windows => vec![
            make_task(
                "dns_flush",
                "optimize.taskDnsFlush",
                "optimize.taskDescDnsFlush",
                "network",
                false,
                preflight,
            ),
            make_task(
                "explorer_restart",
                "optimize.taskExplorerRestart",
                "optimize.taskDescExplorerRestart",
                "ui",
                false,
                preflight,
            ),
            make_task(
                "thumbnails_clear",
                "optimize.taskThumbnailsClear",
                "optimize.taskDescThumbnailsClear",
                "cache",
                false,
                preflight,
            ),
            make_task(
                "icon_cache",
                "optimize.taskIconCache",
                "optimize.taskDescIconCache",
                "cache",
                false,
                preflight,
            ),
        ],
        OsKind::Linux => Vec::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn optimize_status_serializes_camelcase() {
        assert_eq!(
            serde_json::to_string(&OptimizeTaskStatus::Ready).unwrap(),
            "\"ready\""
        );
        assert_eq!(
            serde_json::to_string(&OptimizeTaskStatus::RequiresPrivilege).unwrap(),
            "\"requiresPrivilege\""
        );
        assert_eq!(
            serde_json::from_str::<OptimizeTaskStatus>("\"skipped\"").unwrap(),
            OptimizeTaskStatus::Skipped
        );
    }

    #[test]
    fn optimize_dtos_roundtrip_and_omit_none() {
        let preflight = OptimizePreflight {
            vpn_active: true,
            external_audio: false,
            external_display: true,
            bluetooth_peripherals: false,
        };
        let pf_val = serde_json::to_value(preflight).unwrap();
        assert_eq!(pf_val["vpnActive"], true);
        assert_eq!(pf_val["externalAudio"], false);
        assert_eq!(pf_val["externalDisplay"], true);
        assert_eq!(pf_val["bluetoothPeripherals"], false);

        let task = OptimizeTask {
            id: "dock".into(),
            title_key: "optimize.taskDock".into(),
            desc_key: "optimize.taskDescDock".into(),
            category: "ui".into(),
            requires_privilege: false,
            skip_reason_key: None,
            selected: true,
        };
        let task_val = serde_json::to_value(&task).unwrap();
        assert_eq!(task_val["requiresPrivilege"], false);
        assert!(task_val.get("skipReasonKey").is_none());
        assert_eq!(
            serde_json::from_value::<OptimizeTask>(task_val).unwrap(),
            task
        );

        let run = OptimizeRunResult {
            timestamp_ms: 1_700_000_000_000,
            executed_count: 1,
            skipped_count: 1,
            failed_count: 0,
            results: vec![
                OptimizeTaskResult {
                    id: "dock".into(),
                    status: OptimizeTaskStatus::Executed,
                    reason_key: None,
                    detail: None,
                },
                OptimizeTaskResult {
                    id: "dns".into(),
                    status: OptimizeTaskStatus::Skipped,
                    reason_key: Some("optimize.skipVpn".into()),
                    detail: Some("vpn".into()),
                },
            ],
        };
        let run_val = serde_json::to_value(&run).unwrap();
        assert_eq!(run_val["executedCount"], 1);
        assert!(run_val["results"][0].get("reasonKey").is_none());
        assert!(run_val["results"][0].get("detail").is_none());
        assert_eq!(run_val["results"][1]["reasonKey"], "optimize.skipVpn");
        assert_eq!(
            serde_json::from_value::<OptimizeRunResult>(run_val).unwrap(),
            run
        );
    }

    #[test]
    fn evaluate_optimize_task_checks_privilege_and_preflight() {
        let all_clear = OptimizePreflight::default();
        assert_eq!(evaluate_optimize_task("dock_restart", false, &all_clear), None);
        assert_eq!(
            evaluate_optimize_task("dns_flush", true, &all_clear),
            Some("optimize.skipPrivilege")
        );

        let all_active = OptimizePreflight {
            vpn_active: true,
            external_audio: true,
            external_display: true,
            bluetooth_peripherals: true,
        };
        // Privilege wins over preflight flags.
        assert_eq!(
            evaluate_optimize_task("dns_flush", true, &all_active),
            Some("optimize.skipPrivilege")
        );
        assert_eq!(
            evaluate_optimize_task("dns_flush", false, &all_active),
            Some("optimize.skipVpn")
        );
        assert_eq!(
            evaluate_optimize_task("network_reset", false, &all_active),
            Some("optimize.skipVpn")
        );
        assert_eq!(
            evaluate_optimize_task("audio_reset", false, &all_active),
            Some("optimize.skipAudio")
        );
        assert_eq!(
            evaluate_optimize_task("dock_restart", false, &all_active),
            Some("optimize.skipDisplay")
        );
        assert_eq!(
            evaluate_optimize_task("display_refresh", false, &all_active),
            Some("optimize.skipDisplay")
        );
        assert_eq!(
            evaluate_optimize_task("bluetooth_reset", false, &all_active),
            Some("optimize.skipBluetooth")
        );
        assert_eq!(evaluate_optimize_task("icon_cache", false, &all_active), None);
    }

    #[test]
    fn build_default_optimize_tasks_by_os_and_preflight() {
        let clear = OptimizePreflight::default();
        let mac_tasks = build_default_optimize_tasks(OsKind::MacOs, &clear);
        let mac_ids: Vec<&str> = mac_tasks.iter().map(|t| t.id.as_str()).collect();
        assert!(mac_ids.contains(&"dock_restart"));
        assert!(mac_ids.contains(&"finder_refresh"));
        assert!(mac_ids.contains(&"font_cache"));
        assert!(mac_ids.contains(&"icon_cache"));
        assert!(mac_ids.contains(&"app_nap_audit"));
        assert!(mac_ids.contains(&"spotlight_user"));
        let mac_spotlight = mac_tasks.iter().find(|t| t.id == "spotlight_user").unwrap();
        assert!(mac_spotlight.requires_privilege);
        assert_eq!(
            mac_spotlight.skip_reason_key.as_deref(),
            Some("optimize.skipPrivilege")
        );
        assert!(!mac_spotlight.selected);
        let mac_dns = mac_tasks.iter().find(|t| t.id == "dns_flush").unwrap();
        assert!(mac_dns.requires_privilege);
        assert_eq!(mac_dns.skip_reason_key.as_deref(), Some("optimize.skipPrivilege"));
        assert!(!mac_dns.selected);
        let mac_dock = mac_tasks.iter().find(|t| t.id == "dock_restart").unwrap();
        assert!(!mac_dock.requires_privilege);
        assert_eq!(mac_dock.skip_reason_key, None);
        assert!(mac_dock.selected);

        let display_pf = OptimizePreflight {
            external_display: true,
            ..OptimizePreflight::default()
        };
        let mac_ext = build_default_optimize_tasks(OsKind::MacOs, &display_pf);
        let ext_dock = mac_ext.iter().find(|t| t.id == "dock_restart").unwrap();
        assert_eq!(ext_dock.skip_reason_key.as_deref(), Some("optimize.skipDisplay"));
        assert!(!ext_dock.selected);

        let win_tasks = build_default_optimize_tasks(OsKind::Windows, &clear);
        let win_ids: Vec<&str> = win_tasks.iter().map(|t| t.id.as_str()).collect();
        assert_eq!(
            win_ids,
            vec!["dns_flush", "explorer_restart", "thumbnails_clear", "icon_cache"]
        );
        let win_dns = win_tasks.iter().find(|t| t.id == "dns_flush").unwrap();
        assert!(!win_dns.requires_privilege);
        assert_eq!(win_dns.skip_reason_key, None);
        assert!(win_dns.selected);

        let vpn_pf = OptimizePreflight {
            vpn_active: true,
            ..OptimizePreflight::default()
        };
        let win_vpn = build_default_optimize_tasks(OsKind::Windows, &vpn_pf);
        let win_vpn_dns = win_vpn.iter().find(|t| t.id == "dns_flush").unwrap();
        assert_eq!(win_vpn_dns.skip_reason_key.as_deref(), Some("optimize.skipVpn"));
        assert!(!win_vpn_dns.selected);

        assert!(build_default_optimize_tasks(OsKind::Linux, &clear).is_empty());
    }
}
