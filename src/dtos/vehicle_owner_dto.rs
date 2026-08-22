//! src/dtos/vehicle_owner_dto.rs
//! Request/response types for the user vehicle resource.

use serde::{Deserialize, Serialize};
use utoipa::ToSchema;
use uuid::Uuid;

use crate::models::vehicle_owner_models::UserVehicle;

#[derive(Debug, Deserialize, ToSchema)]
pub struct CreateUserVehicleRequest {
    pub plate: String,
    pub vehicle_class: String,
    #[serde(default = "default_fuel")]
    pub fuel: String,
    #[serde(default = "default_transmission")]
    pub transmission: String,
}

fn default_fuel() -> String { "nafta".to_string() }
fn default_transmission() -> String { "manual".to_string() }

#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct UserVehicleResponse {
    pub id: Uuid,
    pub plate: String,
    pub vehicle_class: String,
    pub fuel: String,
    pub transmission: String,
    pub is_default: bool,
}

impl From<UserVehicle> for UserVehicleResponse {
    fn from(v: UserVehicle) -> Self {
        Self {
            id: v.id,
            plate: v.plate,
            vehicle_class: v.vehicle_class,
            fuel: v.fuel,
            transmission: v.transmission,
            is_default: v.is_default,
        }
    }
}

// End of File
