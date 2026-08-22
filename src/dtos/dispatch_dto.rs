//! src/dtos/dispatch_dto.rs
//! Request/response DTOs for the dispatch resource, plus the (dispatch + vehicle) → response mapping.

use chrono::serde::ts_milliseconds::serialize as ts_to_ms;
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;

use crate::{
    dtos::vehicle_dto::VehicleResponse,
    models::dispatch_models::{Dispatch, DispatchEvent},
    models::vehicle_models::Vehicle,
};

/// Payload to open a new dispatch: plate + vehicle attributes (validated server-side).
#[derive(Debug, Deserialize, ToSchema)]
pub struct CreateDispatchRequest {
    /// Vehicle plate as typed by the caller.
    pub plate: String,
    /// Vehicle class (`car` · `motorcycle` · `heavy_vehicle`).
    pub class: String,
    /// Fuel (`combustion` · `electric` · `plugin_hybrid`).
    pub fuel: String,
    /// Drivetrain (`fwd` · `rwd` · `awd`).
    pub drivetrain: String,
    /// Transmission (`manual` · `automatic`).
    pub transmission: String,
    /// Low/sport clearance.
    pub low_clearance: bool,
    /// Latitude where the vehicle is stranded.
    pub incident_lat: f64,
    /// Longitude where the vehicle is stranded.
    pub incident_lon: f64,
    /// Photos taken during intake (base64 with mime_type and description).
    #[serde(default)]
    pub photos: Option<serde_json::Value>,
}

/// A dispatch as returned by the API, with its vehicle nested.
#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct DispatchResponse {
    /// Unique dispatch id.
    pub id: uuid::Uuid,
    /// Lifecycle state in canonical text.
    pub status: String,
    /// Creation date as Unix ms.
    #[serde(serialize_with = "ts_to_ms")]
    #[schema(value_type = i64)]
    pub dttm_created: DateTime<Utc>,
    /// Last update date as Unix ms.
    #[serde(serialize_with = "ts_to_ms")]
    #[schema(value_type = i64)]
    pub dttm_updated: DateTime<Utc>,
    /// The vehicle this dispatch is for, with derived compatibility.
    pub vehicle: VehicleResponse,
    /// The tow unit assigned to this dispatch, if any.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub assigned_unit_id: Option<uuid::Uuid>,
    /// Incident latitude.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub incident_lat: Option<f64>,
    /// Incident longitude.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub incident_lon: Option<f64>,
    /// Photos taken during intake.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub photos: Option<serde_json::Value>,
    /// 4-digit delivery verification code.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub delivery_code: Option<String>,
    /// Plate of the assigned tow unit (if any).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub assigned_unit_plate: Option<String>,
    /// Tow type of the assigned unit (if any).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub assigned_unit_tow_type: Option<String>,
    /// Email of the operator driving the assigned unit (if any).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub assigned_operator_email: Option<String>,
    /// Name of the operator driving the assigned unit (if any).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub assigned_operator_name: Option<String>,
}

impl DispatchResponse {
    /// Builds the response from a dispatch row and its vehicle.
    #[must_use]
    pub fn from_parts(dispatch: Dispatch, vehicle: Vehicle) -> Self {
        Self {
            id: dispatch.id,
            status: dispatch.status.as_str().to_string(),
            dttm_created: dispatch.dttm_created,
            dttm_updated: dispatch.dttm_updated,
            vehicle: VehicleResponse::from(vehicle),
            assigned_unit_id: dispatch.assigned_unit_id,
            incident_lat: dispatch.incident_lat,
            incident_lon: dispatch.incident_lon,
            photos: dispatch.photos,
            delivery_code: dispatch.delivery_code,
            assigned_unit_plate: dispatch.assigned_unit_plate,
            assigned_unit_tow_type: dispatch.assigned_unit_tow_type,
            assigned_operator_email: dispatch.assigned_operator_email,
            assigned_operator_name: dispatch.assigned_operator_name,
        }
    }
}

