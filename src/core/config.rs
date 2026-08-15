//! src/core/config.rs
//! Runtime configuration read from the environment (or a local `.env`).
//! All variable names and defaults live in [`crate::constant::constants`].

use crate::{
    constant::constants::{
        DEFAULT_ALLOWED_ORIGIN, DEFAULT_BIND_ADDR, DEFAULT_BIND_HOST, DEFAULT_JWT_TTL_SECS,
        ENV_ALLOWED_ORIGIN, ENV_BIND_ADDR, ENV_DATABASE_URL, ENV_GEMINI_API_KEY, ENV_JWT_SECRET,
        ENV_JWT_TTL_SECONDS, ENV_OSRM_URL, ENV_PORT, ENV_RESEND_API_KEY,
    },
    core::errors::AppError,
};

/// Everything the server needs to start.
#[derive(Debug, Clone)]
pub struct Config {
    /// PostgreSQL connection string, e.g. `postgres://remo:pass@localhost:5432/remo`.
    pub database_url: String,
    /// Address the HTTP server binds to. Defaults to `127.0.0.1:8080`.
    pub bind_addr: String,
    /// HS256 secret used to sign/verify JWTs.
    pub jwt_secret: String,
    /// JWT lifetime in seconds. Defaults to 900 (15 min).
    pub jwt_ttl_secs: i64,
    /// Allowed CORS origin. Defaults to `http://localhost:5173` (Vite dev server).
    pub allowed_origin: String,
    /// OSRM base URL. When set, the server uses real road routing instead of haversine.
    pub osrm_url: Option<String>,
    /// Gemini API key for LLM intake. If absent, the intake endpoint returns 503.
    pub gemini_api_key: Option<String>,
    /// Resend API key for OTP email delivery. If absent, codes are logged to console.
    pub resend_api_key: Option<String>,
}

impl Config {
    /// Reads the configuration from environment variables.
    /// # Errors
    /// [`AppError::Internal`] if `DATABASE_URL` or `JWT_SECRET` is missing.
    pub fn from_env() -> Result<Self, AppError> {
        let database_url = match std::env::var(ENV_DATABASE_URL) {
            Ok(value) => value,
            Err(_) => {
                return Err(AppError::Internal(format!(
                    "{ENV_DATABASE_URL} is not set (see .env.example)"
                )));
            }
        };
        let bind_addr = std::env::var(ENV_BIND_ADDR).unwrap_or_else(|_| {
            // Render injects PORT; default to 0.0.0.0:PORT in production, 127.0.0.1:8080 in dev.
            match std::env::var(ENV_PORT) {
                Ok(port) => format!("{DEFAULT_BIND_HOST}:{port}"),
                Err(_) => DEFAULT_BIND_ADDR.to_string(),
            }
        });
        let jwt_secret = match std::env::var(ENV_JWT_SECRET) {
            Ok(value) => value,
            Err(_) => {
                return Err(AppError::Internal(format!(
                    "{ENV_JWT_SECRET} is not set (see .env.example)"
                )));
            }
        };
        let jwt_ttl_secs = std::env::var(ENV_JWT_TTL_SECONDS)
            .ok()
            .and_then(|value| value.parse().ok())
            .unwrap_or(DEFAULT_JWT_TTL_SECS);
        let allowed_origin = std::env::var(ENV_ALLOWED_ORIGIN)
            .unwrap_or_else(|_| DEFAULT_ALLOWED_ORIGIN.to_string());
        let osrm_url = std::env::var(ENV_OSRM_URL).ok();
        let gemini_api_key = std::env::var(ENV_GEMINI_API_KEY).ok();
        let resend_api_key = std::env::var(ENV_RESEND_API_KEY).ok();
        Ok(Self {
            database_url,
            bind_addr,
            jwt_secret,
            jwt_ttl_secs,
            allowed_origin,
            osrm_url,
            gemini_api_key,
            resend_api_key,
        })
    }
}

// End of File
