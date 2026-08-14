//! src/enums/fuel_type_enum.rs
//! Fuel/propulsion: electric and plug-in hybrids must be flatbedded. See docs/DOMINIO.md 2.3.

use std::fmt;

use thiserror::Error;

/// Fuel/propulsion type of a vehicle.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum FuelType {
    /// Internal combustion (petrol/diesel) or non-plug-in hybrid.
    Combustion,
    /// Fully electric.
    Electric,
    /// Plug-in hybrid.
    PluginHybrid,
}

impl FuelType {
    /// Canonical snake_case form, stable across persistence and serialization.
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            FuelType::Combustion => "combustion",
            FuelType::Electric => "electric",
            FuelType::PluginHybrid => "plugin_hybrid",
        }
    }

    /// Parses the canonical text form (inverse of [`as_str`](Self::as_str)).
    /// # Errors
    /// [`UnknownFuelType`] if the text matches no variant.
    pub fn parse(text: &str) -> Result<Self, UnknownFuelType> {
        match text {
            "combustion" => Ok(FuelType::Combustion),
            "electric" => Ok(FuelType::Electric),
            "plugin_hybrid" => Ok(FuelType::PluginHybrid),
            other => Err(UnknownFuelType(other.to_string())),
        }
    }
}

impl fmt::Display for FuelType {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.as_str())
    }
}

/// Lets SQLx decode the text column straight into a [`FuelType`].
impl TryFrom<String> for FuelType {
    type Error = UnknownFuelType;
    fn try_from(text: String) -> Result<Self, Self::Error> {
        FuelType::parse(&text)
    }
}

/// A stored/received fuel string matched no known variant.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
#[error("`{0}` is not a known fuel type")]
pub struct UnknownFuelType(pub String);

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
    #[case(FuelType::Combustion, "combustion")]
    #[case(FuelType::Electric, "electric")]
    #[case(FuelType::PluginHybrid, "plugin_hybrid")]
    fn when_round_tripping_fuel_should_preserve_variant(
        #[case] fuel: FuelType,
        #[case] text: &str,
    ) {
        assert_eq!(text, fuel.as_str());
        assert_eq!(Ok(fuel), FuelType::parse(text));
    }

    /// Scenario:
    /// Unknown text is parsed
    /// Expectation:
    /// Rejected with UnknownFuelType
    #[test]
    fn when_parsing_unknown_fuel_should_fail() {
        assert!(FuelType::parse("nuclear").is_err());
    }

    #[rstest]
    #[case(FuelType::Combustion, "combustion")]
    #[case(FuelType::Electric, "electric")]
    #[case(FuelType::PluginHybrid, "plugin_hybrid")]
    fn when_displaying_should_match_canonical(#[case] fuel: FuelType, #[case] text: &str) {
        assert_eq!(text, format!("{fuel}"));
    }

    #[rstest]
    #[case("combustion", FuelType::Combustion)]
    #[case("electric", FuelType::Electric)]
    #[case("plugin_hybrid", FuelType::PluginHybrid)]
    fn when_try_from_string_should_convert(#[case] text: &str, #[case] expected: FuelType) {
        assert_eq!(Ok(expected), FuelType::try_from(text.to_string()));
    }

    #[test]
    fn when_try_from_unknown_string_should_fail() {
        assert!(FuelType::try_from("nuclear".to_string()).is_err());
    }
}

// End of File
