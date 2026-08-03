//! src/controllers/auth_controller.rs
//! HTTP surface for authentication. Handlers only route; logic lives in the auth service.

use axum::{
    Json, Router,
    extract::State,
    http::StatusCode,
    routing::{get, post},
};

use crate::{
    constant::constants::{
        PATH_API_V1_AUTH_LOGIN, PATH_API_V1_AUTH_ME, PATH_API_V1_AUTH_REGISTER, PATH_LOGIN,
        PATH_ME, PATH_REGISTER,
    },
    core::{errors::AppError, require_role::{AnyAuthenticated, RequireRole}},
    dtos::auth_dto::{LoginRequest, RegisterRequest, TokenResponse, UserResponse},
    services::auth_service::DynAuthService,
};

/// Mounts the auth routes onto a router carrying [`DynAuthService`] state.
pub fn router() -> Router<DynAuthService> {
    Router::new()
        .route(PATH_REGISTER, post(register))
        .route(PATH_LOGIN, post(login))
        .route(PATH_ME, get(me))
}

/// Registers a new user; `201 Created` on success.
/// # Errors
/// [`AppError`] as mapped by the service (`400` invalid, `409` duplicate email).
#[utoipa::path(
    post,
    path = PATH_API_V1_AUTH_REGISTER,
    request_body = RegisterRequest,
    responses(
        (status = CREATED, body = UserResponse, description = "User created"),
        (status = BAD_REQUEST, description = "Invalid input"),
        (status = CONFLICT, description = "Email already registered"),
        (status = INTERNAL_SERVER_ERROR, description = "Register failed")
    ),
    tag = "auth"
)]
pub async fn register(
    State(auth): State<DynAuthService>,
    Json(request): Json<RegisterRequest>,
) -> Result<(StatusCode, Json<UserResponse>), AppError> {
    match auth.register(&request).await {
        Ok(response) => Ok((StatusCode::CREATED, Json(response))),
        Err(e) => Err(e),
    }
}

/// Logs in and returns a bearer token.
/// # Errors
/// [`AppError`] as mapped by the service (`401` on bad credentials).
#[utoipa::path(
    post,
    path = PATH_API_V1_AUTH_LOGIN,
    request_body = LoginRequest,
    responses(
        (status = OK, body = TokenResponse, description = "Authenticated"),
        (status = UNAUTHORIZED, description = "Invalid credentials"),
        (status = INTERNAL_SERVER_ERROR, description = "Login failed")
    ),
    tag = "auth"
)]
pub async fn login(
    State(auth): State<DynAuthService>,
    Json(request): Json<LoginRequest>,
) -> Result<Json<TokenResponse>, AppError> {
    match auth.login(&request).await {
        Ok(response) => Ok(Json(response)),
        Err(e) => Err(e),
    }
}

/// Returns the authenticated user.
/// # Errors
/// [`AppError`] as mapped by the service (`401` without a valid token).
#[utoipa::path(
    get,
    path = PATH_API_V1_AUTH_ME,
    responses(
        (status = OK, body = UserResponse, description = "Current user"),
        (status = UNAUTHORIZED, description = "Not authenticated"),
        (status = INTERNAL_SERVER_ERROR, description = "Lookup failed")
    ),
    tag = "auth"
)]
pub async fn me(
    State(auth): State<DynAuthService>,
    guard: RequireRole<AnyAuthenticated>,
) -> Result<Json<UserResponse>, AppError> {
    match auth.me(guard.user_id).await {
        Ok(response) => Ok(Json(response)),
        Err(e) => Err(e),
    }
}

// ─── Tests ───────────────────────────────────────────────────────────────────

/// Unit test cases
#[cfg(test)]
mod tests {
    use super::*;
    use crate::services::auth_service::MockAuthServiceTrait;
    use axum::response::IntoResponse;
    use std::sync::Arc;
    use uuid::Uuid;

    const STUB_EMAIL: &str = "a@b.com";
    const STUB_PASSWORD: &str = "secret12";
    const STUB_TOKEN: &str = "a.b.c";

    // ── register ────────────────────────────────────────────────────────────────

    /// Scenario:
    /// A register request the service accepts
    /// Expectation:
    /// The handler responds 201 Created
    #[tokio::test]
    async fn when_register_succeeds_should_return_created() {
        let mut mock = MockAuthServiceTrait::new();
        mock.expect_register().return_once(|_| Ok(stub_user()));

        let response = register(State(Arc::new(mock)), Json(stub_register()))
            .await
            .into_response();

        assert_eq!(StatusCode::CREATED, response.status());
    }

    /// Scenario:
    /// A register request the service rejects as a duplicate email
    /// Expectation:
    /// The handler responds 409 Conflict
    #[tokio::test]
    async fn when_register_conflicts_should_return_conflict() {
        let mut mock = MockAuthServiceTrait::new();
        mock.expect_register()
            .return_once(|_| Err(AppError::Conflict("email already registered".to_string())));

        let response = register(State(Arc::new(mock)), Json(stub_register()))
            .await
            .into_response();

        assert_eq!(StatusCode::CONFLICT, response.status());
    }

    // ── login ───────────────────────────────────────────────────────────────────

    /// Scenario:
    /// A login the service accepts
    /// Expectation:
    /// The handler responds 200 OK
    #[tokio::test]
    async fn when_login_succeeds_should_return_ok() {
        let mut mock = MockAuthServiceTrait::new();
        mock.expect_login().return_once(|_| {
            Ok(TokenResponse {
                token: STUB_TOKEN.to_string(),
                token_type: "Bearer".to_string(),
                expires_in: 3600,
            })
        });

        let response = login(State(Arc::new(mock)), Json(stub_login()))
            .await
            .into_response();

        assert_eq!(StatusCode::OK, response.status());
    }

    /// Scenario:
    /// A login the service rejects
    /// Expectation:
    /// The handler responds 401 Unauthorized
    #[tokio::test]
    async fn when_login_fails_should_return_unauthorized() {
        let mut mock = MockAuthServiceTrait::new();
        mock.expect_login()
            .return_once(|_| Err(AppError::Unauthorized("invalid credentials".to_string())));

        let response = login(State(Arc::new(mock)), Json(stub_login()))
            .await
            .into_response();

        assert_eq!(StatusCode::UNAUTHORIZED, response.status());
    }

    // ── Helpers ──────────────────────────────────────────────────────────────────

    /// Builds a [`RegisterRequest`] stub for handler tests.
    fn stub_register() -> RegisterRequest {
        RegisterRequest {
            email: STUB_EMAIL.to_string(),
            password: STUB_PASSWORD.to_string(),
            role: "driver".to_string(),
        }
    }

    /// Builds a [`LoginRequest`] stub for handler tests.
    fn stub_login() -> LoginRequest {
        LoginRequest {
            email: STUB_EMAIL.to_string(),
            password: STUB_PASSWORD.to_string(),
        }
    }

    /// Builds a [`UserResponse`] stub for handler tests.
    fn stub_user() -> UserResponse {
        UserResponse {
            id: Uuid::new_v4(),
            email: STUB_EMAIL.to_string(),
            roles: vec!["driver".to_string()],
        }
    }
}

// End of File
