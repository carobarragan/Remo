//! src/repositories/offer_repository.rs
//! Data access for `offer` and `offer_cycle` tables. Services depend on the trait, never the impl.

use std::sync::Arc;

use async_trait::async_trait;
use sqlx::PgPool;
use tracing::instrument;
use uuid::Uuid;

use crate::{
    core::errors::AppError,
    enums::offer_outcome_enum::OfferOutcome,
    models::offer_models::{NewOffer, Offer, OfferCycle, OfferWithOperator},
    utils::db_query::{Args, QueryExecutor},
};

/// Data-access contract for `offer` and `offer_cycle`.
#[cfg_attr(test, mockall::automock)]
#[async_trait]
pub trait OfferRepository: Send + Sync {
    /// Inserts a new offer (outcome defaults to `pending`).
    async fn create_offer(&self, offer: &NewOffer) -> Result<Offer, AppError>;

    /// Atomically sets the outcome on a pending offer. Returns `None` if already processed.
    async fn set_outcome(
        &self,
        id: Uuid,
        outcome: OfferOutcome,
    ) -> Result<Option<Offer>, AppError>;

    /// Finds the pending offer for a dispatch, if any.
    async fn find_pending_by_dispatch(
        &self,
        dispatch_id: Uuid,
    ) -> Result<Option<Offer>, AppError>;

    /// Returns all pending offers past their TTL.
    async fn find_expired_pending(&self) -> Result<Vec<Offer>, AppError>;

    /// Returns pending offers for a given operator (via tow_unit.operator_user_id).
    async fn find_pending_by_operator(&self, user_id: Uuid) -> Result<Vec<Offer>, AppError>;

    /// Returns all offers for a dispatch (any outcome), ordered by offered_at.
    async fn find_by_dispatch(&self, dispatch_id: Uuid) -> Result<Vec<Offer>, AppError>;

    /// Finds a single offer by id.
    async fn find_by_id(&self, id: Uuid) -> Result<Option<Offer>, AppError>;

    /// Upserts an offer cycle (INSERT ... ON CONFLICT DO UPDATE).
    async fn upsert_cycle(
        &self,
        dispatch_id: Uuid,
        attempt: i32,
        candidates: &[Uuid],
    ) -> Result<OfferCycle, AppError>;

    /// Loads the cycle state for a dispatch.
    async fn find_cycle(&self, dispatch_id: Uuid) -> Result<Option<OfferCycle>, AppError>;

    /// Advances the cycle position by 1 and returns the updated row.
    async fn advance_cycle_position(&self, dispatch_id: Uuid) -> Result<OfferCycle, AppError>;

    /// Returns offers for a dispatch enriched with operator/unit info.
    async fn find_offers_with_operators(&self, dispatch_id: Uuid) -> Result<Vec<OfferWithOperator>, AppError>;
}

/// DI alias for the offer layer.
pub type DynOfferRepository = Arc<dyn OfferRepository>;

/// `offer` columns for SELECT/RETURNING.
const OFFER_FIELDS: &str =
    "id, dispatch_id, unit_id, offered_at, expires_at, outcome, responded_at";

/// `offer_cycle` columns.
const CYCLE_FIELDS: &str = "dispatch_id, attempt, candidates, position, started_at";

/// [`OfferRepository`] over a PostgreSQL pool.
pub struct PgOfferRepository {
    executor: QueryExecutor,
}

impl PgOfferRepository {
    /// Creates a new repository from a connection pool.
    #[must_use]
    pub fn new(pool: PgPool) -> Self {
        Self {
            executor: QueryExecutor::new(pool),
        }
    }
}

#[async_trait]
impl OfferRepository for PgOfferRepository {
    #[instrument(skip(self))]
    async fn create_offer(&self, offer: &NewOffer) -> Result<Offer, AppError> {
        let sql = format!(
            "INSERT INTO offer (id, dispatch_id, unit_id, expires_at) \
             VALUES ($1, $2, $3, $4) RETURNING {OFFER_FIELDS}"
        );
        let args = match Args::new()
            .push(Uuid::new_v4())
            .push(offer.dispatch_id)
            .push(offer.unit_id)
            .push(offer.expires_at)
            .build()
        {
            Ok(args) => args,
            Err(e) => return Err(e),
        };
        self.executor.fetch_one(&sql, args).await
    }

