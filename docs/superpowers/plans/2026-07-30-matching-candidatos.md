# Matching de candidatos (primer slice) — Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Que un caller autenticado obtenga, para un dispatch existente, las grúas compatibles ordenadas por ETA (`GET /api/v1/dispatches/{id}/candidates`), read-only.

**Architecture:** Rebanada vertical nueva (controller → service → repositories), con un `MatchingService` que **orquesta** los repos existentes (`dispatch`, `vehicle`, `tow_unit`) y el `RouteEngine`, sin persistir. Filtro duro de compatibilidad (tipo de grúa + capacidades) y ranking por ETA con el placeholder haversine ya existente.

**Tech Stack:** Rust 2024, Axum 0.7, SQLx 0.8 (Postgres) vía `QueryExecutor`, `async-trait`, `mockall`, `utoipa`, `thiserror`, `tracing`.

## Global Constraints

- Edition 2024. Todo el código y su doc en **inglés**; los docs de `docs/` en español.
- **Sin `?`**: propagación de errores con `match` explícito. **Sin `if/else`** para branching: usar `match` / iteradores.
- **Doc comments ≤ 2 líneas** (las secciones `# Errors` no cuentan). Todo `.rs` abre con dos `//!` (ruta + descripción) y cierra con `// End of File`.
- Nombres de archivo: `{entity}_{domain}[_qualifier]_{type}.rs`.
- Lints (`Cargo.toml`): `missing_docs`, `missing_errors_doc`, `must_use_candidate`, `unwrap_used`/`expect_used` (solo tests), `clone_on_ref_ptr`. `cargo clippy --all-targets -- -D warnings` y `cargo fmt --all -- --check` verdes. **No** hay `clippy::pedantic` (los casts `as` simples pasan).
- Services: `#[cfg_attr(test, mockall::automock)]` sobre `#[async_trait]`, `pub type DynX = Arc<dyn XTrait + Send + Sync>`, log `info!` start/completed · `debug!` en sub-checks OK · `warn!` 4xx · `error!` (con `{e:?}`) 5xx, un `//` por paso.
- **Git:** el repo aún no está inicializado. Los pasos `git commit` son **opcionales**; corré `git init` primero si querés el flujo de commits, o saltealos.

## File Structure

- `src/dtos/matching_dto.rs` (crear) — `CandidateResponse` + `from_parts`. Registrar en `src/dtos/mod.rs`.
- `src/services/matching_service.rs` (crear) — `MatchingServiceTrait` + `DynMatchingService` + `MatchingService` + funciones puras `is_compatible`/`rank_candidates`/`incident_coord`. Registrar en `src/services/mod.rs`.
- `src/controllers/matching_controller.rs` (crear) — `router()` + `list_candidates`. Registrar en `src/controllers/mod.rs`.
- `src/constant/constants.rs` (modificar) — `PATH_DISPATCH_CANDIDATES` + `PATH_API_V1_DISPATCH_CANDIDATES`.
- `src/core/wiring.rs` (modificar) — `build_matching_service`.
- `src/main.rs` (modificar) — merge del router.
- `tests/matching_it.rs` (crear) — test de integración punta a punta.

---

### Task 1: DTO `CandidateResponse`

Response de un candidato: unidad compatible + su ETA. El mapeo necesita la unidad y la ETA (dos entradas), así que va por `from_parts`, como `DispatchResponse::from_parts`.

**Files:**
- Create: `src/dtos/matching_dto.rs`
- Modify: `src/dtos/mod.rs`

**Interfaces:**
- Consumes: `TowUnit` (existente), `TowType::as_str` (existente).
- Produces: `struct CandidateResponse { unit_id: Uuid, plate: String, tow_type: String, eta_seconds: i64 }` (`Serialize, ToSchema`); `CandidateResponse::from_parts(unit: TowUnit, eta_seconds: f64) -> Self` (redondea a `i64`).

- [ ] **Step 1: Escribir el test que falla**

