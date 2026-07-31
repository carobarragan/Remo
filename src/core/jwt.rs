//! src/core/jwt.rs
//! JWT issuing/verification (HS256). Claims carry the user id and roles. See docs/ANALISIS.md §7.

use jsonwebtoken::{Algorithm, DecodingKey, EncodingKey, Header, Validation, decode, encode};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::core::errors::AppError;
use crate::enums::role_enum::Role;

/// Claims carried by an access token.
#[derive(Debug, Serialize, Deserialize)]
pub struct Claims {
    /// Subject: the user id.
    pub sub: Uuid,
    /// Roles held by the user (active-role selection is 2b).
    pub roles: Vec<Role>,
    /// Expiry (Unix seconds).
    pub exp: i64,
    /// Issued-at (Unix seconds).
    pub iat: i64,
}

/// Issues an HS256 token valid for `ttl_secs` seconds.
/// # Errors
/// [`AppError::Internal`] if encoding fails.
pub fn issue_token(
    secret: &str,
    ttl_secs: i64,
    user_id: Uuid,
    roles: &[Role],
) -> Result<String, AppError> {
    let now = chrono::Utc::now().timestamp();
    let claims = Claims {
        sub: user_id,
        roles: roles.to_vec(),
        iat: now,
        exp: now + ttl_secs,
    };
    match encode(
        &Header::new(Algorithm::HS256),
        &claims,
        &EncodingKey::from_secret(secret.as_bytes()),
    ) {
        Ok(token) => Ok(token),
        Err(e) => Err(AppError::Internal(format!("failed to issue token: {e}"))),
    }
}

/// Verifies an HS256 token and returns its claims.
/// # Errors
/// [`AppError::Unauthorized`] if the token is invalid, tampered or expired.
pub fn verify_token(secret: &str, token: &str) -> Result<Claims, AppError> {
    let validation = Validation::new(Algorithm::HS256);
    match decode::<Claims>(
        token,
        &DecodingKey::from_secret(secret.as_bytes()),
        &validation,
    ) {
        Ok(data) => Ok(data.claims),
        Err(e) => Err(AppError::Unauthorized(format!("invalid token: {e}"))),
    }
}

// ─── Tests ───────────────────────────────────────────────────────────────────

/// Unit test cases
#[cfg(test)]
mod tests {
    use super::*;

    const STUB_SECRET: &str = "test-secret-value";

    /// Scenario:
    /// A token is issued then verified
    /// Expectation:
    /// The subject and roles round-trip
    #[test]
    fn when_issuing_then_verifying_should_round_trip() {
        let user_id = Uuid::new_v4();
        let token = issue_token(STUB_SECRET, 3600, user_id, &[Role::Dispatcher]).unwrap();
        let claims = verify_token(STUB_SECRET, &token).unwrap();
        assert_eq!(user_id, claims.sub);
        assert_eq!(vec![Role::Dispatcher], claims.roles);
    }

    /// Scenario:
    /// A token verified with the wrong secret, and an expired token
    /// Expectation:
    /// Both are rejected
    #[test]
    fn when_token_is_tampered_or_expired_should_fail() {
        let token = issue_token(STUB_SECRET, 3600, Uuid::new_v4(), &[Role::Driver]).unwrap();
        assert!(verify_token("other-secret", &token).is_err());

        let expired = issue_token(STUB_SECRET, -120, Uuid::new_v4(), &[Role::Driver]).unwrap();
        assert!(verify_token(STUB_SECRET, &expired).is_err());
    }
}

// End of File