    #[instrument(skip(self))]
    async fn set_outcome(
        &self,
        id: Uuid,
        outcome: OfferOutcome,
    ) -> Result<Option<Offer>, AppError> {
        let sql = format!(
            "UPDATE offer SET outcome = $2, responded_at = now() \
             WHERE id = $1 AND outcome = 'pending' RETURNING {OFFER_FIELDS}"
        );
        let args = match Args::new()
            .push(id)
            .push(outcome.as_str().to_string())
            .build()
        {
            Ok(args) => args,
            Err(e) => return Err(e),
        };
        self.executor.fetch_optional(&sql, args).await
    }

    #[instrument(skip(self))]
    async fn find_pending_by_dispatch(
        &self,
        dispatch_id: Uuid,
    ) -> Result<Option<Offer>, AppError> {
        let sql = format!(
            "SELECT {OFFER_FIELDS} FROM offer \
             WHERE dispatch_id = $1 AND outcome = 'pending' LIMIT 1"
        );
        let args = match Args::new().push(dispatch_id).build() {
            Ok(args) => args,
            Err(e) => return Err(e),
        };
        self.executor.fetch_optional(&sql, args).await
    }

    #[instrument(skip(self))]
    async fn find_expired_pending(&self) -> Result<Vec<Offer>, AppError> {
        let sql = format!(
            "SELECT {OFFER_FIELDS} FROM offer \
             WHERE outcome = 'pending' AND expires_at < now()"
        );
        let args = match Args::new().build() {
            Ok(args) => args,
            Err(e) => return Err(e),
        };
        self.executor.fetch_all(&sql, args).await
    }

    #[instrument(skip(self))]
    async fn find_pending_by_operator(&self, user_id: Uuid) -> Result<Vec<Offer>, AppError> {
        let sql =
            "SELECT o.id, o.dispatch_id, o.unit_id, o.offered_at, o.expires_at, o.outcome, o.responded_at \
             FROM offer o \
             JOIN tow_unit tu ON tu.id = o.unit_id \
             WHERE tu.operator_user_id = $1 AND o.outcome = 'pending'"
            .to_string();
        let args = match Args::new().push(user_id).build() {
            Ok(args) => args,
            Err(e) => return Err(e),
        };
        self.executor.fetch_all(&sql, args).await
    }

    #[instrument(skip(self))]
    async fn find_by_dispatch(&self, dispatch_id: Uuid) -> Result<Vec<Offer>, AppError> {
        let sql = format!(
            "SELECT {OFFER_FIELDS} FROM offer \
             WHERE dispatch_id = $1 ORDER BY offered_at"
        );
        let args = match Args::new().push(dispatch_id).build() {
            Ok(args) => args,
            Err(e) => return Err(e),
        };
        self.executor.fetch_all(&sql, args).await
    }

    #[instrument(skip(self))]
    async fn find_by_id(&self, id: Uuid) -> Result<Option<Offer>, AppError> {
        let sql = format!("SELECT {OFFER_FIELDS} FROM offer WHERE id = $1");
        let args = match Args::new().push(id).build() {
            Ok(args) => args,
            Err(e) => return Err(e),
        };
        self.executor.fetch_optional(&sql, args).await
    }

    #[instrument(skip(self))]
    async fn upsert_cycle(
        &self,
        dispatch_id: Uuid,
        attempt: i32,
        candidates: &[Uuid],
    ) -> Result<OfferCycle, AppError> {
        let sql = format!(
            "INSERT INTO offer_cycle (dispatch_id, attempt, candidates, position) \
             VALUES ($1, $2, $3, 0) \
             ON CONFLICT (dispatch_id) DO UPDATE SET \
               attempt = $2, candidates = $3, position = 0, started_at = now() \
             RETURNING {CYCLE_FIELDS}"
        );
        let args = match Args::new()
            .push(dispatch_id)
            .push(attempt)
            .push(candidates.to_vec())
            .build()
        {
            Ok(args) => args,
            Err(e) => return Err(e),
        };
        self.executor.fetch_one(&sql, args).await
    }

    #[instrument(skip(self))]
    async fn find_cycle(&self, dispatch_id: Uuid) -> Result<Option<OfferCycle>, AppError> {
        let sql = format!(
            "SELECT {CYCLE_FIELDS} FROM offer_cycle WHERE dispatch_id = $1"
        );
        let args = match Args::new().push(dispatch_id).build() {
            Ok(args) => args,
            Err(e) => return Err(e),
        };
        self.executor.fetch_optional(&sql, args).await
    }

