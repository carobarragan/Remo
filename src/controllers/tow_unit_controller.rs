//! src/controllers/tow_unit_controller.rs
//! HTTP surface for the tow-unit (fleet) resource. Handlers only route; logic lives in the service.

use axum::{Json, Router, extract::{Path, State}, http::StatusCode, routing::{post, put}};
use serde::Deserialize;
use uuid::Uuid;

use crate::{
    constant::constants::{PATH_API_V1_TOW_UNITS, PATH_TOW_UNIT_AVAILABILITY, PATH_TOW_UNIT_POSITION, PATH_TOW_UNITS},
    core::{errors::AppError, require_role::{RequireRole, OnlyTowOperator, TowOperatorOrDispatcher}},
    dtos::tow_unit_dto::{CreateTowUnitRequest, TowUnitResponse, UpdatePositionRequest},
    models::position_models::PositionUpdate,
    services::tow_unit_service::DynTowUnitService,
};

/// Shared state for tow-unit routes that need the broadcast channel.
#[derive(Clone)]
pub struct TowUnitState {
    /// The tow-unit business-logic service.
    pub service: DynTowUnitService,
    /// Broadcast sender for live position updates (consumed by SSE endpoints).
    pub position_tx: tokio::sync::broadcast::Sender<PositionUpdate>,
}

/// Request body for the availability toggle endpoint.
#[derive(Deserialize)]
pub struct AvailabilityBody {
    /// `true` to mark the operator as available; `false` to go offline.
    pub available: bool,
}

/// Mounts the tow-unit routes onto a router carrying [`TowUnitState`] state.
pub fn router() -> Router<TowUnitState> {
    Router::new()
        .route(PATH_TOW_UNITS, post(register_tow_unit))
        .route(PATH_TOW_UNIT_POSITION, put(update_position))
        .route(PATH_TOW_UNIT_AVAILABILITY, put(set_availability))
}

/// Registers a tow unit; `201 Created` on success. Requires authentication.
/// # Errors
/// [`AppError`] as mapped by the service (`400` invalid, `401` unauthenticated).
#[utoipa::path(
    post,
    path = PATH_API_V1_TOW_UNITS,
    request_body = CreateTowUnitRequest,
    responses(
        (status = CREATED, body = TowUnitResponse, description = "Unit registered"),
        (status = BAD_REQUEST, description = "Invalid attributes"),
        (status = UNAUTHORIZED, description = "Not authenticated"),
        (status = INTERNAL_SERVER_ERROR, description = "Register failed")
    ),
    tag = "fleet"
)]
pub async fn register_tow_unit(
    State(state): State<TowUnitState>,
    guard: RequireRole<TowOperatorOrDispatcher>,
    Json(request): Json<CreateTowUnitRequest>,
) -> Result<(StatusCode, Json<TowUnitResponse>), AppError> {
    match state.service.register(&request, Some(guard.user_id)).await {
        Ok(response) => Ok((StatusCode::CREATED, Json(response))),
        Err(e) => Err(e),
    }
}

/// Updates the position of a tow unit; `200 OK` on success.
/// Broadcasts the new position to any active SSE subscribers.
/// # Errors
/// [`AppError`] as mapped by the service.
async fn update_position(
    guard: RequireRole<OnlyTowOperator>,
    State(state): State<TowUnitState>,
    Path(id): Path<Uuid>,
    Json(body): Json<UpdatePositionRequest>,
) -> Result<StatusCode, AppError> {
    state.service.update_position(id, guard.user_id, body.lat, body.lon).await?;
    let update = PositionUpdate {
        unit_id: id,
        lat: body.lat,
        lon: body.lon,
        timestamp: chrono::Utc::now().to_rfc3339(),
    };
    // Best-effort broadcast; if no subscribers, the send fails silently
    let _ = state.position_tx.send(update);
    Ok(StatusCode::OK)
}

/// Sets the operator availability flag on a tow unit; `204 No Content` on success.
/// # Errors
/// [`AppError`] as mapped by the service.
async fn set_availability(
    State(state): State<TowUnitState>,
    Path(id): Path<Uuid>,
    Json(body): Json<AvailabilityBody>,
) -> Result<StatusCode, AppError> {
    state.service.set_available(id, body.available).await?;
    Ok(StatusCode::NO_CONTENT)
}

// ─── Tests ───────────────────────────────────────────────────────────────────

