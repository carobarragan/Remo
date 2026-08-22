//! src/controllers/tracking_controller.rs
//! SSE endpoints for live position tracking.

use std::convert::Infallible;
use std::time::Duration;

use axum::{
    Router,
    extract::{Path, State},
    response::sse::{Event, KeepAlive, Sse},
    routing::get,
};
use tokio::sync::broadcast;
use tokio_stream::StreamExt;
use tokio_stream::wrappers::BroadcastStream;
use uuid::Uuid;

use crate::{
    constant::constants::{PATH_DISPATCH_TRACK, PATH_FLEET_POSITIONS},
    core::{
        errors::AppError,
        require_role::{DriverOrDispatcher, OnlyDispatcher, RequireRole},
    },
    models::position_models::PositionUpdate,
    services::dispatch_service::DynDispatchService,
};

/// Shared state for tracking routes.
#[derive(Clone)]
pub struct TrackingState {
    /// Broadcast sender to subscribe for position updates.
    pub position_tx: broadcast::Sender<PositionUpdate>,
    /// Dispatch service to look up dispatch details.
    pub dispatch_service: DynDispatchService,
}

/// Mounts the tracking routes onto a router carrying [`TrackingState`] state.
/// # Errors
/// Route handlers return [`AppError`] on auth or lookup failure.
pub fn router() -> Router<TrackingState> {
    Router::new()
        .route(PATH_DISPATCH_TRACK, get(track_dispatch))
        .route(PATH_FLEET_POSITIONS, get(fleet_positions))
}

/// SSE stream for a single dispatch: emits only positions of the assigned tow unit.
///
/// Requires the caller to be a driver or dispatcher. Returns `400 Bad Request`
/// if the dispatch has no assigned unit.
/// # Errors
/// [`AppError::BadRequest`] if no unit is assigned; [`AppError::NotFound`] if the dispatch is absent.
async fn track_dispatch(
    guard: RequireRole<DriverOrDispatcher>,
    State(state): State<TrackingState>,
    Path(dispatch_id): Path<Uuid>,
) -> Result<Sse<impl tokio_stream::Stream<Item = Result<Event, Infallible>>>, AppError> {
    let scope = guard.access_scope();
    let dispatch = match state.dispatch_service.get_dispatch(&scope, dispatch_id).await {
        Ok(d) => d,
        Err(e) => return Err(e),
    };
    let assigned_unit_id = match dispatch.assigned_unit_id {
        Some(id) => id,
        None => {
            return Err(AppError::BadRequest(
                "dispatch has no assigned unit".to_string(),
            ))
        }
    };

    let rx = state.position_tx.subscribe();
    let stream = BroadcastStream::new(rx).filter_map(move |result| match result {
        Ok(update) if update.unit_id == assigned_unit_id => {
            let data = match serde_json::to_string(&update) {
                Ok(s) => s,
                Err(_) => return None,
            };
            Some(Ok(Event::default().data(data)))
        }
        _ => None,
    });

    Ok(Sse::new(stream).keep_alive(KeepAlive::new().interval(Duration::from_secs(15))))
}

/// SSE stream of all fleet positions. Dispatcher-only.
async fn fleet_positions(
    _guard: RequireRole<OnlyDispatcher>,
    State(state): State<TrackingState>,
) -> Sse<impl tokio_stream::Stream<Item = Result<Event, Infallible>>> {
    let rx = state.position_tx.subscribe();
    let stream = BroadcastStream::new(rx).filter_map(|result| match result {
        Ok(update) => {
            let data = match serde_json::to_string(&update) {
                Ok(s) => s,
                Err(_) => return None,
            };
            Some(Ok(Event::default().data(data)))
        }
        _ => None,
    });

    Sse::new(stream).keep_alive(KeepAlive::new().interval(Duration::from_secs(15)))
}

// ─── Tests ───────────────────────────────────────────────────────────────────

