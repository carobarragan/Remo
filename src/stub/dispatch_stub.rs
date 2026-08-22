//! src/stub/dispatch_stub.rs
//! Test fixtures for dispatches and vehicles.

use chrono::{DateTime, TimeZone, Utc};
use uuid::Uuid;

use crate::{
    dtos::dispatch_dto::{CreateDispatchRequest, DispatchResponse},
    dtos::vehicle_dto::VehicleResponse,
    enums::{
        dispatch_status_enum::DispatchStatus,
        drivetrain_enum::Drivetrain,
        fuel_type_enum::FuelType,
        transmission_enum::Transmission,
        vehicle_class_enum::VehicleClass,
    },
    models::dispatch_models::Dispatch,
    models::vehicle_models::Vehicle,
};

/// Common test timestamp (2024-01-15T10:30:00Z).
pub const STUB_DTTM_MS: i64 = 1705315800000;

/// Default stub plate.
pub const STUB_PLATE: &str = "AB123CD";

/// Default stub status text.
pub const STUB_STATUS: &str = "requested";

/// Default stub incident latitude (Buenos Aires).
pub const STUB_LAT: f64 = -34.6037;

/// Default stub incident longitude (Buenos Aires).
pub const STUB_LON: f64 = -58.3816;

/// Builds a [`DateTime<Utc>`] from the stub millisecond constant.
#[must_use]
pub fn stub_datetime() -> DateTime<Utc> {
    Utc.timestamp_millis_opt(STUB_DTTM_MS).unwrap()
}

/// Builds a [`Dispatch`] in the given status.
#[must_use]
pub fn make_dispatch(status: DispatchStatus) -> Dispatch {
    let dt = stub_datetime();
    Dispatch {
        id: Uuid::new_v4(),
        vehicle_id: Uuid::new_v4(),
        status,
        incident_lat: Some(STUB_LAT),
        incident_lon: Some(STUB_LON),
        assigned_unit_id: None,
        photos: None,
        delivery_code: None,
        assigned_unit_plate: None,
        assigned_unit_tow_type: None,
        assigned_operator_email: None,
        assigned_operator_name: None,
        dttm_created: dt,
        dttm_updated: dt,
    }
}

/// Builds a [`Vehicle`] with sensible defaults.
#[must_use]
pub fn make_vehicle() -> Vehicle {
    let dt = stub_datetime();
    Vehicle {
        id: Uuid::new_v4(),
        plate: STUB_PLATE.to_string(),
        class: VehicleClass::Car,
        fuel: FuelType::Combustion,
        drivetrain: Drivetrain::Fwd,
        transmission: Transmission::Manual,
        low_clearance: false,
        dttm_created: dt,
        dttm_updated: dt,
    }
}

/// Builds a [`CreateDispatchRequest`] for the given plate.
#[must_use]
pub fn make_create_request(plate: &str) -> CreateDispatchRequest {
    CreateDispatchRequest {
        plate: plate.to_string(),
        class: "car".to_string(),
        fuel: "combustion".to_string(),
        drivetrain: "fwd".to_string(),
        transmission: "manual".to_string(),
        low_clearance: false,
        incident_lat: STUB_LAT,
        incident_lon: STUB_LON,
        photos: None,
    }
}

/// Builds a [`DispatchResponse`] with sensible defaults.
#[must_use]
pub fn make_dispatch_response() -> DispatchResponse {
    let now = Utc::now();
    DispatchResponse {
        id: Uuid::new_v4(),
        status: STUB_STATUS.to_string(),
        dttm_created: now,
        dttm_updated: now,
        vehicle: VehicleResponse {
            plate: STUB_PLATE.to_string(),
            class: "car".to_string(),
            fuel: "combustion".to_string(),
            drivetrain: "fwd".to_string(),
            transmission: "manual".to_string(),
            low_clearance: false,
            required_tow_types: vec!["flatbed".to_string(), "wheel_lift".to_string()],
            capabilities_needed: vec![],
        },
        assigned_unit_id: None,
        incident_lat: Some(STUB_LAT),
        incident_lon: Some(STUB_LON),
        photos: None,
        delivery_code: None,
        assigned_unit_plate: None,
        assigned_unit_tow_type: None,
        assigned_operator_email: None,
        assigned_operator_name: None,
    }
}

// End of File
