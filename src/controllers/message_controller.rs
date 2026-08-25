//! src/controllers/message_controller.rs
//! HTTP surface for dispatch chat messages and operator profile.

use axum::{
    Json, Router,
    extract::{Path, State},
    http::StatusCode,
    routing::{get, post},
};
use uuid::Uuid;

use crate::{
    constant::constants::{PATH_DISPATCH_MESSAGES, PATH_DISPATCH_OPERATOR_PROFILE},
    core::{
        errors::AppError,
        require_role::{DriverDispatcherOrTowOperator, DriverOrDispatcher, RequireRole},
    },
    dtos::message_dto::{MessageResponse, OperatorProfileResponse, SendMessageRequest},
    services::{
        dispatch_service::DynDispatchService,
        message_service::DynDispatchMessageService,
    },
};

/// Shared state for message routes.
#[derive(Clone)]
pub struct MessageState {
    /// Message service for chat operations.
    pub message_service: DynDispatchMessageService,
    /// Dispatch service to look up dispatch details (for operator profile).
    pub dispatch_service: DynDispatchService,
}

/// Mounts the message routes onto a router carrying [`MessageState`] state.
pub fn router() -> Router<MessageState> {
    Router::new()
        .route(PATH_DISPATCH_MESSAGES, get(list_messages).post(send_message))
        .route(PATH_DISPATCH_OPERATOR_PROFILE, get(operator_profile))
}

/// Sends a new message in the dispatch chat. Driver or tow operator only.
/// Verifies the caller has access to the dispatch before sending.
async fn send_message(
    guard: RequireRole<DriverDispatcherOrTowOperator>,
    State(state): State<MessageState>,
    Path(dispatch_id): Path<Uuid>,
    Json(req): Json<SendMessageRequest>,
) -> Result<(StatusCode, Json<MessageResponse>), AppError> {
    // Verify the caller belongs to (or can see) this dispatch.
    let scope = guard.access_scope();
    state.dispatch_service.get_dispatch(&scope, dispatch_id).await?;

    let sender_role = pick_sender_role(&guard);
    let message = state
        .message_service
        .send_message(dispatch_id, guard.user_id, sender_role, req.body, req.photo_data)
        .await?;
    Ok((StatusCode::CREATED, Json(MessageResponse::from(message))))
}

/// Lists all messages for a dispatch. Driver, dispatcher, or tow operator may read.
/// Verifies the caller has access to the dispatch before listing.
async fn list_messages(
    guard: RequireRole<DriverDispatcherOrTowOperator>,
    State(state): State<MessageState>,
    Path(dispatch_id): Path<Uuid>,
) -> Result<Json<Vec<MessageResponse>>, AppError> {
    // Verify the caller belongs to (or can see) this dispatch.
    let scope = guard.access_scope();
    state.dispatch_service.get_dispatch(&scope, dispatch_id).await?;

    let messages = state.message_service.list_messages(dispatch_id).await?;
    Ok(Json(messages.into_iter().map(MessageResponse::from).collect()))
}

/// Returns the profile of the operator assigned to a dispatch.
async fn operator_profile(
    guard: RequireRole<DriverOrDispatcher>,
    State(state): State<MessageState>,
    Path(dispatch_id): Path<Uuid>,
) -> Result<Json<OperatorProfileResponse>, AppError> {
    let scope = guard.access_scope();
    let dispatch = state.dispatch_service.get_dispatch(&scope, dispatch_id).await?;
    let name = match dispatch.assigned_operator_name {
        Some(n) => n,
        None => return Err(AppError::NotFound("operator not assigned".to_string())),
    };
    let email = dispatch.assigned_operator_email.unwrap_or_default();
    Ok(Json(OperatorProfileResponse {
        name,
        email,
        unit_plate: dispatch.assigned_unit_plate,
        unit_tow_type: dispatch.assigned_unit_tow_type,
    }))
}

/// Picks the sender role string from the guard's verified roles.
fn pick_sender_role(guard: &RequireRole<DriverDispatcherOrTowOperator>) -> String {
    use crate::enums::role_enum::Role;
    guard
        .roles
        .iter()
        .find_map(|r| match r {
            Role::TowOperator => Some(Role::TowOperator.as_str().to_string()),
            Role::Driver => Some(Role::Driver.as_str().to_string()),
            _ => None,
        })
        .unwrap_or_else(|| Role::Dispatcher.as_str().to_string())
}

