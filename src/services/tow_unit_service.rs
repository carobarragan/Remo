//! src/services/tow_unit_service.rs
//! Business logic for the tow-unit (fleet) resource.

use std::sync::Arc;

use async_trait::async_trait;
use tracing::{debug, error, info, warn};

use uuid::Uuid;

use crate::{
    core::errors::AppError,
    dtos::tow_unit_dto::{CreateTowUnitRequest, TowUnitResponse},
    enums::{capability_enum::Capability, tow_type_enum::TowType},
    models::{plate_models::Plate, tow_unit_models::NewTowUnit},
    repositories::tow_unit_repository::DynTowUnitRepository,
};

/// Business logic for the tow-unit resource.
#[cfg_attr(test, mockall::automock)]
#[async_trait]
pub trait TowUnitServiceTrait: Send + Sync {
    /// Validates and registers a new tow unit.
    /// # Errors
    /// [`AppError::BadRequest`] on invalid input; [`AppError::Database`] on failure.
    async fn register(
        &self,
        request: &CreateTowUnitRequest,
        operator_user_id: Option<Uuid>,
    ) -> Result<TowUnitResponse, AppError>;

    /// Updates the position of a tow unit owned by the given operator.
    /// # Errors
    /// [`AppError::Database`] on failure; [`AppError::NotFound`] if not owned by caller.
    async fn update_position(&self, id: Uuid, operator_id: Uuid, lat: f64, lon: f64) -> Result<(), AppError>;

    /// Sets the `available` flag on a tow unit, controlling eligibility for new dispatches.
    /// # Errors
    /// [`AppError::Database`] on failure.
    async fn set_available(&self, id: Uuid, available: bool) -> Result<(), AppError>;
}

/// [`TowUnitServiceTrait`] implementation over an injected repository.
pub struct TowUnitService {
    tow_unit_repository: DynTowUnitRepository,
}

impl TowUnitService {
    /// Creates a new service by injecting the repository.
    #[must_use]
    pub fn new(tow_unit_repository: DynTowUnitRepository) -> Self {
        Self {
            tow_unit_repository,
        }
    }
}

/// DI alias for the router state.
pub type DynTowUnitService = Arc<dyn TowUnitServiceTrait + Send + Sync>;

#[async_trait]
impl TowUnitServiceTrait for TowUnitService {
    async fn update_position(&self, id: Uuid, operator_id: Uuid, lat: f64, lon: f64) -> Result<(), AppError> {
        self.tow_unit_repository.update_position(id, operator_id, lat, lon).await
    }

    async fn set_available(&self, id: Uuid, available: bool) -> Result<(), AppError> {
        self.tow_unit_repository.set_available(id, available).await
    }

    async fn register(
        &self,
        request: &CreateTowUnitRequest,
        operator_user_id: Option<Uuid>,
    ) -> Result<TowUnitResponse, AppError> {
        info!("register_unit - start plate={}", request.plate);
        // validate the payload into a unit to persist
        let new_unit = match build_new_unit(request, operator_user_id) {
            Ok(new_unit) => {
                debug!("register_unit - attributes valid, proceeding");
                new_unit
            }
            Err(e) => {
                warn!("register_unit - bad request while validating unit: {e:?}");
                return Err(e);
            }
        };
        // persist the unit
        match self.tow_unit_repository.create(&new_unit).await {
            Ok(unit) => {
                info!("register_unit - completed id={}", unit.id);
                Ok(TowUnitResponse::from(unit))
            }
            Err(e) => {
                error!("register_unit - database error while creating unit: {e:?}");
                Err(e)
            }
        }
    }
}

/// Validates the request into a [`NewTowUnit`].
/// # Errors
/// [`AppError::BadRequest`] if the plate, tow type, a capability, or the coordinates are invalid.
fn build_new_unit(
    request: &CreateTowUnitRequest,
    operator_user_id: Option<Uuid>,
) -> Result<NewTowUnit, AppError> {
    let plate = match Plate::parse(&request.plate) {
        Ok(plate) => plate,
        Err(e) => return Err(AppError::BadRequest(format!("invalid plate: {e}"))),
    };
    let tow_type = match TowType::parse(&request.tow_type) {
        Ok(tow_type) => tow_type,
        Err(e) => return Err(AppError::BadRequest(format!("invalid tow_type: {e}"))),
    };
    let capabilities = match request
        .capabilities
        .iter()
        .map(|capability| Capability::parse(capability))
        .collect::<Result<Vec<_>, _>>()
    {
        Ok(parsed) => parsed
            .iter()
            .map(|capability| capability.as_str().to_string())
            .collect(),
        Err(e) => return Err(AppError::BadRequest(format!("invalid capability: {e}"))),
    };
    match (-90.0..=90.0).contains(&request.lat) && (-180.0..=180.0).contains(&request.lon) {
        true => {}
        false => {
            return Err(AppError::BadRequest("lat/lon out of range".to_string()));
        }
    }
    Ok(NewTowUnit {
        plate: plate.normalized().to_string(),
        tow_type,
        capabilities,
        lat: request.lat,
        lon: request.lon,
        operator_user_id,
    })
}

