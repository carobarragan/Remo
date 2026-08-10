//! src/controllers/dispatch_controller.rs
//! HTTP surface for the `dispatch` resource. Handlers only route; logic lives in the dispatch.

use axum::{
    Json, Router,
    extract::{Path, State},
    http::StatusCode,
    routing::{get, post},
};
use uuid::Uuid;

use crate::{
    constant::constants::{
        PATH_API_V1_DISPATCH_BY_ID, PATH_API_V1_DISPATCH_EVENTS, PATH_API_V1_DISPATCH_TRANSITIONS,
        PATH_API_V1_DISPATCHES, PATH_DISPATCH_BY_ID, PATH_DISPATCH_EVENTS,
        PATH_DISPATCH_TRANSITIONS, PATH_DISPATCHES, PATH_DISPATCHES_MY_HISTORY,
    },
    core::{errors::AppError, require_role::{DriverDispatcherOrTowOperator, DriverOrDispatcher, OnlyTowOperator, RequireRole}},
    dtos::dispatch_dto::{
        CreateDispatchRequest, DispatchEventResponse, DispatchResponse, TransitionRequest,
    },
    services::dispatch_service::DynDispatchService,
};

/// Mounts the dispatch routes onto a router carrying [`DynDispatchService`] state.
pub fn router() -> Router<DynDispatchService> {
    Router::new()
        .route(PATH_DISPATCHES, get(list_dispatches).post(create_dispatch))
        // NOTE: my-history must be registered before :id routes so axum does not treat
        // the literal segment "my-history" as a UUID path parameter.
        .route(PATH_DISPATCHES_MY_HISTORY, get(my_history))
        .route(PATH_DISPATCH_BY_ID, get(get_dispatch))
        .route(PATH_DISPATCH_TRANSITIONS, post(transition_dispatch))
        .route(PATH_DISPATCH_EVENTS, get(list_dispatch_events))
}

/// Lists all dispatches, newest first. Dispatcher-only.
async fn list_dispatches(
    _guard: RequireRole<DriverOrDispatcher>,
    State(dispatch): State<DynDispatchService>,
) -> Result<Json<Vec<DispatchResponse>>, AppError> {
    let dispatches = dispatch.list_dispatches().await?;
    Ok(Json(dispatches))
}

/// Opens a new dispatch; `201 Created` on success.
/// # Errors
/// [`AppError`] as mapped by the dispatch (`400` on invalid input, `500` on failure).
#[utoipa::path(
    post,
    path = PATH_API_V1_DISPATCHES,
    request_body = CreateDispatchRequest,
    responses(
        (status = CREATED, body = DispatchResponse, description = "Dispatch created"),
        (status = BAD_REQUEST, description = "Invalid plate or vehicle attributes"),
        (status = INTERNAL_SERVER_ERROR, description = "Create failed")
    ),
    tag = "services"
)]
pub async fn create_dispatch(
    State(dispatch): State<DynDispatchService>,
    guard: RequireRole<DriverOrDispatcher>,
    Json(request): Json<CreateDispatchRequest>,
) -> Result<(StatusCode, Json<DispatchResponse>), AppError> {
    let scope = guard.access_scope();
    match dispatch.create_dispatch(&request, &scope).await {
        Ok(response) => Ok((StatusCode::CREATED, Json(response))),
        Err(e) => Err(e),
    }
}

/// Returns a dispatch by id.
/// # Errors
/// [`AppError`] as mapped by the dispatch (`404` if it does not exist, `500` on failure).
#[utoipa::path(
    get,
    path = PATH_API_V1_DISPATCH_BY_ID,
    responses(
        (status = OK, body = DispatchResponse, description = "Dispatch found"),
        (status = NOT_FOUND, description = "Dispatch not found"),
        (status = INTERNAL_SERVER_ERROR, description = "Lookup failed")
    ),
    tag = "services"
)]
pub async fn get_dispatch(
    State(dispatch): State<DynDispatchService>,
    guard: RequireRole<DriverOrDispatcher>,
    Path(id): Path<Uuid>,
) -> Result<Json<DispatchResponse>, AppError> {
    let scope = guard.access_scope();
    match dispatch.get_dispatch(&scope, id).await {
        Ok(response) => Ok(Json(response)),
        Err(e) => Err(e),
    }
}

