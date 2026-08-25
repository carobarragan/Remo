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
    controllers::matching_controller,
    core::{access_scope::AccessScope, auth_user::AuthState, errors::AppError, jwt::issue_token},
    enums::{
        dispatch_status_enum::DispatchStatus, drivetrain_enum::Drivetrain,
        fuel_type_enum::FuelType, role_enum::Role, tow_type_enum::TowType,
        transmission_enum::Transmission, unit_status_enum::UnitStatus,
        vehicle_class_enum::VehicleClass,
    },
    models::{
        dispatch_models::{Dispatch, DispatchEvent},
        tow_unit_models::{NewTowUnit, TowUnit},
        user_models::{NewUser, User, UserRole},
        vehicle_models::{NewVehicle, Vehicle},
    },
    repositories::{
        dispatch_repository::DispatchRepository,
        tow_unit_repository::TowUnitRepository,
        user_repository::{DynUserRepository, UserRepository},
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
    async fn create(&self, _vehicle_id: Uuid, _lat: f64, _lon: f64, _photos: Option<serde_json::Value>) -> Result<Dispatch, AppError> {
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
    async fn set_assigned_unit(&self, _id: Uuid, _unit_id: Uuid) -> Result<(), AppError> {
        Err(AppError::Internal("not used in this test".to_string()))
    }
    async fn find_all(&self) -> Result<Vec<Dispatch>, AppError> {
        Err(AppError::Internal("not used in this test".to_string()))
    }
    async fn find_events(&self, _dispatch_id: Uuid) -> Result<Vec<DispatchEvent>, AppError> {
        Err(AppError::Internal("not used in this test".to_string()))
    }
    async fn find_by_operator(&self, _operator_user_id: Uuid) -> Result<Vec<Dispatch>, AppError> {
        Err(AppError::Internal("not used in this test".to_string()))
    }
    async fn find_by_requester(&self, _user_id: Uuid) -> Result<Vec<Dispatch>, AppError> {
        Err(AppError::Internal("not used in this test".to_string()))
    }
    async fn find_active_for_driver(&self, _user_id: Uuid) -> Result<Option<Dispatch>, AppError> {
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
    async fn find_by_operator(&self, _user_id: Uuid) -> Result<Vec<TowUnit>, AppError> {
        Err(AppError::Internal("not used in this test".to_string()))
    }
    async fn update_position(&self, _id: Uuid, _operator_id: Uuid, _lat: f64, _lon: f64) -> Result<(), AppError> {
        Err(AppError::Internal("not used in this test".to_string()))
    }
    async fn set_available(&self, _id: Uuid, _available: bool) -> Result<(), AppError> {
        Err(AppError::Internal("not used in this test".to_string()))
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
        operator_user_id: None,
        available: true,
        dttm_created: now,
        dttm_updated: now,
    }
}

/// User repository stub that grants all roles to every user so DB-verification always passes.
#[derive(Default)]
struct PermissiveUserRepository;

#[async_trait]
impl UserRepository for PermissiveUserRepository {
    async fn find_by_email(&self, _email: &str) -> Result<Option<User>, AppError> {
        Ok(None)
    }
    async fn find_by_id(&self, _id: Uuid) -> Result<Option<User>, AppError> {
        Ok(None)
    }
    async fn create_user(&self, _user: &NewUser) -> Result<User, AppError> {
        Err(AppError::Internal("not used".to_string()))
    }
    async fn add_role(
        &self,
        _user_id: Uuid,
        _role: Role,
        _scope_id: Option<Uuid>,
    ) -> Result<UserRole, AppError> {
        Err(AppError::Internal("not used".to_string()))
    }
    async fn find_roles(&self, user_id: Uuid) -> Result<Vec<UserRole>, AppError> {
        let now = chrono::Utc::now();
        let all_roles = [
            Role::Driver,
            Role::Dispatcher,
            Role::TowOperator,
            Role::ShopStaff,
        ];
        Ok(all_roles
            .iter()
            .map(|&role| UserRole {
                id: Uuid::new_v4(),
                user_id,
                role,
                scope_id: None,
                valid_from: now,
                valid_to: None,
            })
            .collect())
    }
}

/// Builds the router wired to the real matching service over the seeded fakes, with auth.
fn app(dispatch: Dispatch, vehicle: Vehicle, units: Vec<TowUnit>) -> Router {
    let dispatches = Arc::new(SeededDispatchRepository { dispatch });
    let vehicles = Arc::new(SeededVehicleRepository { vehicle });
    let tow_units = Arc::new(SeededTowUnitRepository { units });
    let engine = Arc::new(HaversineRouteEngine::default());
    let matching: DynMatchingService = Arc::new(MatchingService::new(
        dispatches, vehicles, tow_units, engine,
    ));
    let user_repo: DynUserRepository = Arc::new(PermissiveUserRepository);
    matching_controller::router()
        .with_state(matching)
        .layer(Extension(user_repo))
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
        assigned_unit_id: None,
        photos: None,
        delivery_code: None,
        assigned_unit_plate: None,
        assigned_unit_tow_type: None,
        assigned_operator_email: None,
        assigned_operator_name: None,
        dttm_created: now,
        dttm_updated: now,
    };
    let near = unit(
        TowType::Flatbed,
        vec!["ev_certified".to_string()],
        -34.6100,
        -58.3816,
    );
    let far = unit(
        TowType::Flatbed,
        vec!["ev_certified".to_string()],
        -34.7000,
        -58.3816,
    );
    let wrong_type = unit(
        TowType::WheelLift,
        vec!["ev_certified".to_string()],
        -34.6050,
        -58.3816,
    );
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
        assigned_unit_id: None,
        photos: None,
        delivery_code: None,
        assigned_unit_plate: None,
        assigned_unit_tow_type: None,
        assigned_operator_email: None,
        assigned_operator_name: None,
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
