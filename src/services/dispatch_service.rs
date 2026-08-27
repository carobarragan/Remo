//! src/services/dispatch_service.rs
//! Business logic for the `dispatch` resource. Controllers depend on the trait, never the impl.

use std::sync::Arc;

use async_trait::async_trait;
use metrics::gauge;
use tracing::{debug, error, info, warn};
use uuid::Uuid;

use crate::enums::{
    dispatch_status_enum::DispatchStatus, drivetrain_enum::Drivetrain, fuel_type_enum::FuelType,
    role_enum::Role, transmission_enum::Transmission, vehicle_class_enum::VehicleClass,
};
use crate::{
    core::{access_scope::AccessScope, auth_user::AuthUser, errors::AppError},
    dtos::dispatch_dto::{
        CreateDispatchRequest, DispatchEventResponse, DispatchResponse, TransitionRequest,
    },
    models::dispatch_models::Dispatch,
    models::plate_models::Plate,
    models::vehicle_models::{NewVehicle, Vehicle},
    repositories::{
        dispatch_repository::DynDispatchRepository, vehicle_repository::DynVehicleRepository,
    },
};

/// Business logic for the `dispatch` resource.
#[cfg_attr(test, mockall::automock)]
#[async_trait]
pub trait DispatchServiceTrait: Send + Sync {
    /// Validates the plate and vehicle attributes and opens a new dispatch for the caller.
    /// # Errors
    /// [`AppError::BadRequest`] on invalid input; [`AppError::Database`] on failure.
    async fn create_dispatch(
        &self,
        request: &CreateDispatchRequest,
        scope: &AccessScope,
    ) -> Result<DispatchResponse, AppError>;

    /// Returns a dispatch by id within the caller's scope.
    /// # Errors
    /// [`AppError::NotFound`] if absent; [`AppError::Database`] on failure.
    async fn get_dispatch(
        &self,
        scope: &AccessScope,
        id: Uuid,
    ) -> Result<DispatchResponse, AppError>;

    /// Transitions a dispatch to a new state on behalf of the caller, recording the event.
    /// # Errors
    /// `BadRequest` (bad target), `Conflict` (illegal), `Forbidden` (role), `NotFound` (not visible).
    async fn transition(
        &self,
        caller: &AuthUser,
        id: Uuid,
        request: &TransitionRequest,
    ) -> Result<DispatchResponse, AppError>;

    /// Returns all dispatches, newest first, each enriched with its vehicle.
    /// # Errors
    /// [`AppError::Database`] on failure.
    async fn list_dispatches(&self) -> Result<Vec<DispatchResponse>, AppError>;

    /// Lists a dispatch's transition events within the caller's scope.
    /// # Errors
    /// [`AppError::NotFound`] if not visible; [`AppError::Database`] on failure.
    async fn list_events(
        &self,
        scope: &AccessScope,
        id: Uuid,
    ) -> Result<Vec<DispatchEventResponse>, AppError>;

    /// Returns completed dispatches for a tow operator, newest first.
    /// # Errors
    /// [`AppError::Database`] on failure.
    async fn find_by_operator(&self, operator_user_id: Uuid) -> Result<Vec<DispatchResponse>, AppError>;

    /// Returns the most recent active dispatch for a driver, if any.
    /// # Errors
    /// [`AppError::Database`] on failure.
    async fn find_active_for_driver(&self, user_id: Uuid) -> Result<Option<DispatchResponse>, AppError>;

    /// Returns dispatches requested by a driver, newest first.
    /// # Errors
    /// [`AppError::Database`] on failure.
    async fn find_by_driver(&self, user_id: Uuid) -> Result<Vec<DispatchResponse>, AppError>;
}

/// [`DispatchServiceTrait`] implementation over injected repositories.
pub struct DispatchService {
    dispatch_repository: DynDispatchRepository,
    vehicle_repository: DynVehicleRepository,
    offer_service: Option<crate::services::offer_service::DynOfferService>,
}

