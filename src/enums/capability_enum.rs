//! src/enums/capability_enum.rs
//! Unit capabilities, orthogonal to tow type (§2.2). Derived, not persisted here.

use std::fmt;

use thiserror::Error;

/// A capability a tow unit (or its operator) may need for a job.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Capability {
    /// Winch to drag a vehicle whose wheels do not turn.
    Winch,
    /// Low-angle ramps for low-clearance cars.
    LowClearanceRamps,
    /// Operator certified to handle electric vehicles.
    EvCertified,
    /// Elevated load capacity.
    HeavyLoad,
}

impl Capability {
    /// Canonical snake_case form for serialization and logs.
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Capability::Winch => "winch",
            Capability::LowClearanceRamps => "low_clearance_ramps",
            Capability::EvCertified => "ev_certified",
            Capability::HeavyLoad => "heavy_load",
        }
    }

    /// Parses the canonical text form (inverse of [`as_str`](Self::as_str)).
    /// # Errors
    /// [`UnknownCapability`] if the text matches no variant.
    pub fn parse(text: &str) -> Result<Self, UnknownCapability> {
        match text {
            "winch" => Ok(Capability::Winch),
            "low_clearance_ramps" => Ok(Capability::LowClearanceRamps),
            "ev_certified" => Ok(Capability::EvCertified),
            "heavy_load" => Ok(Capability::HeavyLoad),
            other => Err(UnknownCapability(other.to_string())),
        }
    }
}

/// A stored/received capability string matched no known variant.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
#[error("`{0}` is not a known capability")]
pub struct UnknownCapability(pub String);

impl fmt::Display for Capability {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.as_str())
    }
}

// ─── Tests ───────────────────────────────────────────────────────────────────

/// Unit test cases
#[cfg(test)]
mod tests {
    use super::*;
    use rstest::rstest;

    /// Scenario:
    /// Each capability rendered to canonical text
    /// Expectation:
    /// as_str and Display match the vocabulary
    #[rstest]
    #[case(Capability::Winch, "winch")]
    #[case(Capability::LowClearanceRamps, "low_clearance_ramps")]
    #[case(Capability::EvCertified, "ev_certified")]
    #[case(Capability::HeavyLoad, "heavy_load")]
    fn when_rendering_capability_should_match_vocabulary(
        #[case] capability: Capability,
        #[case] text: &str,
    ) {
        assert_eq!(text, capability.as_str());
        assert_eq!(text, capability.to_string());
    }
}

// End of File