    #[instrument(skip(self))]
    async fn advance_cycle_position(&self, dispatch_id: Uuid) -> Result<OfferCycle, AppError> {
        let sql = format!(
            "UPDATE offer_cycle SET position = position + 1 \
             WHERE dispatch_id = $1 RETURNING {CYCLE_FIELDS}"
        );
        let args = match Args::new().push(dispatch_id).build() {
            Ok(args) => args,
            Err(e) => return Err(e),
        };
        self.executor.fetch_one(&sql, args).await
    }

    async fn find_offers_with_operators(&self, dispatch_id: Uuid) -> Result<Vec<OfferWithOperator>, AppError> {
        let sql =
            "SELECT o.id AS offer_id, COALESCE(au.email, 'unknown') AS operator_name, tu.plate AS unit_plate, \
                    tu.tow_type, o.outcome, o.offered_at \
             FROM offer o \
             JOIN tow_unit tu ON tu.id = o.unit_id \
             LEFT JOIN app_user au ON au.id = tu.operator_user_id \
             WHERE o.dispatch_id = $1 \
             ORDER BY o.offered_at ASC"
            .to_string();
        let args = match Args::new().push(dispatch_id).build() {
            Ok(args) => args,
            Err(e) => return Err(e),
        };
        self.executor.fetch_all(&sql, args).await
    }
}

// ─── Tests ───────────────────────────────────────────────────────────────────

/// Unit test cases
#[cfg(test)]
mod tests {
    use super::*;
    use chrono::{TimeZone, Utc};

    const STUB_DTTM_MS: i64 = 1705315800000;

    /// Scenario:
    /// The mocked repository creates an offer
    /// Expectation:
    /// It returns the stored offer with pending outcome
    #[tokio::test]
    async fn when_create_offer_should_return_pending_offer() {
        let mut mock = MockOfferRepository::new();
        mock.expect_create_offer()
            .return_once(|new_offer| Ok(make_offer(new_offer.dispatch_id, new_offer.unit_id)));

        let offer = mock.create_offer(&make_new_offer()).await.unwrap();

        assert_eq!(OfferOutcome::Pending, offer.outcome);
    }

    /// Scenario:
    /// set_outcome is called on a pending offer
    /// Expectation:
    /// Returns Some(offer) with the new outcome
    #[tokio::test]
    async fn when_set_outcome_on_pending_should_return_updated() {
        let mut mock = MockOfferRepository::new();
        mock.expect_set_outcome()
            .return_once(|_, _| Ok(Some(make_offer_with_outcome(OfferOutcome::Accepted))));

        let result = mock
            .set_outcome(Uuid::new_v4(), OfferOutcome::Accepted)
            .await
            .unwrap();

        assert!(result.is_some());
        assert_eq!(OfferOutcome::Accepted, result.unwrap().outcome);
    }

    /// Scenario:
    /// set_outcome is called on an already-processed offer
    /// Expectation:
    /// Returns None (0 rows affected)
    #[tokio::test]
    async fn when_set_outcome_on_processed_should_return_none() {
        let mut mock = MockOfferRepository::new();
        mock.expect_set_outcome().return_once(|_, _| Ok(None));

        let result = mock
            .set_outcome(Uuid::new_v4(), OfferOutcome::Accepted)
            .await
            .unwrap();

        assert!(result.is_none());
    }

    // ── Helpers ──────────────────────────────────────────────────────────────────

    fn make_new_offer() -> NewOffer {
        let stub_dt = Utc.timestamp_millis_opt(STUB_DTTM_MS).unwrap();
        NewOffer {
            dispatch_id: Uuid::new_v4(),
            unit_id: Uuid::new_v4(),
            expires_at: stub_dt,
        }
    }

    fn make_offer(dispatch_id: Uuid, unit_id: Uuid) -> Offer {
        let stub_dt = Utc.timestamp_millis_opt(STUB_DTTM_MS).unwrap();
        Offer {
            id: Uuid::new_v4(),
            dispatch_id,
            unit_id,
            offered_at: stub_dt,
            expires_at: stub_dt,
            outcome: OfferOutcome::Pending,
            responded_at: None,
        }
    }

    fn make_offer_with_outcome(outcome: OfferOutcome) -> Offer {
        let stub_dt = Utc.timestamp_millis_opt(STUB_DTTM_MS).unwrap();
        Offer {
            id: Uuid::new_v4(),
            dispatch_id: Uuid::new_v4(),
            unit_id: Uuid::new_v4(),
            offered_at: stub_dt,
            expires_at: stub_dt,
            outcome,
            responded_at: Some(stub_dt),
        }
    }
}

// End of File