impl DispatchService {
    /// Creates a new dispatch service by injecting the repositories.
    #[must_use]
    pub fn new(
        dispatch_repository: DynDispatchRepository,
        vehicle_repository: DynVehicleRepository,
    ) -> Self {
        Self {
            dispatch_repository,
            vehicle_repository,
            offer_service: None,
        }
    }

    /// Injects the offer service so that `create_dispatch` auto-starts the offer cycle.
    #[must_use]
    pub fn with_offer_service(
        mut self,
        offer_service: crate::services::offer_service::DynOfferService,
    ) -> Self {
        self.offer_service = Some(offer_service);
        self
    }
}

/// DI alias for the router state.
pub type DynDispatchService = Arc<dyn DispatchServiceTrait + Send + Sync>;

#[async_trait]
impl DispatchServiceTrait for DispatchService {
    /// Validates the plate and vehicle attributes and opens a new dispatch.
    /// # Errors
    /// [`AppError::BadRequest`] on invalid input; [`AppError::Database`] on failure.
    async fn create_dispatch(
        &self,
        request: &CreateDispatchRequest,
        scope: &AccessScope,
    ) -> Result<DispatchResponse, AppError> {
        info!("create_dispatch - start plate={}", request.plate);
        // validate the input into a vehicle to persist
        let new_vehicle = match build_new_vehicle(request) {
            Ok(new_vehicle) => {
                debug!("create_dispatch - vehicle attributes valid, proceeding");
                new_vehicle
            }
            Err(e) => {
                warn!("create_dispatch - bad request while validating vehicle: {e:?}");
                return Err(e);
            }
        };
        // reject out-of-range coordinates before touching the database
        match validate_incident_location(request.incident_lat, request.incident_lon) {
            Ok(()) => debug!("create_dispatch - incident location valid, proceeding"),
            Err(e) => {
                warn!("create_dispatch - bad request: incident location out of range: {e:?}");
                return Err(e);
            }
        }
        // upsert the vehicle, link it to a driver caller, then open a dispatch for it
        let vehicle = match self.upsert_vehicle(&new_vehicle).await {
            Ok(vehicle) => vehicle,
            Err(e) => return Err(e),
        };
        match self.link_if_driver(scope, vehicle.id).await {
            Ok(()) => {}
            Err(e) => return Err(e),
        }
        let dispatch = match self
            .open_dispatch(vehicle.id, request.incident_lat, request.incident_lon, request.photos.clone())
            .await
        {
            Ok(dispatch) => dispatch,
            Err(e) => return Err(e),
        };
        info!("create_dispatch - completed id={}", dispatch.id);
        gauge!("dispatches_active").increment(1.0);
        // auto-start the offer cycle (best-effort: don't fail the dispatch)
        let mut cycle_started = false;
        match self.offer_service {
            Some(ref offer_service) => {
                match offer_service.start_cycle(dispatch.id).await {
                    Ok(()) => cycle_started = true,
                    Err(e) => warn!("create_dispatch - offer cycle failed to start: {e:?}"),
                }
            }
            None => {}
        }
        // reload the dispatch so the response reflects the status change from start_cycle
        let dispatch = match cycle_started {
            true => self.load_dispatch(scope, dispatch.id).await.unwrap_or(dispatch),
            false => dispatch,
        };
        Ok(DispatchResponse::from_parts(dispatch, vehicle))
    }

    /// Returns a dispatch by id within the caller's scope.
    /// # Errors
    /// [`AppError::NotFound`] if absent; [`AppError::Database`] on failure.
    async fn get_dispatch(
        &self,
        scope: &AccessScope,
        id: Uuid,
    ) -> Result<DispatchResponse, AppError> {
        info!("get_dispatch - start id={id}");
        // load the dispatch, then its vehicle
        let dispatch = match self.load_dispatch(scope, id).await {
            Ok(dispatch) => dispatch,
            Err(e) => return Err(e),
        };
        let vehicle = match self.load_vehicle(dispatch.vehicle_id).await {
            Ok(vehicle) => vehicle,
            Err(e) => return Err(e),
        };
        info!("get_dispatch - completed id={id}");
        Ok(DispatchResponse::from_parts(dispatch, vehicle))
    }

