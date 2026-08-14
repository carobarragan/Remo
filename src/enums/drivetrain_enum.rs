//! src/enums/drivetrain_enum.rs
//! Drivetrain: AWD/4x4 cannot leave an axle rolling, so it needs a flatbed. See docs/DOMINIO.md 2.3.

use std::fmt;

use thiserror::Error;

/// Drive configuration of a vehicle.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Drivetrain {
    /// Front-wheel drive.
    Fwd,
    /// Rear-wheel drive.
    Rwd,
    /// All-wheel drive / 4x4.
    Awd,
}

impl Drivetrain {
    /// Canonical snake_case form, stable across persistence and serialization.
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Drivetrain::Fwd => "fwd",
            Drivetrain::Rwd => "rwd",
            Drivetrain::Awd => "awd",
        }
    }

    /// Parses the canonical text form (inverse of [`as_str`](Self::as_str)).
    /// # Errors
    /// [`UnknownDrivetrain`] if the text matches no variant.
    pub fn parse(text: &str) -> Result<Self, UnknownDrivetrain> {
        match text {
            "fwd" => Ok(Drivetrain::Fwd),
            "rwd" => Ok(Drivetrain::Rwd),
            "awd" => Ok(Drivetrain::Awd),
            other => Err(UnknownDrivetrain(other.to_string())),
        }
    }
}

impl fmt::Display for Drivetrain {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.as_str())
    }
}

/// Lets SQLx decode the text column straight into a [`Drivetrain`].
impl TryFrom<String> for Drivetrain {
    type Error = UnknownDrivetrain;
    fn try_from(text: String) -> Result<Self, Self::Error> {
        Drivetrain::parse(&text)
    }
}

/// A stored/received drivetrain string matched no known variant.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
#[error("`{0}` is not a known drivetrain")]
pub struct UnknownDrivetrain(pub String);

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
    #[case(Drivetrain::Fwd, "fwd")]
    #[case(Drivetrain::Rwd, "rwd")]
    #[case(Drivetrain::Awd, "awd")]
    fn when_round_tripping_drivetrain_should_preserve_variant(
        #[case] drivetrain: Drivetrain,
        #[case] text: &str,
    ) {
        assert_eq!(text, drivetrain.as_str());
        assert_eq!(Ok(drivetrain), Drivetrain::parse(text));
    }

    /// Scenario:
    /// Unknown text is parsed
    /// Expectation:
    /// Rejected with UnknownDrivetrain
    #[test]
    fn when_parsing_unknown_drivetrain_should_fail() {
        assert!(Drivetrain::parse("6wd").is_err());
    }

    /// Scenario:
    /// Display is used to format the variant
    /// Expectation:
    /// Matches the canonical text
    #[rstest]
    #[case(Drivetrain::Fwd, "fwd")]
    #[case(Drivetrain::Rwd, "rwd")]
    #[case(Drivetrain::Awd, "awd")]
    fn when_displaying_should_match_canonical(#[case] drivetrain: Drivetrain, #[case] text: &str) {
        assert_eq!(text, format!("{drivetrain}"));
    }

    /// Scenario:
    /// TryFrom<String> is used to convert
    /// Expectation:
    /// Round-trips and rejects unknown
    #[rstest]
    #[case("fwd", Drivetrain::Fwd)]
    #[case("rwd", Drivetrain::Rwd)]
    #[case("awd", Drivetrain::Awd)]
    fn when_try_from_string_should_convert(#[case] text: &str, #[case] expected: Drivetrain) {
        assert_eq!(Ok(expected), Drivetrain::try_from(text.to_string()));
    }

    /// Scenario:
    /// TryFrom<String> with unknown input
    /// Expectation:
    /// Returns error
    #[test]
    fn when_try_from_unknown_string_should_fail() {
        assert!(Drivetrain::try_from("6wd".to_string()).is_err());
    }
}

// End of File
