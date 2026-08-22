//! src/dtos/offer_dto.rs
//! Request/response DTOs for offer endpoints.

use serde::{Deserialize, Serialize};
use utoipa::ToSchema;
use uuid::Uuid;

use crate::models::offer_models::Offer;

/// Body for `POST /offers/:id/respond`.
#[derive(Debug, Deserialize, ToSchema)]
pub struct OfferRespondRequest {
    /// The action to take: `"accept"` or `"reject"`.
    pub action: String,
}

/// Response after accepting or rejecting an offer.
#[derive(Debug, Serialize, ToSchema)]
pub struct OfferRespondResponse {
    /// The offer that was responded to.
    pub offer_id: Uuid,
    /// Resulting outcome (`"accepted"` or `"rejected"`).
    pub outcome: String,
    /// The dispatch this offer belongs to.
    pub dispatch_id: Uuid,
}

/// Maps an [`Offer`] model to its respond response.
impl From<Offer> for OfferRespondResponse {
    fn from(offer: Offer) -> Self {
        Self {
            offer_id: offer.id,
            outcome: offer.outcome.as_str().to_string(),
            dispatch_id: offer.dispatch_id,
        }
    }
}

/// A pending offer visible to the operator, enriched with dispatch details.
#[derive(Debug, Serialize, ToSchema)]
pub struct PendingOfferResponse {
    /// The offer id.
    pub offer_id: Uuid,
    /// The dispatch this offer belongs to.
    pub dispatch_id: Uuid,
    /// When the offer was sent (RFC 3339).
    pub offered_at: String,
    /// When the offer expires (RFC 3339).
    pub expires_at: String,
    /// Incident latitude, if known.
    pub incident_lat: Option<f64>,
    /// Incident longitude, if known.
    pub incident_lon: Option<f64>,
    /// Plate of the vehicle being serviced.
    pub vehicle_plate: String,
}

impl PendingOfferResponse {
    /// Builds the response from an offer row and dispatch details.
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
    /// The offer id.
    pub offer_id: Uuid,
    /// The tow unit that received the offer.
    pub unit_id: Uuid,
    /// Outcome of the offer (`"accepted"`, `"rejected"`, `"expired"`, `"pending"`).
    pub outcome: String,
    /// When the offer was sent (RFC 3339).
    pub offered_at: String,
    /// When the operator responded, if they did (RFC 3339).
    pub responded_at: Option<String>,
}

impl OfferHistoryResponse {
    /// Builds the response from an offer row.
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

/// Status of a single offer as seen by the driver (operator name + outcome).
#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct OfferStatusResponse {
    pub operator_name: String,
    pub unit_plate: String,
    pub tow_type: String,
    pub status: String,
    pub offered_at: String,
}

// End of File
