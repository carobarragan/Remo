//! src/repositories/vehicle_repository.rs
//! Data access for the `vehicle` entity: upsert by plate and lookup by id.

use std::sync::Arc;

use async_trait::async_trait;
use sqlx::PgPool;
use tracing::instrument;
use uuid::Uuid;

use crate::{
    core::errors::AppError,
    models::vehicle_models::{NewVehicle, Vehicle},
    utils::db_query::{Args, QueryExecutor},
};

/// Data-access contract for the `vehicle` entity.
#[cfg_attr(test, mockall::automock)]
#[async_trait]
pub trait VehicleRepository: Send + Sync {
    /// Inserts or updates a vehicle by plate and returns the stored row.
    /// # Errors
    /// [`AppError::Database`] if the statement fails.
    async fn upsert(&self, vehicle: &NewVehicle) -> Result<Vehicle, AppError>;

    /// Finds a vehicle by its id.
    /// # Errors
    /// [`AppError::NotFound`] if absent; [`AppError::Database`] on query failure.
    async fn find_by_id(&self, id: Uuid) -> Result<Vehicle, AppError>;

    /// Links a vehicle to an owning user (idempotent).
    /// # Errors
    /// [`AppError::Database`] if the statement fails.
    async fn link_owner(&self, user_id: Uuid, vehicle_id: Uuid) -> Result<(), AppError>;
}

/// `vehicle` columns, listed once so the SELECT/RETURNING lists cannot drift.
const SELECT_FIELDS: &str =
    "id, plate, class, fuel, drivetrain, transmission, low_clearance, dttm_created, dttm_updated";

/// [`VehicleRepository`] over a PostgreSQL pool.
pub struct PgVehicleRepository {
    executor: QueryExecutor,
}

impl PgVehicleRepository {
    /// Creates a new repository from a connection pool.
    #[must_use]
    pub fn new(pool: PgPool) -> Self {
        Self {
            executor: QueryExecutor::new(pool),
        }
    }
}

#[async_trait]
impl VehicleRepository for PgVehicleRepository {
    /// Inserts or updates a vehicle by plate and returns the stored row.
    /// # Errors
    /// [`AppError::Database`] if the statement fails.
    #[instrument(skip(self))]
    async fn upsert(&self, vehicle: &NewVehicle) -> Result<Vehicle, AppError> {
        let sql = format!(
            "INSERT INTO vehicle (id, plate, class, fuel, drivetrain, transmission, low_clearance) \
             VALUES ($1, $2, $3, $4, $5, $6, $7) \
             ON CONFLICT (plate) DO UPDATE SET \
             class = EXCLUDED.class, fuel = EXCLUDED.fuel, drivetrain = EXCLUDED.drivetrain, \
             transmission = EXCLUDED.transmission, low_clearance = EXCLUDED.low_clearance, \
             dttm_updated = now() \
             RETURNING {SELECT_FIELDS}"
        );
        let args = match Args::new()
            .push(Uuid::new_v4())
            .push(vehicle.plate.clone())
            .push(vehicle.class.as_str().to_string())
            .push(vehicle.fuel.as_str().to_string())
            .push(vehicle.drivetrain.as_str().to_string())
            .push(vehicle.transmission.as_str().to_string())
            .push(vehicle.low_clearance)
            .build()
        {
            Ok(args) => args,
            Err(e) => return Err(e),
        };
        self.executor.fetch_one(&sql, args).await
    }

    /// Finds a vehicle by its id.
    /// # Errors
    /// [`AppError::NotFound`] if absent; [`AppError::Database`] on query failure.
    #[instrument(skip(self))]
    async fn find_by_id(&self, id: Uuid) -> Result<Vehicle, AppError> {
        let sql = format!("SELECT {SELECT_FIELDS} FROM vehicle WHERE id = $1");
        let args = match Args::new().push(id).build() {
            Ok(args) => args,
            Err(e) => return Err(e),
        };
        match self.executor.fetch_optional::<Vehicle>(&sql, args).await {
            Ok(Some(vehicle)) => Ok(vehicle),
            Ok(None) => Err(AppError::NotFound(format!("vehicle `{id}` not found"))),
            Err(e) => Err(e),
        }
    }

    /// Links a vehicle to an owning user (idempotent).
    /// # Errors
    /// [`AppError::Database`] if the statement fails.
    #[instrument(skip(self))]
    async fn link_owner(&self, user_id: Uuid, vehicle_id: Uuid) -> Result<(), AppError> {
        let sql = "INSERT INTO vehicle_owner (id, user_id, vehicle_id) VALUES ($1, $2, $3) \
                   ON CONFLICT (user_id, vehicle_id) DO NOTHING";
        let args = match Args::new()
            .push(Uuid::new_v4())
            .push(user_id)
            .push(vehicle_id)
            .build()
        {
            Ok(args) => args,
            Err(e) => return Err(e),
        };
        match self.executor.execute(sql, args).await {
            Ok(_) => Ok(()),
            Err(e) => Err(e),
        }
    }
}

/// DI alias for the dispatch layer.
pub type DynVehicleRepository = Arc<dyn VehicleRepository>;

// ─── Tests ───────────────────────────────────────────────────────────────────

/// Unit test cases
#[cfg(test)]
mod tests {
    use super::*;
    use crate::enums::{
        drivetrain_enum::Drivetrain, fuel_type_enum::FuelType, transmission_enum::Transmission,
        vehicle_class_enum::VehicleClass,
    };
    use chrono::{TimeZone, Utc};

    const STUB_PLATE: &str = "AB123CD";

    /// Scenario:
    /// The mocked repository upserts a vehicle
    /// Expectation:
    /// It returns the stored row with the same plate
    #[tokio::test]
    async fn when_upsert_is_called_should_return_stored_vehicle() {
        let mut mock = MockVehicleRepository::new();
        mock.expect_upsert()
            .return_once(|req| Ok(make_vehicle(&req.plate)));

        let vehicle = mock.upsert(&make_new_vehicle()).await.unwrap();

        assert_eq!(STUB_PLATE, vehicle.plate);
    }

    // ── Helpers ──────────────────────────────────────────────────────────────────

    /// Builds a [`NewVehicle`] stub for use in repository test fixtures.
    fn make_new_vehicle() -> NewVehicle {
        NewVehicle {
            plate: STUB_PLATE.to_string(),
            class: VehicleClass::Car,
            fuel: FuelType::Combustion,
            drivetrain: Drivetrain::Fwd,
            transmission: Transmission::Manual,
            low_clearance: false,
        }
    }

    /// Builds a stored [`Vehicle`] stub for the given plate.
    fn make_vehicle(plate: &str) -> Vehicle {
        let stub_dt = Utc.timestamp_millis_opt(1705315800000).unwrap();
        Vehicle {
            id: Uuid::new_v4(),
            plate: plate.to_string(),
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
