//! src/dtos/auth_dto.rs
//! Request/response DTOs for authentication.

use serde::Serialize;
use utoipa::ToSchema;
use uuid::Uuid;

/// A bearer token returned on successful authentication.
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

// End of File
