//! tests/message_it.rs
//! Integration tests for dispatch chat message and operator profile endpoints.
//! Uses fake trait implementations (same pattern as dispatch_it.rs).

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
    constant::constants::PATH_API_V1,
    controllers::message_controller::{self, MessageState},
    core::{
        access_scope::AccessScope,
        auth_user::{AuthState, AuthUser},
        errors::AppError,
        jwt::issue_token,
    },
    dtos::dispatch_dto::{CreateDispatchRequest, DispatchEventResponse, DispatchResponse, TransitionRequest},
    dtos::vehicle_dto::VehicleResponse,
    enums::role_enum::Role,
    models::{message_models::DispatchMessage, user_models::UserRole},
    repositories::user_repository::{DynUserRepository, UserRepository},
    services::{
        dispatch_service::DispatchServiceTrait,
        message_service::DispatchMessageServiceTrait,
    },
};

const STUB_SECRET: &str = "test-secret-value";

// ─── Fake user repository (minimal, for RequireRole) ─────────────────────────

struct FakeUserRepo {
    user_id: Uuid,
    role: Role,
}

#[async_trait]
impl UserRepository for FakeUserRepo {
    async fn find_by_email(&self, _email: &str) -> Result<Option<remo::models::user_models::User>, AppError> {
        Ok(None)
    }
    async fn find_by_id(&self, _id: Uuid) -> Result<Option<remo::models::user_models::User>, AppError> {
        Ok(None)
    }
    async fn create_user(&self, _user: &remo::models::user_models::NewUser) -> Result<remo::models::user_models::User, AppError> {
        Err(AppError::Internal("not implemented".to_string()))
    }
    async fn add_role(&self, _user_id: Uuid, _role: Role, _scope_id: Option<Uuid>) -> Result<UserRole, AppError> {
        Err(AppError::Internal("not implemented".to_string()))
    }
    async fn find_roles(&self, _user_id: Uuid) -> Result<Vec<UserRole>, AppError> {
        Ok(vec![UserRole {
            id: Uuid::new_v4(),
            user_id: self.user_id,
            role: self.role,
            scope_id: None,
            valid_from: Utc::now(),
            valid_to: None,
        }])
    }
}

// ─── Fake message service ────────────────────────────────────────────────────

struct FakeMessageService;

#[async_trait]
impl DispatchMessageServiceTrait for FakeMessageService {
    async fn send_message(
        &self,
        dispatch_id: Uuid,
        sender_id: Uuid,
        sender_role: String,
        body: Option<String>,
        _photo_data: Option<serde_json::Value>,
    ) -> Result<DispatchMessage, AppError> {
        Ok(DispatchMessage {
            id: Uuid::new_v4(),
            dispatch_id,
            sender_id,
            sender_role,
            body,
            photo_data: None,
            dttm_created: Utc::now(),
        })
    }

    async fn list_messages(&self, dispatch_id: Uuid) -> Result<Vec<DispatchMessage>, AppError> {
        Ok(vec![DispatchMessage {
            id: Uuid::new_v4(),
            dispatch_id,
            sender_id: Uuid::new_v4(),
            sender_role: "driver".to_string(),
            body: Some("test".to_string()),
            photo_data: None,
            dttm_created: Utc::now(),
        }])
    }
}

// ─── Fake dispatch service (for operator profile) ────────────────────────────

struct FakeDispatchService {
    with_operator: bool,
}

#[async_trait]
impl DispatchServiceTrait for FakeDispatchService {
    async fn create_dispatch(
        &self, _request: &CreateDispatchRequest, _scope: &AccessScope,
    ) -> Result<DispatchResponse, AppError> {
        Err(AppError::Internal("not implemented".to_string()))
    }

    async fn get_dispatch(&self, _scope: &AccessScope, _id: Uuid) -> Result<DispatchResponse, AppError> {
        Ok(DispatchResponse {
            id: Uuid::new_v4(),
            status: "on_route".to_string(),
            dttm_created: Utc::now(),
            dttm_updated: Utc::now(),
            vehicle: VehicleResponse {
                plate: "AA000BB".to_string(),
                class: "car".to_string(),
                fuel: "combustion".to_string(),
                drivetrain: "fwd".to_string(),
                transmission: "manual".to_string(),
                low_clearance: false,
                required_tow_types: vec![],
                capabilities_needed: vec![],
            },
            assigned_unit_id: Some(Uuid::new_v4()),
            incident_lat: Some(-34.6),
            incident_lon: Some(-58.4),
            photos: None,
            delivery_code: None,
            assigned_unit_plate: Some("AB421KJ".to_string()),
            assigned_unit_tow_type: Some("flatbed".to_string()),
            assigned_operator_email: match self.with_operator {
                true => Some("martin@gruas.com".to_string()),
                false => None,
            },
            assigned_operator_name: match self.with_operator {
                true => Some("Martin Quiroga".to_string()),
                false => None,
            },
        })
    }