```rust
// ─── Tests ───────────────────────────────────────────────────────────────────

/// Unit test cases
#[cfg(test)]
mod tests {
    use super::*;
    use crate::enums::{tow_type_enum::TowType, unit_status_enum::UnitStatus};
    use chrono::{TimeZone, Utc};

    const STUB_PLATE: &str = "TOW001";

    /// Scenario:
    /// A unit and a fractional ETA are mapped into a candidate
    /// Expectation:
    /// The plate and type are carried over and the ETA is rounded to whole seconds
    #[test]
    fn when_building_from_parts_should_round_eta() {
        let candidate = CandidateResponse::from_parts(make_unit(), 129.6);
        assert_eq!(STUB_PLATE, candidate.plate);
        assert_eq!("flatbed", candidate.tow_type);
        assert_eq!(130, candidate.eta_seconds);
    }

    // ── Helpers ──────────────────────────────────────────────────────────────────

    /// Builds a stored [`TowUnit`] stub for the mapping test.
    fn make_unit() -> TowUnit {
        let stub_dt = Utc.timestamp_millis_opt(1705315800000).unwrap();
        TowUnit {
            id: Uuid::new_v4(),
            plate: STUB_PLATE.to_string(),
            tow_type: TowType::Flatbed,
            capabilities: vec![],
            lat: -34.6,
            lon: -58.4,
            status: UnitStatus::Available,
            dttm_created: stub_dt,
            dttm_updated: stub_dt,
        }
    }
}
```

- [ ] **Step 2: Correr y verificar que falla**

Run: `cargo test --lib dtos::matching_dto 2>&1 | tail -5`
Expected: FAIL (no compila: `CandidateResponse` no existe).

- [ ] **Step 3: Escribir el DTO + mapeo**

```rust
//! src/dtos/matching_dto.rs
//! Response DTO for a ranked matching candidate: a compatible unit and its ETA.

use serde::Serialize;
use utoipa::ToSchema;
use uuid::Uuid;

use crate::models::tow_unit_models::TowUnit;

/// A compatible tow unit ranked for a dispatch, with its estimated time of arrival.
#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct CandidateResponse {
    /// The unit's id.
    pub unit_id: Uuid,
    /// The unit's plate.
    pub plate: String,
    /// Equipment type in canonical text.
    pub tow_type: String,
    /// Estimated time of arrival in seconds (placeholder haversine engine for now, 5.5).
    pub eta_seconds: i64,
}

impl CandidateResponse {
    /// Builds a candidate from a unit and its ETA in seconds, rounded to whole seconds.
    #[must_use]
    pub fn from_parts(unit: TowUnit, eta_seconds: f64) -> Self {
        Self {
            unit_id: unit.id,
            plate: unit.plate,
            tow_type: unit.tow_type.as_str().to_string(),
            eta_seconds: eta_seconds.round() as i64,
        }
    }
}

// (tests from Step 1 go here)

// End of File
```

Registrar en `src/dtos/mod.rs` (orden alfabético, conservar `// End of File`):
```rust
pub mod matching_dto;
```

- [ ] **Step 4: Correr y verificar que pasa**

Run: `cargo test --lib dtos::matching_dto 2>&1 | grep "test result"`
Expected: PASS.

- [ ] **Step 5: Commit (opcional — requiere `git init`)**

```bash
git add src/dtos/matching_dto.rs src/dtos/mod.rs
git commit -m "feat(dtos): add CandidateResponse for matching"
```

---

### Task 2: `MatchingService`

El corazón del slice: orquesta los repos + el route engine, filtra por compatibilidad y rankea por ETA. Funciones puras (`is_compatible`, `rank_candidates`, `incident_coord`) debajo del `impl`, testeadas inline.

**Files:**
- Create: `src/services/matching_service.rs`
- Modify: `src/services/mod.rs`

**Interfaces:**
- Consumes: `CandidateResponse`/`from_parts` (Task 1); `DynDispatchRepository`/`find_by_id` (existente), `DynVehicleRepository`/`find_by_id` (existente), `DynTowUnitRepository`/`find_available` (existente), `DynRouteEngine`/`etas` (existente); `Vehicle::required_tow_types`/`capabilities_needed`, `Coord::new`, `Capability::as_str`.
- Produces: `trait MatchingServiceTrait { async fn candidates(&self, scope: &AccessScope, dispatch_id: Uuid) -> Result<Vec<CandidateResponse>, AppError> }`, `pub type DynMatchingService = Arc<dyn MatchingServiceTrait + Send + Sync>`, `MatchingService::new(DynDispatchRepository, DynVehicleRepository, DynTowUnitRepository, DynRouteEngine)`, y (bajo `#[cfg(test)]`) `MockMatchingServiceTrait`. Funciones libres: `is_compatible(&TowUnit, &BTreeSet<TowType>, &BTreeSet<Capability>) -> bool`, `rank_candidates(Vec<TowUnit>, Vec<f64>) -> Vec<CandidateResponse>`, `incident_coord(&Dispatch) -> Result<Coord, AppError>`.

- [ ] **Step 1: Escribir los tests que fallan**