    async fn transition(
        &self,
        caller: &AuthUser,
        id: Uuid,
        request: &TransitionRequest,
    ) -> Result<DispatchResponse, AppError> {
        info!("transition - start id={id} to={}", request.to);
        // parse the target state
        let to = match DispatchStatus::parse(&request.to) {
            Ok(to) => to,
            Err(e) => {
                warn!(
                    "transition - bad request: unknown target `{}`: {e:?}",
                    request.to
                );
                return Err(AppError::BadRequest(format!("invalid target status: {e}")));
            }
        };
        // load the current dispatch within the caller's scope
        let current = match self.load_dispatch(&caller.access_scope(), id).await {
            Ok(current) => current,
            Err(e) => return Err(e),
        };
        // validate the transition is legal, then authorize the actor's role
        let next = match validate_transition(current.status, to) {
            Ok(next) => next,
            Err(e) => return Err(e),
        };
        match authorize_actor(caller, to) {
            Ok(()) => {}
            Err(e) => return Err(e),
        }
        // apply the change, recording the event, then respond
        let updated = match self
            .apply_transition(id, current.status, next, caller)
            .await
        {
            Ok(updated) => updated,
            Err(e) => return Err(e),
        };
        let vehicle = match self.load_vehicle(updated.vehicle_id).await {
            Ok(vehicle) => vehicle,
            Err(e) => return Err(e),
        };
        match updated.status.is_terminal() {
            true => gauge!("dispatches_active").decrement(1.0),
            false => {}
        }
        info!("transition - completed id={id} status={}", updated.status);
        Ok(DispatchResponse::from_parts(updated, vehicle))
    }

    async fn list_dispatches(&self) -> Result<Vec<DispatchResponse>, AppError> {
        info!("list_dispatches - start");
        let dispatches = self.dispatch_repository.find_all().await?;
        let mut results = Vec::with_capacity(dispatches.len());
        for dispatch in dispatches {
            let vehicle = self
                .vehicle_repository
                .find_by_id(dispatch.vehicle_id)
                .await?;
            results.push(DispatchResponse::from_parts(dispatch, vehicle));
        }
        info!("list_dispatches - completed count={}", results.len());
        Ok(results)
    }

    async fn list_events(
        &self,
        scope: &AccessScope,
        id: Uuid,
    ) -> Result<Vec<DispatchEventResponse>, AppError> {
        info!("list_events - start id={id}");
        // verify the dispatch is visible, then load its event trail
        match self.load_dispatch(scope, id).await {
            Ok(_) => {}
            Err(e) => return Err(e),
        }
        match self.dispatch_repository.find_events(id).await {
            Ok(events) => {
                info!("list_events - completed id={id} count={}", events.len());
                Ok(events
                    .into_iter()
                    .map(DispatchEventResponse::from)
                    .collect())
            }
            Err(e) => {
                error!("list_events - database error while loading events id={id}: {e:?}");
                Err(e)
            }
        }
    }

    async fn find_by_operator(&self, operator_user_id: Uuid) -> Result<Vec<DispatchResponse>, AppError> {
        info!("find_by_operator - start operator_user_id={operator_user_id}");
        let dispatches = self.dispatch_repository.find_by_operator(operator_user_id).await?;
        let mut results = Vec::with_capacity(dispatches.len());
        for dispatch in dispatches {
            let vehicle = self.vehicle_repository.find_by_id(dispatch.vehicle_id).await?;
            results.push(DispatchResponse::from_parts(dispatch, vehicle));
        }
        info!("find_by_operator - completed count={}", results.len());
        Ok(results)
    }

    async fn find_active_for_driver(&self, user_id: Uuid) -> Result<Option<DispatchResponse>, AppError> {
        info!(%user_id, "find_active_for_driver - start");
        let dispatch = self.dispatch_repository.find_active_for_driver(user_id).await?;
        let result = match dispatch {
            Some(d) => {
                let vehicle = self.vehicle_repository.find_by_id(d.vehicle_id).await?;
                Some(DispatchResponse::from_parts(d, vehicle))
            }
            None => None,
        };
        info!(%user_id, found = result.is_some(), "find_active_for_driver - completed");
        Ok(result)
    }

