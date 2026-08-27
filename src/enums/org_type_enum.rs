//! src/enums/org_type_enum.rs
//! Organization types for multi-tenant workspaces.

use std::fmt;

use serde::{Deserialize, Serialize};
use thiserror::Error;

/// The kind of organization a tenant represents.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum OrgType {
    /// Remo itself (dispatching operations).
    Operator,
    /// Insurance company (La Caja, Sancor).
    Insurer,
    /// Tow truck company (Grúas Chascomús).
    TowCompany,
}

impl OrgType {
    /// Canonical snake_case form, stable across persistence and serialization.
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            OrgType::Operator => "operator",
            OrgType::Insurer => "insurer",
            OrgType::TowCompany => "tow_company",
        }
    }

    /// Parses the canonical text form (inverse of [`as_str`](Self::as_str)).
    /// # Errors
    /// [`UnknownOrgType`] if the text matches no variant.
    pub fn parse(text: &str) -> Result<Self, UnknownOrgType> {
        match text {
            "operator" => Ok(OrgType::Operator),
            "insurer" => Ok(OrgType::Insurer),
            "tow_company" => Ok(OrgType::TowCompany),
            other => Err(UnknownOrgType(other.to_string())),
        }
    }
}

impl fmt::Display for OrgType {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.as_str())
    }
}

/// Lets SQLx decode the text column straight into an [`OrgType`].
impl TryFrom<String> for OrgType {
    type Error = UnknownOrgType;
    fn try_from(text: String) -> Result<Self, Self::Error> {
        OrgType::parse(&text)
    }
}

/// A stored/received org-type string matched no known variant.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
#[error("`{0}` is not a known org type")]
pub struct UnknownOrgType(pub String);

// ─── Tests ───────────────────────────────────────────────────────────────────

#[cfg(test)]
mod tests {
    use super::*;
    use rstest::rstest;

    /// Scenario:
    /// Each org type rendered to canonical text and parsed back
    /// Expectation:
    /// as_str matches the vocabulary and parse round-trips
    #[rstest]
    #[case(OrgType::Operator, "operator")]
    #[case(OrgType::Insurer, "insurer")]
    #[case(OrgType::TowCompany, "tow_company")]
    fn when_round_tripping_org_type_should_preserve_variant(
        #[case] org_type: OrgType,
        #[case] text: &str,
    ) {
        assert_eq!(text, org_type.as_str());
        assert_eq!(text, org_type.to_string());
        assert_eq!(Ok(org_type), OrgType::parse(text));
    }

    /// Scenario:
    /// Unknown text is parsed
    /// Expectation:
    /// Rejected with UnknownOrgType
    #[test]
    fn when_parsing_unknown_org_type_should_fail() {
        assert!(OrgType::parse("conglomerate").is_err());
    }

    #[rstest]
    #[case("operator", OrgType::Operator)]
    #[case("insurer", OrgType::Insurer)]
    #[case("tow_company", OrgType::TowCompany)]
    fn when_try_from_string_should_convert(#[case] text: &str, #[case] expected: OrgType) {
        assert_eq!(Ok(expected), OrgType::try_from(text.to_string()));
    }

    #[test]
    fn when_try_from_unknown_string_should_fail() {
        assert!(OrgType::try_from("conglomerate".to_string()).is_err());
    }
}

// End of File