// ─── Tests ───────────────────────────────────────────────────────────────────

/// Unit test cases
#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::require_role::{DriverDispatcherOrTowOperator, DriverOrDispatcher, RequireRole};
    use crate::dtos::dispatch_dto::DispatchResponse;
    use crate::dtos::vehicle_dto::VehicleResponse;
    use crate::enums::role_enum::Role;
    use crate::models::message_models::DispatchMessage;
    use crate::services::dispatch_service::MockDispatchServiceTrait;
    use crate::services::message_service::MockDispatchMessageServiceTrait;
    use chrono::Utc;
    use std::sync::Arc;
    use uuid::Uuid;

    fn stub_state(
        msg_mock: MockDispatchMessageServiceTrait,
        disp_mock: MockDispatchServiceTrait,
    ) -> MessageState {
        MessageState {
            message_service: Arc::new(msg_mock),
            dispatch_service: Arc::new(disp_mock),
        }
    }

    fn stub_message(dispatch_id: Uuid) -> DispatchMessage {
        DispatchMessage {
            id: Uuid::new_v4(),
            dispatch_id,
            sender_id: Uuid::new_v4(),
            sender_role: "driver".to_string(),
            body: Some("Hola".to_string()),
            photo_data: None,
            dttm_created: Utc::now(),
        }
    }

    fn stub_dispatch_response(with_operator: bool) -> DispatchResponse {
        DispatchResponse {
            id: Uuid::new_v4(),
            status: "on_route".to_string(),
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
            assigned_unit_id: Some(Uuid::new_v4()),
            incident_lat: Some(-34.6),
            incident_lon: Some(-58.4),
            photos: None,
            delivery_code: None,
            assigned_unit_plate: Some("AB421KJ".to_string()),
            assigned_unit_tow_type: Some("flatbed".to_string()),
            assigned_operator_email: match with_operator {
                true => Some("martin@gruas.com".to_string()),
                false => None,
            },
            assigned_operator_name: match with_operator {
                true => Some("Martin Quiroga".to_string()),
                false => None,
            },
        }
    }

    /// Scenario:
    /// send_message is called by a driver with a text body
    /// Expectation:
    /// Returns 201 with the message
    #[tokio::test]
    async fn when_driver_sends_message_should_return_created() {
        let dispatch_id = Uuid::new_v4();
        let did = dispatch_id;
        let mut msg_mock = MockDispatchMessageServiceTrait::new();
        msg_mock
            .expect_send_message()
            .return_once(move |_, _, _, _, _| Ok(stub_message(did)));
        let mut disp_mock = MockDispatchServiceTrait::new();
        disp_mock
            .expect_get_dispatch()
            .return_once(move |_, _| Ok(stub_dispatch_response(true)));

        let guard = RequireRole::<DriverDispatcherOrTowOperator>::stub(
            Uuid::new_v4(),
            vec![Role::Driver],
        );
        let req = SendMessageRequest {
            body: Some("Hola".to_string()),
            photo_data: None,
        };
        let result = send_message(
            guard,
            State(stub_state(msg_mock, disp_mock)),
            Path(dispatch_id),
            Json(req),
        )
        .await;
        assert!(result.is_ok());
        let (status, _) = result.unwrap();
        assert_eq!(StatusCode::CREATED, status);
    }

    /// Scenario:
    /// send_message is called by a driver who does not own the dispatch
    /// Expectation:
    /// Returns NotFound (dispatch not visible to this driver)
    #[tokio::test]
    async fn when_driver_sends_to_foreign_dispatch_should_return_not_found() {
        let msg_mock = MockDispatchMessageServiceTrait::new();
        let mut disp_mock = MockDispatchServiceTrait::new();
        disp_mock
            .expect_get_dispatch()
            .return_once(move |_, _| Err(AppError::NotFound("dispatch not found".to_string())));

        let guard = RequireRole::<DriverDispatcherOrTowOperator>::stub(
            Uuid::new_v4(),
            vec![Role::Driver],
        );
        let req = SendMessageRequest {
            body: Some("Hola".to_string()),
            photo_data: None,
        };
        let result = send_message(
            guard,
            State(stub_state(msg_mock, disp_mock)),
            Path(Uuid::new_v4()),
            Json(req),
        )
        .await;
        assert!(matches!(result, Err(AppError::NotFound(_))));
    }

    /// Scenario:
    /// list_messages is called for a dispatch the caller can see
    /// Expectation:
    /// Returns 200 with messages array
    #[tokio::test]
    async fn when_listing_messages_should_return_ok() {
        let dispatch_id = Uuid::new_v4();
        let did = dispatch_id;
        let mut msg_mock = MockDispatchMessageServiceTrait::new();
        msg_mock
            .expect_list_messages()
            .return_once(move |_| Ok(vec![stub_message(did)]));
        let mut disp_mock = MockDispatchServiceTrait::new();
        disp_mock
            .expect_get_dispatch()
            .return_once(move |_, _| Ok(stub_dispatch_response(true)));

        let guard = RequireRole::<DriverDispatcherOrTowOperator>::stub(
            Uuid::new_v4(),
            vec![Role::Driver],
        );
        let result = list_messages(
            guard,
            State(stub_state(msg_mock, disp_mock)),
            Path(dispatch_id),
        )
        .await;
        assert!(result.is_ok());
        assert_eq!(1, result.unwrap().0.len());
    }

    /// Scenario:
    /// list_messages is called for a dispatch the driver cannot see
    /// Expectation:
    /// Returns NotFound
    #[tokio::test]
    async fn when_listing_foreign_dispatch_messages_should_return_not_found() {
        let msg_mock = MockDispatchMessageServiceTrait::new();
        let mut disp_mock = MockDispatchServiceTrait::new();
        disp_mock
            .expect_get_dispatch()
            .return_once(move |_, _| Err(AppError::NotFound("dispatch not found".to_string())));

        let guard = RequireRole::<DriverDispatcherOrTowOperator>::stub(
            Uuid::new_v4(),
            vec![Role::Driver],
        );
        let result = list_messages(
            guard,
            State(stub_state(msg_mock, disp_mock)),
            Path(Uuid::new_v4()),
        )
        .await;
        assert!(matches!(result, Err(AppError::NotFound(_))));
    }

    /// Scenario:
    /// operator_profile is called for a dispatch with an assigned operator
    /// Expectation:
    /// Returns the operator's name and unit info
    #[tokio::test]
    async fn when_operator_assigned_should_return_profile() {
        let dispatch_id = Uuid::new_v4();
        let mut disp_mock = MockDispatchServiceTrait::new();
        disp_mock
            .expect_get_dispatch()
            .return_once(move |_, _| Ok(stub_dispatch_response(true)));

        let guard = RequireRole::<DriverOrDispatcher>::stub(Uuid::new_v4(), vec![Role::Driver]);
        let result = operator_profile(
            guard,
            State(stub_state(MockDispatchMessageServiceTrait::new(), disp_mock)),
            Path(dispatch_id),
        )
        .await;
        assert!(result.is_ok());
        assert_eq!("Martin Quiroga", result.unwrap().0.name);
    }

    /// Scenario:
    /// operator_profile is called for a dispatch with no operator assigned
    /// Expectation:
    /// Returns 404
    #[tokio::test]
    async fn when_no_operator_assigned_should_return_not_found() {
        let dispatch_id = Uuid::new_v4();
        let mut disp_mock = MockDispatchServiceTrait::new();
        disp_mock
            .expect_get_dispatch()
            .return_once(move |_, _| Ok(stub_dispatch_response(false)));

        let guard = RequireRole::<DriverOrDispatcher>::stub(Uuid::new_v4(), vec![Role::Driver]);
        let result = operator_profile(
            guard,
            State(stub_state(MockDispatchMessageServiceTrait::new(), disp_mock)),
            Path(dispatch_id),
        )
        .await;
        assert!(matches!(result, Err(AppError::NotFound(_))));
    }
}

// End of File