    async fn find_by_driver(&self, user_id: Uuid) -> Result<Vec<DispatchResponse>, AppError> {
        info!(%user_id, "find_by_driver - start");
        let dispatches = self.dispatch_repository.find_by_requester(user_id).await?;
        let mut results = Vec::with_capacity(dispatches.len());
        for dispatch in dispatches {
            let vehicle = self.vehicle_repository.find_by_id(dispatch.vehicle_id).await?;
            results.push(DispatchResponse::from_parts(dispatch, vehicle));
        }
        info!(%user_id, count = results.len(), "find_by_driver - completed");
        Ok(results)
    }
}

/// Private methods — each a single step of the public orchestrators above.
impl DispatchService {
    /// Upserts the vehicle by plate.
    /// # Errors
    /// [`AppError::Database`] if the statement fails.
    async fn upsert_vehicle(&self, new_vehicle: &NewVehicle) -> Result<Vehicle, AppError> {
        match self.vehicle_repository.upsert(new_vehicle).await {
            Ok(vehicle) => Ok(vehicle),
            Err(e) => {
                error!("upsert_vehicle - database error while upserting vehicle: {e:?}");
                Err(e)
            }
        }
    }

    /// Links the vehicle to the caller as owner when the scope is a driver (no-op otherwise).
    /// # Errors
    /// [`AppError::Database`] if the link statement fails.
    async fn link_if_driver(&self, scope: &AccessScope, vehicle_id: Uuid) -> Result<(), AppError> {
        match scope {
            AccessScope::Driver { user_id } => {
                match self
                    .vehicle_repository
                    .link_owner(*user_id, vehicle_id)
                    .await
                {
                    Ok(()) => Ok(()),
                    Err(e) => {
                        error!("link_if_driver - database error while linking owner: {e:?}");
                        Err(e)
                    }
                }
            }
            AccessScope::Unrestricted | AccessScope::Organization { .. } => Ok(()),
        }
    }

    /// Opens a new dispatch for the given vehicle at the incident location.
    /// # Errors
    /// [`AppError::Database`] if the insert fails.
    async fn open_dispatch(
        &self,
        vehicle_id: Uuid,
        incident_lat: f64,
        incident_lon: f64,
        photos: Option<serde_json::Value>,
    ) -> Result<Dispatch, AppError> {
        match self
            .dispatch_repository
            .create(vehicle_id, incident_lat, incident_lon, photos)
            .await
        {
            Ok(dispatch) => Ok(dispatch),
            Err(e) => {
                error!("open_dispatch - database error while inserting dispatch: {e:?}");
                Err(e)
            }
        }
    }

    /// Loads a dispatch by id within the caller's scope.
    /// # Errors
    /// [`AppError::NotFound`] if absent; [`AppError::Database`] on query failure.
    async fn load_dispatch(&self, scope: &AccessScope, id: Uuid) -> Result<Dispatch, AppError> {
        match self.dispatch_repository.find_by_id(scope, id).await {
            Ok(dispatch) => Ok(dispatch),
            Err(e) => {
                match &e {
                    AppError::NotFound(_) => warn!("load_dispatch - not found id={id}: {e:?}"),
                    _ => error!("load_dispatch - database error id={id}: {e:?}"),
                }
                Err(e)
            }
        }
    }

    /// Loads the vehicle a dispatch points at.
    /// # Errors
    /// [`AppError::NotFound`] if absent; [`AppError::Database`] on query failure.
    async fn load_vehicle(&self, vehicle_id: Uuid) -> Result<Vehicle, AppError> {
        match self.vehicle_repository.find_by_id(vehicle_id).await {
            Ok(vehicle) => Ok(vehicle),
            Err(e) => {
                error!("load_vehicle - database error loading vehicle_id={vehicle_id}: {e:?}");
                Err(e)
            }
        }
    }

