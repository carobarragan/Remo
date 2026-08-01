//! src/controllers/tow_unit_controller.rs
//! HTTP surface for the tow-unit (fleet) resource. Handlers only route; logic lives in the service.

use axum::{Json, Router, extract::State, http::StatusCode, routing::post};

use crate::{
    constant::constants::{PATH_API_V1_TOW_UNITS, PATH_TOW_UNITS},
    core::{auth_user::AuthUser, errors::AppError},
    dtos::tow_unit_dto::{CreateTowUnitRequest, TowUnitResponse},
    enums::role_enum::Role,
    services::tow_unit_service::DynTowUnitService,
};

/// Mounts the tow-unit routes onto a router carrying [`DynTowUnitService`] state.
pub fn router() -> Router<DynTowUnitService> {
    Router::new().route(PATH_TOW_UNITS, post(register_tow_unit))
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
    State(service): State<DynTowUnitService>,
    auth: AuthUser,
    Json(request): Json<CreateTowUnitRequest>,
) -> Result<(StatusCode, Json<TowUnitResponse>), AppError> {
    let allowed = auth
        .roles
        .iter()
        .any(|r| matches!(r, Role::TowOperator | Role::Dispatcher));
    match allowed {
        true => {}
        false => {
            return Err(AppError::Forbidden(
                "only tow_operator or dispatcher may register tow units".to_string(),
            ));
        }
    }
    match service.register(&request).await {
        Ok(response) => Ok((StatusCode::CREATED, Json(response))),
        Err(e) => Err(e),
    }
}

// ─── Tests ───────────────────────────────────────────────────────────────────

/// Unit test cases
#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::auth_user::AuthUser;
    use crate::dtos::tow_unit_dto::TowUnitResponse;
    use crate::enums::role_enum::Role;
    use crate::services::tow_unit_service::MockTowUnitServiceTrait;
    use axum::response::IntoResponse;
    use std::sync::Arc;
    use uuid::Uuid;

    const STUB_PLATE: &str = "AB123CD";

    /// Scenario:
    /// A tow operator registers a unit
    /// Expectation:
    /// The handler responds 201 Created
    #[tokio::test]
    async fn when_register_unit_succeeds_should_return_created() {
        let mut mock = MockTowUnitServiceTrait::new();
        mock.expect_register().return_once(|_| Ok(stub_response()));

        let response = register_tow_unit(
            State(Arc::new(mock)),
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
            .return_once(|_| Err(AppError::BadRequest("invalid".to_string())));

        let response = register_tow_unit(
            State(Arc::new(mock)),
            stub_auth(Role::Dispatcher),
            Json(stub_request()),
        )
        .await
        .into_response();

        assert_eq!(StatusCode::BAD_REQUEST, response.status());
    }

    /// Scenario:
    /// A driver tries to register a tow unit
    /// Expectation:
    /// The handler responds 403 Forbidden
    #[tokio::test]
    async fn when_driver_registers_unit_should_return_forbidden() {
        let mock = MockTowUnitServiceTrait::new();

        let response = register_tow_unit(
            State(Arc::new(mock)),
            stub_auth(Role::Driver),
            Json(stub_request()),
        )
        .await
        .into_response();

        assert_eq!(StatusCode::FORBIDDEN, response.status());
    }

    // ── Helpers ──────────────────────────────────────────────────────────────────

    /// Builds an [`AuthUser`] stub with the given role.
    fn stub_auth(role: Role) -> AuthUser {
        AuthUser {
            user_id: Uuid::new_v4(),
            roles: vec![role],
        }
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
