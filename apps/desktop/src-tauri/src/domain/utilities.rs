use serde::{Deserialize, Serialize};

use crate::domain::types::OsKind;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum KeepAwakeMode {
    Off,
    M15,
    H1,
    Indefinite,
}

impl KeepAwakeMode {
    pub fn duration_secs(self) -> Option<u64> {
        match self {
            KeepAwakeMode::Off => None,
            KeepAwakeMode::M15 => Some(15 * 60),
            KeepAwakeMode::H1 => Some(60 * 60),
            KeepAwakeMode::Indefinite => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct KeepAwakeStatus {
    pub active: bool,
    pub mode: KeepAwakeMode,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub expires_at_ms: Option<i64>,
    pub supported: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reason_key: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ExternalVolume {
    pub id: String,
    pub name: String,
    pub device_id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mount_point: Option<String>,
    pub total_bytes: u64,
    pub ejectable: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PrivacyStatus {
    pub camera_active: bool,
    pub microphone_active: bool,
    pub supported: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reason_key: Option<String>,
}

pub fn is_valid_disk_device_id(os: OsKind, id: &str) -> bool {
    let t = id.trim();
    if t.is_empty() || t.len() > 32 {
        return false;
    }
    match os {
        OsKind::MacOs => {
            let Some(rest) = t.strip_prefix("disk") else {
                return false;
            };
            if rest.is_empty() {
                return false;
            }
            if let Some((disk_num, slice_num)) = rest.split_once('s') {
                !disk_num.is_empty()
                    && !slice_num.is_empty()
                    && disk_num.bytes().all(|b| b.is_ascii_digit())
                    && slice_num.bytes().all(|b| b.is_ascii_digit())
            } else {
                rest.bytes().all(|b| b.is_ascii_digit())
            }
        }
        OsKind::Windows => {
            let bytes = t.as_bytes();
            (bytes.len() == 2 && bytes[0].is_ascii_alphabetic() && bytes[1] == b':')
                || (bytes.len() == 1 && bytes[0].is_ascii_alphabetic())
        }
        OsKind::Linux => false,
    }
}

pub fn parse_diskutil_external_json(json: &str) -> Vec<ExternalVolume> {
    let Ok(value) = serde_json::from_str::<serde_json::Value>(json) else {
        return Vec::new();
    };
    let Some(disks) = value.get("AllDisksAndPartitions").and_then(|v| v.as_array()) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for disk in disks {
        let Some(dev_id) = disk.get("DeviceIdentifier").and_then(|v| v.as_str()) else {
            continue;
        };
        if !is_valid_disk_device_id(OsKind::MacOs, dev_id) {
            continue;
        }
        let total_bytes = disk.get("Size").and_then(|v| v.as_u64()).unwrap_or(0);
        let mut label = None::<String>;
        let mut mount = None::<String>;
        let mut fallback_label = None::<String>;
        if let Some(parts) = disk.get("Partitions").and_then(|v| v.as_array()) {
            for p in parts {
                let p_mount = p
                    .get("MountPoint")
                    .and_then(|v| v.as_str())
                    .map(str::trim)
                    .filter(|s| !s.is_empty());
                let p_name = p
                    .get("VolumeName")
                    .and_then(|v| v.as_str())
                    .map(str::trim)
                    .filter(|s| !s.is_empty());
                if let Some(m) = p_mount {
                    if mount.is_none() {
                        mount = Some(m.to_string());
                    }
                    if label.is_none() {
                        label = p_name.map(str::to_string);
                    }
                } else if fallback_label.is_none() {
                    fallback_label = p_name
                        .filter(|n| !n.eq_ignore_ascii_case("EFI"))
                        .map(str::to_string);
                }
            }
        }
        if let Some(vols) = disk.get("APFSVolumes").and_then(|v| v.as_array()) {
            for v in vols {
                let v_mount = v
                    .get("MountPoint")
                    .and_then(|x| x.as_str())
                    .map(str::trim)
                    .filter(|s| !s.is_empty());
                let v_name = v
                    .get("VolumeName")
                    .and_then(|x| x.as_str())
                    .map(str::trim)
                    .filter(|s| !s.is_empty());
                if let Some(m) = v_mount {
                    if mount.is_none() {
                        mount = Some(m.to_string());
                    }
                    if label.is_none() {
                        label = v_name.map(str::to_string);
                    }
                } else if fallback_label.is_none() {
                    fallback_label = v_name.map(str::to_string);
                }
            }
        }
        let name = label
            .or(fallback_label)
            .or_else(|| {
                mount.as_deref().and_then(|m| {
                    m.rsplit('/')
                        .find(|s| !s.is_empty())
                        .map(str::to_string)
                })
            })
            .unwrap_or_else(|| dev_id.to_string());
        out.push(ExternalVolume {
            id: format!("mac:{dev_id}"),
            name,
            device_id: dev_id.to_string(),
            mount_point: mount,
            total_bytes,
            ejectable: true,
        });
    }
    out
}

pub fn parse_windows_removable_volumes_json(json: &str) -> Vec<ExternalVolume> {
    let trimmed = json.trim();
    if trimmed.is_empty() {
        return Vec::new();
    }
    let Ok(value) = serde_json::from_str::<serde_json::Value>(trimmed) else {
        return Vec::new();
    };
    let items: Vec<&serde_json::Value> = match &value {
        serde_json::Value::Array(arr) => arr.iter().collect(),
        obj @ serde_json::Value::Object(_) => vec![obj],
        _ => return Vec::new(),
    };
    let mut out = Vec::new();
    for item in items {
        let Some(letter) = item
            .get("DriveLetter")
            .and_then(|v| v.as_str())
            .map(|s| s.trim().trim_end_matches(':'))
            .filter(|s| !s.is_empty())
        else {
            continue;
        };
        let dev_id = format!("{}:", letter.to_ascii_uppercase());
        if !is_valid_disk_device_id(OsKind::Windows, &dev_id) {
            continue;
        }
        let total_bytes = item.get("Size").and_then(|v| v.as_u64()).unwrap_or(0);
        let label = item
            .get("FileSystemLabel")
            .and_then(|v| v.as_str())
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_string)
            .unwrap_or_else(|| format!("Drive {dev_id}"));
        out.push(ExternalVolume {
            id: format!("win:{dev_id}"),
            name: label,
            mount_point: Some(format!("{dev_id}\\")),
            device_id: dev_id,
            total_bytes,
            ejectable: true,
        });
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validates_device_ids_strictly() {
        assert!(is_valid_disk_device_id(OsKind::MacOs, "disk2"));
        assert!(is_valid_disk_device_id(OsKind::MacOs, "disk14s2"));
        assert!(!is_valid_disk_device_id(OsKind::MacOs, "disk0; rm -rf /"));
        assert!(!is_valid_disk_device_id(OsKind::MacOs, "../disk2"));
        assert!(!is_valid_disk_device_id(OsKind::MacOs, "sda1"));
        assert!(is_valid_disk_device_id(OsKind::Windows, "E:"));
        assert!(is_valid_disk_device_id(OsKind::Windows, "f"));
        assert!(!is_valid_disk_device_id(OsKind::Windows, "C:\\foo"));
        assert!(!is_valid_disk_device_id(OsKind::Linux, "disk2"));
    }

    #[test]
    fn parses_diskutil_and_windows_removable_volume_json() {
        let mac_json = r#"{
          "AllDisksAndPartitions": [
            {
              "DeviceIdentifier": "disk4",
              "Size": 500107862016,
              "Partitions": [
                {"VolumeName": "EFI", "MountPoint": ""},
                {"VolumeName": "Backup SSD", "MountPoint": "/Volumes/Backup SSD"}
              ]
            },
            {
              "DeviceIdentifier": "bad;id",
              "Size": 100
            }
          ]
        }"#;
        let mac = parse_diskutil_external_json(mac_json);
        assert_eq!(mac.len(), 1);
        assert_eq!(mac[0].device_id, "disk4");
        assert_eq!(mac[0].name, "Backup SSD");
        assert_eq!(mac[0].mount_point.as_deref(), Some("/Volumes/Backup SSD"));

        let win_single = r#"{"DriveLetter":"E","FileSystemLabel":"USB Drive","Size":32000000000}"#;
        let win = parse_windows_removable_volumes_json(win_single);
        assert_eq!(win.len(), 1);
        assert_eq!(win[0].device_id, "E:");
        assert_eq!(win[0].name, "USB Drive");
        assert_eq!(win[0].mount_point.as_deref(), Some("E:\\"));
    }

    #[test]
    fn keep_awake_mode_durations_and_serde() {
        assert_eq!(KeepAwakeMode::Off.duration_secs(), None);
        assert_eq!(KeepAwakeMode::M15.duration_secs(), Some(900));
        assert_eq!(KeepAwakeMode::H1.duration_secs(), Some(3600));
        assert_eq!(KeepAwakeMode::Indefinite.duration_secs(), None);
        assert_eq!(
            serde_json::to_string(&KeepAwakeMode::M15).unwrap(),
            "\"m15\""
        );
    }
}
