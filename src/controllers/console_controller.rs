//! src/controllers/console_controller.rs
//! HTTP surface for console operations. Handlers only route; logic lives in the org service.

use axum::{Json, Router, extract::State, routing::get};

use crate::{
    constant::constants::PATH_CONSOLE_MEMBERSHIPS,
    core::{errors::AppError, require_role::{AnyAuthenticated, RequireRole}},
    dtos::org_dto::MembershipResponse,
    services::org_service::DynOrgService,
};

/// Mounts the console routes onto a router carrying [`DynOrgService`] state.
pub fn router() -> Router<DynOrgService> {
    Router::new().route(PATH_CONSOLE_MEMBERSHIPS, get(list_memberships))
}

/// `GET /api/v1/console/memberships`
///
/// Returns all organization memberships for the authenticated user.
async fn list_memberships(
    State(org_service): State<DynOrgService>,
    guard: RequireRole<AnyAuthenticated>,
) -> Result<Json<Vec<MembershipResponse>>, AppError> {
    let memberships = org_service.get_memberships(guard.user_id).await?;
    Ok(Json(memberships))
}

// End of File
