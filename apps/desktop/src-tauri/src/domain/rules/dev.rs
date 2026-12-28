use crate::domain::types::RiskLevel;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DevArtifactRule {
    pub dir_name: &'static str,
    pub category: &'static str,
    pub description_key: &'static str,
    pub risk: RiskLevel,
    pub requires_marker: bool,
}

pub const DEV_ARTIFACT_RULES: &[DevArtifactRule] = &[
    DevArtifactRule {
        dir_name: "node_modules",
        category: "dev_artifact",
        description_key: "desc.devNodeModules",
        risk: RiskLevel::Caution,
        requires_marker: true,
    },
    DevArtifactRule {
        dir_name: "target",
        category: "dev_artifact",
        description_key: "desc.devRustTarget",
        risk: RiskLevel::Caution,
        requires_marker: true,
    },
    DevArtifactRule {
        dir_name: ".gradle",
        category: "dev_artifact",
        description_key: "desc.devGradle",
        risk: RiskLevel::Caution,
        requires_marker: false,
    },
    DevArtifactRule {
        dir_name: "build",
        category: "dev_artifact",
        description_key: "desc.devBuild",
        risk: RiskLevel::Caution,
        requires_marker: true,
    },
    DevArtifactRule {
        dir_name: "DerivedData",
        category: "dev_artifact",
        description_key: "desc.devDerivedData",
        risk: RiskLevel::Caution,
        requires_marker: false,
    },
];

pub fn project_markers_for(dir_name: &str) -> &'static [&'static str] {
    match dir_name {
        "node_modules" => &["package.json"],
        "target" => &["Cargo.toml", "pom.xml"],
        "build" => &[
            "build.gradle",
            "build.gradle.kts",
            "settings.gradle",
            "settings.gradle.kts",
            "CMakeLists.txt",
        ],
        _ => &[],
    }
}

pub fn dev_cache_desc_key(label: &str) -> &'static str {
    match label {
        "uv cache" => "desc.devUvCache",
        "mise cache" | "mise xdg cache" => "desc.devMiseCache",
        "SwiftPM cache" => "desc.devSwiftPm",
        "Gradle caches" => "desc.devGradleCache",
        "CoreSimulator caches" => "desc.devSimulatorCache",
        _ => "desc.devCache",
    }
}

pub fn match_dev_artifact(dir_name: &str, sibling_files: &[&str]) -> Option<DevArtifactRule> {
    let rule = DEV_ARTIFACT_RULES.iter().copied().find(|r| r.dir_name == dir_name)?;
    if !rule.requires_marker {
        return Some(rule);
    }
    let markers = project_markers_for(dir_name);
    if sibling_files.iter().any(|name| markers.contains(name)) {
        Some(rule)
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn build_requires_project_marker() {
        assert!(match_dev_artifact("build", &["README.md"]).is_none());
        assert!(match_dev_artifact("build", &["build.gradle.kts"]).is_some());
        assert!(match_dev_artifact("build", &["CMakeLists.txt"]).is_some());
    }

    #[test]
    fn node_modules_and_target_check_markers() {
        assert!(match_dev_artifact("node_modules", &["package.json"]).is_some());
        assert!(match_dev_artifact("node_modules", &[]).is_none());
        assert!(match_dev_artifact("target", &["Cargo.toml"]).is_some());
        assert!(match_dev_artifact("target", &["notes.txt"]).is_none());
    }

    #[test]
    fn derived_data_needs_no_marker() {
        assert!(match_dev_artifact("DerivedData", &[]).is_some());
    }

    #[test]
    fn dev_cache_desc_key_maps_known_labels_and_fallback() {
        assert_eq!(dev_cache_desc_key("uv cache"), "desc.devUvCache");
        assert_eq!(dev_cache_desc_key("mise cache"), "desc.devMiseCache");
        assert_eq!(dev_cache_desc_key("mise xdg cache"), "desc.devMiseCache");
        assert_eq!(dev_cache_desc_key("SwiftPM cache"), "desc.devSwiftPm");
        assert_eq!(dev_cache_desc_key("Gradle caches"), "desc.devGradleCache");
        assert_eq!(
            dev_cache_desc_key("CoreSimulator caches"),
            "desc.devSimulatorCache"
        );
        assert_eq!(dev_cache_desc_key("npm cache"), "desc.devCache");
    }
}
