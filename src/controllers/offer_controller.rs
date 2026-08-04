//! src/controllers/offer_controller.rs
//! HTTP handlers for offer endpoints.

use axum::{
    Json, Router,
    extract::{Path, State},
    routing::{get, post},
};
use uuid::Uuid;

use crate::{
    constant::constants::{PATH_DISPATCH_OFFERS, PATH_OFFERS_PENDING, PATH_OFFER_RESPOND},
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

async fn respond_to_offer(
    guard: RequireRole<OnlyTowOperator>,
    State(service): State<DynOfferService>,
    Path(id): Path<Uuid>,
    Json(body): Json<OfferRespondRequest>,
) -> Result<Json<OfferRespondResponse>, AppError> {
    let offer = service.respond(id, guard.user_id, &body.action).await?;
    Ok(Json(OfferRespondResponse {
        offer_id: offer.id,
        outcome: offer.outcome.as_str().to_string(),
        dispatch_id: offer.dispatch_id,
    }))
}

async fn list_pending(
    guard: RequireRole<OnlyTowOperator>,
    State(service): State<DynOfferService>,
) -> Result<Json<Vec<PendingOfferResponse>>, AppError> {
    let offers = service.pending_for_operator(guard.user_id).await?;
    let response: Vec<PendingOfferResponse> =
        offers.iter().map(PendingOfferResponse::from_offer).collect();
    Ok(Json(response))
}

async fn list_dispatch_offers(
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
