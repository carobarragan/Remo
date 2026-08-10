//! src/services/offer_service.rs
//! Orchestrates the offer cycle: start, respond (accept/reject), advance, expire.

use std::sync::Arc;

use async_trait::async_trait;
use chrono::{Duration, Utc};
use metrics::gauge;
use tracing::{info, warn};
use uuid::Uuid;

use crate::{
    core::{access_scope::AccessScope, errors::AppError},
    dtos::offer_dto::PendingOfferResponse,
    enums::{
        dispatch_status_enum::DispatchStatus,
        offer_outcome_enum::OfferOutcome,
    },
    models::offer_models::{NewOffer, Offer},
    repositories::{
        dispatch_repository::DynDispatchRepository,
        offer_repository::DynOfferRepository,
        vehicle_repository::DynVehicleRepository,
    },
    services::matching_service::DynMatchingService,
};

const OFFER_TTL_SECS: i64 = 45;
const MAX_ATTEMPTS: i32 = 3;

/// Actions an operator can take on an offer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OfferAction {
    /// Operator accepts the offer.
    Accept,
    /// Operator rejects the offer.
    Reject,
}

impl OfferAction {
    /// Parses an action string into a variant.
    /// # Errors
    /// [`AppError::BadRequest`] if the text is not `"accept"` or `"reject"`.
    pub fn parse(text: &str) -> Result<Self, AppError> {
        match text {
            "accept" => Ok(OfferAction::Accept),
            "reject" => Ok(OfferAction::Reject),
            other => Err(AppError::BadRequest(format!(
                "unknown action `{other}`, expected `accept` or `reject`"
            ))),
        }
    }
}

/// Business logic for the offer cycle.
#[cfg_attr(test, mockall::automock)]
#[async_trait]
pub trait OfferServiceTrait: Send + Sync {
    /// Runs matching, saves the cycle, creates the first offer, transitions dispatch to Offered.
    async fn start_cycle(&self, dispatch_id: Uuid) -> Result<(), AppError>;

    /// Operator accepts or rejects an offer.
    async fn respond(
        &self,
        offer_id: Uuid,
        user_id: Uuid,
        action: &str,
    ) -> Result<Offer, AppError>;

    /// Finds and expires overdue offers, advancing each to the next candidate.
    async fn expire_stale(&self) -> Result<u64, AppError>;

    /// Returns pending offers for an operator, enriched with dispatch details.
    async fn pending_for_operator(&self, user_id: Uuid) -> Result<Vec<PendingOfferResponse>, AppError>;

    /// Returns all offers for a dispatch (any outcome), ordered by offered_at.
    async fn history_for_dispatch(&self, dispatch_id: Uuid) -> Result<Vec<Offer>, AppError>;
}

/// DI alias for the router state.
pub type DynOfferService = Arc<dyn OfferServiceTrait + Send + Sync>;

/// [`OfferServiceTrait`] implementation.
pub struct OfferService {
    offer_repository: DynOfferRepository,
    dispatch_repository: DynDispatchRepository,
    vehicle_repository: DynVehicleRepository,
    matching_service: DynMatchingService,
}

impl OfferService {
    /// Creates a new offer service by injecting its dependencies.
    #[must_use]
    pub fn new(
        offer_repository: DynOfferRepository,
        dispatch_repository: DynDispatchRepository,
        vehicle_repository: DynVehicleRepository,
        matching_service: DynMatchingService,
    ) -> Self {
        Self {
            offer_repository,
            dispatch_repository,
            vehicle_repository,
            matching_service,
        }
    }

