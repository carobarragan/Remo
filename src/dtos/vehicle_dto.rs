//! src/dtos/vehicle_dto.rs
//! Response DTO for a vehicle, with the derived compatibility sets rendered as text.

use serde::Serialize;
use utoipa::ToSchema;

use crate::models::vehicle_models::Vehicle;

/// A vehicle as returned by the API, including its derived compatibility sets.
#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct VehicleResponse {
    /// Normalized plate.
    pub plate: String,
    /// Vehicle class.
    pub class: String,
    /// Fuel/propulsion.
    pub fuel: String,
    /// Drivetrain.
    pub drivetrain: String,
    /// Transmission.
    pub transmission: String,
    /// Low/sport clearance.
    pub low_clearance: bool,
    /// Tow equipment that fits, derived (§2.3), canonical text, sorted.
    pub required_tow_types: Vec<String>,
    /// Capabilities the job needs, derived (§2.2), canonical text, sorted.
    pub capabilities_needed: Vec<String>,
}

/// Maps a [`Vehicle`] to its response, computing the derived sets on the way out.
impl From<Vehicle> for VehicleResponse {
    fn from(vehicle: Vehicle) -> Self {
        let required_tow_types = vehicle
            .required_tow_types()
            .into_iter()
            .map(|t| t.as_str().to_string())
            .collect();
        let capabilities_needed = vehicle
            .capabilities_needed()
            .into_iter()
            .map(|c| c.as_str().to_string())
            .collect();
        Self {
            plate: vehicle.plate,
            class: vehicle.class.as_str().to_string(),
            fuel: vehicle.fuel.as_str().to_string(),
            drivetrain: vehicle.drivetrain.as_str().to_string(),
            transmission: vehicle.transmission.as_str().to_string(),
            low_clearance: vehicle.low_clearance,
            required_tow_types,
            capabilities_needed,
        }
    }
}

// ─── Tests ───────────────────────────────────────────────────────────────────

/// Unit test cases
#[cfg(test)]
mod tests {
    use super::*;
    use crate::enums::{
        drivetrain_enum::Drivetrain, fuel_type_enum::FuelType, transmission_enum::Transmission,
        vehicle_class_enum::VehicleClass,
    };
    use crate::models::vehicle_models::Vehicle;
    use chrono::{TimeZone, Utc};
    use uuid::Uuid;

    const STUB_PLATE: &str = "AB123CD";

    /// Scenario:
    /// An electric AWD car is mapped to its response DTO
    /// Expectation:
    /// The derived sets are rendered as canonical text (flatbed + ev_certified)
    #[test]
    fn when_mapping_electric_awd_should_render_derived_sets() {
        let response = VehicleResponse::from(make_vehicle());
        assert_eq!(STUB_PLATE, response.plate);
        assert_eq!(vec!["flatbed".to_string()], response.required_tow_types);
        assert_eq!(
            vec!["ev_certified".to_string()],
            response.capabilities_needed
        );
    }

    // ── Helpers ──────────────────────────────────────────────────────────────────

    /// Builds an electric AWD [`Vehicle`] stub for use in mapping tests.
    fn make_vehicle() -> Vehicle {
        let stub_dt = Utc.timestamp_millis_opt(1705315800000).unwrap();
        Vehicle {
            id: Uuid::new_v4(),
            plate: STUB_PLATE.to_string(),
            class: VehicleClass::Car,
            fuel: FuelType::Electric,
            drivetrain: Drivetrain::Awd,
            transmission: Transmission::Automatic,
            low_clearance: false,
            dttm_created: stub_dt,
            dttm_updated: stub_dt,
        }
    }
}

// End of File
