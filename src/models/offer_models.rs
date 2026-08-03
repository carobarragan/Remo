//! src/models/offer_models.rs
//! Row types for the `offer` and `offer_cycle` tables.

use chrono::{DateTime, Utc};
use sqlx::FromRow;
use uuid::Uuid;

use crate::enums::offer_outcome_enum::OfferOutcome;

/// A single offer sent to a tow operator for a dispatch.
#[derive(Debug, Clone, FromRow)]
pub struct Offer {
    pub id: Uuid,
    pub dispatch_id: Uuid,
    pub unit_id: Uuid,
    pub offered_at: DateTime<Utc>,
    pub expires_at: DateTime<Utc>,
    #[sqlx(try_from = "String")]
    pub outcome: OfferOutcome,
    pub responded_at: Option<DateTime<Utc>>,
}

/// Tracks retry state for the offer cycle of a dispatch.
#[derive(Debug, Clone, FromRow)]
pub struct OfferCycle {
    pub dispatch_id: Uuid,
    pub attempt: i32,
    pub candidates: Vec<Uuid>,
    pub position: i32,
    pub started_at: DateTime<Utc>,
}

/// Attributes needed to insert a new offer row (id/timestamps are DB-generated).
#[derive(Debug, Clone)]
pub struct NewOffer {
    pub dispatch_id: Uuid,
    pub unit_id: Uuid,
    pub expires_at: DateTime<Utc>,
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
