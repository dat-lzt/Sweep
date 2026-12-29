use crate::domain::types::{OsKind, RiskLevel};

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

/// Known developer toolchain or package-manager cache directory names that can appear
/// inside OS user cache roots (`~/Library/Caches`, etc.) and should not be treated as Safe junk.
pub const TOOLCHAIN_CACHE_DIR_NAMES: &[&str] = &[
    "puccinialin",
    "org.swift.swiftpm",
    "homebrew",
    "pip",
    "yarn",
    "mise",
    "uv",
    "node-gyp",
    "pnpm",
];

pub fn should_descend_app_cache_parent(os_kind: OsKind, dir_name: &str) -> bool {
    os_kind == OsKind::MacOs && dir_name.eq_ignore_ascii_case("google")
}

pub fn is_transient_staging_cache_name(dir_name: &str) -> bool {
    dir_name
        .trim()
        .to_ascii_lowercase()
        .starts_with("com.apple.swiftui.drag-")
}

pub fn is_updater_cache_dir_or_children(dir_name: &str, children: &[(&str, bool)]) -> bool {
    let lower_dir = dir_name.trim().to_ascii_lowercase();
    if lower_dir.ends_with(".shipit") {
        return true;
    }
    children.iter().any(|(name, is_dir)| {
        let lower = name.trim().to_ascii_lowercase();
        if *is_dir {
            lower == "pending" || lower.ends_with(".shipit")
        } else {
            matches!(
                lower.as_str(),
                "update.zip" | "update-info.json" | "latest-mac.yml" | "latest.yml"
            )
        }
    })
}

pub fn is_toolchain_cache_dir_or_children(dir_name: &str, children: &[(&str, bool)]) -> bool {
    let lower_dir = dir_name.trim().to_ascii_lowercase();
    if TOOLCHAIN_CACHE_DIR_NAMES.contains(&lower_dir.as_str()) {
        return true;
    }
    let rust_markers = children
        .iter()
        .filter(|(name, is_dir)| {
            *is_dir
                && matches!(
                    name.trim().to_ascii_lowercase().as_str(),
                    "cargo" | "rustup" | "rustup-init"
                )
        })
        .count();
    rust_markers >= 2
}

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
        "app_staging_cache" => JunkRule {
            category: "app_staging_cache",
            description_key: "desc.appStagingCache",
            risk: RiskLevel::Caution,
        },
        "toolchain_cache" => JunkRule {
            category: "toolchain_cache",
            description_key: "desc.toolchainCache",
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

    #[test]
    fn classifies_staging_updater_and_toolchain_caches_as_caution() {
        assert!(is_transient_staging_cache_name(
            "com.apple.SwiftUI.Drag-FA5D3E8D-49CA-4B71-B260-A1E2E471AFD6"
        ));
        assert!(!is_transient_staging_cache_name("com.example.App"));

        assert!(is_updater_cache_dir_or_children(
            "com.google.antigravity",
            &[("pending", true), ("Cache.db", false)]
        ));
        assert!(is_updater_cache_dir_or_children(
            "com.google.antigravity",
            &[("update.zip", false)]
        ));
        assert!(!is_updater_cache_dir_or_children(
            "com.example.App",
            &[("pending", false), ("Cache.db", false)]
        ));

        assert!(is_toolchain_cache_dir_or_children("puccinialin", &[]));
        assert!(is_toolchain_cache_dir_or_children("org.swift.swiftpm", &[]));
        assert!(is_toolchain_cache_dir_or_children(
            "custom-rust-bootstrap",
            &[("cargo", true), ("rustup", true), ("rustup-init", true)]
        ));
        assert!(!is_toolchain_cache_dir_or_children(
            "com.example.App",
            &[("cargo", true)]
        ));

        assert!(should_descend_app_cache_parent(OsKind::MacOs, "Google"));
        assert!(!should_descend_app_cache_parent(OsKind::Windows, "Google"));
        assert_eq!(
            rule_for_category("app_staging_cache").risk,
            RiskLevel::Caution
        );
        assert_eq!(
            rule_for_category("toolchain_cache").risk,
            RiskLevel::Caution
        );
    }
}