/// Unit test cases
#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::require_role::{DriverOrDispatcher, OnlyDispatcher, RequireRole};
    use crate::dtos::dispatch_dto::DispatchResponse;
    use crate::dtos::vehicle_dto::VehicleResponse;
    use crate::enums::role_enum::Role;
    use crate::services::dispatch_service::MockDispatchServiceTrait;
    use chrono::Utc;
    use std::sync::Arc;
    use tokio::sync::broadcast;
    use uuid::Uuid;

    /// Builds a [`TrackingState`] stub with the given mock dispatch service.
    fn stub_state(mock: MockDispatchServiceTrait) -> TrackingState {
        let (position_tx, _) = broadcast::channel::<PositionUpdate>(16);
        TrackingState {
            position_tx,
            dispatch_service: Arc::new(mock),
        }
    }

    /// Builds a minimal [`DispatchResponse`] stub with the given `assigned_unit_id`.
    fn stub_dispatch(assigned_unit_id: Option<Uuid>) -> DispatchResponse {
        DispatchResponse {
            id: Uuid::new_v4(),
            status: "assigned".to_string(),
            dttm_created: Utc::now(),
            dttm_updated: Utc::now(),
            vehicle: VehicleResponse {
                plate: "AA000BB".to_string(),
                class: "car".to_string(),
                fuel: "combustion".to_string(),
                drivetrain: "fwd".to_string(),
                transmission: "manual".to_string(),
                low_clearance: false,
                required_tow_types: vec![],
                capabilities_needed: vec![],
            },
            assigned_unit_id,
            incident_lat: Some(-34.6037),
            incident_lon: Some(-58.3816),
            photos: None,
            delivery_code: None,
            assigned_unit_plate: None,
            assigned_unit_tow_type: None,
            assigned_operator_email: None,
            assigned_operator_name: None,
        }
    }

    /// Scenario:
    /// track_dispatch is called for a dispatch that has an assigned unit
    /// Expectation:
    /// The handler returns an SSE stream (Ok result)
    #[tokio::test]
    async fn when_dispatch_has_assigned_unit_should_return_sse_stream() {
        let unit_id = Uuid::new_v4();
        let dispatch_id = Uuid::new_v4();
        let mut mock = MockDispatchServiceTrait::new();
        mock.expect_get_dispatch()
            .return_once(move |_, _| Ok(stub_dispatch(Some(unit_id))));

        let guard = RequireRole::<DriverOrDispatcher>::stub(Uuid::new_v4(), vec![Role::Driver]);
        let result = track_dispatch(guard, State(stub_state(mock)), Path(dispatch_id)).await;
        assert!(result.is_ok(), "expected SSE stream, got error: {result:?}");
    }

    /// Scenario:
    /// track_dispatch is called for a dispatch with no assigned unit
    /// Expectation:
    /// The handler returns 400 Bad Request
    #[tokio::test]
    async fn when_dispatch_has_no_assigned_unit_should_return_bad_request() {
        let dispatch_id = Uuid::new_v4();
        let mut mock = MockDispatchServiceTrait::new();
        mock.expect_get_dispatch()
            .return_once(move |_, _| Ok(stub_dispatch(None)));

        let guard = RequireRole::<DriverOrDispatcher>::stub(Uuid::new_v4(), vec![Role::Driver]);
        let result = track_dispatch(guard, State(stub_state(mock)), Path(dispatch_id)).await;
        assert!(
            matches!(result, Err(AppError::BadRequest(_))),
            "expected BadRequest, got: {result:?}"
        );
    }

    /// Scenario:
    /// track_dispatch is called for a dispatch that does not exist
    /// Expectation:
    /// The handler propagates NotFound
    #[tokio::test]
    async fn when_dispatch_not_found_should_propagate_not_found() {
        let dispatch_id = Uuid::new_v4();
        let mut mock = MockDispatchServiceTrait::new();
        mock.expect_get_dispatch()
            .return_once(move |_, _| Err(AppError::NotFound("dispatch".to_string())));

        let guard = RequireRole::<DriverOrDispatcher>::stub(Uuid::new_v4(), vec![Role::Driver]);
        let result = track_dispatch(guard, State(stub_state(mock)), Path(dispatch_id)).await;
        assert!(
            matches!(result, Err(AppError::NotFound(_))),
            "expected NotFound, got: {result:?}"
        );
    }

    /// Scenario:
    /// fleet_positions is called by a dispatcher
    /// Expectation:
    /// The handler returns an SSE stream (no error path — it's infallible at setup time)
    #[tokio::test]
    async fn when_fleet_positions_called_by_dispatcher_should_return_sse_stream() {
        let mock = MockDispatchServiceTrait::new();
        let guard = RequireRole::<OnlyDispatcher>::stub(Uuid::new_v4(), vec![Role::Dispatcher]);
        // fleet_positions is async and always succeeds (no Result wrapper)
        let _sse = fleet_positions(guard, State(stub_state(mock))).await;
        // reaching here without panic is sufficient
    }

    /// Scenario:
    /// A PositionUpdate is sent on the broadcast channel while a fleet_positions subscriber is active
    /// Expectation:
    /// The subscriber receives the broadcast before any SSE poll is needed
    #[tokio::test]
    async fn when_position_broadcast_sent_subscriber_receives_it() {
        let (position_tx, mut rx) = broadcast::channel::<PositionUpdate>(16);
        let unit_id = Uuid::new_v4();
        let update = PositionUpdate {
            unit_id,
            lat: -34.6,
            lon: -58.4,
            timestamp: "2026-08-04T00:00:00Z".to_string(),
        };
        let _ = position_tx.send(update);
        let received = rx.try_recv().expect("broadcast should have a message");
        assert_eq!(unit_id, received.unit_id);
    }
}

// End of File