    /// Advances to the next candidate, retries, or marks unserviceable.
    async fn advance_to_next(&self, dispatch_id: Uuid) -> Result<(), AppError> {
        let cycle = match self.offer_repository.find_cycle(dispatch_id).await? {
            Some(c) => c,
            None => {
                warn!("advance_to_next - no cycle for dispatch {dispatch_id}");
                return Err(AppError::Internal(format!(
                    "no offer cycle for dispatch `{dispatch_id}`"
                )));
            }
        };

        let next_pos = cycle.position + 1;
        if next_pos < cycle.candidates.len() as i32 {
            // advance within current attempt
            let updated = self
                .offer_repository
                .advance_cycle_position(dispatch_id)
                .await?;
            let unit_id = updated.candidates[updated.position as usize];
            let expires_at = Utc::now() + Duration::seconds(OFFER_TTL_SECS);
            self.offer_repository
                .create_offer(&NewOffer {
                    dispatch_id,
                    unit_id,
                    expires_at,
                })
                .await?;
            gauge!("offers_pending").increment(1.0);
            info!("advance_to_next - offered unit {unit_id} for dispatch {dispatch_id}");
        } else if cycle.attempt < MAX_ATTEMPTS {
            // start a new attempt by re-running matching
            let candidates = self
                .matching_service
                .candidates(&AccessScope::Unrestricted, dispatch_id)
                .await?;
            if candidates.is_empty() {
                self.dispatch_repository
                    .set_status(dispatch_id, DispatchStatus::Unserviceable)
                    .await?;
                info!("advance_to_next - no candidates on retry, dispatch {dispatch_id} unserviceable");
                return Ok(());
            }
            let candidate_ids: Vec<Uuid> =
                candidates.iter().map(|c| c.unit_id).collect();
            self.offer_repository
                .upsert_cycle(dispatch_id, cycle.attempt + 1, &candidate_ids)
                .await?;
            let expires_at = Utc::now() + Duration::seconds(OFFER_TTL_SECS);
            self.offer_repository
                .create_offer(&NewOffer {
                    dispatch_id,
                    unit_id: candidate_ids[0],
                    expires_at,
                })
                .await?;
            gauge!("offers_pending").increment(1.0);
            info!(
                "advance_to_next - retry attempt {} for dispatch {dispatch_id}",
                cycle.attempt + 1
            );
        } else {
            // all attempts exhausted
            self.dispatch_repository
                .set_status(dispatch_id, DispatchStatus::Unserviceable)
                .await?;
            info!("advance_to_next - all attempts exhausted, dispatch {dispatch_id} unserviceable");
        }
        Ok(())
    }
}

#[async_trait]
impl OfferServiceTrait for OfferService {
    async fn start_cycle(&self, dispatch_id: Uuid) -> Result<(), AppError> {
        info!("start_cycle - dispatch {dispatch_id}");
        let candidates = self
            .matching_service
            .candidates(&AccessScope::Unrestricted, dispatch_id)
            .await?;
        if candidates.is_empty() {
            self.dispatch_repository
                .set_status(dispatch_id, DispatchStatus::Unserviceable)
                .await?;
            info!("start_cycle - no candidates, dispatch {dispatch_id} unserviceable");
            return Ok(());
        }
        let candidate_ids: Vec<Uuid> = candidates.iter().map(|c| c.unit_id).collect();
        self.offer_repository
            .upsert_cycle(dispatch_id, 1, &candidate_ids)
            .await?;
        let expires_at = Utc::now() + Duration::seconds(OFFER_TTL_SECS);
        self.offer_repository
            .create_offer(&NewOffer {
                dispatch_id,
                unit_id: candidate_ids[0],
                expires_at,
            })
            .await?;
        gauge!("offers_pending").increment(1.0);
        self.dispatch_repository
            .set_status(dispatch_id, DispatchStatus::Offered)
            .await?;
        info!("start_cycle - offered first candidate for dispatch {dispatch_id}");
        Ok(())
    }

    async fn respond(
        &self,
        offer_id: Uuid,
        user_id: Uuid,
        action: &str,
    ) -> Result<Offer, AppError> {
        info!("respond - offer {offer_id} action={action}");
        let action = OfferAction::parse(action)?;

        // verify the offer belongs to this operator
        let pending = self
            .offer_repository
            .find_pending_by_operator(user_id)
            .await?;
        if !pending.iter().any(|o| o.id == offer_id) {
            return Err(AppError::NotFound(format!(
                "no pending offer `{offer_id}` for this operator"
            )));
        }

        let outcome = match action {
            OfferAction::Accept => OfferOutcome::Accepted,
            OfferAction::Reject => OfferOutcome::Rejected,
        };

        let offer = match self
            .offer_repository
            .set_outcome(offer_id, outcome)
            .await?
        {
            Some(offer) => offer,
            None => {
                return Err(AppError::Conflict(
                    "offer already processed".to_string(),
                ))
            }
        };

        gauge!("offers_pending").decrement(1.0);
        match action {
            OfferAction::Accept => {
                self.dispatch_repository
                    .set_assigned_unit(offer.dispatch_id, offer.unit_id)
                    .await?;
                self.dispatch_repository
                    .set_status(offer.dispatch_id, DispatchStatus::Assigned)
                    .await?;
                info!("respond - accepted, dispatch {} assigned to unit {}", offer.dispatch_id, offer.unit_id);
            }
            OfferAction::Reject => {
                self.advance_to_next(offer.dispatch_id).await?;
                info!("respond - rejected, advancing dispatch {}", offer.dispatch_id);
            }
        }

        Ok(offer)
    }

