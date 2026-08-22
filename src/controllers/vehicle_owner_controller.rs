//! src/controllers/vehicle_owner_controller.rs

use axum::{Json, Router, extract::State, http::StatusCode, routing::{get, post}};

use crate::{
    constant::constants::{PATH_API_V1_VEHICLES_MINE, PATH_VEHICLES, PATH_VEHICLES_MINE},
    core::{errors::AppError, require_role::{DriverOrDispatcher, RequireRole}},
    dtos::vehicle_owner_dto::{CreateUserVehicleRequest, UserVehicleResponse},
    services::vehicle_owner_service::DynVehicleOwnerService,
};

pub fn router() -> Router<DynVehicleOwnerService> {
    Router::new()
        .route(PATH_VEHICLES_MINE, get(list_mine))
        .route(PATH_VEHICLES, post(create_vehicle))
}

#[utoipa::path(
    get,
    path = PATH_API_V1_VEHICLES_MINE,
    responses(
        (status = OK, body = Vec<UserVehicleResponse>, description = "User's vehicles"),
    ),
    tag = "vehicles"
)]
pub async fn list_mine(
    State(service): State<DynVehicleOwnerService>,
    guard: RequireRole<DriverOrDispatcher>,
) -> Result<Json<Vec<UserVehicleResponse>>, AppError> {
    match service.list_by_user(guard.user_id).await {
        Ok(vehicles) => Ok(Json(vehicles)),
        Err(e) => Err(e),
    }
}

#[utoipa::path(
    post,
    path = PATH_API_V1_VEHICLES_MINE,
    request_body = CreateUserVehicleRequest,
    responses(
        (status = CREATED, body = UserVehicleResponse, description = "Vehicle associated"),
    ),
    tag = "vehicles"
)]
pub async fn create_vehicle(
    State(service): State<DynVehicleOwnerService>,
    guard: RequireRole<DriverOrDispatcher>,
    Json(request): Json<CreateUserVehicleRequest>,
) -> Result<(StatusCode, Json<UserVehicleResponse>), AppError> {
    match service.create(guard.user_id, &request).await {
        Ok(response) => Ok((StatusCode::CREATED, Json(response))),
        Err(e) => Err(e),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::enums::role_enum::Role;
    use crate::services::vehicle_owner_service::MockVehicleOwnerServiceTrait;
    use crate::stub::vehicle_owner_stub::{make_user_vehicle_response, make_create_user_vehicle_request};
    use axum::response::IntoResponse;
    use std::sync::Arc;
    use uuid::Uuid;

    /// Scenario:
    /// A driver lists their vehicles
    /// Expectation:
    /// Returns 200 OK
    #[tokio::test]
    async fn when_list_mine_should_return_ok() {
        let mut mock = MockVehicleOwnerServiceTrait::new();
        mock.expect_list_by_user()
            .return_once(|_| Ok(vec![make_user_vehicle_response()]));
        let response = list_mine(State(Arc::new(mock)), stub_auth()).await.into_response();
        assert_eq!(StatusCode::OK, response.status());
    }

    /// Scenario:
    /// A driver creates a vehicle
    /// Expectation:
    /// Returns 201 Created
    #[tokio::test]
    async fn when_create_vehicle_should_return_created() {
        let mut mock = MockVehicleOwnerServiceTrait::new();
        mock.expect_create()
            .return_once(|_, _| Ok(make_user_vehicle_response()));
        let response = create_vehicle(
            State(Arc::new(mock)),
            stub_auth(),
            Json(make_create_user_vehicle_request()),
        )
        .await
        .into_response();
        assert_eq!(StatusCode::CREATED, response.status());
    }

    fn stub_auth() -> RequireRole<DriverOrDispatcher> {
        RequireRole::stub(Uuid::new_v4(), vec![Role::Driver])
    }
}

// End of File
