//! src/dtos/tow_unit_dto.rs
//! Request/response DTOs for the tow-unit (fleet) resource.

use serde::{Deserialize, Serialize};
use utoipa::ToSchema;
use uuid::Uuid;

use crate::models::tow_unit_models::TowUnit;

/// Payload to register a tow unit.
#[derive(Debug, Deserialize, ToSchema)]
pub struct CreateTowUnitRequest {
    /// Unit plate.
    pub plate: String,
    /// Equipment type (`flatbed` · `wheel_lift` · `hook_chain` · `heavy_duty` · `motorcycle`).
    pub tow_type: String,
    /// Capabilities in canonical text (`winch` · `low_clearance_ramps` · `ev_certified` · `heavy_load`).
    pub capabilities: Vec<String>,
    /// Latitude of the unit's current position.
    pub lat: f64,
    /// Longitude of the unit's current position.
    pub lon: f64,
}

/// Body for `PUT /tow-units/:id/position`.
#[derive(Debug, Deserialize, ToSchema)]
pub struct UpdatePositionRequest {
    /// New latitude.
    pub lat: f64,
    /// New longitude.
    pub lon: f64,
}

/// A tow unit as returned by the API.
#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct TowUnitResponse {
    /// Unique unit id.
    pub id: Uuid,
    /// Unit plate.
    pub plate: String,
    /// Equipment type.
    pub tow_type: String,
    /// Capabilities in canonical text.
    pub capabilities: Vec<String>,
    /// Latitude.
    pub lat: f64,
    /// Longitude.
    pub lon: f64,
    /// Availability status.
    pub status: String,
}

/// Maps a [`TowUnit`] row to its response.
impl From<TowUnit> for TowUnitResponse {
    fn from(unit: TowUnit) -> Self {
        Self {
            id: unit.id,
            plate: unit.plate,
            tow_type: unit.tow_type.as_str().to_string(),
            capabilities: unit.capabilities,
            lat: unit.lat,
            lon: unit.lon,
            status: unit.status.as_str().to_string(),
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
    /// A tow unit row is mapped to its response
    /// Expectation:
    /// Tow type and status are rendered as canonical text
    #[test]
    fn when_mapping_unit_to_response_should_render_text() {
        let stub_dt = Utc.timestamp_millis_opt(1705315800000).unwrap();
        let response = TowUnitResponse::from(TowUnit {
            id: Uuid::new_v4(),
            plate: STUB_PLATE.to_string(),
            tow_type: TowType::Flatbed,
            capabilities: vec!["ev_certified".to_string()],
            lat: -34.6,
            lon: -58.4,
            status: UnitStatus::Available,
            operator_user_id: None,
            available: true,
            dttm_created: stub_dt,
            dttm_updated: stub_dt,
        });
        assert_eq!(STUB_PLATE, response.plate);
        assert_eq!("flatbed", response.tow_type);
        assert_eq!("available", response.status);
    }
}

// End of File
