//! src/models/vehicle_owner_models.rs
//! Row of the `user_vehicle` table: a vehicle associated with a user.

use chrono::{DateTime, Utc};
use sqlx::FromRow;
use uuid::Uuid;

/// A user's associated vehicle.
#[derive(Debug, Clone, FromRow)]
pub struct UserVehicle {
    pub id: Uuid,
    pub user_id: Uuid,
    pub plate: String,
    pub vehicle_class: String,
    pub fuel: String,
    pub transmission: String,
    pub is_default: bool,
    pub dttm_created: DateTime<Utc>,
}

// End of File
