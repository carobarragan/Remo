//! src/stub/tow_unit_stub.rs
//! Test fixtures for tow units.

use uuid::Uuid;

use crate::{
    dtos::matching_dto::CandidateResponse,
    dtos::tow_unit_dto::{CreateTowUnitRequest, TowUnitResponse},
    enums::{tow_type_enum::TowType, unit_status_enum::UnitStatus},
    models::tow_unit_models::TowUnit,
    stub::dispatch_stub::{STUB_LAT, STUB_LON, stub_datetime},
};

/// Default stub tow-unit plate.
pub const STUB_UNIT_PLATE: &str = "TOW001";

/// Builds a [`TowUnit`] model with sensible defaults.
#[must_use]
pub fn make_tow_unit() -> TowUnit {
    let dt = stub_datetime();
    TowUnit {
        id: Uuid::new_v4(),
        plate: STUB_UNIT_PLATE.to_string(),
        tow_type: TowType::Flatbed,
        capabilities: vec![],
        lat: STUB_LAT,
        lon: STUB_LON,
        status: UnitStatus::Available,
        operator_user_id: None,
        available: true,
        dttm_created: dt,
        dttm_updated: dt,
    }
}

/// Builds a [`CreateTowUnitRequest`] with sensible defaults.
#[must_use]
pub fn make_create_tow_unit_request() -> CreateTowUnitRequest {
    CreateTowUnitRequest {
        plate: STUB_UNIT_PLATE.to_string(),
        tow_type: "flatbed".to_string(),
        capabilities: vec![],
        lat: STUB_LAT,
        lon: STUB_LON,
    }
}

/// Builds a [`TowUnitResponse`] with sensible defaults.
#[must_use]
pub fn make_tow_unit_response() -> TowUnitResponse {
    TowUnitResponse {
        id: Uuid::new_v4(),
        plate: STUB_UNIT_PLATE.to_string(),
        tow_type: "flatbed".to_string(),
        capabilities: vec![],
        lat: STUB_LAT,
        lon: STUB_LON,
        status: "available".to_string(),
    }
}

/// Builds a [`CandidateResponse`] for matching tests.
#[must_use]
pub fn make_candidate(unit_id: Uuid) -> CandidateResponse {
    CandidateResponse {
        unit_id,
        plate: STUB_UNIT_PLATE.to_string(),
        tow_type: "flatbed".to_string(),
        eta_seconds: 120,
        distance_km: 5.0,
    }
}

// End of File