```rust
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
        engine.expect_etas().return_once(|_, _| Ok(vec![300.0, 100.0]));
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

        let ranked = rank_candidates(vec![a, b], vec![300.0, 100.0]);

        assert_eq!(2, ranked.len());
        assert_eq!(id_b, ranked[0].unit_id);
        assert_eq!(100, ranked[0].eta_seconds);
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
    fn make_vehicle(
        fuel: FuelType,
        drivetrain: Drivetrain,
        transmission: Transmission,
    ) -> Vehicle {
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
            dttm_created: stub_dt,
            dttm_updated: stub_dt,
        }
    }
}
```

- [ ] **Step 2: Correr y verificar que falla**

Run: `cargo test --lib services::matching_service 2>&1 | tail -8`
Expected: FAIL (no compila: `MatchingService` no existe).

- [ ] **Step 3: Escribir el servicio + funciones puras**

```rust
//! src/services/matching_service.rs
//! Matching for the `dispatch` resource: rank the compatible tow units for a dispatch by ETA.

use std::collections::BTreeSet;
use std::sync::Arc;

use async_trait::async_trait;
use tracing::{debug, error, info, warn};
use uuid::Uuid;

use crate::{
    core::{access_scope::AccessScope, errors::AppError},
    dtos::matching_dto::CandidateResponse,
    enums::{capability_enum::Capability, tow_type_enum::TowType},
    models::{dispatch_models::Dispatch, geo_models::Coord, tow_unit_models::TowUnit},
    repositories::{
        dispatch_repository::DynDispatchRepository, tow_unit_repository::DynTowUnitRepository,
        vehicle_repository::DynVehicleRepository,
    },
    services::route_engine::DynRouteEngine,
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
        info!("candidates - start dispatch_id={dispatch_id}");
        // load the dispatch within the caller's scope
        let dispatch = match self.dispatch_repository.find_by_id(scope, dispatch_id).await {
            Ok(dispatch) => dispatch,
            Err(e) => {
                match &e {
                    AppError::NotFound(_) => {
                        warn!("candidates - dispatch not visible id={dispatch_id}: {e:?}");
                    }
                    _ => error!("candidates - database error loading dispatch id={dispatch_id}: {e:?}"),
                }
                return Err(e);
            }
        };
        // the incident location is required to rank by ETA
        let incident = match incident_coord(&dispatch) {
            Ok(incident) => incident,
            Err(e) => {
                error!("candidates - dispatch missing incident location id={dispatch_id}: {e:?}");
                return Err(e);
            }
        };
        // load the vehicle to derive its compatibility requirements
        let vehicle = match self.vehicle_repository.find_by_id(dispatch.vehicle_id).await {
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
                info!("candidates - completed dispatch_id={dispatch_id} count=0");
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
        let ranked = rank_candidates(compatible, etas);
        info!(
            "candidates - completed dispatch_id={dispatch_id} count={}",
            ranked.len()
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

/// Pairs each unit with its ETA (aligned by index) and returns them sorted by ETA ascending.
fn rank_candidates(units: Vec<TowUnit>, etas: Vec<f64>) -> Vec<CandidateResponse> {
    let mut paired: Vec<(TowUnit, f64)> = units.into_iter().zip(etas).collect();
    paired.sort_by(|a, b| a.1.total_cmp(&b.1));
    paired
        .into_iter()
        .map(|(unit, eta)| CandidateResponse::from_parts(unit, eta))
        .collect()
}

// (tests from Step 1 go here)

// End of File
```

Registrar en `src/services/mod.rs` (orden alfabético, conservar `// End of File`):
```rust
pub mod matching_service;
```

- [ ] **Step 4: Correr y verificar que pasan**

Run: `cargo test --lib services::matching_service 2>&1 | grep "test result"`
Expected: PASS (8 tests).

- [ ] **Step 5: Commit (opcional)**

```bash
git add src/services/matching_service.rs src/services/mod.rs
git commit -m "feat(services): add MatchingService ranking candidates by ETA"
```

---

### Task 3: Controller + rutas

Handler que delega, más las constantes de ruta. Sin lógica en el controller.

**Files:**
- Create: `src/controllers/matching_controller.rs`
- Modify: `src/controllers/mod.rs`, `src/constant/constants.rs`

**Interfaces:**
- Consumes: `DynMatchingService`/`candidates` + `MockMatchingServiceTrait` (Task 2), `CandidateResponse` (Task 1), `AuthUser`/`access_scope` (existente), `AppError` (existente).
- Produces: `pub fn router() -> Router<DynMatchingService>`; `pub async fn list_candidates(...) -> Result<Json<Vec<CandidateResponse>>, AppError>`. Constantes `PATH_DISPATCH_CANDIDATES`, `PATH_API_V1_DISPATCH_CANDIDATES`.

