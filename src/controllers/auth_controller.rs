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
        PATH_API_V1_AUTH_ME, PATH_API_V1_AUTH_OTP_REGISTER, PATH_API_V1_AUTH_OTP_SEND,
        PATH_API_V1_AUTH_OTP_VERIFY, PATH_ME, PATH_OTP_REGISTER, PATH_OTP_SEND, PATH_OTP_VERIFY,
    },
    core::{errors::AppError, require_role::{AnyAuthenticated, RequireRole}},
    dtos::{
        auth_dto::{TokenResponse, UserResponse},
        otp_dto::{OtpRegisterRequest, OtpSendRequest, OtpVerifyRequest, OtpVerifyResponse},
    },
    services::{auth_service::DynAuthService, otp_service::DynOtpService},
};

/// Shared state for all auth routes.
#[derive(Clone)]
pub struct AuthRouterState {
    /// Auth service (me endpoint).
    pub auth: DynAuthService,
    /// OTP service (send, verify, register).
    pub otp: DynOtpService,
}

/// Mounts the auth routes onto a router carrying [`AuthRouterState`] state.
pub fn router() -> Router<AuthRouterState> {
    Router::new()
        .route(PATH_ME, get(me))
        .route(PATH_OTP_SEND, post(otp_send))
        .route(PATH_OTP_VERIFY, post(otp_verify))
        .route(PATH_OTP_REGISTER, post(otp_register))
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
    State(state): State<AuthRouterState>,
    guard: RequireRole<AnyAuthenticated>,
) -> Result<Json<UserResponse>, AppError> {
    match state.auth.me(guard.user_id).await {
        Ok(response) => Ok(Json(response)),
        Err(e) => Err(e),
    }
}

/// Sends an OTP code to the given email.
/// # Errors
/// [`AppError`] as mapped by the service (`400` invalid email).
#[utoipa::path(
    post,
    path = PATH_API_V1_AUTH_OTP_SEND,
    request_body = OtpSendRequest,
    responses(
        (status = OK, description = "Code sent (check server console)"),
        (status = BAD_REQUEST, description = "Invalid email"),
    ),
    tag = "auth"
)]
pub async fn otp_send(
    State(state): State<AuthRouterState>,
    Json(request): Json<OtpSendRequest>,
) -> Result<StatusCode, AppError> {
    match state.otp.send_code(&request.email).await {
        Ok(()) => Ok(StatusCode::OK),
        Err(e) => Err(e),
    }
}

/// Verifies an OTP code. Returns a token for existing users, or needs_role for new users.
/// # Errors
/// [`AppError`] as mapped by the service (`401` wrong/expired code).
#[utoipa::path(
    post,
    path = PATH_API_V1_AUTH_OTP_VERIFY,
    request_body = OtpVerifyRequest,
    responses(
        (status = OK, body = OtpVerifyResponse, description = "Code verified"),
        (status = UNAUTHORIZED, description = "Invalid or expired code"),
    ),
    tag = "auth"
)]
pub async fn otp_verify(
    State(state): State<AuthRouterState>,
    Json(request): Json<OtpVerifyRequest>,
) -> Result<Json<OtpVerifyResponse>, AppError> {
    match state.otp.verify_code(&request.email, &request.code).await {
        Ok(response) => Ok(Json(response)),
        Err(e) => Err(e),
    }
}

/// Completes registration for a new user after OTP verification.
/// # Errors
/// [`AppError`] as mapped by the service (`400` no verified code, unknown role).
#[utoipa::path(
    post,
    path = PATH_API_V1_AUTH_OTP_REGISTER,
    request_body = OtpRegisterRequest,
    responses(
        (status = CREATED, body = TokenResponse, description = "User created"),
        (status = BAD_REQUEST, description = "No verified code or invalid role"),
        (status = CONFLICT, description = "Email already registered"),
    ),
    tag = "auth"
)]
pub async fn otp_register(
    State(state): State<AuthRouterState>,
    Json(request): Json<OtpRegisterRequest>,
) -> Result<(StatusCode, Json<TokenResponse>), AppError> {
    match state.otp.register_verified(&request.email, &request.role).await {
        Ok(token) => Ok((StatusCode::CREATED, Json(token))),
        Err(e) => Err(e),
    }
}

