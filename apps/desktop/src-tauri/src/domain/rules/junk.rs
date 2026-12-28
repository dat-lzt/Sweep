use crate::domain::types::RiskLevel;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct JunkRule {
    pub category: &'static str,
    pub description_key: &'static str,
    pub risk: RiskLevel,
}

pub const SENSITIVE_BROWSER_NAMES: &[&str] = &[
    "bookmarks",
    "bookmarks.bak",
    "bookmarks.plist",
    "cookies",
    "cookies-journal",
    "cookies.sqlite",
    "cookies.binarycookies",
    "login data",
    "login data-journal",
    "login data for account",
    "logins.json",
    "key4.db",
    "key3.db",
    "history",
    "history-journal",
    "history.db",
    "places.sqlite",
    "web data",
    "web data-journal",
    "local storage",
    "indexeddb",
    "sessions",
    "current session",
    "last session",
    "current tabs",
    "last tabs",
];

pub fn is_sensitive_browser_relpath(path: &str) -> bool {
    let lower = path.to_ascii_lowercase().replace('\\', "/");
    for seg in lower.split('/') {
        if seg.is_empty() {
            continue;
        }
        if SENSITIVE_BROWSER_NAMES.contains(&seg) {
            return true;
        }
    }
    false
}

/// Safe browser cache directory leaf names allowed under browser profile roots.
pub const BROWSER_CACHE_DIRS: &[&str] = &[
    "Cache",
    "Cache2",
    "Code Cache",
    "GPUCache",
    "GrShaderCache",
    "ShaderCache",
    "cache2/entries",
];

/// Caution browser cache directory leaf names that may require re-caching offline data.
pub const BROWSER_CAUTION_CACHE_DIRS: &[&str] = &["Service Worker/CacheStorage"];

pub fn rule_for_category(category: &str) -> JunkRule {
    match category {
        "system_cache" => JunkRule {
            category: "system_cache",
            description_key: "desc.systemCache",
            risk: RiskLevel::Safe,
        },
        "app_cache" => JunkRule {
            category: "app_cache",
            description_key: "desc.appCache",
            risk: RiskLevel::Safe,
        },
        "browser_cache" => JunkRule {
            category: "browser_cache",
            description_key: "desc.browserCache",
            risk: RiskLevel::Safe,
        },
        "browser_service_worker" => JunkRule {
            category: "browser_service_worker",
            description_key: "desc.browserServiceWorker",
            risk: RiskLevel::Caution,
        },
        "app_updater_cache" => JunkRule {
            category: "app_updater_cache",
            description_key: "desc.appUpdaterCache",
            risk: RiskLevel::Caution,
        },
        "logs" => JunkRule {
            category: "logs",
            description_key: "desc.logs",
            risk: RiskLevel::Safe,
        },
        "crash_reports" => JunkRule {
            category: "crash_reports",
            description_key: "desc.crashReports",
            risk: RiskLevel::Safe,
        },
        "temp" => JunkRule {
            category: "temp",
            description_key: "desc.temp",
            risk: RiskLevel::Safe,
        },
        _ => JunkRule {
            category: "custom_junk",
            description_key: "desc.customJunk",
            risk: RiskLevel::Caution,
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detects_sensitive_browser_segments_case_insensitively() {
        assert!(is_sensitive_browser_relpath("/a/Chrome/Default/Bookmarks"));
        assert!(is_sensitive_browser_relpath("C:\\Edge\\User Data\\Default\\Login Data"));
        assert!(is_sensitive_browser_relpath("/a/Firefox/xyz/key4.db"));
        assert!(is_sensitive_browser_relpath("/a/Firefox/xyz/logins.json"));
        assert!(!is_sensitive_browser_relpath("/a/Chrome/Default/Cache/Cache_Data"));
        assert!(!is_sensitive_browser_relpath("/a/Chrome/Default/Code Cache/js"));
    }

    #[test]
    fn custom_junk_defaults_to_caution() {
        assert_eq!(rule_for_category("browser_cache").risk, RiskLevel::Safe);
        assert_eq!(rule_for_category("custom_junk").risk, RiskLevel::Caution);
    }

    #[test]
    fn service_worker_cache_moved_to_caution_rules() {
        assert!(!BROWSER_CACHE_DIRS.contains(&"Service Worker/CacheStorage"));
        assert!(BROWSER_CAUTION_CACHE_DIRS.contains(&"Service Worker/CacheStorage"));
        assert_eq!(
            rule_for_category("browser_service_worker").risk,
            RiskLevel::Caution
        );
        assert_eq!(
            rule_for_category("browser_service_worker").description_key,
            "desc.browserServiceWorker"
        );
        assert_eq!(
            rule_for_category("app_updater_cache").risk,
            RiskLevel::Caution
        );
        assert_eq!(
            rule_for_category("app_updater_cache").description_key,
            "desc.appUpdaterCache"
        );
    }
}
