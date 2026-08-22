//! src/services/matching_service.rs
//! Matching for the `dispatch` resource: rank the compatible tow units for a dispatch by ETA.

use std::collections::BTreeSet;
use std::sync::Arc;
use std::time::Instant;

use async_trait::async_trait;
use tracing::{debug, error, info, warn};
use uuid::Uuid;

use crate::{
    core::{access_scope::AccessScope, errors::AppError},
    dtos::matching_dto::CandidateResponse,
    enums::{
        capability_enum::Capability,
        dispatch_status_enum::DispatchStatus,
        tow_type_enum::TowType,
    },
    models::{dispatch_models::Dispatch, geo_models::Coord, tow_unit_models::TowUnit},
    repositories::{
        dispatch_repository::DynDispatchRepository, tow_unit_repository::DynTowUnitRepository,
        vehicle_repository::DynVehicleRepository,
    },
    services::route_engine::{DynRouteEngine, haversine_km},
};

/// Matching logic for the `dispatch` resource.
#[cfg_attr(test, mockall::automock)]
#[async_trait]
pub trait MatchingServiceTrait: Send + Sync {
    /// Ranks the available tow units that fit a dispatch, closest ETA first.
    /// # Errors
    /// [`AppError::NotFound`] if the dispatch is not visible; [`AppError::Database`] on failure.
    async fn candidates(
        &self,
        scope: &AccessScope,
        dispatch_id: Uuid,
    ) -> Result<Vec<CandidateResponse>, AppError>;
}

/// DI alias for the router state.
pub type DynMatchingService = Arc<dyn MatchingServiceTrait + Send + Sync>;

/// [`MatchingServiceTrait`] implementation over injected repositories and a route engine.
pub struct MatchingService {
    dispatch_repository: DynDispatchRepository,
    vehicle_repository: DynVehicleRepository,
    tow_unit_repository: DynTowUnitRepository,
    route_engine: DynRouteEngine,
}

impl MatchingService {
    /// Creates a new matching service by injecting the repositories and the route engine.
    #[must_use]
    pub fn new(
        dispatch_repository: DynDispatchRepository,
        vehicle_repository: DynVehicleRepository,
        tow_unit_repository: DynTowUnitRepository,
        route_engine: DynRouteEngine,
    ) -> Self {
        Self {
            dispatch_repository,
            vehicle_repository,
            tow_unit_repository,
            route_engine,
        }
    }
}

