//! src/enums/vehicle_class_enum.rs
//! Vehicle class: motorcycles and heavy vehicles need dedicated equipment. See docs/DOMINIO.md 2.

use std::fmt;

use thiserror::Error;

/// Broad class of vehicle, used to pick towing equipment.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum VehicleClass {
    /// Passenger car or light utility.
    Car,
    /// Motorcycle — needs a dedicated ramp/cradle.
    Motorcycle,
    /// Heavy vehicle (> 3500 kg GVW) — needs heavy-duty equipment.
    HeavyVehicle,
}

impl VehicleClass {
    /// Canonical snake_case form, stable across persistence and serialization.
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            VehicleClass::Car => "car",
            VehicleClass::Motorcycle => "motorcycle",
            VehicleClass::HeavyVehicle => "heavy_vehicle",
        }
    }

    /// Parses the canonical text form (inverse of [`as_str`](Self::as_str)).
    /// # Errors
    /// [`UnknownVehicleClass`] if the text matches no variant.
    pub fn parse(text: &str) -> Result<Self, UnknownVehicleClass> {
        match text {
            "car" => Ok(VehicleClass::Car),
            "motorcycle" => Ok(VehicleClass::Motorcycle),
            "heavy_vehicle" => Ok(VehicleClass::HeavyVehicle),
            other => Err(UnknownVehicleClass(other.to_string())),
        }
    }
}

impl fmt::Display for VehicleClass {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.as_str())
    }
}

/// Lets SQLx decode the text column straight into a [`VehicleClass`].
impl TryFrom<String> for VehicleClass {
    type Error = UnknownVehicleClass;
    fn try_from(text: String) -> Result<Self, Self::Error> {
        VehicleClass::parse(&text)
    }
}

/// A stored/received class string matched no known variant.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
#[error("`{0}` is not a known vehicle class")]
pub struct UnknownVehicleClass(pub String);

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
    #[case(VehicleClass::Car, "car")]
    #[case(VehicleClass::Motorcycle, "motorcycle")]
    #[case(VehicleClass::HeavyVehicle, "heavy_vehicle")]
    fn when_round_tripping_class_should_preserve_variant(
        #[case] class: VehicleClass,
        #[case] text: &str,
    ) {
        assert_eq!(text, class.as_str());
        assert_eq!(Ok(class), VehicleClass::parse(text));
    }

    /// Scenario:
    /// Unknown text is parsed
    /// Expectation:
    /// Rejected with UnknownVehicleClass
    #[test]
    fn when_parsing_unknown_class_should_fail() {
        assert!(VehicleClass::parse("spaceship").is_err());
    }

    #[rstest]
    #[case(VehicleClass::Car, "car")]
    #[case(VehicleClass::Motorcycle, "motorcycle")]
    #[case(VehicleClass::HeavyVehicle, "heavy_vehicle")]
    fn when_displaying_should_match_canonical(#[case] class: VehicleClass, #[case] text: &str) {
        assert_eq!(text, format!("{class}"));
    }

    #[rstest]
    #[case("car", VehicleClass::Car)]
    #[case("motorcycle", VehicleClass::Motorcycle)]
    #[case("heavy_vehicle", VehicleClass::HeavyVehicle)]
    fn when_try_from_string_should_convert(#[case] text: &str, #[case] expected: VehicleClass) {
        assert_eq!(Ok(expected), VehicleClass::try_from(text.to_string()));
    }

    #[test]
    fn when_try_from_unknown_string_should_fail() {
        assert!(VehicleClass::try_from("spaceship".to_string()).is_err());
    }
}

// End of File
