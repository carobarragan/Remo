//! tests/auth_it.rs
//! End-to-end auth test over an in-memory fake user store: register → login → me, plus a
//! protected route rejecting an anonymous request. Real hashing and JWT, no database. See §4.2.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::sync::{Arc, Mutex};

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
    constant::constants::{
        PATH_API_V1, PATH_API_V1_AUTH, PATH_API_V1_AUTH_LOGIN, PATH_API_V1_AUTH_ME,
        PATH_API_V1_AUTH_REGISTER, PATH_API_V1_DISPATCHES,
    },
    controllers::{auth_controller, dispatch_controller},
    core::{access_scope::AccessScope, auth_user::AuthState, errors::AppError},
    enums::{dispatch_status_enum::DispatchStatus, role_enum::Role},
    models::{
        dispatch_models::{Dispatch, DispatchEvent},
        user_models::{NewUser, User, UserRole},
        vehicle_models::{NewVehicle, Vehicle},
    },
    repositories::{
        dispatch_repository::DispatchRepository, user_repository::UserRepository,
        vehicle_repository::VehicleRepository,
    },
    services::{
        auth_service::{AuthService, DynAuthService},
        dispatch_service::{DispatchService, DynDispatchService},
    },
};

const STUB_SECRET: &str = "test-secret-value";
const STUB_EMAIL: &str = "a@b.com";
const STUB_REGISTER_JSON: &str = r#"{"email":"a@b.com","password":"secret12","role":"dispatcher"}"#;
const STUB_LOGIN_JSON: &str = r#"{"email":"a@b.com","password":"secret12"}"#;
const STUB_CONTENT_TYPE: &str = "content-type";
const STUB_JSON_MIME: &str = "application/json";
const STUB_AUTHORIZATION: &str = "authorization";

/// In-memory user store backing the real [`AuthService`].
#[derive(Default)]
struct FakeUserRepository {
    users: Mutex<Vec<User>>,
    roles: Mutex<Vec<UserRole>>,
}

#[async_trait]
impl UserRepository for FakeUserRepository {
    async fn find_by_email(&self, email: &str) -> Result<Option<User>, AppError> {
        Ok(self
            .users
            .lock()
            .unwrap()
            .iter()
            .find(|user| user.email == email)
            .cloned())
    }

    async fn find_by_id(&self, id: Uuid) -> Result<Option<User>, AppError> {
        Ok(self
            .users
            .lock()
            .unwrap()
            .iter()
            .find(|user| user.id == id)
            .cloned())
    }

    async fn create_user(&self, user: &NewUser) -> Result<User, AppError> {
        let now = Utc::now();
        let stored = User {
            id: Uuid::new_v4(),
            email: user.email.clone(),
            password_hash: user.password_hash.clone(),
            dttm_created: now,
            dttm_updated: now,
        };
        self.users.lock().unwrap().push(stored.clone());
        Ok(stored)
    }

    async fn add_role(
        &self,
        user_id: Uuid,
        role: Role,
        scope_id: Option<Uuid>,
    ) -> Result<UserRole, AppError> {
        let now = Utc::now();
        let grant = UserRole {
            id: Uuid::new_v4(),
            user_id,
            role,
            scope_id,
            valid_from: now,
            valid_to: None,
        };
        self.roles.lock().unwrap().push(grant.clone());
        Ok(grant)
    }

    async fn find_roles(&self, user_id: Uuid) -> Result<Vec<UserRole>, AppError> {
        Ok(self
            .roles
            .lock()
            .unwrap()
            .iter()
            .filter(|grant| grant.user_id == user_id)
            .cloned()
            .collect())
    }
}

/// Dispatch repository stub — never reached by the anonymous request under test.
#[derive(Default)]
struct UnusedDispatchRepository;