    /// Applies the status change and records the transition event.
    /// # Errors
    /// [`AppError::Database`] if the update or the event insert fails.
    async fn apply_transition(
        &self,
        id: Uuid,
        from: DispatchStatus,
        to: DispatchStatus,
        caller: &AuthUser,
    ) -> Result<Dispatch, AppError> {
        let updated = match self.dispatch_repository.set_status(id, to).await {
            Ok(updated) => updated,
            Err(e) => {
                error!("apply_transition - database error while setting status: {e:?}");
                return Err(e);
            }
        };
        let actor_role = actor_role_for(caller, to);
        match self
            .dispatch_repository
            .append_event(id, from, to, caller.user_id, actor_role)
            .await
        {
            Ok(()) => Ok(updated),
            Err(e) => {
                error!("apply_transition - database error while recording event: {e:?}");
                Err(e)
            }
        }
    }
}

/// Validates the request's plate and attributes into a [`NewVehicle`].
/// # Errors
/// [`AppError::BadRequest`] if the plate or any attribute is invalid.
fn build_new_vehicle(request: &CreateDispatchRequest) -> Result<NewVehicle, AppError> {
    let plate = match Plate::parse(&request.plate) {
        Ok(plate) => plate,
        Err(e) => return Err(AppError::BadRequest(format!("invalid plate: {e}"))),
    };
    let class = match VehicleClass::parse(&request.class) {
        Ok(class) => class,
        Err(e) => return Err(AppError::BadRequest(format!("invalid class: {e}"))),
    };
    let fuel = match FuelType::parse(&request.fuel) {
        Ok(fuel) => fuel,
        Err(e) => return Err(AppError::BadRequest(format!("invalid fuel: {e}"))),
    };
    let drivetrain = match Drivetrain::parse(&request.drivetrain) {
        Ok(drivetrain) => drivetrain,
        Err(e) => return Err(AppError::BadRequest(format!("invalid drivetrain: {e}"))),
    };
    let transmission = match Transmission::parse(&request.transmission) {
        Ok(transmission) => transmission,
        Err(e) => return Err(AppError::BadRequest(format!("invalid transmission: {e}"))),
    };
    Ok(NewVehicle {
        plate: plate.normalized().to_string(),
        class,
        fuel,
        drivetrain,
        transmission,
        low_clearance: request.low_clearance,
    })
}

/// Validates the incident coordinates fall within WGS84 range.
/// # Errors
/// [`AppError::BadRequest`] if latitude or longitude is out of range.
fn validate_incident_location(lat: f64, lon: f64) -> Result<(), AppError> {
    match (-90.0..=90.0).contains(&lat) && (-180.0..=180.0).contains(&lon) {
        true => Ok(()),
        false => Err(AppError::BadRequest(
            "incident lat/lon out of range".to_string(),
        )),
    }
}

/// Validates that `to` is a legal successor of `from`.
/// # Errors
/// [`AppError::Conflict`] if the transition is illegal.
fn validate_transition(
    from: DispatchStatus,
    to: DispatchStatus,
) -> Result<DispatchStatus, AppError> {
    match from.transition_to(to) {
        Ok(next) => Ok(next),
        Err(e) => {
            warn!("validate_transition - illegal transition: {e:?}");
            Err(AppError::Conflict(format!("illegal transition: {e}")))
        }
    }
}

/// Checks the caller holds a role authorized to move a dispatch into `to`.
/// # Errors
/// [`AppError::Forbidden`] if none of the caller's roles may perform it.
fn authorize_actor(caller: &AuthUser, to: DispatchStatus) -> Result<(), AppError> {
    let allowed = to.authorized_roles();
    match caller.roles.iter().any(|role| allowed.contains(role)) {
        true => Ok(()),
        false => {
            warn!("authorize_actor - forbidden: caller role may not move to {to}");
            Err(AppError::Forbidden(
                "your role may not perform this transition".to_string(),
            ))
        }
    }
}

