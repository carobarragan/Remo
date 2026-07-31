//! src/enums/tow_type_enum.rs
//! Tow equipment types. Orthogonal to `Capability` (unit attributes) on purpose, to avoid
//! the combinatorial explosion of types. See docs/DOMINIO.md §2.1.

use std::fmt;

use thiserror::Error;

/// A kind of towing equipment a unit can carry.
// A vehicle's `required_tow_types` is a *set* ("which ones work"), not one value (§2.3).
// `Flatbed` sits in almost every set because it is the universal equipment.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum TowType {
    /// Flatbed / rollback — full platform; works for almost any vehicle.
    Flatbed,
    /// Wheel-lift — raises one axle while the other rolls.
    WheelLift,
    /// Hook-and-chain — obsolete, only for already-damaged vehicles.
    HookChain,
    /// Heavy-duty — trucks, large vans, buses.
    HeavyDuty,
    /// Motorcycle — dedicated ramp or cradle.
    Motorcycle,
}

impl TowType {
    /// Canonical snake_case form, stable across persistence, logs and serialization.
    #[must_use]
    pub fn as_str(self) -> &'static str {
        use TowType::{Flatbed, HeavyDuty, HookChain, Motorcycle, WheelLift};
        match self {
            Flatbed => "flatbed",
            WheelLift => "wheel_lift",
            HookChain => "hook_chain",
            HeavyDuty => "heavy_duty",
            Motorcycle => "motorcycle",
        }
    }

    /// Parses the canonical text form (inverse of [`as_str`](Self::as_str)).
    /// # Errors
    /// [`UnknownTowType`] if the text matches no variant.
    pub fn parse(text: &str) -> Result<Self, UnknownTowType> {
        use TowType::{Flatbed, HeavyDuty, HookChain, Motorcycle, WheelLift};
        match text {
            "flatbed" => Ok(Flatbed),
            "wheel_lift" => Ok(WheelLift),
            "hook_chain" => Ok(HookChain),
            "heavy_duty" => Ok(HeavyDuty),
            "motorcycle" => Ok(Motorcycle),
            other => Err(UnknownTowType(other.to_string())),
        }
    }
}

impl fmt::Display for TowType {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.as_str())
    }
}

/// Lets SQLx decode the text column straight into a [`TowType`].
impl TryFrom<String> for TowType {
    type Error = UnknownTowType;
    fn try_from(text: String) -> Result<Self, Self::Error> {
        TowType::parse(&text)
    }
}

/// A stored/received tow-type string matched no known variant.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
#[error("`{0}` is not a known tow type")]
pub struct UnknownTowType(pub String);

// ─── Tests ───────────────────────────────────────────────────────────────────

/// Unit test cases
#[cfg(test)]
mod tests {
    use super::*;
    use rstest::rstest;

    /// Scenario:
    /// Each tow type rendered to its canonical string
    /// Expectation:
    /// The snake_case form matches the domain vocabulary
    #[rstest]
    #[case(TowType::Flatbed, "flatbed")]
    #[case(TowType::WheelLift, "wheel_lift")]
    #[case(TowType::HookChain, "hook_chain")]
    #[case(TowType::HeavyDuty, "heavy_duty")]
    #[case(TowType::Motorcycle, "motorcycle")]
    fn when_display_tow_type_should_render_canonical_form(
        #[case] tow_type: TowType,
        #[case] expected: &str,
    ) {
        assert_eq!(expected, tow_type.as_str());
        assert_eq!(expected, tow_type.to_string());
        assert_eq!(Ok(tow_type), TowType::parse(expected));
    }

    /// Scenario:
    /// Two references to the same variant are compared
    /// Expectation:
    /// They are equal, so the type works as a set member and lookup key
    #[test]
    fn when_comparing_same_variant_should_be_equal() {
        assert_eq!(TowType::Flatbed, TowType::Flatbed);
        assert_ne!(TowType::Flatbed, TowType::WheelLift);
    }
}

// End of File