/// Transitions a dispatch to a new state; `200 OK` on success.
/// # Errors
/// [`AppError`] as mapped by the service (`400`/`409`/`403`/`404`).
#[utoipa::path(
    post,
    path = PATH_API_V1_DISPATCH_TRANSITIONS,
    request_body = TransitionRequest,
    responses(
        (status = OK, body = DispatchResponse, description = "Transition applied"),
        (status = BAD_REQUEST, description = "Unknown target status"),
        (status = CONFLICT, description = "Illegal transition"),
        (status = FORBIDDEN, description = "Role may not perform it"),
        (status = NOT_FOUND, description = "Dispatch not found")
    ),
    tag = "dispatches"
)]
pub async fn transition_dispatch(
    State(dispatch): State<DynDispatchService>,
    guard: RequireRole<DriverDispatcherOrTowOperator>,
    Path(id): Path<Uuid>,
    Json(request): Json<TransitionRequest>,
) -> Result<Json<DispatchResponse>, AppError> {
    let auth = guard.as_auth_user();
    match dispatch.transition(&auth, id, &request).await {
        Ok(response) => Ok(Json(response)),
        Err(e) => Err(e),
    }
}

/// Lists a dispatch's transition events.
/// # Errors
/// [`AppError`] as mapped by the service (`404` if not visible).
#[utoipa::path(
    get,
    path = PATH_API_V1_DISPATCH_EVENTS,
    responses(
        (status = OK, body = Vec<DispatchEventResponse>, description = "Event trail"),
        (status = NOT_FOUND, description = "Dispatch not found"),
        (status = INTERNAL_SERVER_ERROR, description = "Lookup failed")
    ),
    tag = "dispatches"
)]
pub async fn list_dispatch_events(
    State(dispatch): State<DynDispatchService>,
    guard: RequireRole<DriverDispatcherOrTowOperator>,
    Path(id): Path<Uuid>,
) -> Result<Json<Vec<DispatchEventResponse>>, AppError> {
    let scope = guard.access_scope();
    match dispatch.list_events(&scope, id).await {
        Ok(events) => Ok(Json(events)),
        Err(e) => Err(e),
    }
}

/// GET /dispatches/my-history — returns completed dispatches for the authenticated tow operator.
async fn my_history(
    guard: RequireRole<OnlyTowOperator>,
    State(service): State<DynDispatchService>,
) -> Result<Json<Vec<DispatchResponse>>, AppError> {
    let dispatches = service.find_by_operator(guard.user_id).await?;
    Ok(Json(dispatches))
}

// ─── Tests ───────────────────────────────────────────────────────────────────

