//! src/stub/vehicle_owner_stub.rs

use chrono::Utc;
use uuid::Uuid;

use crate::dtos::vehicle_owner_dto::{CreateUserVehicleRequest, UserVehicleResponse};
use crate::models::vehicle_owner_models::UserVehicle;

pub fn make_user_vehicle() -> UserVehicle {
    UserVehicle {
        id: Uuid::new_v4(),
        user_id: Uuid::new_v4(),
        plate: "ISH345".to_string(),
        vehicle_class: "car".to_string(),
        fuel: "nafta".to_string(),
        transmission: "manual".to_string(),
        is_default: true,
        dttm_created: Utc::now(),
    }
}

pub fn make_user_vehicle_response() -> UserVehicleResponse {
    UserVehicleResponse::from(make_user_vehicle())
}

pub fn make_create_user_vehicle_request() -> CreateUserVehicleRequest {
    CreateUserVehicleRequest {
        plate: "ISH345".to_string(),
        vehicle_class: "car".to_string(),
        fuel: "nafta".to_string(),
        transmission: "manual".to_string(),
    }
}

// End of File
