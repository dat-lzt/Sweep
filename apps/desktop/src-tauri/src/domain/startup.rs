use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum StartupScope {
    User,
    System,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum StartupKind {
    LoginItem,
    LaunchAgent,
    LaunchDaemon,
    RunKey,
    StartupFolder,
    ScheduledTask,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum StartupControl {
    Controllable,
    SystemManaged,
    ReadOnly,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StartupEntry {
    pub id: String,
    pub name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub app_name: Option<String>,
    pub path: String,
    pub scope: StartupScope,
    pub kind: StartupKind,
    pub control: StartupControl,
    pub enabled: bool,
    pub orphaned: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub program: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reason_key: Option<String>,
}

const PROTECTED_STARTUP_PATTERNS: &[&str] = &[
    "crowdstrike",
    "sentinelone",
    "malwarebytes",
    "objective-see",
    "lulu",
    "littlesnitch",
    "defender",
    "windowsdefender",
    "com.apple.",
];

pub fn classify_startup_control(
    scope: StartupScope,
    kind: StartupKind,
    label_or_name: &str,
    program: Option<&str>,
) -> (StartupControl, Option<&'static str>) {
    let label_lower = label_or_name.to_ascii_lowercase();
    let prog_lower = program.unwrap_or("").to_ascii_lowercase();
    if PROTECTED_STARTUP_PATTERNS
        .iter()
        .any(|pat| label_lower.contains(pat) || prog_lower.contains(pat))
    {
        return (StartupControl::ReadOnly, Some("startup.protectedSystem"));
    }

    if kind == StartupKind::LaunchDaemon || scope == StartupScope::System {
        return (StartupControl::ReadOnly, Some("startup.protectedSystem"));
    }

    match kind {
        StartupKind::LoginItem | StartupKind::ScheduledTask => {
            (StartupControl::SystemManaged, None)
        }
        StartupKind::LaunchAgent | StartupKind::RunKey | StartupKind::StartupFolder => {
            (StartupControl::Controllable, None)
        }
        StartupKind::LaunchDaemon => (StartupControl::ReadOnly, Some("startup.protectedSystem")),
    }
}

pub fn can_toggle_startup(entry: &StartupEntry) -> bool {
    entry.control == StartupControl::Controllable && !entry.orphaned
}

pub fn can_remove_orphan_startup(entry: &StartupEntry) -> bool {
    entry.control == StartupControl::Controllable && entry.orphaned
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn startup_enums_and_entry_roundtrip() {
        assert_eq!(
            serde_json::to_string(&StartupScope::User).unwrap(),
            "\"user\""
        );
        assert_eq!(
            serde_json::to_string(&StartupScope::System).unwrap(),
            "\"system\""
        );
        assert_eq!(
            serde_json::to_string(&StartupKind::LaunchAgent).unwrap(),
            "\"launchAgent\""
        );
        assert_eq!(
            serde_json::to_string(&StartupKind::ScheduledTask).unwrap(),
            "\"scheduledTask\""
        );
        assert_eq!(
            serde_json::to_string(&StartupControl::SystemManaged).unwrap(),
            "\"systemManaged\""
        );
        assert_eq!(
            serde_json::to_string(&StartupControl::ReadOnly).unwrap(),
            "\"readOnly\""
        );

        let entry = StartupEntry {
            id: "st-1".into(),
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
        };

        let val = serde_json::to_value(&entry).unwrap();
        assert_eq!(val["appName"], "Example");
        assert!(val.get("program").is_none());
        assert!(val.get("reasonKey").is_none());

        let decoded: StartupEntry = serde_json::from_value(val).unwrap();
        assert_eq!(decoded, entry);
    }

    #[test]
    fn classify_startup_control_rules() {
        assert_eq!(
            classify_startup_control(
                StartupScope::User,
                StartupKind::LaunchAgent,
                "com.crowdstrike.agent",
                None
            ),
            (StartupControl::ReadOnly, Some("startup.protectedSystem"))
        );
        assert_eq!(
            classify_startup_control(
                StartupScope::User,
                StartupKind::RunKey,
                "SecurityAgent",
                Some("C:\\Program Files\\Windows Defender\\MSASCuiL.exe")
            ),
            (StartupControl::ReadOnly, Some("startup.protectedSystem"))
        );
        assert_eq!(
            classify_startup_control(
                StartupScope::User,
                StartupKind::LaunchDaemon,
                "com.example.daemon",
                None
            ),
            (StartupControl::ReadOnly, Some("startup.protectedSystem"))
        );
        assert_eq!(
            classify_startup_control(
                StartupScope::System,
                StartupKind::RunKey,
                "ExampleUpdater",
                None
            ),
            (StartupControl::ReadOnly, Some("startup.protectedSystem"))
        );
        assert_eq!(
            classify_startup_control(
                StartupScope::User,
                StartupKind::LoginItem,
                "Slack",
                None
            ),
            (StartupControl::SystemManaged, None)
        );
        assert_eq!(
            classify_startup_control(
                StartupScope::User,
                StartupKind::ScheduledTask,
                "MyTask",
                None
            ),
            (StartupControl::SystemManaged, None)
        );
        assert_eq!(
            classify_startup_control(
                StartupScope::User,
                StartupKind::LaunchAgent,
                "com.example.agent",
                None
            ),
            (StartupControl::Controllable, None)
        );
        assert_eq!(
            classify_startup_control(
                StartupScope::User,
                StartupKind::RunKey,
                "ExampleApp",
                None
            ),
            (StartupControl::Controllable, None)
        );
        assert_eq!(
            classify_startup_control(
                StartupScope::User,
                StartupKind::StartupFolder,
                "Example.lnk",
                None
            ),
            (StartupControl::Controllable, None)
        );
    }

    #[test]
    fn toggle_and_remove_orphan_guards() {
        let base = StartupEntry {
            id: "s".into(),
            name: "s".into(),
            app_name: None,
            path: "/p".into(),
            scope: StartupScope::User,
            kind: StartupKind::LaunchAgent,
            control: StartupControl::Controllable,
            enabled: true,
            orphaned: false,
            program: None,
            reason_key: None,
        };
        assert!(can_toggle_startup(&base));
        assert!(!can_remove_orphan_startup(&base));

        let orphan = StartupEntry {
            orphaned: true,
            ..base.clone()
        };
        assert!(!can_toggle_startup(&orphan));
        assert!(can_remove_orphan_startup(&orphan));

        let sys_managed = StartupEntry {
            control: StartupControl::SystemManaged,
            orphaned: true,
            ..base.clone()
        };
        assert!(!can_toggle_startup(&sys_managed));
        assert!(!can_remove_orphan_startup(&sys_managed));

        let readonly = StartupEntry {
            control: StartupControl::ReadOnly,
            orphaned: false,
            ..base
        };
        assert!(!can_toggle_startup(&readonly));
        assert!(!can_remove_orphan_startup(&readonly));
    }
}