#[async_trait]
impl MatchingServiceTrait for MatchingService {
    async fn candidates(
        &self,
        scope: &AccessScope,
        dispatch_id: Uuid,
    ) -> Result<Vec<CandidateResponse>, AppError> {
        let started = Instant::now();
        info!(%dispatch_id, "candidates - start");
        // load the dispatch within the caller's scope
        let dispatch = match self
            .dispatch_repository
            .find_by_id(scope, dispatch_id)
            .await
        {
            Ok(dispatch) => dispatch,
            Err(e) => {
                match &e {
                    AppError::NotFound(_) => {
                        warn!("candidates - dispatch not visible id={dispatch_id}: {e:?}");
                    }
                    _ => error!(
                        "candidates - database error loading dispatch id={dispatch_id}: {e:?}"
                    ),
                }
                return Err(e);
            }
        };
        // matching only makes sense for dispatches still awaiting assignment
        match dispatch.status == DispatchStatus::Requested {
            true => {}
            false => {
                warn!(
                    "candidates - dispatch {dispatch_id} has status `{}`, expected `requested`",
                    dispatch.status
                );
                return Err(AppError::Conflict(format!(
                    "dispatch `{dispatch_id}` is `{}`, candidates require `requested`",
                    dispatch.status
                )));
            }
        }
        // the incident location is required to rank by ETA
        let incident = match incident_coord(&dispatch) {
            Ok(incident) => incident,
            Err(e) => {
                error!("candidates - dispatch missing incident location id={dispatch_id}: {e:?}");
                return Err(e);
            }
        };
        // load the vehicle to derive its compatibility requirements
        let vehicle = match self
            .vehicle_repository
            .find_by_id(dispatch.vehicle_id)
            .await
        {
            Ok(vehicle) => vehicle,
            Err(e) => {
                error!(
                    "candidates - database error loading vehicle id={}: {e:?}",
                    dispatch.vehicle_id
                );
                return Err(e);
            }
        };
        let required = vehicle.required_tow_types();
        let needed = vehicle.capabilities_needed();
        // load available units and keep only the compatible ones (hard filter)
        let available = match self.tow_unit_repository.find_available().await {
            Ok(available) => available,
            Err(e) => {
                error!("candidates - database error loading available units: {e:?}");
                return Err(e);
            }
        };
        let compatible: Vec<TowUnit> = available
            .into_iter()
            .filter(|unit| is_compatible(unit, &required, &needed))
            .collect();
        debug!(
            "candidates - {} compatible unit(s) after filter",
            compatible.len()
        );
        // no compatible unit is a valid answer, not an error
        match compatible.is_empty() {
            true => {
                info!(%dispatch_id, count = 0, duration_ms = started.elapsed().as_millis() as u64, "candidates - completed");
                return Ok(Vec::new());
            }
            false => {}
        }
        // one batch ETA call for the compatible units, then rank
        let origins: Vec<Coord> = compatible
            .iter()
            .map(|unit| Coord::new(unit.lat, unit.lon))
            .collect();
        let etas = match self.route_engine.etas(&origins, incident).await {
            Ok(etas) => etas,
            Err(e) => {
                error!("candidates - route engine error: {e:?}");
                return Err(e);
            }
        };
        match compatible.len() == etas.len() {
            true => {}
            false => {
                error!(
                    "candidates - length mismatch: {} units vs {} ETAs",
                    compatible.len(),
                    etas.len()
                );
                return Err(AppError::Internal(format!(
                    "route engine returned {} ETAs for {} units",
                    etas.len(),
                    compatible.len()
                )));
            }
        }
        let ranked = rank_candidates(compatible, etas, &origins, incident);
        info!(
            %dispatch_id,
            count = ranked.len(),
            duration_ms = started.elapsed().as_millis() as u64,
            "candidates - completed"
        );
        Ok(ranked)
    }
}

/// Extracts the incident coordinate a dispatch was created with.
/// # Errors
/// [`AppError::Internal`] if the dispatch has no stored incident location.
fn incident_coord(dispatch: &Dispatch) -> Result<Coord, AppError> {
    match (dispatch.incident_lat, dispatch.incident_lon) {
        (Some(lat), Some(lon)) => Ok(Coord::new(lat, lon)),
        _ => Err(AppError::Internal(format!(
            "dispatch `{}` has no incident location",
            dispatch.id
        ))),
    }
}

/// True when the unit's equipment and capabilities cover what the vehicle needs.
fn is_compatible(
    unit: &TowUnit,
    required_tow_types: &BTreeSet<TowType>,
    capabilities_needed: &BTreeSet<Capability>,
) -> bool {
    let type_ok = required_tow_types.contains(&unit.tow_type);
    let caps_ok = capabilities_needed
        .iter()
        .all(|needed| unit.capabilities.iter().any(|have| have == needed.as_str()));
    type_ok && caps_ok
}

/// Pairs each unit with its ETA and distance, then returns them sorted by ETA ascending.
fn rank_candidates(
    units: Vec<TowUnit>,
    etas: Vec<f64>,
    origins: &[Coord],
    destination: Coord,
) -> Vec<CandidateResponse> {
    let mut paired: Vec<(TowUnit, f64, f64)> = units
        .into_iter()
        .zip(etas)
        .enumerate()
        .map(|(i, (unit, eta))| {
            let dist = haversine_km(origins[i], destination);
            (unit, eta, dist)
        })
        .collect();
    paired.sort_by(|a, b| a.1.total_cmp(&b.1));
    paired
        .into_iter()
        .map(|(unit, eta, dist)| CandidateResponse::from_parts(unit, eta, dist))
        .collect()
}

