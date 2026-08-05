//! src/dtos/offer_dto.rs
//! Request/response DTOs for offer endpoints.

use serde::{Deserialize, Serialize};
use utoipa::ToSchema;
use uuid::Uuid;

use crate::models::offer_models::Offer;

/// Body for `POST /offers/:id/respond`.
#[derive(Debug, Deserialize, ToSchema)]
pub struct OfferRespondRequest {
    pub action: String,
}

/// Response after accepting or rejecting an offer.
#[derive(Debug, Serialize, ToSchema)]
pub struct OfferRespondResponse {
    pub offer_id: Uuid,
    pub outcome: String,
    pub dispatch_id: Uuid,
}

/// A pending offer visible to the operator, enriched with dispatch details.
#[derive(Debug, Serialize, ToSchema)]
pub struct PendingOfferResponse {
    pub offer_id: Uuid,
    pub dispatch_id: Uuid,
    pub offered_at: String,
    pub expires_at: String,
    pub incident_lat: Option<f64>,
    pub incident_lon: Option<f64>,
    pub vehicle_plate: String,
}

impl PendingOfferResponse {
    #[must_use]
    pub fn from_parts(
        offer: &Offer,
        incident_lat: Option<f64>,
        incident_lon: Option<f64>,
        vehicle_plate: &str,
    ) -> Self {
        Self {
            offer_id: offer.id,
            dispatch_id: offer.dispatch_id,
            offered_at: offer.offered_at.to_rfc3339(),
            expires_at: offer.expires_at.to_rfc3339(),
            incident_lat,
            incident_lon,
            vehicle_plate: vehicle_plate.to_string(),
        }
    }
}

/// An offer in the history of a dispatch.
#[derive(Debug, Serialize, ToSchema)]
pub struct OfferHistoryResponse {
    pub offer_id: Uuid,
    pub unit_id: Uuid,
    pub outcome: String,
    pub offered_at: String,
    pub responded_at: Option<String>,
}

impl OfferHistoryResponse {
    #[must_use]
    pub fn from_offer(offer: &Offer) -> Self {
        Self {
            offer_id: offer.id,
            unit_id: offer.unit_id,
            outcome: offer.outcome.as_str().to_string(),
            offered_at: offer.offered_at.to_rfc3339(),
            responded_at: offer.responded_at.map(|dt| dt.to_rfc3339()),
        }
    }
}

// End of File
