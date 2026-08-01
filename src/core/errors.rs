//! src/core/errors.rs
//! Centralised application error. Implements [`IntoResponse`] so any handler returning
//! `Result<T, AppError>` maps to an HTTP status + JSON body automatically.

use axum::{
    Json,
    http::StatusCode,
    response::{IntoResponse, Response},
};
use serde::Serialize;
use thiserror::Error;

/// Every failure the application surfaces to a caller, tagged with its HTTP meaning.
#[derive(Debug, Error)]
pub enum AppError {
    /// Invalid or unrecognised request parameters. Maps to `400`.
    #[error("Bad request: {0}")]
    BadRequest(String),

    /// Well-formed but semantically invalid content. Maps to `422`.
    #[error("Unprocessable entity: {0}")]
    Unprocessable(String),

    /// The requested resource does not exist. Maps to `404`.
    #[error("Resource not found: {0}")]
    NotFound(String),

    /// The request conflicts with existing data. Maps to `409`.
    #[error("Conflict: {0}")]
    Conflict(String),

    /// The request is not authenticated (missing/invalid token). Maps to `401`.
    #[error("Unauthorized: {0}")]
    Unauthorized(String),

    /// The caller is authenticated but not allowed to perform the action. Maps to `403`.
    #[error("Forbidden: {0}")]
    Forbidden(String),

    /// SQLx failure during a database operation. Maps to `500`.
    #[error("Database error: {0}")]
    Database(#[from] sqlx::Error),

    /// Generic internal failure not covered above. Maps to `500`.
    #[error("Internal server error: {0}")]
    Internal(String),
}

/// JSON body returned for every error: `{ "error": "..." }`.
#[derive(Serialize)]
struct ErrorBody {
    error: String,
}

impl IntoResponse for AppError {
    fn into_response(self) -> Response {
        let (status, message) = match &self {
            AppError::BadRequest(msg) => (StatusCode::BAD_REQUEST, msg.clone()),
            AppError::Unprocessable(msg) => (StatusCode::UNPROCESSABLE_ENTITY, msg.clone()),
            AppError::NotFound(msg) => (StatusCode::NOT_FOUND, msg.clone()),
            AppError::Conflict(msg) => (StatusCode::CONFLICT, msg.clone()),
            AppError::Unauthorized(msg) => (StatusCode::UNAUTHORIZED, msg.clone()),
            AppError::Forbidden(msg) => (StatusCode::FORBIDDEN, msg.clone()),
            AppError::Database(e) => {
                // Log the SQLx detail server-side; never leak it to the client.
                tracing::error!(error = ?e, "database error while handling request");
                (
                    StatusCode::INTERNAL_SERVER_ERROR,
                    "Internal server error".to_string(),
                )
            }
            AppError::Internal(msg) => {
                tracing::error!(error = %msg, "internal error while handling request");
                (
                    StatusCode::INTERNAL_SERVER_ERROR,
                    "Internal server error".to_string(),
                )
            }
        };
        (status, Json(ErrorBody { error: message })).into_response()
    }
}

// ─── Tests ───────────────────────────────────────────────────────────────────

/// Unit test cases
#[cfg(test)]
mod tests {
    use super::*;
    use rstest::rstest;

    const STUB_MSG: &str = "boom";

    /// Scenario:
    /// Each AppError variant is converted into an HTTP response
    /// Expectation:
    /// The variant maps to its documented status code
    #[rstest]
    #[case(AppError::BadRequest(STUB_MSG.to_string()), StatusCode::BAD_REQUEST)]
    #[case(AppError::Unprocessable(STUB_MSG.to_string()), StatusCode::UNPROCESSABLE_ENTITY)]
    #[case(AppError::NotFound(STUB_MSG.to_string()), StatusCode::NOT_FOUND)]
    #[case(AppError::Conflict(STUB_MSG.to_string()), StatusCode::CONFLICT)]
    #[case(AppError::Unauthorized(STUB_MSG.to_string()), StatusCode::UNAUTHORIZED)]
    #[case(AppError::Forbidden(STUB_MSG.to_string()), StatusCode::FORBIDDEN)]
    #[case(
        AppError::Database(sqlx::Error::RowNotFound),
        StatusCode::INTERNAL_SERVER_ERROR
    )]
    #[case(AppError::Internal(STUB_MSG.to_string()), StatusCode::INTERNAL_SERVER_ERROR)]
    fn when_error_converted_to_response_should_map_to_status(
        #[case] error: AppError,
        #[case] expected: StatusCode,
    ) {
        assert_eq!(expected, error.into_response().status());
    }
}

// End of File
