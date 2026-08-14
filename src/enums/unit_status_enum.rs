//! src/enums/unit_status_enum.rs
//! Availability of a tow unit for dispatch matching. See docs/ANALISIS.md 5.1.

use std::fmt;

use thiserror::Error;

/// Whether a tow unit can take a new job.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum UnitStatus {
    /// Free to be matched to a new dispatch.
    Available,
    /// Currently working a dispatch.
    InService,
    /// Off shift; not matchable.
    OffShift,
}

impl UnitStatus {
    /// Canonical snake_case form, stable across persistence and serialization.
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            UnitStatus::Available => "available",
            UnitStatus::InService => "in_service",
            UnitStatus::OffShift => "off_shift",
        }
    }

    /// Parses the canonical text form (inverse of [`as_str`](Self::as_str)).
    /// # Errors
    /// [`UnknownUnitStatus`] if the text matches no variant.
    pub fn parse(text: &str) -> Result<Self, UnknownUnitStatus> {
        match text {
            "available" => Ok(UnitStatus::Available),
            "in_service" => Ok(UnitStatus::InService),
            "off_shift" => Ok(UnitStatus::OffShift),
            other => Err(UnknownUnitStatus(other.to_string())),
        }
    }
}

impl fmt::Display for UnitStatus {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.as_str())
    }
}

/// Lets SQLx decode the text column straight into a [`UnitStatus`].
impl TryFrom<String> for UnitStatus {
    type Error = UnknownUnitStatus;
    fn try_from(text: String) -> Result<Self, Self::Error> {
        UnitStatus::parse(&text)
    }
}

/// A stored/received unit-status string matched no known variant.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
#[error("`{0}` is not a known unit status")]
pub struct UnknownUnitStatus(pub String);

// ─── Tests ───────────────────────────────────────────────────────────────────

/// Unit test cases
#[cfg(test)]
mod tests {
    use super::*;
    use rstest::rstest;

    /// Scenario:
    /// Each variant rendered to canonical text and parsed back
    /// Expectation:
    /// as_str matches the vocabulary and parse round-trips
    #[rstest]
    #[case(UnitStatus::Available, "available")]
    #[case(UnitStatus::InService, "in_service")]
    #[case(UnitStatus::OffShift, "off_shift")]
    fn when_round_tripping_status_should_preserve_variant(
        #[case] status: UnitStatus,
        #[case] text: &str,
    ) {
        assert_eq!(text, status.as_str());
        assert_eq!(Ok(status), UnitStatus::parse(text));
    }

    /// Scenario:
    /// Unknown text is parsed
    /// Expectation:
    /// Rejected with UnknownUnitStatus
    #[test]
    fn when_parsing_unknown_status_should_fail() {
        assert!(UnitStatus::parse("napping").is_err());
    }

    #[rstest]
    #[case(UnitStatus::Available, "available")]
    #[case(UnitStatus::InService, "in_service")]
    #[case(UnitStatus::OffShift, "off_shift")]
    fn when_displaying_should_match_canonical(#[case] status: UnitStatus, #[case] text: &str) {
        assert_eq!(text, format!("{status}"));
    }

    #[rstest]
    #[case("available", UnitStatus::Available)]
    #[case("in_service", UnitStatus::InService)]
    #[case("off_shift", UnitStatus::OffShift)]
    fn when_try_from_string_should_convert(#[case] text: &str, #[case] expected: UnitStatus) {
        assert_eq!(Ok(expected), UnitStatus::try_from(text.to_string()));
    }

    #[test]
    fn when_try_from_unknown_string_should_fail() {
        assert!(UnitStatus::try_from("napping".to_string()).is_err());
    }
}

// End of File
