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
        PATH_API_V1_DISPATCH_OFFERS, PATH_API_V1_DISPATCH_OFFERS_STATUS, PATH_API_V1_OFFER_RESPOND,
        PATH_API_V1_OFFERS_PENDING, PATH_DISPATCH_OFFERS, PATH_DISPATCH_OFFERS_STATUS,
        PATH_OFFERS_PENDING, PATH_OFFER_RESPOND,
    },
    core::{
        errors::AppError,
        require_role::{DriverOrDispatcher, OnlyDispatcher, OnlyTowOperator, RequireRole},
    },
    dtos::offer_dto::{
        OfferHistoryResponse, OfferRespondRequest, OfferRespondResponse, OfferStatusResponse,
        PendingOfferResponse,
    },
    services::offer_service::DynOfferService,
};

/// Mounts the offer routes onto a router carrying [`DynOfferService`] state.
pub fn router() -> Router<DynOfferService> {
    Router::new()
        .route(PATH_OFFER_RESPOND, post(respond_to_offer))
        .route(PATH_OFFERS_PENDING, get(list_pending))
        .route(PATH_DISPATCH_OFFERS, get(list_dispatch_offers))
        .route(PATH_DISPATCH_OFFERS_STATUS, get(list_offer_statuses))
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

/// Lists offer statuses for a dispatch with operator names (driver's view).
#[utoipa::path(
    get,
    path = PATH_API_V1_DISPATCH_OFFERS_STATUS,
    responses(
        (status = OK, body = Vec<OfferStatusResponse>, description = "Offer statuses with operator info"),
    ),
    tag = "offers"
)]
pub async fn list_offer_statuses(
    _guard: RequireRole<DriverOrDispatcher>,
    State(service): State<DynOfferService>,
    Path(id): Path<Uuid>,
) -> Result<Json<Vec<OfferStatusResponse>>, AppError> {
    match service.list_offer_statuses(id).await {
        Ok(statuses) => Ok(Json(statuses)),
        Err(e) => Err(e),
    }
}

// ─── Tests ───────────────────────────────────────────────────────────────────

/// Unit test cases
#[cfg(test)]
mod tests {
    use super::*;
    use crate::enums::role_enum::Role;
    use crate::services::offer_service::MockOfferServiceTrait;
    use crate::stub::offer_stub::{make_offer_with_outcome, make_offer};
    use crate::enums::offer_outcome_enum::OfferOutcome;
    use axum::extract::State;
    use axum::response::IntoResponse;
    use axum::http::StatusCode;
    use std::sync::Arc;

    fn stub_service(mock: MockOfferServiceTrait) -> DynOfferService {
        Arc::new(mock)
    }

    fn stub_operator() -> RequireRole<OnlyTowOperator> {
        RequireRole::stub(Uuid::new_v4(), vec![Role::TowOperator])
    }

    fn stub_dispatcher() -> RequireRole<OnlyDispatcher> {
        RequireRole::stub(Uuid::new_v4(), vec![Role::Dispatcher])
    }

    fn stub_driver() -> RequireRole<DriverOrDispatcher> {
        RequireRole::stub(Uuid::new_v4(), vec![Role::Driver])
    }

    /// Scenario:
    /// An operator responds to an offer with accept
    /// Expectation:
    /// The handler responds 200 OK
    #[tokio::test]
    async fn when_respond_to_offer_succeeds_should_return_ok() {
        let dispatch_id = Uuid::new_v4();
        let unit_id = Uuid::new_v4();
        let offer_id = Uuid::new_v4();
        let mut mock = MockOfferServiceTrait::new();
        mock.expect_respond()
            .return_once(move |_, _, _| Ok(make_offer_with_outcome(offer_id, dispatch_id, unit_id, OfferOutcome::Accepted)));

        let body = OfferRespondRequest { action: "accept".to_string() };
        let response = respond_to_offer(
            stub_operator(),
            State(stub_service(mock)),
            Path(offer_id),
            Json(body),
        )
        .await
        .into_response();

        assert_eq!(StatusCode::OK, response.status());
    }

    /// Scenario:
    /// An operator lists their pending offers
    /// Expectation:
    /// The handler responds 200 OK
    #[tokio::test]
    async fn when_list_pending_succeeds_should_return_ok() {
        let mut mock = MockOfferServiceTrait::new();
        mock.expect_pending_for_operator()
            .return_once(|_| Ok(vec![]));

        let response = list_pending(
            stub_operator(),
            State(stub_service(mock)),
        )
        .await
        .into_response();

        assert_eq!(StatusCode::OK, response.status());
    }

    /// Scenario:
    /// A dispatcher lists the offer history for a dispatch
    /// Expectation:
    /// The handler responds 200 OK
    #[tokio::test]
    async fn when_list_dispatch_offers_succeeds_should_return_ok() {
        let dispatch_id = Uuid::new_v4();
        let unit_id = Uuid::new_v4();
        let mut mock = MockOfferServiceTrait::new();
        mock.expect_history_for_dispatch()
            .return_once(move |_| Ok(vec![make_offer(dispatch_id, unit_id)]));

        let response = list_dispatch_offers(
            stub_dispatcher(),
            State(stub_service(mock)),
            Path(dispatch_id),
        )
        .await
        .into_response();

        assert_eq!(StatusCode::OK, response.status());
    }
    /// Scenario:
    /// A driver lists offer statuses for a dispatch
    /// Expectation:
    /// Returns 200 OK
    #[tokio::test]
    async fn when_list_offer_statuses_should_return_ok() {
        let mut mock = MockOfferServiceTrait::new();
        mock.expect_list_offer_statuses()
            .return_once(|_| Ok(vec![]));

        let response = list_offer_statuses(
            stub_driver(),
            State(stub_service(mock)),
            Path(Uuid::new_v4()),
        )
        .await
        .into_response();

        assert_eq!(StatusCode::OK, response.status());
    }
}

// End of File
