//! src/enums/transmission_enum.rs
//! Transmission: an automatic gearbox lacks lubrication with the engine off. See docs/DOMINIO.md 2.3.

use std::fmt;

use thiserror::Error;

/// Gearbox type of a vehicle.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Transmission {
    /// Manual gearbox.
    Manual,
    /// Automatic gearbox.
    Automatic,
}

impl Transmission {
    /// Canonical snake_case form, stable across persistence and serialization.
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Transmission::Manual => "manual",
            Transmission::Automatic => "automatic",
        }
    }

    /// Parses the canonical text form (inverse of [`as_str`](Self::as_str)).
    /// # Errors
    /// [`UnknownTransmission`] if the text matches no variant.
    pub fn parse(text: &str) -> Result<Self, UnknownTransmission> {
        match text {
            "manual" => Ok(Transmission::Manual),
            "automatic" => Ok(Transmission::Automatic),
            other => Err(UnknownTransmission(other.to_string())),
        }
    }
}

impl fmt::Display for Transmission {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.as_str())
    }
}

/// Lets SQLx decode the text column straight into a [`Transmission`].
impl TryFrom<String> for Transmission {
    type Error = UnknownTransmission;
    fn try_from(text: String) -> Result<Self, Self::Error> {
        Transmission::parse(&text)
    }
}

/// A stored/received transmission string matched no known variant.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
#[error("`{0}` is not a known transmission")]
pub struct UnknownTransmission(pub String);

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
    #[case(Transmission::Manual, "manual")]
    #[case(Transmission::Automatic, "automatic")]
    fn when_round_tripping_transmission_should_preserve_variant(
        #[case] transmission: Transmission,
        #[case] text: &str,
    ) {
        assert_eq!(text, transmission.as_str());
        assert_eq!(Ok(transmission), Transmission::parse(text));
    }

    /// Scenario:
    /// Unknown text is parsed
    /// Expectation:
    /// Rejected with UnknownTransmission
    #[test]
    fn when_parsing_unknown_transmission_should_fail() {
        assert!(Transmission::parse("cvt_maybe").is_err());
    }

    #[rstest]
    #[case(Transmission::Manual, "manual")]
    #[case(Transmission::Automatic, "automatic")]
    fn when_displaying_should_match_canonical(#[case] t: Transmission, #[case] text: &str) {
        assert_eq!(text, format!("{t}"));
    }

    #[rstest]
    #[case("manual", Transmission::Manual)]
    #[case("automatic", Transmission::Automatic)]
    fn when_try_from_string_should_convert(#[case] text: &str, #[case] expected: Transmission) {
        assert_eq!(Ok(expected), Transmission::try_from(text.to_string()));
    }

    #[test]
    fn when_try_from_unknown_string_should_fail() {
        assert!(Transmission::try_from("cvt".to_string()).is_err());
    }
}

// End of File