- [ ] **Step 1: Agregar las constantes de ruta** — en `src/constant/constants.rs`, antes de `// End of File`:

```rust
/// Candidates route for a dispatch (axum capture syntax).
pub const PATH_DISPATCH_CANDIDATES: &str = "/dispatches/:id/candidates";

/// Full candidates path for the OpenAPI docs.
pub const PATH_API_V1_DISPATCH_CANDIDATES: &str = "/api/v1/dispatches/{id}/candidates";
```

- [ ] **Step 2: Escribir los tests que fallan** (contenido completo del archivo del controller con sus tests; la implementación de los handlers va en el Step 4)

```rust
//! src/controllers/matching_controller.rs
//! HTTP surface for dispatch matching: ranked candidate tow units for a dispatch.

use axum::{
    Json, Router,
    extract::{Path, State},
    routing::get,
};
use uuid::Uuid;

use crate::{
    constant::constants::{PATH_API_V1_DISPATCH_CANDIDATES, PATH_DISPATCH_CANDIDATES},
    core::{auth_user::AuthUser, errors::AppError},
    dtos::matching_dto::CandidateResponse,
    services::matching_service::DynMatchingService,
};

/// Mounts the matching routes onto a router carrying [`DynMatchingService`] state.
pub fn router() -> Router<DynMatchingService> {
    Router::new().route(PATH_DISPATCH_CANDIDATES, get(list_candidates))
}

/// Lists the tow units that fit a dispatch, ranked by ETA.
/// # Errors
/// [`AppError`] as mapped by the service (`404` if the dispatch is not visible, `500` on failure).
#[utoipa::path(
    get,
    path = PATH_API_V1_DISPATCH_CANDIDATES,
    responses(
        (status = OK, body = Vec<CandidateResponse>, description = "Ranked candidates"),
        (status = NOT_FOUND, description = "Dispatch not found"),
        (status = INTERNAL_SERVER_ERROR, description = "Matching failed")
    ),
    tag = "dispatches"
)]
pub async fn list_candidates(
    State(matching): State<DynMatchingService>,
    auth: AuthUser,
    Path(id): Path<Uuid>,
) -> Result<Json<Vec<CandidateResponse>>, AppError> {
    let scope = auth.access_scope();
    match matching.candidates(&scope, id).await {
        Ok(candidates) => Ok(Json(candidates)),
        Err(e) => Err(e),
    }
}

// ─── Tests ───────────────────────────────────────────────────────────────────

/// Unit test cases
#[cfg(test)]
mod tests {
    use super::*;
    use crate::services::matching_service::MockMatchingServiceTrait;
    use axum::http::StatusCode;
    use axum::response::IntoResponse;
    use std::sync::Arc;

    /// Scenario:
    /// The service returns a ranked list for a visible dispatch
    /// Expectation:
    /// The handler responds 200 OK
    #[tokio::test]
    async fn when_listing_candidates_should_return_ok() {
        let mut mock = MockMatchingServiceTrait::new();
        mock.expect_candidates().return_once(|_, _| Ok(vec![]));

        let response = list_candidates(State(Arc::new(mock)), stub_auth(), Path(Uuid::new_v4()))
            .await
            .into_response();

        assert_eq!(StatusCode::OK, response.status());
    }

    /// Scenario:
    /// The service cannot find the dispatch for the caller
    /// Expectation:
    /// The handler responds 404 Not Found
    #[tokio::test]
    async fn when_dispatch_missing_should_return_not_found() {
        let mut mock = MockMatchingServiceTrait::new();
        mock.expect_candidates()
            .return_once(|_, id| Err(AppError::NotFound(format!("dispatch `{id}` not found"))));

        let response = list_candidates(State(Arc::new(mock)), stub_auth(), Path(Uuid::new_v4()))
            .await
            .into_response();

        assert_eq!(StatusCode::NOT_FOUND, response.status());
    }

    // ── Helpers ──────────────────────────────────────────────────────────────────

    /// Builds an [`AuthUser`] stub (identity is irrelevant to these handler tests).
    fn stub_auth() -> AuthUser {
        AuthUser {
            user_id: Uuid::new_v4(),
            roles: vec![],
        }
    }
}

// End of File
```

Registrar en `src/controllers/mod.rs` (orden alfabético, conservar `// End of File`):
```rust
pub mod matching_controller;
```

- [ ] **Step 3: Correr y verificar que falla**

Run: `cargo test --lib controllers::matching_controller 2>&1 | tail -8`
Expected: FAIL la primera vez solo si falta registrar el módulo o alguna constante; si el archivo del Step 2 ya trae los handlers, compila y pasa. (El archivo del Step 2 incluye ya la implementación completa: este step confirma que compila el árbol con el módulo nuevo.)