// ─── Tests ───────────────────────────────────────────────────────────────────

/// Unit test cases
#[cfg(test)]
mod tests {
    use super::*;
    use crate::enums::{
        drivetrain_enum::Drivetrain, fuel_type_enum::FuelType, transmission_enum::Transmission,
        unit_status_enum::UnitStatus, vehicle_class_enum::VehicleClass,
    };
    use crate::models::dispatch_models::Dispatch;
    use crate::models::vehicle_models::Vehicle;
    use crate::repositories::dispatch_repository::MockDispatchRepository;
    use crate::repositories::tow_unit_repository::MockTowUnitRepository;
    use crate::repositories::vehicle_repository::MockVehicleRepository;
    use crate::services::route_engine::MockRouteEngine;
    use chrono::{TimeZone, Utc};

    const STUB_DTTM_MS: i64 = 1705315800000;

    // ── candidates ───────────────────────────────────────────────────────────────

    /// Scenario:
    /// Two compatible flatbed units, one with a smaller ETA
    /// Expectation:
    /// Both are returned, the smaller-ETA unit first
    #[tokio::test]
    async fn when_candidates_should_rank_by_eta() {
        let mut dispatches = MockDispatchRepository::new();
        dispatches
            .expect_find_by_id()
            .return_once(|_, _| Ok(make_dispatch(Uuid::new_v4())));
        let mut vehicles = MockVehicleRepository::new();
        vehicles.expect_find_by_id().return_once(|_| {
            Ok(make_vehicle(
                FuelType::Combustion,
                Drivetrain::Fwd,
                Transmission::Manual,
            ))
        });
        let unit_a = make_unit(TowType::Flatbed, vec![]);
        let unit_b = make_unit(TowType::Flatbed, vec![]);
        let (id_a, id_b) = (unit_a.id, unit_b.id);
        let mut units = MockTowUnitRepository::new();
        units
            .expect_find_available()
            .return_once(move || Ok(vec![unit_a, unit_b]));
        let mut engine = MockRouteEngine::new();
        engine
            .expect_etas()
            .return_once(|_, _| Ok(vec![300.0, 100.0]));
        let service = MatchingService::new(
            Arc::new(dispatches),
            Arc::new(vehicles),
            Arc::new(units),
            Arc::new(engine),
        );

        let result = service
            .candidates(&AccessScope::Unrestricted, Uuid::new_v4())
            .await
            .unwrap();

        assert_eq!(2, result.len());
        assert_eq!(id_b, result[0].unit_id);
        assert_eq!(100, result[0].eta_seconds);
        assert_eq!(id_a, result[1].unit_id);
    }

    /// Scenario:
    /// A plain car (needs flatbed/wheel-lift) and a motorcycle-only unit
    /// Expectation:
    /// The motorcycle unit is filtered out; only the flatbed remains
    #[tokio::test]
    async fn when_unit_is_incompatible_should_be_filtered_out() {
        let mut dispatches = MockDispatchRepository::new();
        dispatches
            .expect_find_by_id()
            .return_once(|_, _| Ok(make_dispatch(Uuid::new_v4())));
        let mut vehicles = MockVehicleRepository::new();
        vehicles.expect_find_by_id().return_once(|_| {
            Ok(make_vehicle(
                FuelType::Combustion,
                Drivetrain::Fwd,
                Transmission::Manual,
            ))
        });
        let mut units = MockTowUnitRepository::new();
        units.expect_find_available().return_once(|| {
            Ok(vec![
                make_unit(TowType::Motorcycle, vec![]),
                make_unit(TowType::Flatbed, vec![]),
            ])
        });
        let mut engine = MockRouteEngine::new();
        engine.expect_etas().return_once(|_, _| Ok(vec![120.0]));
        let service = MatchingService::new(
            Arc::new(dispatches),
            Arc::new(vehicles),
            Arc::new(units),
            Arc::new(engine),
        );

        let result = service
            .candidates(&AccessScope::Unrestricted, Uuid::new_v4())
            .await
            .unwrap();

        assert_eq!(1, result.len());
        assert_eq!("flatbed", result[0].tow_type);
    }