/// Payload to transition a dispatch to a new state.
#[derive(Debug, Deserialize, ToSchema)]
pub struct TransitionRequest {
    /// Target lifecycle state in canonical text (e.g. `assigned`).
    pub to: String,
}

/// A recorded dispatch transition, as returned by the events endpoint.
#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct DispatchEventResponse {
    /// State before the transition.
    pub from_status: String,
    /// State after the transition.
    pub to_status: String,
    /// The role the actor performed it as.
    pub actor_role: String,
    /// When it happened, as Unix ms.
    #[serde(serialize_with = "ts_to_ms")]
    #[schema(value_type = i64)]
    pub dttm_created: DateTime<Utc>,
}

/// Maps a [`DispatchEvent`] row to its response.
impl From<DispatchEvent> for DispatchEventResponse {
    fn from(event: DispatchEvent) -> Self {
        Self {
            from_status: event.from_status.as_str().to_string(),
            to_status: event.to_status.as_str().to_string(),
            actor_role: event.actor_role.as_str().to_string(),
            dttm_created: event.dttm_created,
        }
    }
}

// ─── Tests ───────────────────────────────────────────────────────────────────

/// Unit test cases
#[cfg(test)]
mod tests {
    use super::*;
    use crate::enums::dispatch_status_enum::DispatchStatus;
    use crate::enums::{
        drivetrain_enum::Drivetrain, fuel_type_enum::FuelType, transmission_enum::Transmission,
        vehicle_class_enum::VehicleClass,
    };
    use chrono::{TimeZone, Utc};
    use uuid::Uuid;

    const STUB_PLATE: &str = "AB123CD";
    const STUB_STATUS: &str = "requested";
    const STUB_CREATE_JSON: &str = r#"{"plate":"AB123CD","class":"car","fuel":"combustion","drivetrain":"fwd","transmission":"manual","low_clearance":false,"incident_lat":-34.6,"incident_lon":-58.4}"#;

    /// Scenario:
    /// A create payload is deserialized from JSON
    /// Expectation:
    /// The plate and attribute fields are read as sent
    #[test]
    fn when_deserializing_create_request_should_read_fields() {
        let req: CreateDispatchRequest =
            serde_json::from_str(STUB_CREATE_JSON).expect("valid json");
        assert_eq!(STUB_PLATE, req.plate);
        assert_eq!("car", req.class);
    }

    /// Scenario:
    /// A dispatch and its vehicle are mapped into the response
    /// Expectation:
    /// Status is text and the vehicle is nested with its plate
    #[test]
    fn when_building_from_parts_should_nest_vehicle() {
        let response = DispatchResponse::from_parts(make_service(), make_vehicle());
        assert_eq!(STUB_STATUS, response.status);
        assert_eq!(STUB_PLATE, response.vehicle.plate);
    }

    // ── Helpers ──────────────────────────────────────────────────────────────────

    /// Builds a [`Dispatch`] stub for use in mapping tests.
    fn make_service() -> Dispatch {
        let stub_dt = Utc.timestamp_millis_opt(1705315800000).unwrap();
        Dispatch {
            id: Uuid::new_v4(),
            vehicle_id: Uuid::new_v4(),
            status: DispatchStatus::Requested,
            incident_lat: Some(-34.6),
            incident_lon: Some(-58.4),
            assigned_unit_id: None,
            photos: None,
            delivery_code: None,
            assigned_unit_plate: None,
            assigned_unit_tow_type: None,
            assigned_operator_email: None,
            assigned_operator_name: None,
            dttm_created: stub_dt,
            dttm_updated: stub_dt,
        }
    }

    /// Builds a [`Vehicle`] stub for use in mapping tests.
    fn make_vehicle() -> Vehicle {
        let stub_dt = Utc.timestamp_millis_opt(1705315800000).unwrap();
        Vehicle {
            id: Uuid::new_v4(),
            plate: STUB_PLATE.to_string(),
            class: VehicleClass::Car,
            fuel: FuelType::Combustion,
            drivetrain: Drivetrain::Fwd,
            transmission: Transmission::Manual,
            low_clearance: false,
            dttm_created: stub_dt,
            dttm_updated: stub_dt,
        }
    }
}

// End of File
