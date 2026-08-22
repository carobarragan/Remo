//! src/controllers/matching_controller.rs
//! HTTP surface for dispatch matching: ranked candidate tow units for a dispatch.

use axum::{
    Json, Router,
    extract::{Path, State},
    routing::get,
};
use uuid::Uuid;

use crate::{
    constant::constants::{PATH_API_V1_DISPATCH_CANDIDATES, PATH_DISPATCH_CANDIDATES},
    core::{errors::AppError, require_role::{DriverOrDispatcher, RequireRole}},
    dtos::matching_dto::CandidateResponse,
    services::matching_service::DynMatchingService,
};

/// Mounts the matching routes onto a router carrying [`DynMatchingService`] state.
pub fn router() -> Router<DynMatchingService> {
    Router::new().route(PATH_DISPATCH_CANDIDATES, get(list_candidates))
}

/// Lists the tow units that fit a dispatch, ranked by ETA.
/// # Errors
/// [`AppError`] as mapped by the service (`404` if the dispatch is not visible, `500` on failure).
#[utoipa::path(
    get,
    path = PATH_API_V1_DISPATCH_CANDIDATES,
    responses(
        (status = OK, body = Vec<CandidateResponse>, description = "Ranked candidates"),
        (status = NOT_FOUND, description = "Dispatch not found"),
        (status = INTERNAL_SERVER_ERROR, description = "Matching failed")
    ),
    tag = "dispatches"
)]
pub async fn list_candidates(
    State(matching): State<DynMatchingService>,
    guard: RequireRole<DriverOrDispatcher>,
    Path(id): Path<Uuid>,
) -> Result<Json<Vec<CandidateResponse>>, AppError> {
    let scope = guard.access_scope();
    match matching.candidates(&scope, id).await {
        Ok(candidates) => Ok(Json(candidates)),
        Err(e) => Err(e),
    }
}

// ─── Tests ───────────────────────────────────────────────────────────────────

/// Unit test cases
#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::require_role::{DriverOrDispatcher, RequireRole};
    use crate::enums::role_enum::Role;
    use crate::services::matching_service::MockMatchingServiceTrait;
    use axum::http::StatusCode;
    use axum::response::IntoResponse;
    use std::sync::Arc;

    /// Scenario:
    /// The service returns a ranked list for a visible dispatch
    /// Expectation:
    /// The handler responds 200 OK
    #[tokio::test]
    async fn when_listing_candidates_should_return_ok() {
        let mut mock = MockMatchingServiceTrait::new();
        mock.expect_candidates().return_once(|_, _| Ok(vec![]));

        let response = list_candidates(State(Arc::new(mock)), stub_auth(), Path(Uuid::new_v4()))
            .await
            .into_response();

        assert_eq!(StatusCode::OK, response.status());
    }

    /// Scenario:
    /// The service cannot find the dispatch for the caller
    /// Expectation:
    /// The handler responds 404 Not Found
    #[tokio::test]
    async fn when_dispatch_missing_should_return_not_found() {
        let mut mock = MockMatchingServiceTrait::new();
        mock.expect_candidates()
            .return_once(|_, id| Err(AppError::NotFound(format!("dispatch `{id}` not found"))));

        let response = list_candidates(State(Arc::new(mock)), stub_auth(), Path(Uuid::new_v4()))
            .await
            .into_response();

        assert_eq!(StatusCode::NOT_FOUND, response.status());
    }

    // ── Helpers ──────────────────────────────────────────────────────────────────

    /// Builds a [`RequireRole<DriverOrDispatcher>`] stub (identity is irrelevant to these handler tests).
    fn stub_auth() -> RequireRole<DriverOrDispatcher> {
        RequireRole::stub(Uuid::new_v4(), vec![Role::Dispatcher])
    }
}

// End of File