    /// Scenario:
    /// An EV needs ev_certified; one flatbed lacks it, one has it
    /// Expectation:
    /// The unit missing the capability is filtered out
    #[tokio::test]
    async fn when_capability_missing_should_be_filtered_out() {
        let mut dispatches = MockDispatchRepository::new();
        dispatches
            .expect_find_by_id()
            .return_once(|_, _| Ok(make_dispatch(Uuid::new_v4())));
        let mut vehicles = MockVehicleRepository::new();
        vehicles.expect_find_by_id().return_once(|_| {
            Ok(make_vehicle(
                FuelType::Electric,
                Drivetrain::Awd,
                Transmission::Automatic,
            ))
        });
        let mut units = MockTowUnitRepository::new();
        units.expect_find_available().return_once(|| {
            Ok(vec![
                make_unit(TowType::Flatbed, vec![]),
                make_unit(TowType::Flatbed, vec!["ev_certified".to_string()]),
            ])
        });
        let mut engine = MockRouteEngine::new();
        engine.expect_etas().return_once(|_, _| Ok(vec![90.0]));
        let service = MatchingService::new(
            Arc::new(dispatches),
            Arc::new(vehicles),
            Arc::new(units),
            Arc::new(engine),
        );

        let result = service
            .candidates(&AccessScope::Unrestricted, Uuid::new_v4())
            .await
            .unwrap();

        assert_eq!(1, result.len());
    }

    /// Scenario:
    /// No available unit fits the vehicle
    /// Expectation:
    /// An empty list is returned and the route engine is never called
    #[tokio::test]
    async fn when_no_compatible_units_should_return_empty() {
        let mut dispatches = MockDispatchRepository::new();
        dispatches
            .expect_find_by_id()
            .return_once(|_, _| Ok(make_dispatch(Uuid::new_v4())));
        let mut vehicles = MockVehicleRepository::new();
        vehicles.expect_find_by_id().return_once(|_| {
            Ok(make_vehicle(
                FuelType::Combustion,
                Drivetrain::Fwd,
                Transmission::Manual,
            ))
        });
        let mut units = MockTowUnitRepository::new();
        units
            .expect_find_available()
            .return_once(|| Ok(vec![make_unit(TowType::Motorcycle, vec![])]));
        let mut engine = MockRouteEngine::new();
        engine.expect_etas().never();
        let service = MatchingService::new(
            Arc::new(dispatches),
            Arc::new(vehicles),
            Arc::new(units),
            Arc::new(engine),
        );

        let result = service
            .candidates(&AccessScope::Unrestricted, Uuid::new_v4())
            .await
            .unwrap();

        assert!(result.is_empty());
    }

    /// Scenario:
    /// The dispatch has a status other than Requested
    /// Expectation:
    /// A Conflict error is returned
    #[tokio::test]
    async fn when_dispatch_not_requested_should_return_conflict() {
        let mut dispatches = MockDispatchRepository::new();
        dispatches.expect_find_by_id().return_once(|_, _| {
            let mut d = make_dispatch(Uuid::new_v4());
            d.status = crate::enums::dispatch_status_enum::DispatchStatus::Assigned;
            Ok(d)
        });
        let mut vehicles = MockVehicleRepository::new();
        vehicles.expect_find_by_id().never();
        let mut units = MockTowUnitRepository::new();
        units.expect_find_available().never();
        let mut engine = MockRouteEngine::new();
        engine.expect_etas().never();
        let service = MatchingService::new(
            Arc::new(dispatches),
            Arc::new(vehicles),
            Arc::new(units),
            Arc::new(engine),
        );

        let result = service
            .candidates(&AccessScope::Unrestricted, Uuid::new_v4())
            .await;

        assert!(matches!(result, Err(AppError::Conflict(_))));
    }

