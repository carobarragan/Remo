//! src/controllers/offer_controller.rs
//! HTTP handlers for offer endpoints. Handlers only route; logic lives in the service.

use axum::{
    Json, Router,
    extract::{Path, State},
    routing::{get, post},
};
use uuid::Uuid;

use crate::{
    constant::constants::{
        PATH_API_V1_DISPATCH_OFFERS, PATH_API_V1_OFFER_RESPOND, PATH_API_V1_OFFERS_PENDING,
        PATH_DISPATCH_OFFERS, PATH_OFFERS_PENDING, PATH_OFFER_RESPOND,
    },
    core::{
        errors::AppError,
        require_role::{OnlyDispatcher, OnlyTowOperator, RequireRole},
    },
    dtos::offer_dto::{
        OfferHistoryResponse, OfferRespondRequest, OfferRespondResponse, PendingOfferResponse,
    },
    services::offer_service::DynOfferService,
};

/// Mounts the offer routes onto a router carrying [`DynOfferService`] state.
pub fn router() -> Router<DynOfferService> {
    Router::new()
        .route(PATH_OFFER_RESPOND, post(respond_to_offer))
        .route(PATH_OFFERS_PENDING, get(list_pending))
        .route(PATH_DISPATCH_OFFERS, get(list_dispatch_offers))
}

/// Responds to an offer (accept or reject).
/// # Errors
/// [`AppError`] as mapped by the service.
#[utoipa::path(
    post,
    path = PATH_API_V1_OFFER_RESPOND,
    request_body = OfferRespondRequest,
    responses(
        (status = OK, body = OfferRespondResponse, description = "Offer responded"),
        (status = BAD_REQUEST, description = "Unknown action"),
        (status = NOT_FOUND, description = "No pending offer for this operator"),
        (status = CONFLICT, description = "Offer already processed")
    ),
    tag = "offers"
)]
pub async fn respond_to_offer(
    guard: RequireRole<OnlyTowOperator>,
    State(service): State<DynOfferService>,
    Path(id): Path<Uuid>,
    Json(body): Json<OfferRespondRequest>,
) -> Result<Json<OfferRespondResponse>, AppError> {
    let offer = service.respond(id, guard.user_id, &body.action).await?;
    Ok(Json(OfferRespondResponse::from(offer)))
}

/// Lists pending offers for the authenticated tow operator.
/// # Errors
/// [`AppError`] as mapped by the service.
#[utoipa::path(
    get,
    path = PATH_API_V1_OFFERS_PENDING,
    responses(
        (status = OK, body = Vec<PendingOfferResponse>, description = "Pending offers"),
        (status = UNAUTHORIZED, description = "Not authenticated"),
        (status = INTERNAL_SERVER_ERROR, description = "Lookup failed")
    ),
    tag = "offers"
)]
pub async fn list_pending(
    guard: RequireRole<OnlyTowOperator>,
    State(service): State<DynOfferService>,
) -> Result<Json<Vec<PendingOfferResponse>>, AppError> {
    let response = service.pending_for_operator(guard.user_id).await?;
    Ok(Json(response))
}

/// Lists all offers for a dispatch, ordered by offered_at.
/// # Errors
/// [`AppError`] as mapped by the service.
#[utoipa::path(
    get,
    path = PATH_API_V1_DISPATCH_OFFERS,
    responses(
        (status = OK, body = Vec<OfferHistoryResponse>, description = "Offer history"),
        (status = UNAUTHORIZED, description = "Not authenticated"),
        (status = INTERNAL_SERVER_ERROR, description = "Lookup failed")
    ),
    tag = "offers"
)]
pub async fn list_dispatch_offers(
    _guard: RequireRole<OnlyDispatcher>,
    State(service): State<DynOfferService>,
    Path(id): Path<Uuid>,
) -> Result<Json<Vec<OfferHistoryResponse>>, AppError> {
    let offers = service.history_for_dispatch(id).await?;
    let response: Vec<OfferHistoryResponse> =
        offers.iter().map(OfferHistoryResponse::from_offer).collect();
    Ok(Json(response))
}

// End of File