/// Unit test cases
#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::require_role::{RequireRole, TowOperatorOrDispatcher};
    use crate::dtos::tow_unit_dto::TowUnitResponse;
    use crate::enums::role_enum::Role;
    use crate::services::tow_unit_service::MockTowUnitServiceTrait;
    use axum::response::IntoResponse;
    use std::sync::Arc;
    use tokio::sync::broadcast;
    use uuid::Uuid;

    const STUB_PLATE: &str = "AB123CD";

    /// Builds a [`TowUnitState`] with the given mock service and a fresh broadcast channel.
    fn stub_state(mock: MockTowUnitServiceTrait) -> TowUnitState {
        let (position_tx, _) = broadcast::channel::<PositionUpdate>(16);
        TowUnitState {
            service: Arc::new(mock),
            position_tx,
        }
    }

    /// Scenario:
    /// A tow operator registers a unit
    /// Expectation:
    /// The handler responds 201 Created
    #[tokio::test]
    async fn when_register_unit_succeeds_should_return_created() {
        let mut mock = MockTowUnitServiceTrait::new();
        mock.expect_register().return_once(|_, _| Ok(stub_response()));

        let response = register_tow_unit(
            State(stub_state(mock)),
            stub_auth(Role::TowOperator),
            Json(stub_request()),
        )
        .await
        .into_response();

        assert_eq!(StatusCode::CREATED, response.status());
    }

    /// Scenario:
    /// A register the service rejects as invalid
    /// Expectation:
    /// The handler responds 400 Bad Request
    #[tokio::test]
    async fn when_register_unit_is_invalid_should_return_bad_request() {
        let mut mock = MockTowUnitServiceTrait::new();
        mock.expect_register()
            .return_once(|_, _| Err(AppError::BadRequest("invalid".to_string())));

        let response = register_tow_unit(
            State(stub_state(mock)),
            stub_auth(Role::Dispatcher),
            Json(stub_request()),
        )
        .await
        .into_response();

        assert_eq!(StatusCode::BAD_REQUEST, response.status());
    }

    /// Scenario:
    /// A tow operator updates their unit's position successfully
    /// Expectation:
    /// The handler responds 200 OK and the broadcast is sent
    #[tokio::test]
    async fn when_update_position_succeeds_should_return_ok() {
        let mut mock = MockTowUnitServiceTrait::new();
        mock.expect_update_position()
            .return_once(|_, _, _, _| Ok(()));

        let (position_tx, mut rx) = broadcast::channel::<PositionUpdate>(16);
        let state = TowUnitState {
            service: Arc::new(mock),
            position_tx,
        };
        let id = Uuid::new_v4();

        let response = update_position(
            RequireRole::stub(id, vec![Role::TowOperator]),
            State(state),
            Path(id),
            Json(UpdatePositionRequest { lat: -34.6, lon: -58.4 }),
        )
        .await
        .into_response();

        assert_eq!(StatusCode::OK, response.status());
        let broadcast = rx.try_recv().expect("expected a broadcast message");
        assert_eq!(id, broadcast.unit_id);
        assert!((broadcast.lat - -34.6).abs() < f64::EPSILON);
    }

    /// Scenario:
    /// The service returns an error when updating position
    /// Expectation:
    /// The handler propagates the error and does not broadcast
    #[tokio::test]
    async fn when_update_position_fails_should_return_error() {
        let mut mock = MockTowUnitServiceTrait::new();
        mock.expect_update_position()
            .return_once(|_, _, _, _| Err(AppError::Internal("db error".to_string())));

        let (position_tx, mut rx) = broadcast::channel::<PositionUpdate>(16);
        let state = TowUnitState {
            service: Arc::new(mock),
            position_tx,
        };
        let id = Uuid::new_v4();

        let result = update_position(
            RequireRole::stub(id, vec![Role::TowOperator]),
            State(state),
            Path(id),
            Json(UpdatePositionRequest { lat: -34.6, lon: -58.4 }),
        )
        .await;

        assert!(matches!(result, Err(AppError::Internal(_))));
        assert!(rx.try_recv().is_err(), "no broadcast on failure");
    }

    /// Scenario:
    /// A tow operator toggles their availability to false
    /// Expectation:
    /// The handler responds 204 No Content
    #[tokio::test]
    async fn when_set_availability_succeeds_should_return_no_content() {
        let mut mock = MockTowUnitServiceTrait::new();
        mock.expect_set_available()
            .return_once(|_, _| Ok(()));

        let response = set_availability(
            State(stub_state(mock)),
            Path(Uuid::new_v4()),
            Json(AvailabilityBody { available: false }),
        )
        .await
        .into_response();

        assert_eq!(StatusCode::NO_CONTENT, response.status());
    }

    // ── Helpers ──────────────────────────────────────────────────────────────────

    /// Builds a [`RequireRole<TowOperatorOrDispatcher>`] stub with the given role.
    fn stub_auth(role: Role) -> RequireRole<TowOperatorOrDispatcher> {
        RequireRole::stub(Uuid::new_v4(), vec![role])
    }

    /// Builds a [`CreateTowUnitRequest`] stub.
    fn stub_request() -> CreateTowUnitRequest {
        CreateTowUnitRequest {
            plate: STUB_PLATE.to_string(),
            tow_type: "flatbed".to_string(),
            capabilities: vec![],
            lat: -34.6,
            lon: -58.4,
        }
    }

    /// Builds a [`TowUnitResponse`] stub.
    fn stub_response() -> TowUnitResponse {
        TowUnitResponse {
            id: Uuid::new_v4(),
            plate: STUB_PLATE.to_string(),
            tow_type: "flatbed".to_string(),
            capabilities: vec![],
            lat: -34.6,
            lon: -58.4,
            status: "available".to_string(),
        }
    }
}

// End of File
