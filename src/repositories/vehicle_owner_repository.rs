//! src/repositories/vehicle_owner_repository.rs

use std::sync::Arc;

use async_trait::async_trait;
use sqlx::PgPool;
use uuid::Uuid;

use crate::core::errors::AppError;
use crate::models::vehicle_owner_models::UserVehicle;
use crate::utils::db_query::{Args, QueryExecutor};

const SELECT_FIELDS: &str =
    "id, user_id, plate, vehicle_class, fuel, transmission, is_default, dttm_created";

#[cfg_attr(test, mockall::automock)]
#[async_trait]
pub trait VehicleOwnerRepository: Send + Sync {
    async fn find_by_user(&self, user_id: Uuid) -> Result<Vec<UserVehicle>, AppError>;
    async fn create(&self, user_id: Uuid, plate: &str, vehicle_class: &str, fuel: &str, transmission: &str) -> Result<UserVehicle, AppError>;
}

pub type DynVehicleOwnerRepository = Arc<dyn VehicleOwnerRepository + Send + Sync>;

pub struct PgVehicleOwnerRepository {
    executor: QueryExecutor,
}

impl PgVehicleOwnerRepository {
    #[must_use]
    pub fn new(pool: PgPool) -> Self {
        Self { executor: QueryExecutor::new(pool) }
    }
}

#[async_trait]
impl VehicleOwnerRepository for PgVehicleOwnerRepository {
    async fn find_by_user(&self, user_id: Uuid) -> Result<Vec<UserVehicle>, AppError> {
        let sql = format!("SELECT {SELECT_FIELDS} FROM user_vehicle WHERE user_id = $1 ORDER BY is_default DESC, dttm_created DESC");
        let args = match Args::new().push(user_id).build() {
            Ok(args) => args,
            Err(e) => return Err(e),
        };
        self.executor.fetch_all(&sql, args).await
    }

    async fn create(&self, user_id: Uuid, plate: &str, vehicle_class: &str, fuel: &str, transmission: &str) -> Result<UserVehicle, AppError> {
        let sql = format!(
            "INSERT INTO user_vehicle (id, user_id, plate, vehicle_class, fuel, transmission) \
             VALUES ($1, $2, $3, $4, $5, $6) \
             RETURNING {SELECT_FIELDS}"
        );
        let args = match Args::new()
            .push(Uuid::new_v4())
            .push(user_id)
            .push(plate.to_uppercase())
            .push(vehicle_class.to_string())
            .push(fuel.to_string())
            .push(transmission.to_string())
            .build()
        {
            Ok(args) => args,
            Err(e) => return Err(e),
        };
        self.executor.fetch_one(&sql, args).await
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Scenario:
    /// The mocked repository is asked to list vehicles for a user
    /// Expectation:
    /// Returns the expected list
    #[tokio::test]
    async fn when_find_by_user_should_return_vehicles() {
        let mut mock = MockVehicleOwnerRepository::new();
        let user_id = Uuid::new_v4();
        mock.expect_find_by_user()
            .return_once(|_| Ok(vec![]));
        let result = mock.find_by_user(user_id).await.unwrap();
        assert!(result.is_empty());
    }

    /// Scenario:
    /// The mocked repository creates a vehicle for a user
    /// Expectation:
    /// Returns a vehicle with the given plate
    #[tokio::test]
    async fn when_create_should_return_vehicle() {
        let mut mock = MockVehicleOwnerRepository::new();
        mock.expect_create()
            .return_once(|_, _, _, _, _| Ok(crate::stub::vehicle_owner_stub::make_user_vehicle()));
        let result = mock.create(Uuid::new_v4(), "ISH345", "car", "nafta", "manual").await.unwrap();
        assert_eq!("ISH345", result.plate);
    }
}

// End of File