    async fn expire_stale(&self) -> Result<u64, AppError> {
        let expired = self.offer_repository.find_expired_pending().await?;
        let mut count = 0u64;
        for offer in expired {
            if self
                .offer_repository
                .set_outcome(offer.id, OfferOutcome::Expired)
                .await?
                .is_some()
            {
                gauge!("offers_pending").decrement(1.0);
                self.advance_to_next(offer.dispatch_id).await?;
                count += 1;
            }
        }
        if count > 0 {
            info!("expire_stale - expired {count} offers");
        }
        Ok(count)
    }

    async fn pending_for_operator(&self, user_id: Uuid) -> Result<Vec<PendingOfferResponse>, AppError> {
        let offers = self.offer_repository.find_pending_by_operator(user_id).await?;
        let mut results = Vec::with_capacity(offers.len());
        for offer in &offers {
            let dispatch = self
                .dispatch_repository
                .find_by_id(&AccessScope::Unrestricted, offer.dispatch_id)
                .await?;
            let vehicle = self.vehicle_repository.find_by_id(dispatch.vehicle_id).await?;
            results.push(PendingOfferResponse::from_parts(
                offer,
                dispatch.incident_lat,
                dispatch.incident_lon,
                &vehicle.plate,
            ));
        }
        Ok(results)
    }

    async fn history_for_dispatch(&self, dispatch_id: Uuid) -> Result<Vec<Offer>, AppError> {
        self.offer_repository
            .find_by_dispatch(dispatch_id)
            .await
    }
}

// ─── Tests ───────────────────────────────────────────────────────────────────

