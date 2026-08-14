//! src/enums/offer_outcome_enum.rs
//! Outcome of an offer sent to a tow operator.

use std::fmt;
use thiserror::Error;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
/// Possible outcomes of an offer sent to a tow operator.
pub enum OfferOutcome {
    /// Awaiting operator response.
    Pending,
    /// Operator accepted the offer.
    Accepted,
    /// Operator rejected the offer.
    Rejected,
    /// Offer expired before the operator responded.
    Expired,
}

impl OfferOutcome {
    /// Returns the canonical text representation.
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            OfferOutcome::Pending => "pending",
            OfferOutcome::Accepted => "accepted",
            OfferOutcome::Rejected => "rejected",
            OfferOutcome::Expired => "expired",
        }
    }

    /// Parses canonical text into an outcome variant.
    /// # Errors
    /// [`UnknownOutcome`] if the text does not match any known outcome.
    pub fn parse(text: &str) -> Result<Self, UnknownOutcome> {
        match text {
            "pending" => Ok(OfferOutcome::Pending),
            "accepted" => Ok(OfferOutcome::Accepted),
            "rejected" => Ok(OfferOutcome::Rejected),
            "expired" => Ok(OfferOutcome::Expired),
            other => Err(UnknownOutcome(other.to_string())),
        }
    }
}

impl fmt::Display for OfferOutcome {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.as_str())
    }
}

impl TryFrom<String> for OfferOutcome {
    type Error = UnknownOutcome;
    fn try_from(text: String) -> Result<Self, Self::Error> {
        OfferOutcome::parse(&text)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Error)]
#[error("`{0}` is not a known offer outcome")]
/// Error returned when parsing an unknown offer outcome string.
pub struct UnknownOutcome(pub String);

#[cfg(test)]
mod tests {
    use super::*;
    use rstest::rstest;

    /// Scenario:
    /// Each outcome rendered to canonical text and parsed back
    /// Expectation:
    /// as_str matches the vocabulary and parse round-trips
    #[rstest]
    #[case(OfferOutcome::Pending, "pending")]
    #[case(OfferOutcome::Accepted, "accepted")]
    #[case(OfferOutcome::Rejected, "rejected")]
    #[case(OfferOutcome::Expired, "expired")]
    fn when_round_tripping_outcome_should_preserve_variant(
        #[case] outcome: OfferOutcome,
        #[case] text: &str,
    ) {
        assert_eq!(text, outcome.as_str());
        assert_eq!(Ok(outcome), OfferOutcome::parse(text));
    }

    /// Scenario:
    /// Unknown text is parsed
    /// Expectation:
    /// Rejected with UnknownOutcome
    #[test]
    fn when_parsing_unknown_outcome_should_fail() {
        assert!(OfferOutcome::parse("maybe").is_err());
    }

    #[rstest]
    #[case(OfferOutcome::Pending, "pending")]
    #[case(OfferOutcome::Accepted, "accepted")]
    #[case(OfferOutcome::Rejected, "rejected")]
    #[case(OfferOutcome::Expired, "expired")]
    fn when_displaying_should_match_canonical(#[case] outcome: OfferOutcome, #[case] text: &str) {
        assert_eq!(text, format!("{outcome}"));
    }

    #[rstest]
    #[case("pending", OfferOutcome::Pending)]
    #[case("accepted", OfferOutcome::Accepted)]
    #[case("rejected", OfferOutcome::Rejected)]
    #[case("expired", OfferOutcome::Expired)]
    fn when_try_from_string_should_convert(#[case] text: &str, #[case] expected: OfferOutcome) {
        assert_eq!(Ok(expected), OfferOutcome::try_from(text.to_string()));
    }

    #[test]
    fn when_try_from_unknown_string_should_fail() {
        assert!(OfferOutcome::try_from("maybe".to_string()).is_err());
    }
}

// End of File
