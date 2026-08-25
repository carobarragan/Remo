//! tests/auth_it.rs
//! End-to-end auth test over an in-memory fake user store: OTP register → verify → me, plus a
//! protected route rejecting an anonymous request. Real hashing and JWT, no database.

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
        PATH_API_V1, PATH_API_V1_AUTH, PATH_API_V1_AUTH_ME, PATH_API_V1_AUTH_OTP_REGISTER,
        PATH_API_V1_AUTH_OTP_SEND, PATH_API_V1_AUTH_OTP_VERIFY, PATH_API_V1_DISPATCHES,
    },
    controllers::{auth_controller, auth_controller::AuthRouterState, dispatch_controller, matching_controller},
    core::{access_scope::AccessScope, auth_user::AuthState, errors::AppError},
    dtos::matching_dto::CandidateResponse,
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
    services::{
        auth_service::{AuthService, DynAuthService},
        dispatch_service::{DispatchService, DynDispatchService},
        matching_service::{DynMatchingService, MatchingServiceTrait},
        otp_service::{DynOtpService, OtpService},
    },
};

const STUB_SECRET: &str = "test-secret-value";
const STUB_EMAIL: &str = "a@b.com";
const STUB_CONTENT_TYPE: &str = "content-type";
const STUB_JSON_MIME: &str = "application/json";
const STUB_AUTHORIZATION: &str = "authorization";

/// In-memory user store backing the real [`AuthService`] and [`OtpService`].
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
        _photos: Option<serde_json::Value>,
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

/// Matching service stub — never reached in these tests (auth is checked before handler runs).
#[derive(Default)]
struct UnusedMatchingService;

#[async_trait]
impl MatchingServiceTrait for UnusedMatchingService {
    async fn candidates(
        &self,
        _scope: &AccessScope,
        _dispatch_id: Uuid,
    ) -> Result<Vec<CandidateResponse>, AppError> {
        Err(AppError::Internal("not used in this test".to_string()))
    }
}

/// Builds the full router: real auth + OTP services over the fake user store, plus the protected
/// dispatch routes and the shared auth-state extension. Returns the router and the OTP service
/// so tests can read `last_code()`.
fn app_with_otp() -> (Router, Arc<OtpService>) {
    let user_repo: DynUserRepository = Arc::new(FakeUserRepository::default());
    let auth: DynAuthService = Arc::new(AuthService::new(user_repo.clone()));
    let otp_svc = Arc::new(OtpService::new(
        user_repo.clone(),
        STUB_SECRET.to_string(),
        3600,
        None,
    ));
    let otp: DynOtpService = otp_svc.clone();
    let auth_state = AuthRouterState { auth, otp };
    let dispatch: DynDispatchService = Arc::new(DispatchService::new(
        Arc::new(UnusedDispatchRepository),
        Arc::new(UnusedVehicleRepository),
    ));
    let matching: DynMatchingService = Arc::new(UnusedMatchingService);
    let api = dispatch_controller::router()
        .with_state(dispatch)
        .merge(matching_controller::router().with_state(matching));
    let router = Router::new()
        .nest(PATH_API_V1, api)
        .nest(PATH_API_V1_AUTH, auth_controller::router().with_state(auth_state))
        .layer(Extension(user_repo))
        .layer(Extension(Arc::new(AuthState {
            jwt_secret: STUB_SECRET.to_string(),
        })));
    (router, otp_svc)
}

/// Reads a JSON response body into a `serde_json::Value`.
async fn json_body(response: axum::response::Response) -> serde_json::Value {
    let bytes = response.into_body().collect().await.unwrap().to_bytes();
    serde_json::from_slice(&bytes).unwrap()
}

/// Posts a JSON body to `uri` and returns the response.
async fn post_json(app: &Router, uri: &str, body: &str) -> axum::response::Response {
    app.clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri(uri)
                .header(STUB_CONTENT_TYPE, STUB_JSON_MIME)
                .body(Body::from(body.to_owned()))
                .unwrap(),
        )
        .await
        .unwrap()
}

