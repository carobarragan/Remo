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
    /// JWT lifetime in seconds. Defaults to 900 (15 min).
    pub jwt_ttl_secs: i64,
    /// Allowed CORS origin. Defaults to `http://localhost:5173` (Vite dev server).
    pub allowed_origin: String,
    /// OSRM base URL. When set, the server uses real road routing instead of haversine.
    pub osrm_url: Option<String>,
    /// Gemini API key for LLM intake. If absent, the intake endpoint returns 503.
    pub gemini_api_key: Option<String>,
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
        let bind_addr = std::env::var("BIND_ADDR").unwrap_or_else(|_| {
            // Render injects PORT; default to 0.0.0.0:PORT in production, 127.0.0.1:8080 in dev.
            match std::env::var("PORT") {
                Ok(port) => format!("0.0.0.0:{port}"),
                Err(_) => "127.0.0.1:8080".to_string(),
            }
        });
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
            .unwrap_or(900);
        let allowed_origin =
            std::env::var("ALLOWED_ORIGIN").unwrap_or_else(|_| "http://localhost:5173".to_string());
        let osrm_url = std::env::var("OSRM_URL").ok();
        let gemini_api_key = std::env::var("GEMINI_API_KEY").ok();
        Ok(Self {
            database_url,
            bind_addr,
            jwt_secret,
            jwt_ttl_secs,
            allowed_origin,
            osrm_url,
            gemini_api_key,
        })
    }
}

// End of File
