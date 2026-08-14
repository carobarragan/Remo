//! src/stub/offer_stub.rs
//! Test fixtures for offers and offer cycles.

use chrono::{TimeZone, Utc};
use uuid::Uuid;

use crate::{
    enums::offer_outcome_enum::OfferOutcome,
    models::offer_models::{Offer, OfferCycle},
    stub::dispatch_stub::STUB_DTTM_MS,
};

/// Builds an [`Offer`] with a fresh id, pending outcome.
#[must_use]
pub fn make_offer(dispatch_id: Uuid, unit_id: Uuid) -> Offer {
    let dt = Utc.timestamp_millis_opt(STUB_DTTM_MS).unwrap();
    Offer {
        id: Uuid::new_v4(),
        dispatch_id,
        unit_id,
        offered_at: dt,
        expires_at: dt,
        outcome: OfferOutcome::Pending,
        responded_at: None,
    }
}

/// Builds an [`Offer`] with a specific id.
#[must_use]
pub fn make_offer_with_id(id: Uuid, dispatch_id: Uuid, unit_id: Uuid) -> Offer {
    let dt = Utc.timestamp_millis_opt(STUB_DTTM_MS).unwrap();
    Offer {
        id,
        dispatch_id,
        unit_id,
        offered_at: dt,
        expires_at: dt,
        outcome: OfferOutcome::Pending,
        responded_at: None,
    }
}

/// Builds an [`Offer`] with a specific outcome.
#[must_use]
pub fn make_offer_with_outcome(
    id: Uuid,
    dispatch_id: Uuid,
    unit_id: Uuid,
    outcome: OfferOutcome,
) -> Offer {
    let dt = Utc.timestamp_millis_opt(STUB_DTTM_MS).unwrap();
    Offer {
        id,
        dispatch_id,
        unit_id,
        offered_at: dt,
        expires_at: dt,
        outcome,
        responded_at: Some(dt),
    }
}

/// Builds an [`OfferCycle`].
#[must_use]
pub fn make_cycle(
    dispatch_id: Uuid,
    attempt: i32,
    candidates: Vec<Uuid>,
    position: i32,
) -> OfferCycle {
    OfferCycle {
        dispatch_id,
        attempt,
        candidates,
        position,
        started_at: Utc.timestamp_millis_opt(STUB_DTTM_MS).unwrap(),
    }
}

// End of File