- [ ] **Step 4: (implementación ya incluida en el Step 2)**

Los handlers `router`/`list_candidates` están escritos en el Step 2 junto a los tests. No hay implementación adicional.

- [ ] **Step 5: Correr y verificar que pasan**

Run: `cargo test --lib controllers::matching_controller 2>&1 | grep "test result"`
Expected: PASS (2 tests).

- [ ] **Step 6: Commit (opcional)**

```bash
git add src/controllers/matching_controller.rs src/controllers/mod.rs src/constant/constants.rs
git commit -m "feat(controllers): add matching candidates endpoint"
```

---

### Task 4: Wiring + montaje en `main`

Compone el grafo del matching y lo monta bajo `/api/v1`.

**Files:**
- Modify: `src/core/wiring.rs`, `src/main.rs`

**Interfaces:**
- Consumes: `MatchingService`/`DynMatchingService` (Task 2), `matching_controller::router` (Task 3), los tres `Pg*Repository` (existentes), `HaversineRouteEngine` (existente).
- Produces: `pub fn build_matching_service(pool: PgPool) -> DynMatchingService`.

- [ ] **Step 1: Agregar `build_matching_service` a `wiring.rs`**

Ampliar los `use` existentes para incluir el route engine y el servicio de matching:
```rust
use crate::{
    core::errors::AppError,
    repositories::{
        dispatch_repository::PgDispatchRepository, tow_unit_repository::PgTowUnitRepository,
        user_repository::PgUserRepository, vehicle_repository::PgVehicleRepository,
    },
    services::{
        auth_service::{AuthService, DynAuthService},
        dispatch_service::{DispatchService, DynDispatchService},
        matching_service::{DynMatchingService, MatchingService},
        route_engine::HaversineRouteEngine,
        tow_unit_service::{DynTowUnitService, TowUnitService},
    },
};
```
Agregar la función (antes de `// End of File`):
```rust
/// Builds the matching graph (repositories + route engine → matching service) from the pool.
#[must_use]
pub fn build_matching_service(pool: PgPool) -> DynMatchingService {
    let dispatch_repo = Arc::new(PgDispatchRepository::new(pool.clone()));
    let vehicle_repo = Arc::new(PgVehicleRepository::new(pool.clone()));
    let tow_unit_repo = Arc::new(PgTowUnitRepository::new(pool));
    let route_engine = Arc::new(HaversineRouteEngine::default());
    Arc::new(MatchingService::new(
        dispatch_repo,
        vehicle_repo,
        tow_unit_repo,
        route_engine,
    ))
}
```

- [ ] **Step 2: Montar el router en `main.rs`**

En los `use`, agregar `matching_controller` y `build_matching_service`:
```rust
    controllers::{auth_controller, dispatch_controller, matching_controller, tow_unit_controller},
```
```rust
        wiring::{
            build_auth_service, build_dispatch_service, build_matching_service, build_pool,
            build_tow_unit_service, init_tracing,
        },
```
Construir el servicio y mergear su router (el `pool` se sigue clonando; `matching` toma un clon antes de mover `pool` a `build_auth_service`):
```rust
    let dispatch = build_dispatch_service(pool.clone());
    let tow_unit = build_tow_unit_service(pool.clone());
    let matching = build_matching_service(pool.clone());
    let auth = build_auth_service(pool, config.jwt_secret.clone(), config.jwt_ttl_secs);
    // dispatch, tow-unit and matching share the `/api/v1` prefix, so merge their routers
    let api = dispatch_controller::router()
        .with_state(dispatch)
        .merge(tow_unit_controller::router().with_state(tow_unit))
        .merge(matching_controller::router().with_state(matching));
```

- [ ] **Step 3: Verificar que compila y que la suite unitaria sigue verde**

Run: `cargo clippy --all-targets -- -D warnings 2>&1 | tail -5 && cargo test --lib 2>&1 | grep "test result"`
Expected: clippy limpio, tests unitarios PASS.

- [ ] **Step 4: Commit (opcional)**

```bash
git add src/core/wiring.rs src/main.rs
git commit -m "feat(wiring): wire the matching endpoint into the server"
```

---

### Task 5: Test de integración de punta a punta

Router de matching real sobre fakes en memoria + `HaversineRouteEngine` real (determinista), auth real. Verifica filtrado y orden por HTTP con coordenadas de AMBA.

**Files:**
- Create: `tests/matching_it.rs`