/// Picks the caller's role that authorizes the transition, for the event record.
fn actor_role_for(caller: &AuthUser, to: DispatchStatus) -> Role {
    let allowed = to.authorized_roles();
    caller
        .roles
        .iter()
        .copied()
        .find(|role| allowed.contains(role))
        .unwrap_or(Role::Dispatcher)
}

// ─── Tests ───────────────────────────────────────────────────────────────────

/// Unit test cases
#[cfg(test)]
mod tests {
    use super::*;
    use crate::enums::dispatch_status_enum::DispatchStatus;
    use crate::models::dispatch_models::{Dispatch, DispatchEvent};
    use crate::models::vehicle_models::Vehicle;
    use crate::repositories::dispatch_repository::MockDispatchRepository;
    use crate::repositories::vehicle_repository::MockVehicleRepository;
    use chrono::{TimeZone, Utc};

    const STUB_DTTM_MS: i64 = 1705315800000;
    const STUB_VALID_PLATE: &str = "AB123CD";
    const STUB_INVALID_PLATE: &str = "!!!";
    const STUB_STATUS: &str = "requested";

    // ── create_dispatch ─────────────────────────────────────────────────────────

    /// Scenario:
    /// A valid request opens a dispatch
    /// Expectation:
    /// Vehicle is upserted, dispatch created, response nests the vehicle
    #[tokio::test]
    async fn when_create_dispatch_with_valid_request_should_return_response() {
        let mut vehicles = MockVehicleRepository::new();
        vehicles
            .expect_upsert()
            .return_once(|req| Ok(make_vehicle(&req.plate)));
        // an unrestricted (dispatcher) caller does not link ownership
        vehicles.expect_link_owner().never();
        let mut dispatches = MockDispatchRepository::new();
        dispatches
            .expect_create()
            .return_once(|vid, _, _, _| Ok(make_dispatch(vid)));
        let service = DispatchService::new(Arc::new(dispatches), Arc::new(vehicles));

        let response = service
            .create_dispatch(&make_request(STUB_VALID_PLATE), &AccessScope::Unrestricted)
            .await
            .unwrap();

        assert_eq!(STUB_VALID_PLATE, response.vehicle.plate);
        assert_eq!(STUB_STATUS, response.status);
    }

    /// Scenario:
    /// A driver opens a dispatch
    /// Expectation:
    /// The vehicle is linked to the driver as owner
    #[tokio::test]
    async fn when_create_dispatch_as_driver_should_link_owner() {
        let user_id = Uuid::new_v4();
        let mut vehicles = MockVehicleRepository::new();
        vehicles
            .expect_upsert()
            .return_once(|req| Ok(make_vehicle(&req.plate)));
        vehicles
            .expect_link_owner()
            .times(1)
            .returning(|_, _| Ok(()));
        let mut dispatches = MockDispatchRepository::new();
        dispatches
            .expect_create()
            .return_once(|vid, _, _, _| Ok(make_dispatch(vid)));
        let service = DispatchService::new(Arc::new(dispatches), Arc::new(vehicles));

        let response = service
            .create_dispatch(
                &make_request(STUB_VALID_PLATE),
                &AccessScope::Driver { user_id },
            )
            .await
            .unwrap();

        assert_eq!(STUB_VALID_PLATE, response.vehicle.plate);
    }

    /// Scenario:
    /// An invalid plate is submitted
    /// Expectation:
    /// BadRequest, and neither repository is touched
    #[tokio::test]
    async fn when_create_dispatch_with_invalid_plate_should_fail_without_repo_calls() {
        let mut vehicles = MockVehicleRepository::new();
        vehicles.expect_upsert().never();
        let mut dispatches = MockDispatchRepository::new();
        dispatches.expect_create().never();
        let service = DispatchService::new(Arc::new(dispatches), Arc::new(vehicles));

        let result = service
            .create_dispatch(
                &make_request(STUB_INVALID_PLATE),
                &AccessScope::Unrestricted,
            )
            .await;

        assert!(matches!(result, Err(AppError::BadRequest(_))));
    }