/// Sends an OTP to `email`, verifies it (new user flow), and registers with `role`.
/// Returns the bearer token string.
async fn register_via_otp(app: &Router, otp_svc: &OtpService, email: &str, role: &str) -> String {
    // Step 1: send code
    let send = post_json(app, PATH_API_V1_AUTH_OTP_SEND, &format!(r#"{{"email":"{email}"}}"#)).await;
    assert_eq!(StatusCode::OK, send.status());
    let code = otp_svc.last_code.lock().unwrap().clone().expect("code was set");
    // Step 2: verify code — marks cache entry as verified=true, returns needs_role:true for new user
    let verify = post_json(
        app,
        PATH_API_V1_AUTH_OTP_VERIFY,
        &format!(r#"{{"email":"{email}","code":"{code}"}}"#),
    )
    .await;
    assert_eq!(StatusCode::OK, verify.status());
    // Step 3: register with role — reads the verified cache entry
    let reg = post_json(
        app,
        PATH_API_V1_AUTH_OTP_REGISTER,
        &format!(r#"{{"email":"{email}","role":"{role}"}}"#),
    )
    .await;
    assert_eq!(StatusCode::CREATED, reg.status());
    json_body(reg).await["token"].as_str().unwrap().to_string()
}

/// Logs in an already-registered user via OTP verify. Returns the bearer token string.
async fn login_via_otp(app: &Router, otp_svc: &OtpService, email: &str) -> String {
    let send = post_json(app, PATH_API_V1_AUTH_OTP_SEND, &format!(r#"{{"email":"{email}"}}"#)).await;
    assert_eq!(StatusCode::OK, send.status());
    let code = otp_svc.last_code.lock().unwrap().clone().expect("code was set");
    let verify = post_json(
        app,
        PATH_API_V1_AUTH_OTP_VERIFY,
        &format!(r#"{{"email":"{email}","code":"{code}"}}"#),
    )
    .await;
    assert_eq!(StatusCode::OK, verify.status());
    // OtpVerifyResponse: { token: { token: "...", token_type: "Bearer", ... }, needs_role: false }
    json_body(verify).await["token"]["token"].as_str().unwrap().to_string()
}

/// Scenario:
/// A user registers via OTP, then logs in again via OTP verify
/// Expectation:
/// Register returns 201 with a token; verify returns 200 with a non-empty token
#[tokio::test]
async fn when_registering_then_logging_in_should_return_token() {
    let (app, otp_svc) = app_with_otp();

    let token = register_via_otp(&app, &otp_svc, STUB_EMAIL, "driver").await;
    assert!(!token.is_empty());

    let login_token = login_via_otp(&app, &otp_svc, STUB_EMAIL).await;
    assert!(!login_token.is_empty());
}

/// Scenario:
/// A registered, logged-in user calls `/auth/me` with its bearer token
/// Expectation:
/// The response is 200 with the caller's email
#[tokio::test]
async fn when_calling_me_with_token_should_return_current_user() {
    let (app, otp_svc) = app_with_otp();
    let token = register_via_otp(&app, &otp_svc, STUB_EMAIL, "driver").await;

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
    let (app, _) = app_with_otp();
    let response = app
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

/// Scenario:
/// A driver token hits the candidates endpoint (driver or dispatcher allowed)
/// Expectation:
/// The response is NOT 401 or 403 (the role check passes; a 500 from the stub repo is expected)
#[tokio::test]
async fn when_driver_calls_candidates_endpoint_should_pass_role_check() {
    let (app, otp_svc) = app_with_otp();
    let token = register_via_otp(&app, &otp_svc, STUB_EMAIL, "driver").await;

    let response = app
        .oneshot(
            Request::builder()
                .method("GET")
                .uri(format!("{}/dispatches/{}/candidates", PATH_API_V1, Uuid::new_v4()))
                .header(STUB_AUTHORIZATION, format!("Bearer {token}"))
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();

    assert_ne!(StatusCode::UNAUTHORIZED, response.status());
    assert_ne!(StatusCode::FORBIDDEN, response.status());
}

/// Scenario:
/// A driver token hits a dispatch endpoint (driver is allowed)
/// Expectation:
/// The response is NOT 401 or 403 (the role check passes; a 500 from the stub repo is expected)
#[tokio::test]
async fn when_driver_calls_dispatch_endpoint_should_pass_role_check() {
    let (app, otp_svc) = app_with_otp();
    let token = register_via_otp(&app, &otp_svc, STUB_EMAIL, "driver").await;

    let response = app
        .oneshot(
            Request::builder()
                .method("GET")
                .uri(format!("{}/dispatches/{}", PATH_API_V1, Uuid::new_v4()))
                .header(STUB_AUTHORIZATION, format!("Bearer {token}"))
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();

    // Should NOT be 401 or 403 — the role check passed.
    // The stub dispatch repo returns 500, which is fine — we're testing auth, not dispatch.
    assert_ne!(StatusCode::UNAUTHORIZED, response.status());
    assert_ne!(StatusCode::FORBIDDEN, response.status());
}

// End of File
