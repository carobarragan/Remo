//! src/stub/auth_stub.rs
//! Test fixtures for authentication.

use uuid::Uuid;

use crate::dtos::auth_dto::{LoginRequest, RegisterRequest, TokenResponse, UserResponse};

/// Default stub email.
pub const STUB_EMAIL: &str = "test@remo.dev";

/// Default stub password.
pub const STUB_PASSWORD: &str = "secret12";

/// Default stub JWT.
pub const STUB_TOKEN: &str = "eyJ.stub.token";

/// Builds a [`RegisterRequest`] with sensible defaults.
#[must_use]
pub fn make_register_request() -> RegisterRequest {
    RegisterRequest {
        email: STUB_EMAIL.to_string(),
        password: STUB_PASSWORD.to_string(),
        role: "driver".to_string(),
    }
}

/// Builds a [`LoginRequest`] with sensible defaults.
#[must_use]
pub fn make_login_request() -> LoginRequest {
    LoginRequest {
        email: STUB_EMAIL.to_string(),
        password: STUB_PASSWORD.to_string(),
    }
}

/// Builds a [`UserResponse`] with a fresh id.
#[must_use]
pub fn make_user_response() -> UserResponse {
    UserResponse {
        id: Uuid::new_v4(),
        email: STUB_EMAIL.to_string(),
        roles: vec!["driver".to_string()],
    }
}

/// Builds a [`TokenResponse`] with sensible defaults.
#[must_use]
pub fn make_token_response() -> TokenResponse {
    TokenResponse {
        token: STUB_TOKEN.to_string(),
        token_type: "Bearer".to_string(),
        expires_in: 3600,
    }
}

// End of File
