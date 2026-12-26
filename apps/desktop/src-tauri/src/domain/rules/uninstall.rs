use crate::domain::types::MatchConfidence;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InstalledApp {
    pub name: String,
    pub bundle_id: Option<String>,
    pub install_path: String,
    pub version: Option<String>,
}

const GENERIC_TOKENS: &[&str] = &[
    "app",
    "com",
    "org",
    "net",
    "io",
    "mac",
    "macos",
    "win",
    "windows",
    "desktop",
    "client",
    "helper",
    "updater",
    "service",
    "inc",
    "llc",
    "ltd",
    "the",
    "data",
    "cache",
    "system",
    "apple",
    "microsoft",
    "google",
];

fn normalize_token(s: &str) -> String {
    s.trim()
        .to_ascii_lowercase()
        .chars()
        .filter(|c| c.is_ascii_alphanumeric())
        .collect()
}

pub fn match_residual_confidence(
    app: &InstalledApp,
    candidate_name: &str,
) -> Option<MatchConfidence> {
    let cand_lower = candidate_name.trim().to_ascii_lowercase();
    if cand_lower.len() < 3 {
        return None;
    }

    // Exact bundle ID match (case-insensitive)
    if let Some(ref bid) = app.bundle_id {
        let bid_lower = bid.trim().to_ascii_lowercase();
        if !bid_lower.is_empty()
            && (cand_lower == bid_lower
                || cand_lower.starts_with(&format!("{bid_lower}."))
                || cand_lower.starts_with(&format!("{bid_lower}-")))
        {
            return Some(MatchConfidence::Exact);
        }
    }

    // Fuzzy app display name match (avoids short generic names)
    let app_norm = normalize_token(&app.name);
    let cand_norm = normalize_token(&cand_lower);
    if app_norm.len() >= 4
        && !GENERIC_TOKENS.contains(&app_norm.as_str())
        && (cand_norm == app_norm || cand_norm.contains(&app_norm))
    {
        return Some(MatchConfidence::Fuzzy);
    }

    None
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_app() -> InstalledApp {
        InstalledApp {
            name: "Notion".into(),
            bundle_id: Some("notion.id".into()),
            install_path: "/Applications/Notion.app".into(),
            version: Some("3.0".into()),
        }
    }

    #[test]
    fn bundle_id_yields_exact_match() {
        let app = sample_app();
        assert_eq!(
            match_residual_confidence(&app, "notion.id"),
            Some(MatchConfidence::Exact)
        );
        assert_eq!(
            match_residual_confidence(&app, "notion.id.savedState"),
            Some(MatchConfidence::Exact)
        );
    }

    #[test]
    fn name_yields_fuzzy_and_rejects_short_generic() {
        let app = sample_app();
        assert_eq!(
            match_residual_confidence(&app, "Notion Desktop"),
            Some(MatchConfidence::Fuzzy)
        );
        assert_eq!(match_residual_confidence(&app, "Slack"), None);

        let generic = InstalledApp {
            name: "App".into(),
            bundle_id: None,
            install_path: "/Applications/App.app".into(),
            version: None,
        };
        assert_eq!(match_residual_confidence(&generic, "Apple"), None);
    }
}
