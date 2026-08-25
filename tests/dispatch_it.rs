//! tests/dispatch_it.rs
//! End-to-end test of the dispatch HTTP surface (authenticated) over in-memory fake
//! repositories. Real JWT, no database. See docs/CONVENCIONES.md 4.2.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::{
    collections::HashMap,
    sync::{Arc, Mutex},
};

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
    constant::constants::PATH_DISPATCHES,
    controllers::dispatch_controller,
    core::{access_scope::AccessScope, auth_user::AuthState, errors::AppError, jwt::issue_token},
    enums::{dispatch_status_enum::DispatchStatus, role_enum::Role},
    models::{
        dispatch_models::{Dispatch, DispatchEvent},
        user_models::{NewUser, User, UserRole},
        vehicle_models::{NewVehicle, Vehicle},
    },
    repositories::{
        dispatch_repository::DispatchRepository,
        user_repository::{DynUserRepository, UserRepository},
        vehicle_repository::VehicleRepository,
    },
    services::dispatch_service::{DispatchService, DynDispatchService},
};

const STUB_SECRET: &str = "test-secret-value";
// electric AWD car → flatbed only, ev_certified required
const STUB_CREATE_JSON: &str = r#"{"plate":"ab 123 cd","class":"car","fuel":"electric","drivetrain":"awd","transmission":"automatic","low_clearance":false,"incident_lat":-34.6,"incident_lon":-58.4}"#;
const STUB_INVALID_JSON: &str = r#"{"plate":"nope","class":"car","fuel":"combustion","drivetrain":"fwd","transmission":"manual","low_clearance":false,"incident_lat":-34.6,"incident_lon":-58.4}"#;
const STUB_PLATE_NORMALIZED: &str = "AB123CD";
const STUB_STATUS: &str = "requested";
const STUB_CONTENT_TYPE: &str = "content-type";
const STUB_JSON_MIME: &str = "application/json";
const STUB_AUTHORIZATION: &str = "authorization";

/// In-memory `vehicle` store: upsert by plate, lookup by id.
#[derive(Default)]
struct FakeVehicleRepository {
    by_id: Mutex<HashMap<Uuid, Vehicle>>,
    by_plate: Mutex<HashMap<String, Uuid>>,
}

#[async_trait]
impl VehicleRepository for FakeVehicleRepository {
    async fn upsert(&self, vehicle: &NewVehicle) -> Result<Vehicle, AppError> {
        let mut by_plate = self.by_plate.lock().unwrap();
        let mut by_id = self.by_id.lock().unwrap();
        let id = *by_plate
            .entry(vehicle.plate.clone())
            .or_insert_with(Uuid::new_v4);
        let now = Utc::now();
        let stored = Vehicle {
            id,
            plate: vehicle.plate.clone(),
            class: vehicle.class,
            fuel: vehicle.fuel,
            drivetrain: vehicle.drivetrain,
            transmission: vehicle.transmission,
            low_clearance: vehicle.low_clearance,
            dttm_created: now,
            dttm_updated: now,
        };
        by_id.insert(id, stored.clone());
        Ok(stored)
    }

    async fn find_by_id(&self, id: Uuid) -> Result<Vehicle, AppError> {
        match self.by_id.lock().unwrap().get(&id) {
            Some(vehicle) => Ok(vehicle.clone()),
            None => Err(AppError::NotFound(format!("vehicle `{id}` not found"))),
        }
    }

    async fn link_owner(&self, _user_id: Uuid, _vehicle_id: Uuid) -> Result<(), AppError> {
        Ok(())
    }
}

/// In-memory `dispatch` store with an event log.
#[derive(Default)]
struct FakeDispatchRepository {
    rows: Mutex<HashMap<Uuid, Dispatch>>,
    events: Mutex<Vec<DispatchEvent>>,
}

#[async_trait]
impl DispatchRepository for FakeDispatchRepository {
    async fn create(
        &self,
        vehicle_id: Uuid,
        incident_lat: f64,
        incident_lon: f64,
        photos: Option<serde_json::Value>,
    ) -> Result<Dispatch, AppError> {
        let now = Utc::now();
        let dispatch = Dispatch {
            id: Uuid::new_v4(),
            vehicle_id,
            status: DispatchStatus::Requested,
            incident_lat: Some(incident_lat),
            incident_lon: Some(incident_lon),
            assigned_unit_id: None,
            photos,
            delivery_code: None,
            assigned_unit_plate: None,
            assigned_unit_tow_type: None,
            assigned_operator_email: None,
            assigned_operator_name: None,
            dttm_created: now,
            dttm_updated: now,
        };
        self.rows
            .lock()
            .unwrap()
            .insert(dispatch.id, dispatch.clone());
        Ok(dispatch)
    }