// ─── Tests ───────────────────────────────────────────────────────────────────

/// Unit test cases
#[cfg(test)]
mod tests {
    use super::*;
    use crate::enums::{tow_type_enum::TowType, unit_status_enum::UnitStatus};
    use crate::models::tow_unit_models::TowUnit;
    use crate::repositories::tow_unit_repository::MockTowUnitRepository;
    use chrono::{TimeZone, Utc};
    use uuid::Uuid;

    const STUB_PLATE: &str = "AB123CD";

    // ── register ────────────────────────────────────────────────────────────────

    /// Scenario:
    /// A valid unit is registered
    /// Expectation:
    /// The repository is called and a response is returned
    #[tokio::test]
    async fn when_register_with_valid_request_should_return_response() {
        let mut mock = MockTowUnitRepository::new();
        mock.expect_create()
            .return_once(|unit| Ok(make_unit(&unit.plate)));
        let service = TowUnitService::new(Arc::new(mock));

        let response = service
            .register(&make_request("flatbed", vec![]), None)
            .await
            .unwrap();

        assert_eq!(STUB_PLATE, response.plate);
        assert_eq!("flatbed", response.tow_type);
    }

    /// Scenario:
    /// The service is asked to update a unit's position
    /// Expectation:
    /// It delegates to the repository and returns Ok(())
    #[tokio::test]
    async fn when_update_position_should_delegate_to_repo() {
        let mut mock = MockTowUnitRepository::new();
        mock.expect_update_position()
            .return_once(|_, _, _, _| Ok(()));
        let service = TowUnitService::new(Arc::new(mock));

        let result = service.update_position(Uuid::new_v4(), Uuid::new_v4(), -34.6, -58.4).await;
        assert!(result.is_ok());
    }

    /// Scenario:
    /// A unit with an unknown tow type or capability
    /// Expectation:
    /// BadRequest, and the repository is never touched
    #[tokio::test]
    async fn when_register_with_invalid_input_should_bad_request() {
        let mut mock = MockTowUnitRepository::new();
        mock.expect_create().never();
        let service = TowUnitService::new(Arc::new(mock));

        let bad_type = service
            .register(&make_request("spaceship", vec![]), None)
            .await;
        assert!(matches!(bad_type, Err(AppError::BadRequest(_))));

        let bad_cap = service
            .register(&make_request("flatbed", vec!["teleport".to_string()]), None)
            .await;
        assert!(matches!(bad_cap, Err(AppError::BadRequest(_))));
    }

    // ── Helpers ──────────────────────────────────────────────────────────────────

    /// Builds a [`CreateTowUnitRequest`] with the given tow type and capabilities.
    fn make_request(tow_type: &str, capabilities: Vec<String>) -> CreateTowUnitRequest {
        CreateTowUnitRequest {
            plate: STUB_PLATE.to_string(),
            tow_type: tow_type.to_string(),
            capabilities,
            lat: -34.6,
            lon: -58.4,
        }
    }

    /// Builds a stored [`TowUnit`] stub for the given plate.
    fn make_unit(plate: &str) -> TowUnit {
        let stub_dt = Utc.timestamp_millis_opt(1705315800000).unwrap();
        TowUnit {
            id: Uuid::new_v4(),
            plate: plate.to_string(),
            tow_type: TowType::Flatbed,
            capabilities: vec![],
            lat: -34.6,
            lon: -58.4,
            status: UnitStatus::Available,
            operator_user_id: None,
            available: true,
            dttm_created: stub_dt,
            dttm_updated: stub_dt,
        }
    }

    /// Scenario:
    /// The service is asked to toggle a unit's availability
    /// Expectation:
    /// It delegates to the repository and returns Ok(())
    #[tokio::test]
    async fn when_set_available_should_delegate_to_repo() {
        let mut mock = MockTowUnitRepository::new();
        mock.expect_set_available()
            .return_once(|_, _| Ok(()));
        let service = TowUnitService::new(Arc::new(mock));

        let result = service.set_available(Uuid::new_v4(), false).await;
        assert!(result.is_ok());
    }
}

// End of File