    /// Scenario:
    /// A request carries an out-of-range incident latitude
    /// Expectation:
    /// BadRequest, and neither repository is touched
    #[tokio::test]
    async fn when_create_dispatch_with_invalid_location_should_fail_without_repo_calls() {
        let mut vehicles = MockVehicleRepository::new();
        vehicles.expect_upsert().never();
        let mut dispatches = MockDispatchRepository::new();
        dispatches.expect_create().never();
        let service = DispatchService::new(Arc::new(dispatches), Arc::new(vehicles));

        let mut request = make_request(STUB_VALID_PLATE);
        request.incident_lat = 91.0;

        let result = service
            .create_dispatch(&request, &AccessScope::Unrestricted)
            .await;

        assert!(matches!(result, Err(AppError::BadRequest(_))));
    }

    // ── get_dispatch ────────────────────────────────────────────────────────────

    /// Scenario:
    /// A missing dispatch is requested by id
    /// Expectation:
    /// NotFound is propagated and the vehicle repository is never touched
    #[tokio::test]
    async fn when_get_dispatch_and_repo_returns_not_found_should_propagate() {
        let mut dispatches = MockDispatchRepository::new();
        dispatches
            .expect_find_by_id()
            .return_once(|_, id| Err(AppError::NotFound(format!("dispatch `{id}` not found"))));
        let mut vehicles = MockVehicleRepository::new();
        vehicles.expect_find_by_id().never();
        let service = DispatchService::new(Arc::new(dispatches), Arc::new(vehicles));

        let result = service
            .get_dispatch(&AccessScope::Unrestricted, Uuid::new_v4())
            .await;

        assert!(matches!(result, Err(AppError::NotFound(_))));
    }

    // ── transition ──────────────────────────────────────────────────────────────

    /// Scenario:
    /// A tow operator advances a requested dispatch to assigned
    /// Expectation:
    /// The status is updated, an event is recorded, and the response reflects it
    #[tokio::test]
    async fn when_tow_operator_transitions_should_advance_and_record() {
        let mut dispatches = MockDispatchRepository::new();
        dispatches
            .expect_find_by_id()
            .return_once(|_, _| Ok(make_dispatch_in(DispatchStatus::Requested)));
        dispatches
            .expect_set_status()
            .return_once(|_, to| Ok(make_dispatch_in(to)));
        dispatches
            .expect_append_event()
            .times(1)
            .returning(|_, _, _, _, _| Ok(()));
        let mut vehicles = MockVehicleRepository::new();
        vehicles
            .expect_find_by_id()
            .return_once(|_| Ok(make_vehicle(STUB_VALID_PLATE)));
        let service = DispatchService::new(Arc::new(dispatches), Arc::new(vehicles));

        let response = service
            .transition(
                &make_caller(Role::TowOperator),
                Uuid::new_v4(),
                &make_transition("assigned"),
            )
            .await
            .unwrap();

        assert_eq!("assigned", response.status);
    }

    /// Scenario:
    /// A driver attempts a transition reserved for the tow operator
    /// Expectation:
    /// Forbidden, and nothing is written
    #[tokio::test]
    async fn when_wrong_role_transitions_should_be_forbidden() {
        let mut dispatches = MockDispatchRepository::new();
        dispatches
            .expect_find_by_id()
            .return_once(|_, _| Ok(make_dispatch_in(DispatchStatus::Requested)));
        dispatches.expect_set_status().never();
        dispatches.expect_append_event().never();
        let vehicles = MockVehicleRepository::new();
        let service = DispatchService::new(Arc::new(dispatches), Arc::new(vehicles));

        let result = service
            .transition(
                &make_caller(Role::Driver),
                Uuid::new_v4(),
                &make_transition("assigned"),
            )
            .await;

        assert!(matches!(result, Err(AppError::Forbidden(_))));
    }

