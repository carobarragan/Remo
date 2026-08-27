//! src/enums/org_role_enum.rs
//! Roles within an organization for RBAC.

use std::fmt;

use serde::{Deserialize, Serialize};
use thiserror::Error;

/// What a user can do within a specific organization.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum OrgRole {
    /// Full access: manage members, approve payments, dispatch.
    Admin,
    /// Can dispatch tow services.
    Dispatch,
    /// View-only access.
    ReadOnly,
    /// Can approve/review payments and conciliation.
    Billing,
}

impl OrgRole {
    /// Canonical snake_case form, stable across persistence and serialization.
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            OrgRole::Admin => "admin",
            OrgRole::Dispatch => "dispatch",
            OrgRole::ReadOnly => "read_only",
            OrgRole::Billing => "billing",
        }
    }

    /// Parses the canonical text form (inverse of [`as_str`](Self::as_str)).
    /// # Errors
    /// [`UnknownOrgRole`] if the text matches no variant.
    pub fn parse(text: &str) -> Result<Self, UnknownOrgRole> {
        match text {
            "admin" => Ok(OrgRole::Admin),
            "dispatch" => Ok(OrgRole::Dispatch),
            "read_only" => Ok(OrgRole::ReadOnly),
            "billing" => Ok(OrgRole::Billing),
            other => Err(UnknownOrgRole(other.to_string())),
        }
    }
}

impl fmt::Display for OrgRole {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.as_str())
    }
}

/// Lets SQLx decode the text column straight into an [`OrgRole`].
impl TryFrom<String> for OrgRole {
    type Error = UnknownOrgRole;
    fn try_from(text: String) -> Result<Self, Self::Error> {
        OrgRole::parse(&text)
    }
}

/// A stored/received org-role string matched no known variant.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
#[error("`{0}` is not a known org role")]
pub struct UnknownOrgRole(pub String);

// ─── Tests ───────────────────────────────────────────────────────────────────

#[cfg(test)]
mod tests {
    use super::*;
    use rstest::rstest;

    /// Scenario:
    /// Each org role rendered to canonical text and parsed back
    /// Expectation:
    /// as_str matches the vocabulary and parse round-trips
    #[rstest]
    #[case(OrgRole::Admin, "admin")]
    #[case(OrgRole::Dispatch, "dispatch")]
    #[case(OrgRole::ReadOnly, "read_only")]
    #[case(OrgRole::Billing, "billing")]
    fn when_round_tripping_org_role_should_preserve_variant(
        #[case] org_role: OrgRole,
        #[case] text: &str,
    ) {
        assert_eq!(text, org_role.as_str());
        assert_eq!(text, org_role.to_string());
        assert_eq!(Ok(org_role), OrgRole::parse(text));
    }

    /// Scenario:
    /// Unknown text is parsed
    /// Expectation:
    /// Rejected with UnknownOrgRole
    #[test]
    fn when_parsing_unknown_org_role_should_fail() {
        assert!(OrgRole::parse("superadmin").is_err());
    }

    #[rstest]
    #[case("admin", OrgRole::Admin)]
    #[case("dispatch", OrgRole::Dispatch)]
    #[case("read_only", OrgRole::ReadOnly)]
    #[case("billing", OrgRole::Billing)]
    fn when_try_from_string_should_convert(#[case] text: &str, #[case] expected: OrgRole) {
        assert_eq!(Ok(expected), OrgRole::try_from(text.to_string()));
    }

    #[test]
    fn when_try_from_unknown_string_should_fail() {
        assert!(OrgRole::try_from("superadmin".to_string()).is_err());
    }
}

// End of File
