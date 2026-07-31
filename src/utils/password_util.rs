//! src/utils/password_util.rs
//! Password hashing and verification with argon2. Plaintext passwords are never stored.

use argon2::password_hash::{SaltString, rand_core::OsRng};
use argon2::{Argon2, PasswordHash, PasswordHasher, PasswordVerifier};

use crate::core::errors::AppError;

/// Hashes a password into an argon2 PHC string (salt + params embedded).
/// # Errors
/// [`AppError::Internal`] if hashing fails.
pub fn hash_password(password: &str) -> Result<String, AppError> {
    let salt = SaltString::generate(&mut OsRng);
    match Argon2::default().hash_password(password.as_bytes(), &salt) {
        Ok(hash) => Ok(hash.to_string()),
        Err(e) => Err(AppError::Internal(format!("password hashing failed: {e}"))),
    }
}

/// Verifies a password against a stored argon2 hash.
/// # Errors
/// [`AppError::Internal`] if the stored hash is malformed or verification errors.
pub fn verify_password(hash: &str, password: &str) -> Result<bool, AppError> {
    let parsed = match PasswordHash::new(hash) {
        Ok(parsed) => parsed,
        Err(e) => return Err(AppError::Internal(format!("invalid password hash: {e}"))),
    };
    match Argon2::default().verify_password(password.as_bytes(), &parsed) {
        Ok(()) => Ok(true),
        Err(argon2::password_hash::Error::Password) => Ok(false),
        Err(e) => Err(AppError::Internal(format!(
            "password verification failed: {e}"
        ))),
    }
}

// ─── Tests ───────────────────────────────────────────────────────────────────

/// Unit test cases
#[cfg(test)]
mod tests {
    use super::*;

    const STUB_PASSWORD: &str = "correct horse";
    const STUB_WRONG: &str = "battery staple";

    /// Scenario:
    /// A password is hashed then verified
    /// Expectation:
    /// The hash differs from the plaintext; the right password verifies, the wrong one does not
    #[test]
    fn when_hashing_and_verifying_should_match_only_the_right_password() {
        let hash = hash_password(STUB_PASSWORD).unwrap();
        assert_ne!(STUB_PASSWORD, hash);
        assert!(verify_password(&hash, STUB_PASSWORD).unwrap());
        assert!(!verify_password(&hash, STUB_WRONG).unwrap());
    }
}

// End of File
