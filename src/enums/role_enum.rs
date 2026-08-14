//! src/enums/role_enum.rs
//! The four authorization roles (firm limit). See docs/ANALISIS.md 7.1.

use std::fmt;

use serde::{Deserialize, Serialize};
use thiserror::Error;

/// An authorization role a user can hold.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Role {
    /// Vehicle owner requesting assistance.
    Driver,
    /// Tow operator executing services.
    TowOperator,
    /// Shop staff receiving vehicles.
    ShopStaff,
    /// Dispatcher/admin of an organization.
    Dispatcher,
}

impl Role {
    /// Canonical snake_case form, stable across persistence and serialization.
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Role::Driver => "driver",
            Role::TowOperator => "tow_operator",
            Role::ShopStaff => "shop_staff",
            Role::Dispatcher => "dispatcher",
        }
    }

    /// Parses the canonical text form (inverse of [`as_str`](Self::as_str)).
    /// # Errors
    /// [`UnknownRole`] if the text matches no variant.
    pub fn parse(text: &str) -> Result<Self, UnknownRole> {
        match text {
            "driver" => Ok(Role::Driver),
            "tow_operator" => Ok(Role::TowOperator),
            "shop_staff" => Ok(Role::ShopStaff),
            "dispatcher" => Ok(Role::Dispatcher),
            other => Err(UnknownRole(other.to_string())),
        }
    }
}

impl fmt::Display for Role {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.as_str())
    }
}

/// Lets SQLx decode the text column straight into a [`Role`].
impl TryFrom<String> for Role {
    type Error = UnknownRole;
    fn try_from(text: String) -> Result<Self, Self::Error> {
        Role::parse(&text)
    }
}

/// A stored/received role string matched no known variant.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
#[error("`{0}` is not a known role")]
pub struct UnknownRole(pub String);

// ─── Tests ───────────────────────────────────────────────────────────────────

/// Unit test cases
#[cfg(test)]
mod tests {
    use super::*;
    use rstest::rstest;

    /// Scenario:
    /// Each role rendered to canonical text and parsed back
    /// Expectation:
    /// as_str matches the vocabulary and parse round-trips
    #[rstest]
    #[case(Role::Driver, "driver")]
    #[case(Role::TowOperator, "tow_operator")]
    #[case(Role::ShopStaff, "shop_staff")]
    #[case(Role::Dispatcher, "dispatcher")]
    fn when_round_tripping_role_should_preserve_variant(#[case] role: Role, #[case] text: &str) {
        assert_eq!(text, role.as_str());
        assert_eq!(Ok(role), Role::parse(text));
    }

    /// Scenario:
    /// Unknown text is parsed
    /// Expectation:
    /// Rejected with UnknownRole
    #[test]
    fn when_parsing_unknown_role_should_fail() {
        assert!(Role::parse("boss").is_err());
    }

    #[rstest]
    #[case(Role::Driver, "driver")]
    #[case(Role::TowOperator, "tow_operator")]
    #[case(Role::ShopStaff, "shop_staff")]
    #[case(Role::Dispatcher, "dispatcher")]
    fn when_displaying_should_match_canonical(#[case] role: Role, #[case] text: &str) {
        assert_eq!(text, format!("{role}"));
    }

    #[rstest]
    #[case("driver", Role::Driver)]
    #[case("tow_operator", Role::TowOperator)]
    #[case("shop_staff", Role::ShopStaff)]
    #[case("dispatcher", Role::Dispatcher)]
    fn when_try_from_string_should_convert(#[case] text: &str, #[case] expected: Role) {
        assert_eq!(Ok(expected), Role::try_from(text.to_string()));
    }

    #[test]
    fn when_try_from_unknown_string_should_fail() {
        assert!(Role::try_from("boss".to_string()).is_err());
    }
}

// End of File