**Interfaces:**
- Consumes: `matching_controller::router`, `MatchingService::new`, los tres traits de repo, `HaversineRouteEngine`, `Dispatch`/`Vehicle`/`TowUnit`, `issue_token`, `AuthState`, `PATH_DISPATCH_CANDIDATES`.

- [ ] **Step 1: Escribir el test de integración**

```rust
//! tests/matching_it.rs
//! End-to-end test of the matching HTTP surface (authenticated) over in-memory fake
//! repositories and the real haversine route engine. See docs/CONVENCIONES.md 4.2.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::sync::Arc;

use async_trait::async_trait;
use axum::{
    Extension, Router,
    body::Body,
    http::{Request, StatusCode},
};
use chrono::Utc;
use http_body_util::BodyExt;
use tower::ServiceExt;
use uuid::Uuid;

use remo::{
    core::{access_scope::AccessScope, auth_user::AuthState, errors::AppError, jwt::issue_token},
    controllers::matching_controller,
    enums::{
        dispatch_status_enum::DispatchStatus, drivetrain_enum::Drivetrain, fuel_type_enum::FuelType,
        role_enum::Role, tow_type_enum::TowType, transmission_enum::Transmission,
        unit_status_enum::UnitStatus, vehicle_class_enum::VehicleClass,
    },
    models::{
        dispatch_models::{Dispatch, DispatchEvent},
        tow_unit_models::{NewTowUnit, TowUnit},
        vehicle_models::{NewVehicle, Vehicle},
    },
    repositories::{
        dispatch_repository::DispatchRepository, tow_unit_repository::TowUnitRepository,
        vehicle_repository::VehicleRepository,
    },
    services::{
        matching_service::{DynMatchingService, MatchingService},
        route_engine::HaversineRouteEngine,
    },
};

const STUB_SECRET: &str = "test-secret-value";
// Obelisco, CABA — the incident location.
const INCIDENT_LAT: f64 = -34.6037;
const INCIDENT_LON: f64 = -58.3816;
const STUB_AUTHORIZATION: &str = "authorization";

/// Serves a single seeded dispatch by id; the other methods are unused here.
struct SeededDispatchRepository {
    dispatch: Dispatch,
}

#[async_trait]
impl DispatchRepository for SeededDispatchRepository {
    async fn create(&self, _vehicle_id: Uuid, _lat: f64, _lon: f64) -> Result<Dispatch, AppError> {
        Err(AppError::Internal("not used in this test".to_string()))
    }
    async fn find_by_id(&self, _scope: &AccessScope, id: Uuid) -> Result<Dispatch, AppError> {
        match id == self.dispatch.id {
            true => Ok(self.dispatch.clone()),
            false => Err(AppError::NotFound(format!("dispatch `{id}` not found"))),
        }
    }
    async fn set_status(&self, _id: Uuid, _to: DispatchStatus) -> Result<Dispatch, AppError> {
        Err(AppError::Internal("not used in this test".to_string()))
    }
    async fn append_event(
        &self,
        _dispatch_id: Uuid,
        _from: DispatchStatus,
        _to: DispatchStatus,
        _actor_id: Uuid,
        _actor_role: Role,
    ) -> Result<(), AppError> {
        Err(AppError::Internal("not used in this test".to_string()))
    }
    async fn find_events(&self, _dispatch_id: Uuid) -> Result<Vec<DispatchEvent>, AppError> {
        Err(AppError::Internal("not used in this test".to_string()))
    }
}

/// Serves a single seeded vehicle by id; upsert/link are unused here.
struct SeededVehicleRepository {
    vehicle: Vehicle,
}

#[async_trait]
impl VehicleRepository for SeededVehicleRepository {
    async fn upsert(&self, _vehicle: &NewVehicle) -> Result<Vehicle, AppError> {
        Err(AppError::Internal("not used in this test".to_string()))
    }
    async fn find_by_id(&self, id: Uuid) -> Result<Vehicle, AppError> {
        match id == self.vehicle.id {
            true => Ok(self.vehicle.clone()),
            false => Err(AppError::NotFound(format!("vehicle `{id}` not found"))),
        }
    }
    async fn link_owner(&self, _user_id: Uuid, _vehicle_id: Uuid) -> Result<(), AppError> {
        Ok(())
    }
}

/// Serves a fixed list of available units; create is unused here.
struct SeededTowUnitRepository {
    units: Vec<TowUnit>,
}

#[async_trait]
impl TowUnitRepository for SeededTowUnitRepository {
    async fn create(&self, _unit: &NewTowUnit) -> Result<TowUnit, AppError> {
        Err(AppError::Internal("not used in this test".to_string()))
    }
    async fn find_available(&self) -> Result<Vec<TowUnit>, AppError> {
        Ok(self.units.clone())
    }
}

/// Builds an available [`TowUnit`] at the given position with the given type and capabilities.
fn unit(tow_type: TowType, capabilities: Vec<String>, lat: f64, lon: f64) -> TowUnit {
    let now = Utc::now();
    TowUnit {
        id: Uuid::new_v4(),
        plate: format!("TOW{}", Uuid::new_v4().simple()),
        tow_type,
        capabilities,
        lat,
        lon,
        status: UnitStatus::Available,
        dttm_created: now,
        dttm_updated: now,
    }
}

/// Builds the router wired to the real matching service over the seeded fakes, with auth.
fn app(dispatch: Dispatch, vehicle: Vehicle, units: Vec<TowUnit>) -> Router {
    let dispatches = Arc::new(SeededDispatchRepository { dispatch });
    let vehicles = Arc::new(SeededVehicleRepository { vehicle });
    let tow_units = Arc::new(SeededTowUnitRepository { units });
    let engine = Arc::new(HaversineRouteEngine::default());
    let matching: DynMatchingService =
        Arc::new(MatchingService::new(dispatches, vehicles, tow_units, engine));
    matching_controller::router()
        .with_state(matching)
        .layer(Extension(Arc::new(AuthState {
            jwt_secret: STUB_SECRET.to_string(),
        })))
}

/// Builds a `Bearer <token>` header value for an authenticated dispatcher.
fn bearer() -> String {
    let token = issue_token(STUB_SECRET, 3600, Uuid::new_v4(), &[Role::Dispatcher]).unwrap();
    format!("Bearer {token}")
}

/// Reads a JSON response body into a `serde_json::Value`.
async fn json_body(response: axum::response::Response) -> serde_json::Value {
    let bytes = response.into_body().collect().await.unwrap().to_bytes();
    serde_json::from_slice(&bytes).unwrap()
}

/// Scenario:
/// An EV AWD car (needs flatbed + ev_certified) with four available units near the incident
/// Expectation:
/// Only the two ev-certified flatbeds are returned, the closer one first
#[tokio::test]
async fn when_listing_candidates_should_filter_and_rank() {
    let now = Utc::now();
    let vehicle = Vehicle {
        id: Uuid::new_v4(),
        plate: "AB123CD".to_string(),
        class: VehicleClass::Car,
        fuel: FuelType::Electric,
        drivetrain: Drivetrain::Awd,
        transmission: Transmission::Automatic,
        low_clearance: false,
        dttm_created: now,
        dttm_updated: now,
    };
    let dispatch = Dispatch {
        id: Uuid::new_v4(),
        vehicle_id: vehicle.id,
        status: DispatchStatus::Requested,
        incident_lat: Some(INCIDENT_LAT),
        incident_lon: Some(INCIDENT_LON),
        dttm_created: now,
        dttm_updated: now,
    };
    let near = unit(TowType::Flatbed, vec!["ev_certified".to_string()], -34.6100, -58.3816);
    let far = unit(TowType::Flatbed, vec!["ev_certified".to_string()], -34.7000, -58.3816);
    let wrong_type = unit(TowType::WheelLift, vec!["ev_certified".to_string()], -34.6050, -58.3816);
    let no_cap = unit(TowType::Flatbed, vec![], -34.6040, -58.3816);
    let near_id = near.id;
    let units = vec![far, near, wrong_type, no_cap];

    let dispatch_id = dispatch.id;
    let response = app(dispatch, vehicle, units)
        .oneshot(
            Request::builder()
                .method("GET")
                .uri(format!("/dispatches/{dispatch_id}/candidates"))
                .header(STUB_AUTHORIZATION, bearer())
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();

    assert_eq!(StatusCode::OK, response.status());
    let body = json_body(response).await;
    let list = body.as_array().unwrap();
    assert_eq!(2, list.len());
    assert_eq!(near_id.to_string(), list[0]["unit_id"].as_str().unwrap());
    assert_eq!("flatbed", list[0]["tow_type"]);
    let first_eta = list[0]["eta_seconds"].as_i64().unwrap();
    let second_eta = list[1]["eta_seconds"].as_i64().unwrap();
    assert!(first_eta <= second_eta);
}

/// Scenario:
/// A candidates request for a dispatch id that does not exist
/// Expectation:
/// The response is 404 Not Found
#[tokio::test]
async fn when_dispatch_is_unknown_should_return_not_found() {
    let now = Utc::now();
    let vehicle = Vehicle {
        id: Uuid::new_v4(),
        plate: "AB123CD".to_string(),
        class: VehicleClass::Car,
        fuel: FuelType::Combustion,
        drivetrain: Drivetrain::Fwd,
        transmission: Transmission::Manual,
        low_clearance: false,
        dttm_created: now,
        dttm_updated: now,
    };
    let dispatch = Dispatch {
        id: Uuid::new_v4(),
        vehicle_id: vehicle.id,
        status: DispatchStatus::Requested,
        incident_lat: Some(INCIDENT_LAT),
        incident_lon: Some(INCIDENT_LON),
        dttm_created: now,
        dttm_updated: now,
    };

    let response = app(dispatch, vehicle, vec![])
        .oneshot(
            Request::builder()
                .method("GET")
                .uri(format!("/dispatches/{}/candidates", Uuid::new_v4()))
                .header(STUB_AUTHORIZATION, bearer())
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();

    assert_eq!(StatusCode::NOT_FOUND, response.status());
}

// End of File
```