/// Unit test cases
#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::require_role::{DriverDispatcherOrTowOperator, DriverOrDispatcher, OnlyTowOperator, RequireRole};
    use crate::dtos::vehicle_dto::VehicleResponse;
    use crate::enums::role_enum::Role;
    use crate::services::dispatch_service::MockDispatchServiceTrait;
    use axum::response::IntoResponse;
    use chrono::Utc;
    use std::sync::Arc;

    const STUB_PLATE: &str = "AB123CD";
    const STUB_STATUS: &str = "requested";
    const STUB_INVALID_PLATE: &str = "!!!";
    const STUB_BAD_REQUEST_MSG: &str = "invalid plate";

    // ── create_dispatch ─────────────────────────────────────────────────────────

    /// Scenario:
    /// A create request the dispatch accepts
    /// Expectation:
    /// The handler responds 201 Created
    #[tokio::test]
    async fn when_create_dispatch_succeeds_should_return_created() {
        let mut mock = MockDispatchServiceTrait::new();
        mock.expect_create_dispatch()
            .return_once(|_, _| Ok(stub_response()));

        let response = create_dispatch(
            State(Arc::new(mock)),
            stub_auth(),
            Json(make_request(STUB_PLATE)),
        )
        .await
        .into_response();

        assert_eq!(StatusCode::CREATED, response.status());
    }

    /// Scenario:
    /// A create request the dispatch rejects as invalid input
    /// Expectation:
    /// The handler responds 400 Bad Request
    #[tokio::test]
    async fn when_create_dispatch_rejects_input_should_return_bad_request() {
        let mut mock = MockDispatchServiceTrait::new();
        mock.expect_create_dispatch()
            .return_once(|_, _| Err(AppError::BadRequest(STUB_BAD_REQUEST_MSG.to_string())));

        let response = create_dispatch(
            State(Arc::new(mock)),
            stub_auth(),
            Json(make_request(STUB_INVALID_PLATE)),
        )
        .await
        .into_response();

        assert_eq!(StatusCode::BAD_REQUEST, response.status());
    }

    // ── get_dispatch ────────────────────────────────────────────────────────────

    /// Scenario:
    /// A get for an id the dispatch cannot find
    /// Expectation:
    /// The handler responds 404 Not Found
    #[tokio::test]
    async fn when_get_dispatch_is_missing_should_return_not_found() {
        let mut mock = MockDispatchServiceTrait::new();
        mock.expect_get_dispatch()
            .return_once(|_, id| Err(AppError::NotFound(format!("dispatch `{id}` not found"))));

        let response = get_dispatch(State(Arc::new(mock)), stub_auth(), Path(Uuid::new_v4()))
            .await
            .into_response();

        assert_eq!(StatusCode::NOT_FOUND, response.status());
    }

    // ── transition_dispatch ─────────────────────────────────────────────────────

    /// Scenario:
    /// A transition the service accepts
    /// Expectation:
    /// The handler responds 200 OK
    #[tokio::test]
    async fn when_transition_succeeds_should_return_ok() {
        let mut mock = MockDispatchServiceTrait::new();
        mock.expect_transition()
            .return_once(|_, _, _| Ok(stub_response()));

        let response = transition_dispatch(
            State(Arc::new(mock)),
            stub_transition_auth(),
            Path(Uuid::new_v4()),
            Json(TransitionRequest {
                to: STUB_STATUS.to_string(),
            }),
        )
        .await
        .into_response();

        assert_eq!(StatusCode::OK, response.status());
    }

    /// Scenario:
    /// A transition the service forbids for the caller's role
    /// Expectation:
    /// The handler responds 403 Forbidden
    #[tokio::test]
    async fn when_transition_is_forbidden_should_return_forbidden() {
        let mut mock = MockDispatchServiceTrait::new();
        mock.expect_transition()
            .return_once(|_, _, _| Err(AppError::Forbidden("nope".to_string())));

        let response = transition_dispatch(
            State(Arc::new(mock)),
            stub_transition_auth(),
            Path(Uuid::new_v4()),
            Json(TransitionRequest {
                to: STUB_STATUS.to_string(),
            }),
        )
        .await
        .into_response();

        assert_eq!(StatusCode::FORBIDDEN, response.status());
    }

    // ── list_dispatch_events ────────────────────────────────────────────────────

    /// Scenario:
    /// The event trail is requested for a visible dispatch
    /// Expectation:
    /// The handler responds 200 OK
    #[tokio::test]
    async fn when_listing_events_should_return_ok() {
        let mut mock = MockDispatchServiceTrait::new();
        mock.expect_list_events().return_once(|_, _| Ok(vec![]));

        let response =
            list_dispatch_events(State(Arc::new(mock)), stub_transition_auth(), Path(Uuid::new_v4()))
                .await
                .into_response();

        assert_eq!(StatusCode::OK, response.status());
    }

    // ── my_history ──────────────────────────────────────────────────────────────

    /// Scenario:
    /// A tow operator requests their completed dispatch history
    /// Expectation:
    /// The handler responds 200 OK with the list
    #[tokio::test]
    async fn when_my_history_succeeds_should_return_ok() {
        let mut mock = MockDispatchServiceTrait::new();
        mock.expect_find_by_operator()
            .return_once(|_| Ok(vec![stub_response()]));

        let response = my_history(stub_operator_auth(), State(Arc::new(mock)))
            .await
            .into_response();

        assert_eq!(StatusCode::OK, response.status());
    }

    // ── Helpers ──────────────────────────────────────────────────────────────────

    /// Builds a [`RequireRole<DriverOrDispatcher>`] stub for create/get handler tests.
    fn stub_auth() -> RequireRole<DriverOrDispatcher> {
        RequireRole::stub(Uuid::new_v4(), vec![Role::Dispatcher])
    }

    /// Builds a [`RequireRole<DriverDispatcherOrTowOperator>`] stub for transition/event handler tests.
    fn stub_transition_auth() -> RequireRole<DriverDispatcherOrTowOperator> {
        RequireRole::stub(Uuid::new_v4(), vec![Role::Dispatcher])
    }

    /// Builds a [`RequireRole<OnlyTowOperator>`] stub for my_history handler tests.
    fn stub_operator_auth() -> RequireRole<OnlyTowOperator> {
        RequireRole::stub(Uuid::new_v4(), vec![Role::TowOperator])
    }

    /// Builds a valid [`CreateDispatchRequest`] for the given plate.
    fn make_request(plate: &str) -> CreateDispatchRequest {
        CreateDispatchRequest {
            plate: plate.to_string(),
            class: "car".to_string(),
            fuel: "combustion".to_string(),
            drivetrain: "fwd".to_string(),
            transmission: "manual".to_string(),
            low_clearance: false,
            incident_lat: -34.6,
            incident_lon: -58.4,
            photos: None,
        }
    }

    /// Builds a [`DispatchResponse`] stub for handler tests.
    fn stub_response() -> DispatchResponse {
        DispatchResponse {
            id: Uuid::new_v4(),
            status: STUB_STATUS.to_string(),
            dttm_created: Utc::now(),
            dttm_updated: Utc::now(),
            vehicle: VehicleResponse {
                plate: STUB_PLATE.to_string(),
                class: "car".to_string(),
                fuel: "combustion".to_string(),
                drivetrain: "fwd".to_string(),
                transmission: "manual".to_string(),
                low_clearance: false,
                required_tow_types: vec!["flatbed".to_string(), "wheel_lift".to_string()],
                capabilities_needed: vec![],
            },
            assigned_unit_id: None,
            incident_lat: Some(-34.6037),
            incident_lon: Some(-58.3816),
            photos: None,
        }
    }
}

// End of File