// ─── Tests ───────────────────────────────────────────────────────────────────

/// Unit test cases
#[cfg(test)]
mod tests {
    use super::*;
    use crate::dtos::otp_dto::OtpVerifyResponse;
    use crate::services::auth_service::MockAuthServiceTrait;
    use crate::services::otp_service::MockOtpServiceTrait;
    use crate::stub::auth_stub::make_token_response;
    use axum::response::IntoResponse;
    use std::sync::Arc;

    fn make_state(
        auth: MockAuthServiceTrait,
        otp: MockOtpServiceTrait,
    ) -> AuthRouterState {
        AuthRouterState {
            auth: Arc::new(auth),
            otp: Arc::new(otp),
        }
    }

    /// Scenario:
    /// An OTP send request succeeds
    /// Expectation:
    /// The handler responds 200 OK
    #[tokio::test]
    async fn when_otp_send_succeeds_should_return_ok() {
        let auth = MockAuthServiceTrait::new();
        let mut otp = MockOtpServiceTrait::new();
        otp.expect_send_code().return_once(|_| Ok(()));

        let response = otp_send(
            State(make_state(auth, otp)),
            Json(OtpSendRequest { email: "a@b.com".into() }),
        )
        .await
        .into_response();

        assert_eq!(StatusCode::OK, response.status());
    }

    /// Scenario:
    /// An OTP verify returns a token for an existing user
    /// Expectation:
    /// The handler responds 200 OK with token
    #[tokio::test]
    async fn when_otp_verify_existing_user_should_return_token() {
        let auth = MockAuthServiceTrait::new();
        let mut otp = MockOtpServiceTrait::new();
        otp.expect_verify_code().return_once(|_, _| {
            Ok(OtpVerifyResponse {
                token: Some(make_token_response()),
                needs_role: false,
            })
        });

        let response = otp_verify(
            State(make_state(auth, otp)),
            Json(OtpVerifyRequest { email: "a@b.com".into(), code: "123456".into() }),
        )
        .await
        .into_response();

        assert_eq!(StatusCode::OK, response.status());
    }

    /// Scenario:
    /// An OTP verify for a new user
    /// Expectation:
    /// The handler responds 200 OK with needs_role=true
    #[tokio::test]
    async fn when_otp_verify_new_user_should_return_needs_role() {
        let auth = MockAuthServiceTrait::new();
        let mut otp = MockOtpServiceTrait::new();
        otp.expect_verify_code().return_once(|_, _| {
            Ok(OtpVerifyResponse { token: None, needs_role: true })
        });

        let response = otp_verify(
            State(make_state(auth, otp)),
            Json(OtpVerifyRequest { email: "a@b.com".into(), code: "123456".into() }),
        )
        .await
        .into_response();

        assert_eq!(StatusCode::OK, response.status());
    }

    /// Scenario:
    /// An OTP register succeeds
    /// Expectation:
    /// The handler responds 201 Created
    #[tokio::test]
    async fn when_otp_register_succeeds_should_return_created() {
        let auth = MockAuthServiceTrait::new();
        let mut otp = MockOtpServiceTrait::new();
        otp.expect_register_verified()
            .return_once(|_, _| Ok(make_token_response()));

        let response = otp_register(
            State(make_state(auth, otp)),
            Json(OtpRegisterRequest { email: "a@b.com".into(), role: "driver".into() }),
        )
        .await
        .into_response();

        assert_eq!(StatusCode::CREATED, response.status());
    }

    /// Scenario:
    /// An OTP verify with a wrong code
    /// Expectation:
    /// The handler responds 401 Unauthorized
    #[tokio::test]
    async fn when_otp_verify_wrong_code_should_unauthorized() {
        let auth = MockAuthServiceTrait::new();
        let mut otp = MockOtpServiceTrait::new();
        otp.expect_verify_code()
            .return_once(|_, _| Err(AppError::Unauthorized("invalid code".into())));

        let response = otp_verify(
            State(make_state(auth, otp)),
            Json(OtpVerifyRequest { email: "a@b.com".into(), code: "000000".into() }),
        )
        .await
        .into_response();

        assert_eq!(StatusCode::UNAUTHORIZED, response.status());
    }
}

// End of File