    async fn transition(
        &self, _caller: &AuthUser, _id: Uuid, _request: &TransitionRequest,
    ) -> Result<DispatchResponse, AppError> {
        Err(AppError::Internal("not implemented".to_string()))
    }

    async fn list_dispatches(&self) -> Result<Vec<DispatchResponse>, AppError> {
        Ok(vec![])
    }

    async fn list_events(
        &self, _scope: &AccessScope, _id: Uuid,
    ) -> Result<Vec<DispatchEventResponse>, AppError> {
        Ok(vec![])
    }

    async fn find_by_operator(&self, _user_id: Uuid) -> Result<Vec<DispatchResponse>, AppError> {
        Ok(vec![])
    }

    async fn find_active_for_driver(&self, _user_id: Uuid) -> Result<Option<DispatchResponse>, AppError> {
        Ok(None)
    }

    async fn find_by_driver(&self, _user_id: Uuid) -> Result<Vec<DispatchResponse>, AppError> {
        Ok(vec![])
    }
}

// ─── Helpers ─────────────────────────────────────────────────────────────────

fn build_app(with_operator: bool, user_id: Uuid, role: Role) -> Router {
    let state = MessageState {
        message_service: Arc::new(FakeMessageService),
        dispatch_service: Arc::new(FakeDispatchService { with_operator }),
    };
    Router::new()
        .nest(PATH_API_V1, message_controller::router().with_state(state))
        .layer(Extension(Arc::new(AuthState {
            jwt_secret: STUB_SECRET.to_string(),
        })))
        .layer(Extension(Arc::new(FakeUserRepo { user_id, role }) as DynUserRepository))
}

// ─── Tests ───────────────────────────────────────────────────────────────────

/// Scenario:
/// POST /dispatches/{id}/messages with a valid text body as a driver
/// Expectation:
/// Returns 201 Created
#[tokio::test]
async fn when_driver_posts_message_should_return_201() {
    let user_id = Uuid::new_v4();
    let dispatch_id = Uuid::new_v4();
    let app = build_app(false, user_id, Role::Driver);
    let token = issue_token(STUB_SECRET, 3600, user_id, &[Role::Driver]).unwrap();

    let response = app
        .oneshot(
            Request::builder()
                .method("POST")
                .uri(format!("/api/v1/dispatches/{dispatch_id}/messages"))
                .header("authorization", format!("Bearer {token}"))
                .header("content-type", "application/json")
                .body(Body::from(r#"{"body":"Hola"}"#))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(StatusCode::CREATED, response.status());
}

/// Scenario:
/// GET /dispatches/{id}/messages as a driver
/// Expectation:
/// Returns 200 with messages array
#[tokio::test]
async fn when_driver_lists_messages_should_return_200() {
    let user_id = Uuid::new_v4();
    let dispatch_id = Uuid::new_v4();
    let app = build_app(false, user_id, Role::Driver);
    let token = issue_token(STUB_SECRET, 3600, user_id, &[Role::Driver]).unwrap();

    let response = app
        .oneshot(
            Request::builder()
                .method("GET")
                .uri(format!("/api/v1/dispatches/{dispatch_id}/messages"))
                .header("authorization", format!("Bearer {token}"))
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(StatusCode::OK, response.status());
    let body = response.into_body().collect().await.unwrap().to_bytes();
    let msgs: Vec<serde_json::Value> = serde_json::from_slice(&body).unwrap();
    assert_eq!(1, msgs.len());
}

/// Scenario:
/// GET /dispatches/{id}/operator-profile with assigned operator
/// Expectation:
/// Returns 200 with operator name
#[tokio::test]
async fn when_operator_assigned_should_return_profile() {
    let user_id = Uuid::new_v4();
    let dispatch_id = Uuid::new_v4();
    let app = build_app(true, user_id, Role::Driver);
    let token = issue_token(STUB_SECRET, 3600, user_id, &[Role::Driver]).unwrap();

    let response = app
        .oneshot(
            Request::builder()
                .method("GET")
                .uri(format!("/api/v1/dispatches/{dispatch_id}/operator-profile"))
                .header("authorization", format!("Bearer {token}"))
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(StatusCode::OK, response.status());
    let body = response.into_body().collect().await.unwrap().to_bytes();
    let profile: serde_json::Value = serde_json::from_slice(&body).unwrap();
    assert_eq!("Martin Quiroga", profile["name"]);
}

/// Scenario:
/// GET /dispatches/{id}/operator-profile with no operator assigned
/// Expectation:
/// Returns 404
#[tokio::test]
async fn when_no_operator_should_return_404() {
    let user_id = Uuid::new_v4();
    let dispatch_id = Uuid::new_v4();
    let app = build_app(false, user_id, Role::Driver);
    let token = issue_token(STUB_SECRET, 3600, user_id, &[Role::Driver]).unwrap();

    let response = app
        .oneshot(
            Request::builder()
                .method("GET")
                .uri(format!("/api/v1/dispatches/{dispatch_id}/operator-profile"))
                .header("authorization", format!("Bearer {token}"))
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(StatusCode::NOT_FOUND, response.status());
}

// End of File
