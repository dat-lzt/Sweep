use serde::{Deserialize, Serialize};

use crate::domain::types::ModuleId;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum ErrorCode {
    InvalidPath,
    ProtectedPath,
    WhitelistedPath,
    SymlinkBlocked,
    NotFound,
    PermissionDenied,
    InUse,
    TrashFailed,
    IoError,
    Cancelled,
    DuplicateKeepRequired,
    SettingsInvalid,
    ExportFailed,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SweepError {
    pub code: ErrorCode,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub module: Option<ModuleId>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub detail: Option<String>,
    pub retryable: bool,
}

impl SweepError {
    pub fn new(
        code: ErrorCode,
        module: Option<ModuleId>,
        detail: impl Into<Option<String>>,
        retryable: bool,
    ) -> Self {
        Self {
            code,
            module,
            detail: detail.into(),
            retryable,
        }
    }

    pub fn invalid_path(module: Option<ModuleId>, detail: impl Into<String>) -> Self {
        Self::new(ErrorCode::InvalidPath, module, Some(detail.into()), false)
    }

    pub fn protected(module: Option<ModuleId>, path: &str) -> Self {
        Self::new(
            ErrorCode::ProtectedPath,
            module,
            Some(path.to_string()),
            false,
        )
    }

    pub fn whitelisted(module: Option<ModuleId>, path: &str) -> Self {
        Self::new(
            ErrorCode::WhitelistedPath,
            module,
            Some(path.to_string()),
            false,
        )
    }

    pub fn symlink_blocked(module: Option<ModuleId>, path: &str) -> Self {
        Self::new(
            ErrorCode::SymlinkBlocked,
            module,
            Some(path.to_string()),
            false,
        )
    }

    pub fn io(module: Option<ModuleId>, detail: impl Into<String>) -> Self {
        Self::new(ErrorCode::IoError, module, Some(detail.into()), true)
    }

    pub fn permission(module: Option<ModuleId>, detail: impl Into<String>) -> Self {
        Self::new(
            ErrorCode::PermissionDenied,
            module,
            Some(detail.into()),
            false,
        )
    }

    pub fn in_use(module: Option<ModuleId>, path: &str) -> Self {
        Self::new(ErrorCode::InUse, module, Some(path.to_string()), true)
    }

    pub fn duplicate_keep_required(group_id: &str) -> Self {
        Self::new(
            ErrorCode::DuplicateKeepRequired,
            Some(ModuleId::Duplicates),
            Some(group_id.to_string()),
            false,
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn serializes_error_in_camel_and_screaming_snake() {
        let err = SweepError::new(
            ErrorCode::DuplicateKeepRequired,
            Some(ModuleId::Duplicates),
            Some("grp-1".to_string()),
            false,
        );
        let json = serde_json::to_value(&err).unwrap();
        assert_eq!(json["code"], "DUPLICATE_KEEP_REQUIRED");
        assert_eq!(json["module"], "duplicates");
        assert_eq!(json["detail"], "grp-1");
        assert_eq!(json["retryable"], false);
    }

    #[test]
    fn omits_none_optional_fields() {
        let err = SweepError::new(ErrorCode::Cancelled, None, None, true);
        let val = serde_json::to_value(&err).unwrap();
        let obj = val.as_object().unwrap();
        assert!(!obj.contains_key("module"));
        assert!(!obj.contains_key("detail"));
        assert_eq!(obj["code"], "CANCELLED");
    }
}
