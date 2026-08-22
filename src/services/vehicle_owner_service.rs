//! src/services/vehicle_owner_service.rs

use async_trait::async_trait;
use std::sync::Arc;
use tracing::info;
use uuid::Uuid;

use crate::core::errors::AppError;
use crate::dtos::vehicle_owner_dto::{CreateUserVehicleRequest, UserVehicleResponse};
use crate::repositories::vehicle_owner_repository::DynVehicleOwnerRepository;

#[cfg_attr(test, mockall::automock)]
#[async_trait]
pub trait VehicleOwnerServiceTrait: Send + Sync {
    async fn list_by_user(&self, user_id: Uuid) -> Result<Vec<UserVehicleResponse>, AppError>;
    async fn create(&self, user_id: Uuid, request: &CreateUserVehicleRequest) -> Result<UserVehicleResponse, AppError>;
}

pub type DynVehicleOwnerService = Arc<dyn VehicleOwnerServiceTrait + Send + Sync>;

pub struct VehicleOwnerService {
    repository: DynVehicleOwnerRepository,
}

impl VehicleOwnerService {
    #[must_use]
    pub fn new(repository: DynVehicleOwnerRepository) -> Self {
        Self { repository }
    }
}

#[async_trait]
impl VehicleOwnerServiceTrait for VehicleOwnerService {
    async fn list_by_user(&self, user_id: Uuid) -> Result<Vec<UserVehicleResponse>, AppError> {
        info!(%user_id, "list_by_user - start");
        let vehicles = self.repository.find_by_user(user_id).await?;
        let results: Vec<UserVehicleResponse> = vehicles.into_iter().map(UserVehicleResponse::from).collect();
        info!(%user_id, count = results.len(), "list_by_user - completed");
        Ok(results)
    }

    async fn create(&self, user_id: Uuid, request: &CreateUserVehicleRequest) -> Result<UserVehicleResponse, AppError> {
        info!(%user_id, plate = %request.plate, "create_vehicle - start");
        let vehicle = self.repository.create(user_id, &request.plate, &request.vehicle_class, &request.fuel, &request.transmission).await?;
        info!(%user_id, id = %vehicle.id, "create_vehicle - completed");
        Ok(UserVehicleResponse::from(vehicle))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::repositories::vehicle_owner_repository::MockVehicleOwnerRepository;
    use crate::stub::vehicle_owner_stub::{make_user_vehicle, make_create_user_vehicle_request};

    /// Scenario:
    /// A user lists their vehicles
    /// Expectation:
    /// Returns the list from the repository
    #[tokio::test]
    async fn when_list_by_user_should_return_vehicles() {
        let mut mock = MockVehicleOwnerRepository::new();
        mock.expect_find_by_user()
            .return_once(|_| Ok(vec![make_user_vehicle()]));
        let service = VehicleOwnerService::new(Arc::new(mock));
        let result = service.list_by_user(Uuid::new_v4()).await.unwrap();
        assert_eq!(1, result.len());
    }

    /// Scenario:
    /// A user creates a vehicle
    /// Expectation:
    /// Returns the created vehicle response
    #[tokio::test]
    async fn when_create_should_return_response() {
        let mut mock = MockVehicleOwnerRepository::new();
        mock.expect_create()
            .return_once(|_, _, _, _, _| Ok(make_user_vehicle()));
        let service = VehicleOwnerService::new(Arc::new(mock));
        let request = make_create_user_vehicle_request();
        let result = service.create(Uuid::new_v4(), &request).await.unwrap();
        assert_eq!("ISH345", result.plate);
    }
}

// End of File