    async fn find_by_id(&self, _scope: &AccessScope, id: Uuid) -> Result<Dispatch, AppError> {
        match self.rows.lock().unwrap().get(&id) {
            Some(dispatch) => Ok(dispatch.clone()),
            None => Err(AppError::NotFound(format!("dispatch `{id}` not found"))),
        }
    }

    async fn set_status(&self, id: Uuid, to: DispatchStatus) -> Result<Dispatch, AppError> {
        let mut rows = self.rows.lock().unwrap();
        match rows.get_mut(&id) {
            Some(dispatch) => {
                dispatch.status = to;
                Ok(dispatch.clone())
            }
            None => Err(AppError::NotFound(format!("dispatch `{id}` not found"))),
        }
    }

    async fn append_event(
        &self,
        dispatch_id: Uuid,
        from: DispatchStatus,
        to: DispatchStatus,
        actor_id: Uuid,
        actor_role: Role,
    ) -> Result<(), AppError> {
        self.events.lock().unwrap().push(DispatchEvent {
            id: Uuid::new_v4(),
            dispatch_id,
            from_status: from,
            to_status: to,
            actor_id,
            actor_role,
            dttm_created: Utc::now(),
        });
        Ok(())
    }

    async fn set_assigned_unit(&self, dispatch_id: Uuid, unit_id: Uuid) -> Result<(), AppError> {
        let mut rows = self.rows.lock().unwrap();
        match rows.get_mut(&dispatch_id) {
            Some(d) => { d.assigned_unit_id = Some(unit_id); Ok(()) }
            None => Err(AppError::NotFound(format!("dispatch `{dispatch_id}` not found"))),
        }
    }

    async fn find_all(&self) -> Result<Vec<Dispatch>, AppError> {
        Ok(self.rows.lock().unwrap().values().cloned().collect())
    }

    async fn find_events(&self, dispatch_id: Uuid) -> Result<Vec<DispatchEvent>, AppError> {
        Ok(self
            .events
            .lock()
            .unwrap()
            .iter()
            .filter(|event| event.dispatch_id == dispatch_id)
            .cloned()
            .collect())
    }

    async fn find_by_operator(&self, _operator_user_id: Uuid) -> Result<Vec<Dispatch>, AppError> {
        // Stub: returns all exited_shop dispatches regardless of operator for integration tests.
        Ok(self
            .rows
            .lock()
            .unwrap()
            .values()
            .filter(|d| d.status == DispatchStatus::ExitedShop)
            .cloned()
            .collect())
    }

    async fn find_active_for_driver(&self, _user_id: Uuid) -> Result<Option<Dispatch>, AppError> {
        Ok(None)
    }

    async fn find_by_requester(&self, _user_id: Uuid) -> Result<Vec<Dispatch>, AppError> {
        Ok(vec![])
    }
}

/// User repository stub that grants all four roles to every user_id it's asked about.
/// This lets integration tests bypass DB-based role verification without a real database.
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
        // Return all roles so any token's claims pass the DB-verification step.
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

/// Builds the router wired to the real dispatch service over the fakes, with the auth extension.
fn app() -> Router {
    let dispatches = Arc::new(FakeDispatchRepository::default());
    let vehicles = Arc::new(FakeVehicleRepository::default());
    let dispatch: DynDispatchService = Arc::new(DispatchService::new(dispatches, vehicles));
    let user_repo: DynUserRepository = Arc::new(PermissiveUserRepository);
    dispatch_controller::router()
        .with_state(dispatch)
        .layer(Extension(user_repo))
        .layer(Extension(Arc::new(AuthState {
            jwt_secret: STUB_SECRET.to_string(),
        })))
}

/// Builds a `Bearer <token>` header value for a caller holding the given role.
fn bearer_as(role: Role) -> String {
    let token = issue_token(STUB_SECRET, 3600, Uuid::new_v4(), &[role]).unwrap();
    format!("Bearer {token}")
}

/// Builds a `Bearer <token>` header value for an authenticated dispatcher.
fn bearer() -> String {
    bearer_as(Role::Dispatcher)
}

/// Reads a JSON response body into a `serde_json::Value`.
async fn json_body(response: axum::response::Response) -> serde_json::Value {
    let bytes = response.into_body().collect().await.unwrap().to_bytes();
    serde_json::from_slice(&bytes).unwrap()
}

