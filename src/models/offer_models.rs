//! src/models/offer_models.rs
//! Row types for the `offer` and `offer_cycle` tables.

use chrono::{DateTime, Utc};
use sqlx::FromRow;
use uuid::Uuid;

use crate::enums::offer_outcome_enum::OfferOutcome;

/// A single offer sent to a tow operator for a dispatch.
#[derive(Debug, Clone, FromRow)]
pub struct Offer {
    /// Unique offer id.
    pub id: Uuid,
    /// The dispatch this offer belongs to.
    pub dispatch_id: Uuid,
    /// The tow unit that received the offer.
    pub unit_id: Uuid,
    /// When the offer was sent.
    pub offered_at: DateTime<Utc>,
    /// When the offer expires.
    pub expires_at: DateTime<Utc>,
    /// Current outcome of the offer.
    #[sqlx(try_from = "String")]
    pub outcome: OfferOutcome,
    /// When the operator responded, if they did.
    pub responded_at: Option<DateTime<Utc>>,
}

/// Tracks retry state for the offer cycle of a dispatch.
#[derive(Debug, Clone, FromRow)]
pub struct OfferCycle {
    /// The dispatch this cycle belongs to.
    pub dispatch_id: Uuid,
    /// Current attempt number (1-based).
    pub attempt: i32,
    /// Ordered list of candidate tow unit ids.
    pub candidates: Vec<Uuid>,
    /// Current position in the candidate list (0-based).
    pub position: i32,
    /// When this cycle started.
    pub started_at: DateTime<Utc>,
}

/// Attributes needed to insert a new offer row (id/timestamps are DB-generated).
#[derive(Debug, Clone)]
pub struct NewOffer {
    /// The dispatch this offer is for.
    pub dispatch_id: Uuid,
    /// The tow unit to offer the dispatch to.
    pub unit_id: Uuid,
    /// When this offer expires.
    pub expires_at: DateTime<Utc>,
}

/// An offer enriched with operator/unit info, for the driver's "offers status" view.
#[derive(Debug, Clone, FromRow)]
pub struct OfferWithOperator {
    pub offer_id: Uuid,
    pub operator_name: String,
    pub unit_plate: String,
    pub tow_type: String,
    pub outcome: String,
    pub offered_at: DateTime<Utc>,
}

// ─── Tests ───────────────────────────────────────────────────────────────────

/// Unit test cases
#[cfg(test)]
mod tests {
    use super::*;
    use chrono::TimeZone;

    /// Scenario:
    /// An Offer row is cloned
    /// Expectation:
    /// The clone preserves all key fields
    #[test]
    fn when_cloning_offer_should_preserve_fields() {
        let now = Utc.timestamp_millis_opt(1705315800000).unwrap();
        let dispatch_id = Uuid::new_v4();
        let unit_id = Uuid::new_v4();
        let offer = Offer {
            id: Uuid::new_v4(),
            dispatch_id,
            unit_id,
            offered_at: now,
            expires_at: now,
            outcome: OfferOutcome::Pending,
            responded_at: None,
        };
        let cloned = offer.clone();
        assert_eq!(dispatch_id, cloned.dispatch_id);
        assert_eq!(unit_id, cloned.unit_id);
        assert_eq!(OfferOutcome::Pending, cloned.outcome);
        assert!(cloned.responded_at.is_none());
    }

    /// Scenario:
    /// An OfferCycle row is cloned
    /// Expectation:
    /// The clone preserves dispatch_id, attempt and position
    #[test]
    fn when_cloning_offer_cycle_should_preserve_fields() {
        let now = Utc.timestamp_millis_opt(1705315800000).unwrap();
        let dispatch_id = Uuid::new_v4();
        let cycle = OfferCycle {
            dispatch_id,
            attempt: 2,
            candidates: vec![Uuid::new_v4()],
            position: 1,
            started_at: now,
        };
        let cloned = cycle.clone();
        assert_eq!(dispatch_id, cloned.dispatch_id);
        assert_eq!(2, cloned.attempt);
        assert_eq!(1, cloned.position);
    }
}

// End of File
