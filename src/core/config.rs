//! src/core/config.rs
//! Runtime configuration read from the environment (or a local `.env`).

use crate::core::errors::AppError;

/// Everything the server needs to start.
#[derive(Debug, Clone)]
pub struct Config {
    /// PostgreSQL connection string, e.g. `postgres://remo:pass@localhost:5432/remo`.
    pub database_url: String,
    /// Address the HTTP server binds to. Defaults to `127.0.0.1:8080`.
    pub bind_addr: String,
    /// HS256 secret used to sign/verify JWTs.
    pub jwt_secret: String,
    /// JWT lifetime in seconds. Defaults to 86400 (24 h).
    pub jwt_ttl_secs: i64,
}

impl Config {
    /// Reads the configuration from environment variables.
    /// # Errors
    /// [`AppError::Internal`] if `DATABASE_URL` is missing.
    pub fn from_env() -> Result<Self, AppError> {
        let database_url = match std::env::var("DATABASE_URL") {
            Ok(value) => value,
            Err(_) => {
                return Err(AppError::Internal(
                    "DATABASE_URL is not set (see .env.example)".to_string(),
                ));
            }
        };
        let bind_addr = std::env::var("BIND_ADDR").unwrap_or_else(|_| "127.0.0.1:8080".to_string());
        let jwt_secret = match std::env::var("JWT_SECRET") {
            Ok(value) => value,
            Err(_) => {
                return Err(AppError::Internal(
                    "JWT_SECRET is not set (see .env.example)".to_string(),
                ));
            }
        };
        let jwt_ttl_secs = std::env::var("JWT_TTL_SECONDS")
            .ok()
            .and_then(|value| value.parse().ok())
            .unwrap_or(86_400);
        Ok(Self {
            database_url,
            bind_addr,
            jwt_secret,
            jwt_ttl_secs,
        })
    }
}

// End of File