    /// Scenario:
    /// The dispatch is not visible to the caller
    /// Expectation:
    /// NotFound is propagated and nothing else is loaded
    #[tokio::test]
    async fn when_dispatch_not_visible_should_propagate_not_found() {
        let mut dispatches = MockDispatchRepository::new();
        dispatches
            .expect_find_by_id()
            .return_once(|_, id| Err(AppError::NotFound(format!("dispatch `{id}` not found"))));
        let mut vehicles = MockVehicleRepository::new();
        vehicles.expect_find_by_id().never();
        let mut units = MockTowUnitRepository::new();
        units.expect_find_available().never();
        let mut engine = MockRouteEngine::new();
        engine.expect_etas().never();
        let service = MatchingService::new(
            Arc::new(dispatches),
            Arc::new(vehicles),
            Arc::new(units),
            Arc::new(engine),
        );

        let result = service
            .candidates(&AccessScope::Unrestricted, Uuid::new_v4())
            .await;

        assert!(matches!(result, Err(AppError::NotFound(_))));
    }

    /// Scenario:
    /// The dispatch has no stored incident location
    /// Expectation:
    /// Internal error, and neither vehicle nor units are loaded
    #[tokio::test]
    async fn when_dispatch_has_no_location_should_be_internal_error() {
        let mut dispatches = MockDispatchRepository::new();
        dispatches
            .expect_find_by_id()
            .return_once(|_, _| Ok(make_dispatch_without_location()));
        let mut vehicles = MockVehicleRepository::new();
        vehicles.expect_find_by_id().never();
        let mut units = MockTowUnitRepository::new();
        units.expect_find_available().never();
        let mut engine = MockRouteEngine::new();
        engine.expect_etas().never();
        let service = MatchingService::new(
            Arc::new(dispatches),
            Arc::new(vehicles),
            Arc::new(units),
            Arc::new(engine),
        );

        let result = service
            .candidates(&AccessScope::Unrestricted, Uuid::new_v4())
            .await;

        assert!(matches!(result, Err(AppError::Internal(_))));
    }

    /// Scenario:
    /// The route engine returns fewer ETAs than compatible units
    /// Expectation:
    /// An Internal error is returned instead of silently dropping units
    #[tokio::test]
    async fn when_eta_count_mismatches_units_should_be_internal_error() {
        let mut dispatches = MockDispatchRepository::new();
        dispatches
            .expect_find_by_id()
            .return_once(|_, _| Ok(make_dispatch(Uuid::new_v4())));
        let mut vehicles = MockVehicleRepository::new();
        vehicles.expect_find_by_id().return_once(|_| {
            Ok(make_vehicle(
                FuelType::Combustion,
                Drivetrain::Fwd,
                Transmission::Manual,
            ))
        });
        let mut units = MockTowUnitRepository::new();
        units.expect_find_available().return_once(|| {
            Ok(vec![
                make_unit(TowType::Flatbed, vec![]),
                make_unit(TowType::Flatbed, vec![]),
            ])
        });
        let mut engine = MockRouteEngine::new();
        // Return only 1 ETA for 2 units
        engine.expect_etas().return_once(|_, _| Ok(vec![100.0]));
        let service = MatchingService::new(
            Arc::new(dispatches),
            Arc::new(vehicles),
            Arc::new(units),
            Arc::new(engine),
        );

        let result = service
            .candidates(&AccessScope::Unrestricted, Uuid::new_v4())
            .await;

        assert!(matches!(result, Err(AppError::Internal(_))));
    }

    // ── pure helpers ───────────────────────────────────────────────────────────