#[async_trait]
impl DispatchRepository for UnusedDispatchRepository {
    async fn create(
        &self,
        _vehicle_id: Uuid,
        _incident_lat: f64,
        _incident_lon: f64,
    ) -> Result<Dispatch, AppError> {
        Err(AppError::Internal("not used in this test".to_string()))
    }
    async fn find_by_id(&self, _scope: &AccessScope, _id: Uuid) -> Result<Dispatch, AppError> {
        Err(AppError::Internal("not used in this test".to_string()))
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

/// Vehicle repository stub — never reached by the anonymous request under test.
#[derive(Default)]
struct UnusedVehicleRepository;

#[async_trait]
impl VehicleRepository for UnusedVehicleRepository {
    async fn upsert(&self, _vehicle: &NewVehicle) -> Result<Vehicle, AppError> {
        Err(AppError::Internal("not used in this test".to_string()))
    }
    async fn find_by_id(&self, _id: Uuid) -> Result<Vehicle, AppError> {
        Err(AppError::Internal("not used in this test".to_string()))
    }
    async fn link_owner(&self, _user_id: Uuid, _vehicle_id: Uuid) -> Result<(), AppError> {
        Err(AppError::Internal("not used in this test".to_string()))
    }
}

/// Builds the full router: real auth service over the fake user store, plus the protected
/// dispatch routes and the shared auth-state extension.
fn app() -> Router {
    let auth: DynAuthService = Arc::new(AuthService::new(
        Arc::new(FakeUserRepository::default()),
        STUB_SECRET.to_string(),
        3600,
    ));
    let dispatch: DynDispatchService = Arc::new(DispatchService::new(
        Arc::new(UnusedDispatchRepository),
        Arc::new(UnusedVehicleRepository),
    ));
    Router::new()
        .nest(
            PATH_API_V1,
            dispatch_controller::router().with_state(dispatch),
        )
        .nest(PATH_API_V1_AUTH, auth_controller::router().with_state(auth))
        .layer(Extension(Arc::new(AuthState {
            jwt_secret: STUB_SECRET.to_string(),
        })))
}

/// Reads a JSON response body into a `serde_json::Value`.
async fn json_body(response: axum::response::Response) -> serde_json::Value {
    let bytes = response.into_body().collect().await.unwrap().to_bytes();
    serde_json::from_slice(&bytes).unwrap()
}

/// Posts a JSON body to `uri` and returns the response.
async fn post_json(app: &Router, uri: &str, body: &'static str) -> axum::response::Response {
    app.clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri(uri)
                .header(STUB_CONTENT_TYPE, STUB_JSON_MIME)
                .body(Body::from(body))
                .unwrap(),
        )
        .await
        .unwrap()
}

/// Scenario:
/// A user registers, then logs in with the same credentials
/// Expectation:
/// Register returns 201 with the email; login returns 200 with a non-empty token
#[tokio::test]
async fn when_registering_then_logging_in_should_return_token() {
    let app = app();

    let registered = post_json(&app, PATH_API_V1_AUTH_REGISTER, STUB_REGISTER_JSON).await;
    assert_eq!(StatusCode::CREATED, registered.status());
    assert_eq!(STUB_EMAIL, json_body(registered).await["email"]);

    let logged_in = post_json(&app, PATH_API_V1_AUTH_LOGIN, STUB_LOGIN_JSON).await;
    assert_eq!(StatusCode::OK, logged_in.status());
    let body = json_body(logged_in).await;
    assert_eq!("Bearer", body["token_type"]);
    assert!(!body["token"].as_str().unwrap().is_empty());
}

/// Scenario:
/// A registered, logged-in user calls `/auth/me` with its bearer token
/// Expectation:
/// The response is 200 with the caller's email
#[tokio::test]
async fn when_calling_me_with_token_should_return_current_user() {
    let app = app();
    post_json(&app, PATH_API_V1_AUTH_REGISTER, STUB_REGISTER_JSON).await;
    let logged_in = post_json(&app, PATH_API_V1_AUTH_LOGIN, STUB_LOGIN_JSON).await;
    let token = json_body(logged_in).await["token"]
        .as_str()
        .unwrap()
        .to_string();

    let me = app
        .oneshot(
            Request::builder()
                .method("GET")
                .uri(PATH_API_V1_AUTH_ME)
                .header(STUB_AUTHORIZATION, format!("Bearer {token}"))
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();

    assert_eq!(StatusCode::OK, me.status());
    assert_eq!(STUB_EMAIL, json_body(me).await["email"]);
}

/// Scenario:
/// An anonymous request hits a protected dispatch route
/// Expectation:
/// The response is 401 Unauthorized
#[tokio::test]
async fn when_calling_protected_route_without_token_should_return_unauthorized() {
    let response = app()
        .oneshot(
            Request::builder()
                .method("GET")
                .uri(format!("{PATH_API_V1_DISPATCHES}/{}", Uuid::new_v4()))
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();

    assert_eq!(StatusCode::UNAUTHORIZED, response.status());
}

// End of File