/// Scenario:
/// An authenticated caller posts an electric AWD car, then fetches the created dispatch
/// Expectation:
/// Create returns 201 with derived sets (flatbed / ev_certified); the follow-up get matches
#[tokio::test]
async fn when_creating_then_fetching_a_dispatch_should_round_trip() {
    let app = app();

    let created = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri(PATH_DISPATCHES)
                .header(STUB_CONTENT_TYPE, STUB_JSON_MIME)
                .header(STUB_AUTHORIZATION, bearer())
                .body(Body::from(STUB_CREATE_JSON))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(StatusCode::CREATED, created.status());

    let body = json_body(created).await;
    assert_eq!(STUB_PLATE_NORMALIZED, body["vehicle"]["plate"]);
    assert_eq!(STUB_STATUS, body["status"]);
    assert_eq!(
        serde_json::json!(["flatbed"]),
        body["vehicle"]["required_tow_types"]
    );
    assert_eq!(
        serde_json::json!(["ev_certified"]),
        body["vehicle"]["capabilities_needed"]
    );
    let id = body["id"].as_str().unwrap().to_string();

    let fetched = app
        .oneshot(
            Request::builder()
                .method("GET")
                .uri(format!("{PATH_DISPATCHES}/{id}"))
                .header(STUB_AUTHORIZATION, bearer())
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(StatusCode::OK, fetched.status());
    let fetched_body = json_body(fetched).await;
    assert_eq!(id, fetched_body["id"].as_str().unwrap());
    assert_eq!(STUB_PLATE_NORMALIZED, fetched_body["vehicle"]["plate"]);
}

/// Scenario:
/// An authenticated caller posts a plate that matches no Argentine format
/// Expectation:
/// The request is rejected with 400 Bad Request
#[tokio::test]
async fn when_creating_a_dispatch_with_invalid_plate_should_return_bad_request() {
    let response = app()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri(PATH_DISPATCHES)
                .header(STUB_CONTENT_TYPE, STUB_JSON_MIME)
                .header(STUB_AUTHORIZATION, bearer())
                .body(Body::from(STUB_INVALID_JSON))
                .unwrap(),
        )
        .await
        .unwrap();

    assert_eq!(StatusCode::BAD_REQUEST, response.status());
}

/// Scenario:
/// An authenticated caller fetches a dispatch id that was never created
/// Expectation:
/// The response is 404 Not Found
#[tokio::test]
async fn when_fetching_an_unknown_dispatch_should_return_not_found() {
    let response = app()
        .oneshot(
            Request::builder()
                .method("GET")
                .uri(format!("{PATH_DISPATCHES}/{}", Uuid::new_v4()))
                .header(STUB_AUTHORIZATION, bearer())
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();

    assert_eq!(StatusCode::NOT_FOUND, response.status());
}

/// Scenario:
/// A dispatch is created, a tow operator advances it to assigned, then the trail is read
/// Expectation:
/// The transition returns 200 with status assigned and the events endpoint lists it
#[tokio::test]
async fn when_transitioning_a_dispatch_should_record_an_event() {
    let app = app();

    let created = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri(PATH_DISPATCHES)
                .header(STUB_CONTENT_TYPE, STUB_JSON_MIME)
                .header(STUB_AUTHORIZATION, bearer())
                .body(Body::from(STUB_CREATE_JSON))
                .unwrap(),
        )
        .await
        .unwrap();
    let id = json_body(created).await["id"].as_str().unwrap().to_string();

    let transitioned = app
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri(format!("{PATH_DISPATCHES}/{id}/transitions"))
                .header(STUB_CONTENT_TYPE, STUB_JSON_MIME)
                .header(STUB_AUTHORIZATION, bearer_as(Role::TowOperator))
                .body(Body::from(r#"{"to":"assigned"}"#))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(StatusCode::OK, transitioned.status());
    assert_eq!("assigned", json_body(transitioned).await["status"]);

    let events = app
        .oneshot(
            Request::builder()
                .method("GET")
                .uri(format!("{PATH_DISPATCHES}/{id}/events"))
                .header(STUB_AUTHORIZATION, bearer_as(Role::TowOperator))
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(StatusCode::OK, events.status());
    let body = json_body(events).await;
    assert_eq!(1, body.as_array().unwrap().len());
    assert_eq!("assigned", body[0]["to_status"]);
}

// End of File