    /// Scenario:
    /// A unit is checked against a vehicle's requirements
    /// Expectation:
    /// It passes only when its type is required and it covers every needed capability
    #[test]
    fn when_checking_compatibility_should_require_type_and_capabilities() {
        let required = BTreeSet::from([TowType::Flatbed]);
        let needed = BTreeSet::from([Capability::EvCertified]);

        let good = make_unit(TowType::Flatbed, vec!["ev_certified".to_string()]);
        assert!(is_compatible(&good, &required, &needed));

        let wrong_type = make_unit(TowType::WheelLift, vec!["ev_certified".to_string()]);
        assert!(!is_compatible(&wrong_type, &required, &needed));

        let missing_cap = make_unit(TowType::Flatbed, vec![]);
        assert!(!is_compatible(&missing_cap, &required, &needed));
    }

    /// Scenario:
    /// Units paired with ETAs are ranked
    /// Expectation:
    /// They come out sorted by ETA ascending, with the ETA rounded
    #[test]
    fn when_ranking_should_sort_by_eta_ascending() {
        let a = make_unit(TowType::Flatbed, vec![]);
        let b = make_unit(TowType::Flatbed, vec![]);
        let (id_a, id_b) = (a.id, b.id);
        let origins = vec![Coord::new(-34.6, -58.4), Coord::new(-34.61, -58.4)];
        let destination = Coord::new(-34.6037, -58.3816);

        let ranked = rank_candidates(vec![a, b], vec![300.0, 100.0], &origins, destination);

        assert_eq!(2, ranked.len());
        assert_eq!(id_b, ranked[0].unit_id);
        assert_eq!(100, ranked[0].eta_seconds);
        assert!(ranked[0].distance_km > 0.0);
        assert_eq!(id_a, ranked[1].unit_id);
    }

    // ── Helpers ──────────────────────────────────────────────────────────────────

    /// Builds a [`Dispatch`] stub with an incident location for the given vehicle.
    fn make_dispatch(vehicle_id: Uuid) -> Dispatch {
        let stub_dt = Utc.timestamp_millis_opt(STUB_DTTM_MS).unwrap();
        Dispatch {
            id: Uuid::new_v4(),
            vehicle_id,
            status: crate::enums::dispatch_status_enum::DispatchStatus::Requested,
            incident_lat: Some(-34.6037),
            incident_lon: Some(-58.3816),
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

    /// Builds a [`Dispatch`] stub with no incident location.
    fn make_dispatch_without_location() -> Dispatch {
        let mut dispatch = make_dispatch(Uuid::new_v4());
        dispatch.incident_lat = None;
        dispatch.incident_lon = None;
        dispatch
    }

    /// Builds a car [`Vehicle`] stub with the given fuel/drivetrain/transmission.
    fn make_vehicle(fuel: FuelType, drivetrain: Drivetrain, transmission: Transmission) -> Vehicle {
        let stub_dt = Utc.timestamp_millis_opt(STUB_DTTM_MS).unwrap();
        Vehicle {
            id: Uuid::new_v4(),
            plate: "AB123CD".to_string(),
            class: VehicleClass::Car,
            fuel,
            drivetrain,
            transmission,
            low_clearance: false,
            dttm_created: stub_dt,
            dttm_updated: stub_dt,
        }
    }

    /// Builds an available [`TowUnit`] stub with the given type and capabilities.
    fn make_unit(tow_type: TowType, capabilities: Vec<String>) -> TowUnit {
        let stub_dt = Utc.timestamp_millis_opt(STUB_DTTM_MS).unwrap();
        TowUnit {
            id: Uuid::new_v4(),
            plate: "TOW001".to_string(),
            tow_type,
            capabilities,
            lat: -34.6,
            lon: -58.4,
            status: UnitStatus::Available,
            operator_user_id: None,
            available: true,
            dttm_created: stub_dt,
            dttm_updated: stub_dt,
        }
    }
}

// End of File
