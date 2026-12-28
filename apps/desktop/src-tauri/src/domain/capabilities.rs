use serde::{Deserialize, Serialize};

use crate::domain::types::OsKind;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum PermissionStatus {
    Granted,
    Denied,
    NotApplicable,
    Unknown,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum PrivacyPane {
    FullDiskAccess,
    LoginItems,
    Privacy,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum CapabilityId {
    AppUninstall,
    CliInventory,
    StartupControl,
    DiskTreemap,
    FullDiskAccess,
    AppUpdates,
    TrayMonitor,
    OptimizeBasic,
    OptimizePrivileged,
    FanControl,
    BatteryLimit,
    FinderCut,
    WifiLowLatency,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CapabilitySupport {
    pub id: CapabilityId,
    pub supported: bool,
    pub requires_privilege: bool,
    pub requires_network: bool,
    pub helper_installed: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reason_key: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PermissionState {
    pub full_disk_access: PermissionStatus,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CapabilityReport {
    pub permissions: PermissionState,
    pub capabilities: Vec<CapabilitySupport>,
}

fn cap(
    id: CapabilityId,
    supported: bool,
    requires_privilege: bool,
    requires_network: bool,
    reason_key: Option<&str>,
) -> CapabilitySupport {
    CapabilitySupport {
        id,
        supported,
        requires_privilege,
        requires_network,
        helper_installed: false,
        reason_key: reason_key.map(str::to_string),
    }
}

pub fn default_capabilities(os_kind: OsKind, fda: PermissionStatus) -> CapabilityReport {
    let capabilities = match os_kind {
        OsKind::MacOs => vec![
            cap(CapabilityId::AppUninstall, true, false, false, None),
            cap(CapabilityId::CliInventory, true, false, false, None),
            cap(CapabilityId::StartupControl, true, false, false, None),
            cap(CapabilityId::DiskTreemap, true, false, false, None),
            cap(CapabilityId::FullDiskAccess, true, false, false, None),
            cap(
                CapabilityId::AppUpdates,
                false,
                false,
                true,
                Some("cap.phase4Planned"),
            ),
            cap(CapabilityId::TrayMonitor, true, false, false, None),
            cap(CapabilityId::OptimizeBasic, true, false, false, None),
            cap(
                CapabilityId::OptimizePrivileged,
                false,
                true,
                false,
                Some("cap.phase5HelperRequired"),
            ),
            cap(
                CapabilityId::FanControl,
                false,
                true,
                false,
                Some("cap.phase5HelperRequired"),
            ),
            cap(
                CapabilityId::BatteryLimit,
                false,
                true,
                false,
                Some("cap.phase5HelperRequired"),
            ),
            cap(
                CapabilityId::FinderCut,
                false,
                false,
                false,
                Some("cap.phase5HelperRequired"),
            ),
            cap(
                CapabilityId::WifiLowLatency,
                false,
                true,
                false,
                Some("cap.phase5HelperRequired"),
            ),
        ],
        OsKind::Windows => vec![
            cap(CapabilityId::AppUninstall, true, false, false, None),
            cap(CapabilityId::CliInventory, true, false, false, None),
            cap(CapabilityId::StartupControl, true, false, false, None),
            cap(CapabilityId::DiskTreemap, true, false, false, None),
            cap(
                CapabilityId::FullDiskAccess,
                false,
                false,
                false,
                Some("cap.notApplicable"),
            ),
            cap(
                CapabilityId::AppUpdates,
                false,
                false,
                true,
                Some("cap.phase4Planned"),
            ),
            cap(CapabilityId::TrayMonitor, true, false, false, None),
            cap(CapabilityId::OptimizeBasic, true, false, false, None),
            cap(
                CapabilityId::OptimizePrivileged,
                false,
                true,
                false,
                Some("cap.phase5HelperRequired"),
            ),
            cap(
                CapabilityId::FanControl,
                false,
                true,
                false,
                Some("cap.phase5HelperRequired"),
            ),
            cap(
                CapabilityId::BatteryLimit,
                false,
                true,
                false,
                Some("cap.phase5HelperRequired"),
            ),
            cap(
                CapabilityId::FinderCut,
                false,
                false,
                false,
                Some("cap.windowsNativeCut"),
            ),
            cap(
                CapabilityId::WifiLowLatency,
                false,
                true,
                false,
                Some("cap.phase5HelperRequired"),
            ),
        ],
        OsKind::Linux => vec![
            cap(
                CapabilityId::AppUninstall,
                false,
                false,
                false,
                Some("cap.notSupported"),
            ),
            cap(
                CapabilityId::CliInventory,
                false,
                false,
                false,
                Some("cap.notSupported"),
            ),
            cap(
                CapabilityId::StartupControl,
                false,
                false,
                false,
                Some("cap.notSupported"),
            ),
            cap(
                CapabilityId::DiskTreemap,
                false,
                false,
                false,
                Some("cap.notSupported"),
            ),
            cap(
                CapabilityId::FullDiskAccess,
                false,
                false,
                false,
                Some("cap.notSupported"),
            ),
            cap(
                CapabilityId::AppUpdates,
                false,
                false,
                true,
                Some("cap.notSupported"),
            ),
            cap(
                CapabilityId::TrayMonitor,
                false,
                false,
                false,
                Some("cap.notSupported"),
            ),
            cap(
                CapabilityId::OptimizeBasic,
                false,
                false,
                false,
                Some("cap.notSupported"),
            ),
            cap(
                CapabilityId::OptimizePrivileged,
                false,
                true,
                false,
                Some("cap.notSupported"),
            ),
            cap(
                CapabilityId::FanControl,
                false,
                true,
                false,
                Some("cap.notSupported"),
            ),
            cap(
                CapabilityId::BatteryLimit,
                false,
                true,
                false,
                Some("cap.notSupported"),
            ),
            cap(
                CapabilityId::FinderCut,
                false,
                false,
                false,
                Some("cap.notSupported"),
            ),
            cap(
                CapabilityId::WifiLowLatency,
                false,
                true,
                false,
                Some("cap.notSupported"),
            ),
        ],
    };

    CapabilityReport {
        permissions: PermissionState {
            full_disk_access: fda,
        },
        capabilities,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn capability_enums_serialize_camelcase() {
        assert_eq!(
            serde_json::to_string(&PermissionStatus::NotApplicable).unwrap(),
            "\"notApplicable\""
        );
        assert_eq!(
            serde_json::from_str::<PermissionStatus>("\"granted\"").unwrap(),
            PermissionStatus::Granted
        );
        assert_eq!(
            serde_json::to_string(&PrivacyPane::FullDiskAccess).unwrap(),
            "\"fullDiskAccess\""
        );
        assert_eq!(
            serde_json::to_string(&PrivacyPane::LoginItems).unwrap(),
            "\"loginItems\""
        );
        assert_eq!(
            serde_json::to_string(&PrivacyPane::Privacy).unwrap(),
            "\"privacy\""
        );
        assert_eq!(
            serde_json::to_string(&CapabilityId::WifiLowLatency).unwrap(),
            "\"wifiLowLatency\""
        );
        assert_eq!(
            serde_json::from_str::<CapabilityId>("\"optimizePrivileged\"").unwrap(),
            CapabilityId::OptimizePrivileged
        );
    }

    #[test]
    fn capability_report_roundtrip_and_omits_none_reason() {
        let report = CapabilityReport {
            permissions: PermissionState {
                full_disk_access: PermissionStatus::Unknown,
            },
            capabilities: vec![
                CapabilitySupport {
                    id: CapabilityId::AppUninstall,
                    supported: true,
                    requires_privilege: false,
                    requires_network: false,
                    helper_installed: false,
                    reason_key: None,
                },
                CapabilitySupport {
                    id: CapabilityId::FanControl,
                    supported: false,
                    requires_privilege: true,
                    requires_network: false,
                    helper_installed: false,
                    reason_key: Some("cap.phase5HelperRequired".into()),
                },
            ],
        };

        let val = serde_json::to_value(&report).unwrap();
        assert_eq!(val["permissions"]["fullDiskAccess"], "unknown");
        assert!(val["capabilities"][0].get("reasonKey").is_none());
        assert_eq!(val["capabilities"][0]["requiresPrivilege"], false);
        assert_eq!(val["capabilities"][1]["reasonKey"], "cap.phase5HelperRequired");

        let decoded: CapabilityReport = serde_json::from_value(val).unwrap();
        assert_eq!(decoded, report);
    }

    fn find_cap(report: &CapabilityReport, id: CapabilityId) -> &CapabilitySupport {
        report
            .capabilities
            .iter()
            .find(|c| c.id == id)
            .expect("capability present")
    }

    #[test]
    fn default_capabilities_macos_windows_and_linux() {
        let mac = default_capabilities(OsKind::MacOs, PermissionStatus::Granted);
        assert_eq!(mac.permissions.full_disk_access, PermissionStatus::Granted);
        assert_eq!(mac.capabilities.len(), 13);
        for id in [
            CapabilityId::AppUninstall,
            CapabilityId::CliInventory,
            CapabilityId::StartupControl,
            CapabilityId::DiskTreemap,
            CapabilityId::FullDiskAccess,
        ] {
            let c = find_cap(&mac, id);
            assert!(c.supported, "mac {id:?} supported");
            assert!(!c.requires_privilege);
            assert!(!c.requires_network);
            assert_eq!(c.reason_key, None);
        }
        assert_eq!(
            find_cap(&mac, CapabilityId::AppUpdates).reason_key.as_deref(),
            Some("cap.phase4Planned")
        );
        assert!(find_cap(&mac, CapabilityId::AppUpdates).requires_network);
        let mac_tray = find_cap(&mac, CapabilityId::TrayMonitor);
        assert!(mac_tray.supported);
        assert!(!mac_tray.requires_privilege);
        assert!(!mac_tray.requires_network);
        assert_eq!(mac_tray.reason_key, None);
        let mac_opt = find_cap(&mac, CapabilityId::OptimizeBasic);
        assert!(mac_opt.supported);
        assert!(!mac_opt.requires_privilege);
        assert!(!mac_opt.requires_network);
        assert_eq!(mac_opt.reason_key, None);
        for id in [
            CapabilityId::OptimizePrivileged,
            CapabilityId::FanControl,
            CapabilityId::BatteryLimit,
            CapabilityId::WifiLowLatency,
        ] {
            let c = find_cap(&mac, id);
            assert!(!c.supported);
            assert!(c.requires_privilege);
            assert_eq!(c.reason_key.as_deref(), Some("cap.phase5HelperRequired"));
        }
        let mac_cut = find_cap(&mac, CapabilityId::FinderCut);
        assert!(!mac_cut.supported);
        assert!(!mac_cut.requires_privilege);
        assert_eq!(mac_cut.reason_key.as_deref(), Some("cap.phase5HelperRequired"));

        let win = default_capabilities(OsKind::Windows, PermissionStatus::NotApplicable);
        assert_eq!(
            win.permissions.full_disk_access,
            PermissionStatus::NotApplicable
        );
        assert_eq!(win.capabilities.len(), 13);
        for id in [
            CapabilityId::AppUninstall,
            CapabilityId::CliInventory,
            CapabilityId::StartupControl,
            CapabilityId::DiskTreemap,
            CapabilityId::TrayMonitor,
            CapabilityId::OptimizeBasic,
        ] {
            assert!(find_cap(&win, id).supported);
        }
        let win_fda = find_cap(&win, CapabilityId::FullDiskAccess);
        assert!(!win_fda.supported);
        assert_eq!(win_fda.reason_key.as_deref(), Some("cap.notApplicable"));
        let win_cut = find_cap(&win, CapabilityId::FinderCut);
        assert!(!win_cut.supported);
        assert_eq!(win_cut.reason_key.as_deref(), Some("cap.windowsNativeCut"));

        let linux = default_capabilities(OsKind::Linux, PermissionStatus::NotApplicable);
        assert_eq!(linux.capabilities.len(), 13);
        for c in &linux.capabilities {
            assert!(!c.supported);
            assert_eq!(c.reason_key.as_deref(), Some("cap.notSupported"));
        }
    }
}
