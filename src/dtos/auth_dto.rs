//! src/dtos/auth_dto.rs
//! Request/response DTOs for authentication.

use serde::{Deserialize, Serialize};
use utoipa::ToSchema;
use uuid::Uuid;

/// Payload to register a new user.
/// `role` must be a canonical text value: `driver`, `tow_operator`, `dispatcher`, `shop_staff`.
#[derive(Debug, Deserialize, ToSchema)]
pub struct RegisterRequest {
    /// Login email.
    pub email: String,
    /// Plaintext password (validated and hashed server-side; never stored).
    pub password: String,
    /// Role to grant (canonical text: `driver`, `tow_operator`, `dispatcher`, `shop_staff`).
    pub role: String,
}

/// Payload to log in.
#[derive(Debug, Deserialize, ToSchema)]
pub struct LoginRequest {
    /// Login email.
    pub email: String,
    /// Plaintext password.
    pub password: String,
}

/// A bearer token returned on successful login.
#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct TokenResponse {
    /// The signed JWT.
    pub token: String,
    /// Token scheme, always `Bearer`.
    pub token_type: String,
    /// Lifetime in seconds.
    pub expires_in: i64,
}

/// A user as returned by the API (never includes the password hash).
#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct UserResponse {
    /// Unique user id.
    pub id: Uuid,
    /// Login email.
    pub email: String,
    /// Roles held, in canonical text.
    pub roles: Vec<String>,
}

// ─── Tests ───────────────────────────────────────────────────────────────────

/// Unit test cases
#[cfg(test)]
mod tests {
    use super::*;

    const STUB_EMAIL: &str = "a@b.com";
    const STUB_REGISTER_JSON: &str = r#"{"email":"a@b.com","password":"secret12","role":"driver"}"#;

    /// Scenario:
    /// A register payload is deserialized from JSON
    /// Expectation:
    /// The email and role fields are read as sent
    #[test]
    fn when_deserializing_register_request_should_read_fields() {
        let req: RegisterRequest = serde_json::from_str(STUB_REGISTER_JSON).expect("valid json");
        assert_eq!(STUB_EMAIL, req.email);
        assert_eq!("driver", req.role);
    }
}

// End of File
