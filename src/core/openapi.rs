//! src/core/openapi.rs
//! OpenAPI documentation and Swagger UI configuration.
//! Aggregates all endpoint paths and schema definitions in a single place.

use utoipa::OpenApi;

/// OpenAPI documentation for the Remo dispatch API.
#[derive(OpenApi)]
#[openapi(
    info(
        title = "Remo — Dispatch API",
        version = "0.1.0",
        description = "Dispatch system for tow trucks and roadside assistance.",
        contact(name = "Remo", url = "https://github.com/remo")
    ),
    paths(
        // auth
        crate::controllers::auth_controller::me,
        crate::controllers::auth_controller::otp_send,
        crate::controllers::auth_controller::otp_verify,
        crate::controllers::auth_controller::otp_register,
        // dispatches
        crate::controllers::dispatch_controller::create_dispatch,
        crate::controllers::dispatch_controller::get_dispatch,
        crate::controllers::dispatch_controller::transition_dispatch,
        crate::controllers::dispatch_controller::list_dispatch_events,
        // matching
        crate::controllers::matching_controller::list_candidates,
        // fleet
        crate::controllers::tow_unit_controller::register_tow_unit,
        crate::controllers::tow_unit_controller::update_position,
        crate::controllers::tow_unit_controller::set_availability,
        // offers
        crate::controllers::offer_controller::respond_to_offer,
        crate::controllers::offer_controller::list_pending,
        crate::controllers::offer_controller::list_dispatch_offers,
        // reviews & suggestions
        crate::controllers::review_controller::create_review,
        crate::controllers::review_controller::list_reviews,
        crate::controllers::review_controller::get_review_stats,
        crate::controllers::review_controller::create_suggestion,
        crate::controllers::review_controller::list_suggestions,
        crate::controllers::review_controller::vote_suggestion,
    ),
    components(schemas(
        // auth
        crate::dtos::auth_dto::TokenResponse,
        crate::dtos::auth_dto::UserResponse,
        crate::dtos::otp_dto::OtpSendRequest,
        crate::dtos::otp_dto::OtpVerifyRequest,
        crate::dtos::otp_dto::OtpRegisterRequest,
        crate::dtos::otp_dto::OtpVerifyResponse,
        // dispatch
        crate::dtos::dispatch_dto::CreateDispatchRequest,
        crate::dtos::dispatch_dto::DispatchResponse,
        crate::dtos::dispatch_dto::TransitionRequest,
        crate::dtos::dispatch_dto::DispatchEventResponse,
        // vehicle
        crate::dtos::vehicle_dto::VehicleResponse,
        // matching
        crate::dtos::matching_dto::CandidateResponse,
        // tow unit
        crate::dtos::tow_unit_dto::CreateTowUnitRequest,
        crate::dtos::tow_unit_dto::UpdatePositionRequest,
        crate::dtos::tow_unit_dto::TowUnitResponse,
        // offers
        crate::dtos::offer_dto::OfferRespondRequest,
        crate::dtos::offer_dto::OfferRespondResponse,
        crate::dtos::offer_dto::PendingOfferResponse,
        crate::dtos::offer_dto::OfferHistoryResponse,
        // reviews & suggestions
        crate::dtos::review_dto::CreateReviewBody,
        crate::dtos::review_dto::ReviewResponse,
        crate::dtos::review_dto::ReviewStats,
        crate::dtos::review_dto::TagCount,
        crate::dtos::review_dto::CreateSuggestionBody,
        crate::dtos::review_dto::SuggestionResponse,
    )),
    tags(
        (name = "auth", description = "Authentication and user management"),
        (name = "dispatches", description = "Dispatch lifecycle and transitions"),
        (name = "services", description = "Dispatch creation and listing"),
        (name = "fleet", description = "Tow unit registration and position tracking"),
        (name = "offers", description = "Offer cycle: send, respond, expire"),
        (name = "reviews", description = "Post-service reviews and suggestions"),
    )
)]
pub struct ApiDoc;

// End of File