- [ ] **Step 2: Correr el test de integración**

Run: `cargo test --test matching_it 2>&1 | grep "test result"`
Expected: PASS (2 tests).

- [ ] **Step 3: Gate completo**

Run: `cargo fmt --all -- --check && cargo clippy --all-targets -- -D warnings 2>&1 | tail -3 && cargo test 2>&1 | grep "test result"`
Expected: fmt ok, clippy limpio, todos los tests PASS.

- [ ] **Step 4: Verificación contra Postgres real (manual, opcional pero recomendada)**

Aplicar migraciones si faltan, registrar una tow unit y un dispatch, y:
```powershell
curl.exe http://127.0.0.1:8080/api/v1/dispatches/<dispatch_id>/candidates -H "authorization: Bearer <token>"
```
Expected: `200` con la lista de candidatos ordenada por `eta_seconds`.

- [ ] **Step 5: Commit (opcional)**

```bash
git add tests/matching_it.rs
git commit -m "test(matching): cover filter and ranking end-to-end"
```

---

## Self-Review

- **Cobertura del spec:** Endpoint + orquestación → Task 2 (servicio) + Task 3 (controller/rutas) + Task 4 (wiring/main). Filtro duro (`is_compatible`) y ranking (`rank_candidates`) → Task 2. DTO `CandidateResponse` → Task 1. Errores (NotFound, `[]` en cero candidatos, Internal sin ubicación) → tests de Task 2 + Task 3 + Task 5. Testing (unit + integración con coords AMBA) → Tasks 2, 3, 5. Cada sección del spec tiene su task.
- **Placeholders:** ninguno — cada step lleva su código real. Los "(tests from Step 1 go here)" indican dónde pegar bloques ya escritos en el mismo task, no contenido faltante.
- **Consistencia de tipos:** `candidates(scope, dispatch_id) -> Vec<CandidateResponse>` coincide entre trait (Task 2), controller (Task 3) y mock. `CandidateResponse::from_parts(TowUnit, f64)` coincide entre Task 1 y su uso en `rank_candidates` (Task 2). `MatchingService::new(dispatch, vehicle, tow_unit, route_engine)` coincide entre Task 2, `build_matching_service` (Task 4) y el test de integración (Task 5). Las firmas de los fakes en Task 5 (`create(vehicle_id, f64, f64)`, `find_available`, `upsert`/`find_by_id`/`link_owner`) coinciden con los traits actuales.

