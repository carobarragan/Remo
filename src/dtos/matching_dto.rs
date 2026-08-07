//! src/dtos/matching_dto.rs
//! Response DTO for a ranked matching candidate: a compatible unit and its ETA.

use serde::Serialize;
use utoipa::ToSchema;
use uuid::Uuid;

use crate::models::tow_unit_models::TowUnit;

/// A compatible tow unit ranked for a dispatch, with its estimated time of arrival.
#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct CandidateResponse {
    /// The unit's id.
    pub unit_id: Uuid,
    /// The unit's plate.
    pub plate: String,
    /// Equipment type in canonical text.
    pub tow_type: String,
    /// Estimated time of arrival in seconds (placeholder haversine engine for now, 5.5).
    pub eta_seconds: i64,
    /// Great-circle distance from the unit to the incident in kilometers, rounded to 1 decimal.
    pub distance_km: f64,
}

impl CandidateResponse {
    /// Builds a candidate from a unit, its ETA in seconds, and straight-line distance in km.
    #[must_use]
    pub fn from_parts(unit: TowUnit, eta_seconds: f64, distance_km: f64) -> Self {
        Self {
            unit_id: unit.id,
            plate: unit.plate,
            tow_type: unit.tow_type.as_str().to_string(),
            eta_seconds: eta_seconds.round().min(86_400.0) as i64,
            distance_km: (distance_km * 10.0).round() / 10.0,
        }
    }
}

// ─── Tests ───────────────────────────────────────────────────────────────────

/// Unit test cases
#[cfg(test)]
mod tests {
    use super::*;
    use crate::enums::{tow_type_enum::TowType, unit_status_enum::UnitStatus};
    use chrono::{TimeZone, Utc};

    const STUB_PLATE: &str = "TOW001";

    /// Scenario:
    /// A unit and a fractional ETA are mapped into a candidate
    /// Expectation:
    /// The plate and type are carried over and the ETA is rounded to whole seconds
    #[test]
    fn when_building_from_parts_should_round_eta() {
        let candidate = CandidateResponse::from_parts(make_unit(), 129.6, 3.33);
        assert_eq!(STUB_PLATE, candidate.plate);
        assert_eq!("flatbed", candidate.tow_type);
        assert_eq!(130, candidate.eta_seconds);
        assert!((candidate.distance_km - 3.3).abs() < 0.01);
    }

    /// Scenario:
    /// An ETA exceeding 24 hours (86,400 seconds) is passed to from_parts
    /// Expectation:
    /// The value is capped at 86,400
    #[test]
    fn when_eta_exceeds_cap_should_clamp_to_86400() {
        let candidate = CandidateResponse::from_parts(make_unit(), 100_000.0, 5.0);
        assert_eq!(86_400, candidate.eta_seconds);
    }

    // ── Helpers ──────────────────────────────────────────────────────────────────

    /// Builds a stored [`TowUnit`] stub for the mapping test.
    fn make_unit() -> TowUnit {
        let stub_dt = Utc.timestamp_millis_opt(1705315800000).unwrap();
        TowUnit {
            id: Uuid::new_v4(),
            plate: STUB_PLATE.to_string(),
            tow_type: TowType::Flatbed,
            capabilities: vec![],
            lat: -34.6,
            lon: -58.4,
            status: UnitStatus::Available,
            operator_user_id: None,
            available: true,
            dttm_created: stub_dt,
            dttm_updated: stub_dt,
        }
    }
}

// End of File