/// Unit test cases
#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        dtos::matching_dto::CandidateResponse,
        models::offer_models::{Offer, OfferCycle},
        repositories::{
            dispatch_repository::MockDispatchRepository,
            offer_repository::MockOfferRepository,
            vehicle_repository::MockVehicleRepository,
        },
        services::matching_service::MockMatchingServiceTrait,
    };
    use chrono::{TimeZone, Utc};
    use mockall::predicate::*;

    const STUB_DTTM_MS: i64 = 1705315800000;

    /// Scenario:
    /// start_cycle is called for a dispatch with 2 matching candidates
    /// Expectation:
    /// An offer_cycle is created with attempt=1, an offer is created for the first candidate,
    /// and the dispatch transitions to Offered
    #[tokio::test]
    async fn when_start_cycle_should_create_cycle_and_first_offer() {
        let unit_a = Uuid::new_v4();
        let unit_b = Uuid::new_v4();
        let dispatch_id = Uuid::new_v4();

        let mut matching = MockMatchingServiceTrait::new();
        matching
            .expect_candidates()
            .return_once(move |_, _| {
                Ok(vec![
                    make_candidate(unit_a),
                    make_candidate(unit_b),
                ])
            });

        let mut offer_repo = MockOfferRepository::new();
        offer_repo
            .expect_upsert_cycle()
            .withf(move |did, attempt, cands| {
                *did == dispatch_id && *attempt == 1 && cands.len() == 2
            })
            .return_once(move |did, _, cands| Ok(make_cycle(did, 1, cands.to_vec(), 0)));
        offer_repo
            .expect_create_offer()
            .withf(move |offer| offer.unit_id == unit_a)
            .return_once(move |new| Ok(make_offer(new.dispatch_id, new.unit_id)));

        let mut dispatch_repo = MockDispatchRepository::new();
        dispatch_repo
            .expect_set_status()
            .withf(move |did, to| *did == dispatch_id && *to == DispatchStatus::Offered)
            .return_once(|_, _| Ok(make_dispatch(DispatchStatus::Offered)));

        let vehicle_repo = MockVehicleRepository::new();
        let service = OfferService::new(
            Arc::new(offer_repo),
            Arc::new(dispatch_repo),
            Arc::new(vehicle_repo),
            Arc::new(matching),
        );

        service.start_cycle(dispatch_id).await.unwrap();
    }

    /// Scenario:
    /// start_cycle is called but matching returns no candidates
    /// Expectation:
    /// Dispatch transitions to Unserviceable
    #[tokio::test]
    async fn when_start_cycle_no_candidates_should_become_unserviceable() {
        let dispatch_id = Uuid::new_v4();

        let mut matching = MockMatchingServiceTrait::new();
        matching
            .expect_candidates()
            .return_once(|_, _| Ok(vec![]));

        let offer_repo = MockOfferRepository::new();

        let mut dispatch_repo = MockDispatchRepository::new();
        dispatch_repo
            .expect_set_status()
            .withf(move |did, to| *did == dispatch_id && *to == DispatchStatus::Unserviceable)
            .return_once(|_, _| Ok(make_dispatch(DispatchStatus::Unserviceable)));

        let vehicle_repo = MockVehicleRepository::new();
        let service = OfferService::new(
            Arc::new(offer_repo),
            Arc::new(dispatch_repo),
            Arc::new(vehicle_repo),
            Arc::new(matching),
        );

        service.start_cycle(dispatch_id).await.unwrap();
    }

    /// Scenario:
    /// Operator accepts a pending offer
    /// Expectation:
    /// Offer outcome is set to Accepted, dispatch transitions to Assigned
    #[tokio::test]
    async fn when_respond_accept_should_assign_dispatch() {
        let offer_id = Uuid::new_v4();
        let dispatch_id = Uuid::new_v4();
        let user_id = Uuid::new_v4();
        let unit_id = Uuid::new_v4();

        let mut offer_repo = MockOfferRepository::new();
        offer_repo
            .expect_find_pending_by_operator()
            .return_once(move |_| {
                Ok(vec![make_offer_with_id(offer_id, dispatch_id, unit_id)])
            });
        offer_repo
            .expect_set_outcome()
            .return_once(move |_, _| {
                Ok(Some(make_offer_with_outcome(
                    offer_id,
                    dispatch_id,
                    unit_id,
                    OfferOutcome::Accepted,
                )))
            });

        let mut dispatch_repo = MockDispatchRepository::new();
        dispatch_repo
            .expect_set_assigned_unit()
            .withf(move |did, uid| *did == dispatch_id && *uid == unit_id)
            .return_once(|_, _| Ok(()));
        dispatch_repo
            .expect_set_status()
            .withf(move |did, to| *did == dispatch_id && *to == DispatchStatus::Assigned)
            .return_once(|_, _| Ok(make_dispatch(DispatchStatus::Assigned)));

        let matching = MockMatchingServiceTrait::new();
        let vehicle_repo = MockVehicleRepository::new();

        let service = OfferService::new(
            Arc::new(offer_repo),
            Arc::new(dispatch_repo),
            Arc::new(vehicle_repo),
            Arc::new(matching),
        );

        let offer = service.respond(offer_id, user_id, "accept").await.unwrap();
        assert_eq!(OfferOutcome::Accepted, offer.outcome);
    }

    /// Scenario:
    /// Operator rejects offer, there is a next candidate in the cycle
    /// Expectation:
    /// Offer rejected, cycle position advances, new offer created for next candidate
    #[tokio::test]
    async fn when_respond_reject_with_next_candidate_should_advance() {
        let offer_id = Uuid::new_v4();
        let dispatch_id = Uuid::new_v4();
        let user_id = Uuid::new_v4();
        let unit_a = Uuid::new_v4();
        let unit_b = Uuid::new_v4();

        let mut offer_repo = MockOfferRepository::new();
        offer_repo
            .expect_find_pending_by_operator()
            .return_once(move |_| {
                Ok(vec![make_offer_with_id(offer_id, dispatch_id, unit_a)])
            });
        offer_repo
            .expect_set_outcome()
            .return_once(move |_, _| {
                Ok(Some(make_offer_with_outcome(
                    offer_id,
                    dispatch_id,
                    unit_a,
                    OfferOutcome::Rejected,
                )))
            });
        offer_repo
            .expect_find_cycle()
            .return_once(move |_| {
                Ok(Some(make_cycle(dispatch_id, 1, vec![unit_a, unit_b], 0)))
            });
        offer_repo
            .expect_advance_cycle_position()
            .return_once(move |_| Ok(make_cycle(dispatch_id, 1, vec![unit_a, unit_b], 1)));
        offer_repo
            .expect_create_offer()
            .withf(move |new| new.unit_id == unit_b)
            .return_once(move |new| Ok(make_offer(new.dispatch_id, new.unit_id)));

        let dispatch_repo = MockDispatchRepository::new();
        let matching = MockMatchingServiceTrait::new();
        let vehicle_repo = MockVehicleRepository::new();

        let service = OfferService::new(
            Arc::new(offer_repo),
            Arc::new(dispatch_repo),
            Arc::new(vehicle_repo),
            Arc::new(matching),
        );

        let offer = service.respond(offer_id, user_id, "reject").await.unwrap();
        assert_eq!(OfferOutcome::Rejected, offer.outcome);
    }

    /// Scenario:
    /// Last candidate of attempt 3 is rejected
    /// Expectation:
    /// Dispatch transitions to Unserviceable
    #[tokio::test]
    async fn when_all_attempts_exhausted_should_become_unserviceable() {
        let offer_id = Uuid::new_v4();
        let dispatch_id = Uuid::new_v4();
        let user_id = Uuid::new_v4();
        let unit_id = Uuid::new_v4();

        let mut offer_repo = MockOfferRepository::new();
        offer_repo
            .expect_find_pending_by_operator()
            .return_once(move |_| {
                Ok(vec![make_offer_with_id(offer_id, dispatch_id, unit_id)])
            });
        offer_repo
            .expect_set_outcome()
            .return_once(move |_, _| {
                Ok(Some(make_offer_with_outcome(
                    offer_id,
                    dispatch_id,
                    unit_id,
                    OfferOutcome::Rejected,
                )))
            });
        offer_repo
            .expect_find_cycle()
            .return_once(move |_| {
                Ok(Some(make_cycle(dispatch_id, 3, vec![unit_id], 0)))
            });

        let mut dispatch_repo = MockDispatchRepository::new();
        dispatch_repo
            .expect_set_status()
            .withf(move |did, to| *did == dispatch_id && *to == DispatchStatus::Unserviceable)
            .return_once(|_, _| Ok(make_dispatch(DispatchStatus::Unserviceable)));

        let matching = MockMatchingServiceTrait::new();
        let vehicle_repo = MockVehicleRepository::new();

        let service = OfferService::new(
            Arc::new(offer_repo),
            Arc::new(dispatch_repo),
            Arc::new(vehicle_repo),
            Arc::new(matching),
        );

        let offer = service.respond(offer_id, user_id, "reject").await.unwrap();
        assert_eq!(OfferOutcome::Rejected, offer.outcome);
    }

    /// Scenario:
    /// Two offers are past their TTL
    /// Expectation:
    /// Both are expired and advance_to_next is called for each
    #[tokio::test]
    async fn when_expire_stale_should_expire_and_advance() {
        let dispatch_a = Uuid::new_v4();
        let dispatch_b = Uuid::new_v4();
        let unit_a = Uuid::new_v4();
        let unit_b = Uuid::new_v4();
        let unit_c = Uuid::new_v4();

        let mut offer_repo = MockOfferRepository::new();
        offer_repo
            .expect_find_expired_pending()
            .return_once(move || {
                Ok(vec![
                    make_offer(dispatch_a, unit_a),
                    make_offer(dispatch_b, unit_b),
                ])
            });
        // both set_outcome calls succeed (we win the race)
        offer_repo
            .expect_set_outcome()
            .times(2)
            .returning(move |id, outcome| {
                Ok(Some(Offer {
                    id,
                    dispatch_id: dispatch_a, // simplified for test
                    unit_id: unit_a,
                    offered_at: Utc.timestamp_millis_opt(STUB_DTTM_MS).unwrap(),
                    expires_at: Utc.timestamp_millis_opt(STUB_DTTM_MS).unwrap(),
                    outcome,
                    responded_at: Some(Utc::now()),
                }))
            });
        // advance_to_next: each finds a cycle with one more candidate
        offer_repo
            .expect_find_cycle()
            .times(2)
            .returning(move |did| {
                Ok(Some(make_cycle(did, 1, vec![unit_a, unit_c], 0)))
            });
        offer_repo
            .expect_advance_cycle_position()
            .times(2)
            .returning(move |did| Ok(make_cycle(did, 1, vec![unit_a, unit_c], 1)));
        offer_repo
            .expect_create_offer()
            .times(2)
            .returning(move |new| Ok(make_offer(new.dispatch_id, new.unit_id)));

        let dispatch_repo = MockDispatchRepository::new();
        let matching = MockMatchingServiceTrait::new();
        let vehicle_repo = MockVehicleRepository::new();

        let service = OfferService::new(
            Arc::new(offer_repo),
            Arc::new(dispatch_repo),
            Arc::new(vehicle_repo),
            Arc::new(matching),
        );

        let count = service.expire_stale().await.unwrap();
        assert_eq!(2, count);
    }

    /// Scenario:
    /// respond is called with an already-processed offer
    /// Expectation:
    /// Returns Conflict error
    #[tokio::test]
    async fn when_respond_to_processed_offer_should_conflict() {
        let offer_id = Uuid::new_v4();
        let user_id = Uuid::new_v4();

        let mut offer_repo = MockOfferRepository::new();
        offer_repo
            .expect_find_pending_by_operator()
            .return_once(move |_| {
                Ok(vec![make_offer_with_id(
                    offer_id,
                    Uuid::new_v4(),
                    Uuid::new_v4(),
                )])
            });
        offer_repo
            .expect_set_outcome()
            .return_once(|_, _| Ok(None));

        let dispatch_repo = MockDispatchRepository::new();
        let matching = MockMatchingServiceTrait::new();
        let vehicle_repo = MockVehicleRepository::new();

        let service = OfferService::new(
            Arc::new(offer_repo),
            Arc::new(dispatch_repo),
            Arc::new(vehicle_repo),
            Arc::new(matching),
        );

        let result = service.respond(offer_id, user_id, "accept").await;
        assert!(matches!(result, Err(AppError::Conflict(_))));
    }

    // ── Helpers ──────────────────────────────────────────────────────────────────

    fn make_candidate(unit_id: Uuid) -> CandidateResponse {
        CandidateResponse {
            unit_id,
            plate: "TOW001".to_string(),
            tow_type: "flatbed".to_string(),
            eta_seconds: 120,
            distance_km: 5.0,
        }
    }

    fn make_cycle(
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

    fn make_offer_with_id(id: Uuid, dispatch_id: Uuid, unit_id: Uuid) -> Offer {
        let stub_dt = Utc.timestamp_millis_opt(STUB_DTTM_MS).unwrap();
        Offer {
            id,
            dispatch_id,
            unit_id,
            offered_at: stub_dt,
            expires_at: stub_dt,
            outcome: OfferOutcome::Pending,
            responded_at: None,
        }
    }

    fn make_offer_with_outcome(
        id: Uuid,
        dispatch_id: Uuid,
        unit_id: Uuid,
        outcome: OfferOutcome,
    ) -> Offer {
        let stub_dt = Utc.timestamp_millis_opt(STUB_DTTM_MS).unwrap();
        Offer {
            id,
            dispatch_id,
            unit_id,
            offered_at: stub_dt,
            expires_at: stub_dt,
            outcome,
            responded_at: Some(stub_dt),
        }
    }

    fn make_dispatch(status: DispatchStatus) -> crate::models::dispatch_models::Dispatch {
        let stub_dt = Utc.timestamp_millis_opt(STUB_DTTM_MS).unwrap();
        crate::models::dispatch_models::Dispatch {
            id: Uuid::new_v4(),
            vehicle_id: Uuid::new_v4(),
            status,
            incident_lat: Some(-34.6),
            incident_lon: Some(-58.4),
            assigned_unit_id: None,
            photos: None,
            dttm_created: stub_dt,
            dttm_updated: stub_dt,
        }
    }
}

// End of File