## GSTACK REVIEW REPORT

| Run | Reviewer | Status | Findings |
|-----|----------|--------|----------|
| CEO Review | /plan-ceo-review (SELECTIVE EXPANSION) | DONE | 7 expansiones aceptadas, 3 diferidas |
| Outside Voice | Subagente Claude | DONE | 3 tensiones resueltas (D5-D7) |
| Spec Review | Subagente adversarial | DONE | 4 issues menores corregidos (8/10) |

**Expansiones aceptadas (D3.1-D3.6, D6):**
- D3.1: Fix bug mismatch ETAs (zip silencioso -> AppError::Internal)
- D3.2: Test del mismatch
- D3.3: Metricas estructuradas en logs
- D3.4: Validar dispatch.status == Requested (409 si no)
- D3.5: Rate limiting global con tower
- D3.6: distance_km en CandidateResponse
- D6: Documentar y testear cap 86_400

**Diferidos a TODOS.md:**
- D4: Paginacion (cuando Redis GEOSEARCH)
- D5: AccessScope en vehicle_repo (cambio transversal)
- D7: location_updated_at (Fase 3, tracking SSE)

**VERDICT:** PASS — plan solido con 7 mejoras concretas de bajo esfuerzo que endurecen el slice sin cambiar su naturaleza read-only. Listo para /plan-eng-review.

NO UNRESOLVED DECISIONS

<!-- End of File -->