    /// Scenario:
    /// A tow operator requests an illegal jump (requested → delivered)
    /// Expectation:
    /// Conflict, and nothing is written
    #[tokio::test]
    async fn when_transition_is_illegal_should_conflict() {
        let mut dispatches = MockDispatchRepository::new();
        dispatches
            .expect_find_by_id()
            .return_once(|_, _| Ok(make_dispatch_in(DispatchStatus::Requested)));
        dispatches.expect_set_status().never();
        let vehicles = MockVehicleRepository::new();
        let service = DispatchService::new(Arc::new(dispatches), Arc::new(vehicles));

        let result = service
            .transition(
                &make_caller(Role::TowOperator),
                Uuid::new_v4(),
                &make_transition("delivered"),
            )
            .await;

        assert!(matches!(result, Err(AppError::Conflict(_))));
    }

    // ── list_events ─────────────────────────────────────────────────────────────

    /// Scenario:
    /// A visible dispatch with one recorded event is queried
    /// Expectation:
    /// Its event trail is returned
    #[tokio::test]
    async fn when_listing_events_should_return_the_trail() {
        let mut dispatches = MockDispatchRepository::new();
        dispatches
            .expect_find_by_id()
            .return_once(|_, _| Ok(make_dispatch_in(DispatchStatus::Assigned)));
        dispatches
            .expect_find_events()
            .return_once(|id| Ok(vec![make_event(id)]));
        let vehicles = MockVehicleRepository::new();
        let service = DispatchService::new(Arc::new(dispatches), Arc::new(vehicles));

        let events = service
            .list_events(&AccessScope::Unrestricted, Uuid::new_v4())
            .await
            .unwrap();

        assert_eq!(1, events.len());
    }

    // ── Helpers ──────────────────────────────────────────────────────────────────

    /// Builds a valid [`CreateDispatchRequest`] for the given plate.
    fn make_request(plate: &str) -> CreateDispatchRequest {
        CreateDispatchRequest {
            plate: plate.to_string(),
            class: "car".to_string(),
            fuel: "combustion".to_string(),
            drivetrain: "fwd".to_string(),
            transmission: "manual".to_string(),
            low_clearance: false,
            incident_lat: -34.6,
            incident_lon: -58.4,
            photos: None,
        }
    }

    /// Builds a stored [`Vehicle`] stub for the given plate.
    fn make_vehicle(plate: &str) -> Vehicle {
        let stub_dt = Utc.timestamp_millis_opt(STUB_DTTM_MS).unwrap();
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

    /// Builds a [`Dispatch`] stub in the requested state for the given vehicle.
    fn make_dispatch(vehicle_id: Uuid) -> Dispatch {
        let stub_dt = Utc.timestamp_millis_opt(STUB_DTTM_MS).unwrap();
        Dispatch {
            id: Uuid::new_v4(),
            vehicle_id,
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

    /// Builds a [`Dispatch`] stub in the given status.
    fn make_dispatch_in(status: DispatchStatus) -> Dispatch {
        let stub_dt = Utc.timestamp_millis_opt(STUB_DTTM_MS).unwrap();
        Dispatch {
            id: Uuid::new_v4(),
            vehicle_id: Uuid::new_v4(),
            status,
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

    /// Builds an [`AuthUser`] caller holding the given role.
    fn make_caller(role: Role) -> AuthUser {
        AuthUser {
            user_id: Uuid::new_v4(),
            roles: vec![role],
        }
    }

    /// Builds a [`TransitionRequest`] targeting the given status text.
    fn make_transition(to: &str) -> TransitionRequest {
        TransitionRequest { to: to.to_string() }
    }

    /// Builds a [`DispatchEvent`] stub for the given dispatch.
    fn make_event(dispatch_id: Uuid) -> DispatchEvent {
        let stub_dt = Utc.timestamp_millis_opt(STUB_DTTM_MS).unwrap();
        DispatchEvent {
            id: Uuid::new_v4(),
            dispatch_id,
            from_status: DispatchStatus::Requested,
            to_status: DispatchStatus::Assigned,
            actor_id: Uuid::new_v4(),
            actor_role: Role::TowOperator,
            dttm_created: stub_dt,
        }
    }
}

// End of File
