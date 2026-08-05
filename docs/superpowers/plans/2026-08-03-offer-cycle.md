# Offer Cycle Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Implement the complete offer cycle — when a dispatch is created, the system automatically offers the job to the best candidate tow operator, handles accept/reject/timeout, retries up to 3 times, and surfaces the flow in a functional MyServices UI.

**Architecture:** New `offer` and `offer_cycle` tables track the state machine. An `OfferService` orchestrates the cycle (start, respond, advance, expire). A Tokio periodic task (5s) expires stale offers. The existing `MatchingService::candidates()` is reused to rank tow units. The frontend polls `GET /offers/pending` every 3s and renders a countdown card.

**Tech Stack:** Rust/Axum, SQLx (Postgres), Tokio, React/TypeScript, existing DI patterns (Arc\<dyn Trait\>, Extension).

## Global Constraints

- Offer TTL: 45 seconds.
- Max retry attempts: 3.
- Expiration task interval: 5 seconds.
- Concurrency: optimistic locking via `UPDATE ... WHERE outcome = 'pending' RETURNING id`.
- A dispatch has at most one offer with `outcome = 'pending'` at any time.
- New dispatch states: `Offered`, `Assigned` (already exists but unused until now), `Unserviceable`.
- Follow existing codebase patterns: `#[cfg_attr(test, mockall::automock)]`, `DynXxxRepository = Arc<dyn XxxRepository>`, `QueryExecutor`/`Args` for SQL, `AppError` for errors.
- Migration numbering continues from `0008` (next is `0009`).
- All new endpoints use `RequireRole<P>` extractors (never raw `AuthUser`).
- Tests follow the existing scenario/expectation docstring pattern.

---

### Task 1: Data Foundations — Migration, Enums, Models

**Files:**
- Create: `migrations/0009_offer_cycle.sql`
- Create: `src/enums/offer_outcome_enum.rs`
- Modify: `src/enums/mod.rs` — add `pub mod offer_outcome_enum;`
- Modify: `src/enums/dispatch_status_enum.rs` — add `Offered`, `Unserviceable` variants
- Create: `src/models/offer_models.rs`
- Modify: `src/models/mod.rs` — add `pub mod offer_models;`

**Interfaces:**
- Consumes: nothing (foundational task)
- Produces:
  - `OfferOutcome` enum with `Pending`, `Accepted`, `Rejected`, `Expired` + `as_str()`, `parse()`, `TryFrom<String>`
  - `DispatchStatus::Offered`, `DispatchStatus::Unserviceable` variants integrated into state machine
  - `Offer` struct: `{ id: Uuid, dispatch_id: Uuid, unit_id: Uuid, offered_at: DateTime<Utc>, expires_at: DateTime<Utc>, outcome: OfferOutcome, responded_at: Option<DateTime<Utc>> }`
  - `OfferCycle` struct: `{ dispatch_id: Uuid, attempt: i32, candidates: Vec<Uuid>, position: i32, started_at: DateTime<Utc> }`
  - `NewOffer` struct: `{ dispatch_id: Uuid, unit_id: Uuid, expires_at: DateTime<Utc> }`
  - SQL tables: `offer`, `offer_cycle`, plus `operator_user_id UUID REFERENCES app_user(id)` column on `tow_unit`

- [ ] **Step 1: Write the migration SQL**

Create `migrations/0009_offer_cycle.sql`:

```sql
-- Add operator_user_id to tow_unit (links unit to its operator)
ALTER TABLE tow_unit ADD COLUMN operator_user_id UUID REFERENCES app_user(id);

-- Offer table: one row per offer sent to an operator
CREATE TABLE offer (
    id           UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    dispatch_id  UUID NOT NULL REFERENCES dispatch(id),
    unit_id      UUID NOT NULL REFERENCES tow_unit(id),
    offered_at   TIMESTAMPTZ NOT NULL DEFAULT now(),
    expires_at   TIMESTAMPTZ NOT NULL,
    outcome      TEXT NOT NULL DEFAULT 'pending',
    responded_at TIMESTAMPTZ,
    UNIQUE(dispatch_id, unit_id)
);

-- Offer cycle: tracks retry state per dispatch
CREATE TABLE offer_cycle (
    dispatch_id UUID PRIMARY KEY REFERENCES dispatch(id),
    attempt     INT NOT NULL DEFAULT 1,
    candidates  UUID[] NOT NULL DEFAULT '{}',
    position    INT NOT NULL DEFAULT 0,
    started_at  TIMESTAMPTZ NOT NULL DEFAULT now()
);
```

- [ ] **Step 2: Create the OfferOutcome enum**

Create `src/enums/offer_outcome_enum.rs`:

```rust
//! src/enums/offer_outcome_enum.rs
//! Outcome of an offer sent to a tow operator.

use std::fmt;
use thiserror::Error;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum OfferOutcome {
    Pending,
    Accepted,
    Rejected,
    Expired,
}

impl OfferOutcome {
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            OfferOutcome::Pending => "pending",
            OfferOutcome::Accepted => "accepted",
            OfferOutcome::Rejected => "rejected",
            OfferOutcome::Expired => "expired",
        }
    }

    pub fn parse(text: &str) -> Result<Self, UnknownOutcome> {
        match text {
            "pending" => Ok(OfferOutcome::Pending),
            "accepted" => Ok(OfferOutcome::Accepted),
            "rejected" => Ok(OfferOutcome::Rejected),
            "expired" => Ok(OfferOutcome::Expired),
            other => Err(UnknownOutcome(other.to_string())),
        }
    }
}

impl fmt::Display for OfferOutcome {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.as_str())
    }
}

impl TryFrom<String> for OfferOutcome {
    type Error = UnknownOutcome;
    fn try_from(text: String) -> Result<Self, Self::Error> {
        OfferOutcome::parse(&text)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Error)]
#[error("`{0}` is not a known offer outcome")]
pub struct UnknownOutcome(pub String);

#[cfg(test)]
mod tests {
    use super::*;
    use rstest::rstest;

    #[rstest]
    #[case(OfferOutcome::Pending, "pending")]
    #[case(OfferOutcome::Accepted, "accepted")]
    #[case(OfferOutcome::Rejected, "rejected")]
    #[case(OfferOutcome::Expired, "expired")]
    fn when_round_tripping_outcome_should_preserve_variant(
        #[case] outcome: OfferOutcome,
        #[case] text: &str,
    ) {
        assert_eq!(text, outcome.as_str());
        assert_eq!(Ok(outcome), OfferOutcome::parse(text));
    }

    #[test]
    fn when_parsing_unknown_outcome_should_fail() {
        assert!(OfferOutcome::parse("maybe").is_err());
    }
}
```

- [ ] **Step 3: Add Offered and Unserviceable to DispatchStatus**

In `src/enums/dispatch_status_enum.rs`, add two variants and update all match arms:

- Add `Offered` variant (doc: "An offer is pending to a tow operator")
- Add `Unserviceable` variant (doc: "Terminal: all retry attempts exhausted, no operator available")
- Update `next_states()`:
  - `Requested => &[Offered, Cancelled]` (replaces `Assigned` — the system moves to Offered, not directly to Assigned)
  - `Offered => &[Assigned, Offered, Requested, Unserviceable, Cancelled]`
  - `Unserviceable => &[]` (terminal)
- Update `as_str()`: `Offered => "offered"`, `Unserviceable => "unserviceable"`
- Update `parse()`: add `"offered"` and `"unserviceable"` arms
- Update `authorized_roles()`:
  - `Offered => &[Dispatcher]` (system-driven, but Dispatcher is the fallback actor)
  - `Unserviceable => &[Dispatcher]`
- Update existing tests to account for new transitions (Requested no longer goes directly to Assigned)

**Key test changes:**
- Happy path test: `Requested → Offered` replaces `Requested → Assigned`. Add `Offered → Assigned`.
- Cancel test: add `Offered` to cancellable states.
- Terminal test: add `Unserviceable`.
- Transition test: `Requested → Assigned` is now illegal (must go through Offered).

- [ ] **Step 4: Create offer models**

Create `src/models/offer_models.rs`:

```rust
//! src/models/offer_models.rs
//! Row types for the `offer` and `offer_cycle` tables.

use chrono::{DateTime, Utc};
use sqlx::FromRow;
use uuid::Uuid;

use crate::enums::offer_outcome_enum::OfferOutcome;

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

#[derive(Debug, Clone, FromRow)]
pub struct OfferCycle {
    pub dispatch_id: Uuid,
    pub attempt: i32,
    pub candidates: Vec<Uuid>,
    pub position: i32,
    pub started_at: DateTime<Utc>,
}

#[derive(Debug, Clone)]
pub struct NewOffer {
    pub dispatch_id: Uuid,
    pub unit_id: Uuid,
    pub expires_at: DateTime<Utc>,
}
```

- [ ] **Step 5: Register new modules**

Add `pub mod offer_outcome_enum;` to `src/enums/mod.rs`.
Add `pub mod offer_models;` to `src/models/mod.rs`.

- [ ] **Step 6: Run tests to verify everything compiles**

Run: `cargo test --lib`
Expected: All existing tests pass. New OfferOutcome tests pass. DispatchStatus tests pass with updated assertions.

- [ ] **Step 7: Commit**

```bash
git add migrations/0009_offer_cycle.sql src/enums/offer_outcome_enum.rs src/enums/mod.rs src/enums/dispatch_status_enum.rs src/models/offer_models.rs src/models/mod.rs
git commit -m "feat(offer): add offer/offer_cycle tables, OfferOutcome enum, Offered/Unserviceable states"
```

---

### Task 2: Operator Link — Add operator_user_id to TowUnit

**Files:**
- Modify: `src/models/tow_unit_models.rs` — add `operator_user_id: Option<Uuid>` to `TowUnit` and `NewTowUnit`
- Modify: `src/repositories/tow_unit_repository.rs` — add `operator_user_id` to SELECT_FIELDS and INSERT, add `find_by_operator(user_id)` method
- Modify: `src/services/tow_unit_service.rs` — pass `operator_user_id` through
- Modify: `src/controllers/tow_unit_controller.rs` — extract user_id from RequireRole and pass to service
- Modify: `src/dtos/tow_unit_dto.rs` — add `operator_user_id` to request/response if it exists

**Interfaces:**
- Consumes: `TowUnit` model (Task 1 migration adds the column)
- Produces:
  - `TowUnit.operator_user_id: Option<Uuid>`
  - `TowUnitRepository::find_by_operator(user_id: Uuid) -> Result<Vec<TowUnit>, AppError>` — returns all units owned by this operator
  - Updated INSERT that includes `operator_user_id`

- [ ] **Step 1: Write the failing test for find_by_operator**

In `src/repositories/tow_unit_repository.rs`, add to the trait:

```rust
async fn find_by_operator(&self, user_id: Uuid) -> Result<Vec<TowUnit>, AppError>;
```

Add a mock test:

```rust
/// Scenario:
/// The mocked repository is asked for units belonging to an operator
/// Expectation:
/// It returns the stubbed list
#[tokio::test]
async fn when_find_by_operator_should_return_units() {
    let user_id = Uuid::new_v4();
    let mut mock = MockTowUnitRepository::new();
    mock.expect_find_by_operator()
        .return_once(|_| Ok(vec![make_unit("TOW001")]));

    let units = mock.find_by_operator(user_id).await.unwrap();
    assert_eq!(1, units.len());
}
```

- [ ] **Step 2: Run test to verify it fails**

Run: `cargo test --lib tow_unit_repository`
Expected: FAIL — `find_by_operator` not implemented on `PgTowUnitRepository`.

- [ ] **Step 3: Update TowUnit model**

In `src/models/tow_unit_models.rs`, add `pub operator_user_id: Option<Uuid>` to both `TowUnit` and `NewTowUnit`. Update the clone test to include the new field.

- [ ] **Step 4: Update repository — SELECT_FIELDS, INSERT, find_by_operator**

In `src/repositories/tow_unit_repository.rs`:

- Update `SELECT_FIELDS` to include `operator_user_id`
- Update `create()` INSERT to include `$7` for `operator_user_id`
- Implement `find_by_operator`:

```rust
async fn find_by_operator(&self, user_id: Uuid) -> Result<Vec<TowUnit>, AppError> {
    let sql = format!("SELECT {SELECT_FIELDS} FROM tow_unit WHERE operator_user_id = $1");
    let args = match Args::new().push(user_id).build() {
        Ok(args) => args,
        Err(e) => return Err(e),
    };
    self.executor.fetch_all(&sql, args).await
}
```

- [ ] **Step 5: Update service and controller to pass operator_user_id**

In `src/services/tow_unit_service.rs`, update `build_new_unit` to accept and set `operator_user_id`.
In `src/controllers/tow_unit_controller.rs`, extract `guard.user_id` and pass it through to the service so the registering operator is linked to the unit.

- [ ] **Step 6: Update all test helpers that construct TowUnit to include operator_user_id**

Any `make_unit()` helper across `tow_unit_repository.rs`, `tow_unit_models.rs`, `matching_service.rs`, etc., must include `operator_user_id: None` (or `Some(Uuid::new_v4())` where relevant).

- [ ] **Step 7: Run tests**

Run: `cargo test --lib`
Expected: All tests pass.

- [ ] **Step 8: Commit**

```bash
git add src/models/tow_unit_models.rs src/repositories/tow_unit_repository.rs src/services/tow_unit_service.rs src/controllers/tow_unit_controller.rs src/dtos/tow_unit_dto.rs
git commit -m "feat(tow-unit): add operator_user_id to tow_unit, find_by_operator query"
```

---

### Task 3: Offer Repository

**Files:**
- Create: `src/repositories/offer_repository.rs`
- Modify: `src/repositories/mod.rs` — add `pub mod offer_repository;`

**Interfaces:**
- Consumes: `Offer`, `OfferCycle`, `NewOffer` (Task 1), `OfferOutcome` (Task 1)
- Produces:
  - `OfferRepository` trait with:
    - `create_offer(offer: &NewOffer) -> Result<Offer, AppError>`
    - `set_outcome(id: Uuid, outcome: OfferOutcome) -> Result<Option<Offer>, AppError>` — atomic UPDATE WHERE outcome='pending', returns None if 0 rows
    - `find_pending_by_dispatch(dispatch_id: Uuid) -> Result<Option<Offer>, AppError>`
    - `find_expired_pending() -> Result<Vec<Offer>, AppError>` — WHERE outcome='pending' AND expires_at < now()
    - `find_pending_by_operator(user_id: Uuid) -> Result<Vec<Offer>, AppError>` — JOIN tow_unit ON operator_user_id
    - `find_by_dispatch(dispatch_id: Uuid) -> Result<Vec<Offer>, AppError>` — all offers for a dispatch
    - `upsert_cycle(dispatch_id: Uuid, attempt: i32, candidates: &[Uuid]) -> Result<OfferCycle, AppError>`
    - `find_cycle(dispatch_id: Uuid) -> Result<Option<OfferCycle>, AppError>`
    - `advance_cycle_position(dispatch_id: Uuid) -> Result<OfferCycle, AppError>` — position += 1
    - `reset_cycle(dispatch_id: Uuid, attempt: i32, candidates: &[Uuid]) -> Result<OfferCycle, AppError>` — new attempt, position=0
  - `DynOfferRepository = Arc<dyn OfferRepository>`
  - `PgOfferRepository` implementation

- [ ] **Step 1: Write the failing test for create_offer**

Create `src/repositories/offer_repository.rs` with the trait and a mock test:

```rust
/// Scenario:
/// The mocked repository creates an offer
/// Expectation:
/// It returns the stored offer with pending outcome
#[tokio::test]
async fn when_create_offer_should_return_pending_offer() {
    let mut mock = MockOfferRepository::new();
    mock.expect_create_offer()
        .return_once(|new_offer| Ok(make_offer(new_offer.dispatch_id, new_offer.unit_id)));

    let offer = mock
        .create_offer(&make_new_offer())
        .await
        .unwrap();

    assert_eq!(OfferOutcome::Pending, offer.outcome);
}
```

- [ ] **Step 2: Run test to verify it fails**

Run: `cargo test --lib offer_repository`
Expected: FAIL — `PgOfferRepository` not implemented.

- [ ] **Step 3: Implement PgOfferRepository**

Full implementation of all trait methods using `QueryExecutor`/`Args` pattern matching the codebase. Key SQL patterns:

- `create_offer`: INSERT with RETURNING
- `set_outcome`: `UPDATE offer SET outcome = $2, responded_at = now() WHERE id = $1 AND outcome = 'pending' RETURNING ...` — use `fetch_optional`, return `Ok(None)` if no row affected
- `find_expired_pending`: `SELECT ... WHERE outcome = 'pending' AND expires_at < now()`
- `find_pending_by_operator`: `SELECT o.* FROM offer o JOIN tow_unit tu ON tu.id = o.unit_id WHERE tu.operator_user_id = $1 AND o.outcome = 'pending'`
- `upsert_cycle`: `INSERT INTO offer_cycle ... ON CONFLICT (dispatch_id) DO UPDATE SET ...`

- [ ] **Step 4: Add more mock tests for key methods**

```rust
/// Scenario:
/// set_outcome is called on a pending offer
/// Expectation:
/// Returns Some(offer) with the new outcome
#[tokio::test]
async fn when_set_outcome_on_pending_should_return_updated() {
    let mut mock = MockOfferRepository::new();
    mock.expect_set_outcome()
        .return_once(|_, _| Ok(Some(make_offer_with_outcome(OfferOutcome::Accepted))));

    let result = mock.set_outcome(Uuid::new_v4(), OfferOutcome::Accepted).await.unwrap();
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
    mock.expect_set_outcome()
        .return_once(|_, _| Ok(None));

    let result = mock.set_outcome(Uuid::new_v4(), OfferOutcome::Accepted).await.unwrap();
    assert!(result.is_none());
}
```

- [ ] **Step 5: Register module**

Add `pub mod offer_repository;` to `src/repositories/mod.rs`.

- [ ] **Step 6: Run tests**

Run: `cargo test --lib offer_repository`
Expected: All tests pass.

- [ ] **Step 7: Commit**

```bash
git add src/repositories/offer_repository.rs src/repositories/mod.rs
git commit -m "feat(offer): add OfferRepository trait + PgOfferRepository"
```

---

### Task 4: Offer Service — Core Business Logic

**Files:**
- Create: `src/services/offer_service.rs`
- Modify: `src/services/mod.rs` — add `pub mod offer_service;`

**Interfaces:**
- Consumes:
  - `DynOfferRepository` (Task 3): `create_offer`, `set_outcome`, `find_cycle`, `upsert_cycle`, `advance_cycle_position`, `reset_cycle`, `find_expired_pending`
  - `DynDispatchRepository` (existing): `set_status`, `find_by_id`
  - `DynMatchingService` (existing): `candidates(scope, dispatch_id) -> Vec<CandidateResponse>`
- Produces:
  - `OfferServiceTrait` with:
    - `start_cycle(dispatch_id: Uuid) -> Result<(), AppError>` — runs matching, saves cycle, creates first offer, dispatch → Offered
    - `respond(offer_id: Uuid, user_id: Uuid, action: OfferAction) -> Result<Offer, AppError>` — accept or reject
    - `expire_stale() -> Result<u64, AppError>` — finds and expires overdue offers, advances each
  - `OfferAction` enum: `Accept`, `Reject`
  - `DynOfferService = Arc<dyn OfferServiceTrait + Send + Sync>`
  - Internal `advance_to_next(dispatch_id: Uuid) -> Result<(), AppError>` — next candidate or retry or unserviceable

- [ ] **Step 1: Write the failing test for start_cycle**

Create `src/services/offer_service.rs` with the trait and test:

```rust
/// Scenario:
/// start_cycle is called for a dispatch with 2 matching candidates
/// Expectation:
/// An offer_cycle is created with attempt=1, an offer is created for the first candidate,
/// and the dispatch transitions to Offered
#[tokio::test]
async fn when_start_cycle_should_create_cycle_and_first_offer() {
    // Mock matching returns 2 candidates
    // Mock offer_repo.upsert_cycle is called with attempt=1, 2 candidate UUIDs
    // Mock offer_repo.create_offer is called for candidates[0]
    // Mock dispatch_repo.set_status is called with Offered
    // Assert all called once
}
```

- [ ] **Step 2: Run test to verify it fails**

Run: `cargo test --lib offer_service`
Expected: FAIL — `OfferService` not implemented.

- [ ] **Step 3: Implement OfferService struct and start_cycle**

```rust
pub struct OfferService {
    offer_repository: DynOfferRepository,
    dispatch_repository: DynDispatchRepository,
    matching_service: DynMatchingService,
}

impl OfferService {
    pub fn new(
        offer_repository: DynOfferRepository,
        dispatch_repository: DynDispatchRepository,
        matching_service: DynMatchingService,
    ) -> Self {
        Self { offer_repository, dispatch_repository, matching_service }
    }
}
```

`start_cycle` implementation:
1. Call `matching_service.candidates(&AccessScope::Unrestricted, dispatch_id)` to get ranked list
2. If empty, transition dispatch to `Unserviceable`, return
3. Extract `Vec<Uuid>` of unit_ids from candidates
4. `offer_repository.upsert_cycle(dispatch_id, 1, &candidate_ids)`
5. Create offer for `candidates[0]` with `expires_at = Utc::now() + Duration::seconds(45)`
6. `dispatch_repository.set_status(dispatch_id, DispatchStatus::Offered)`

- [ ] **Step 4: Run test**

Run: `cargo test --lib offer_service::tests::when_start_cycle`
Expected: PASS

- [ ] **Step 5: Write test for respond — accept path**

```rust
/// Scenario:
/// Operator accepts a pending offer
/// Expectation:
/// Offer outcome is set to Accepted, dispatch transitions to Assigned
#[tokio::test]
async fn when_respond_accept_should_assign_dispatch() {
    // Mock offer_repo.set_outcome returns Some(offer with Accepted)
    // Mock dispatch_repo.set_status called with Assigned
    // Assert offer returned has Accepted outcome
}
```

- [ ] **Step 6: Implement respond**

`respond` implementation:
1. Validate: the offer's unit belongs to this operator (via `find_by_operator` or a direct check)
2. Call `offer_repo.set_outcome(offer_id, outcome)` — if returns `None`, return `AppError::Conflict("offer already processed")`
3. If Accept: `dispatch_repo.set_status(dispatch_id, Assigned)`
4. If Reject: call `advance_to_next(dispatch_id)`

- [ ] **Step 7: Run test**

Run: `cargo test --lib offer_service::tests::when_respond_accept`
Expected: PASS

- [ ] **Step 8: Write test for respond — reject advances to next**

```rust
/// Scenario:
/// Operator rejects offer, there is a next candidate
/// Expectation:
/// Offer rejected, cycle position advances, new offer created for next candidate
#[tokio::test]
async fn when_respond_reject_with_next_candidate_should_advance() {
    // Mock set_outcome returns Some(rejected)
    // Mock find_cycle returns cycle with position=0, 2 candidates
    // Mock advance_cycle_position called
    // Mock create_offer called for candidates[1]
}
```

- [ ] **Step 9: Implement advance_to_next**

`advance_to_next` implementation:
1. `offer_repo.find_cycle(dispatch_id)` — load current cycle
2. If `position + 1 < candidates.len()`: advance position, create offer for next candidate
3. Else if `attempt < 3`: `reset_cycle(dispatch_id, attempt + 1, new_candidates)` — re-run matching, position=0, offer first
4. Else: `dispatch_repo.set_status(dispatch_id, Unserviceable)`

- [ ] **Step 10: Run test**

Run: `cargo test --lib offer_service::tests::when_respond_reject`
Expected: PASS

- [ ] **Step 11: Write test for expire_stale**

```rust
/// Scenario:
/// Two offers are past their TTL
/// Expectation:
/// Both are expired and advance_to_next is called for each
#[tokio::test]
async fn when_expire_stale_should_expire_and_advance() {
    // Mock find_expired_pending returns 2 offers
    // Mock set_outcome called twice with Expired
    // Each returns Some (meaning we won the race)
    // advance_to_next logic is triggered for each
}
```

- [ ] **Step 12: Implement expire_stale**

```rust
async fn expire_stale(&self) -> Result<u64, AppError> {
    let expired = self.offer_repository.find_expired_pending().await?;
    let mut count = 0u64;
    for offer in expired {
        if let Some(_) = self.offer_repository.set_outcome(offer.id, OfferOutcome::Expired).await? {
            self.advance_to_next(offer.dispatch_id).await?;
            count += 1;
        }
    }
    Ok(count)
}
```

- [ ] **Step 13: Write test for exhaustion → unserviceable**

```rust
/// Scenario:
/// Last candidate of attempt 3 is rejected
/// Expectation:
/// Dispatch transitions to Unserviceable
#[tokio::test]
async fn when_all_attempts_exhausted_should_become_unserviceable() {
    // Mock find_cycle returns cycle with attempt=3, position=last
    // Mock dispatch_repo.set_status called with Unserviceable
}
```

- [ ] **Step 14: Run all offer_service tests**

Run: `cargo test --lib offer_service`
Expected: All tests pass.

- [ ] **Step 15: Register module**

Add `pub mod offer_service;` to `src/services/mod.rs`.

- [ ] **Step 16: Commit**

```bash
git add src/services/offer_service.rs src/services/mod.rs
git commit -m "feat(offer): add OfferService with start_cycle, respond, expire_stale"
```

---

### Task 5: Offer DTOs, Controller, Wiring, and Expiration Task

**Files:**
- Create: `src/dtos/offer_dto.rs`
- Modify: `src/dtos/mod.rs` — add `pub mod offer_dto;`
- Create: `src/controllers/offer_controller.rs`
- Modify: `src/controllers/mod.rs` — add `pub mod offer_controller;`
- Modify: `src/constant/constants.rs` — add offer route constants
- Modify: `src/core/wiring.rs` — add `build_offer_service`
- Modify: `src/main.rs` — merge offer router, spawn expiration task

**Interfaces:**
- Consumes:
  - `OfferServiceTrait` (Task 4): `respond`, `expire_stale`
  - `OfferRepository` (Task 3): `find_pending_by_operator`, `find_by_dispatch`
  - `RequireRole<OnlyTowOperator>`, `RequireRole<OnlyDispatcher>` (existing)
  - `DynOfferService` (Task 4)
- Produces:
  - `OfferRespondRequest { action: String }` — "accept" or "reject"
  - `OfferRespondResponse { offer_id: Uuid, outcome: String, dispatch_id: Uuid }`
  - `PendingOfferResponse { offer_id: Uuid, dispatch_id: Uuid, offered_at: String, expires_at: String, unit_plate: String, incident_lat: f64, incident_lon: f64, estimated_distance_km: f64 }`
  - `POST /api/v1/offers/:id/respond` — OnlyTowOperator
  - `GET /api/v1/offers/pending` — OnlyTowOperator
  - `GET /api/v1/dispatches/:id/offers` — OnlyDispatcher
  - Expiration task spawned in main.rs

- [ ] **Step 1: Create offer DTOs**

Create `src/dtos/offer_dto.rs`:

```rust
//! src/dtos/offer_dto.rs
//! Request/response DTOs for offer endpoints.

use serde::{Deserialize, Serialize};
use utoipa::ToSchema;
use uuid::Uuid;

#[derive(Debug, Deserialize, ToSchema)]
pub struct OfferRespondRequest {
    pub action: String,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct OfferRespondResponse {
    pub offer_id: Uuid,
    pub outcome: String,
    pub dispatch_id: Uuid,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct PendingOfferResponse {
    pub offer_id: Uuid,
    pub dispatch_id: Uuid,
    pub offered_at: String,
    pub expires_at: String,
    pub unit_plate: String,
    pub incident_lat: f64,
    pub incident_lon: f64,
}

#[derive(Debug, Serialize, ToSchema)]
pub struct OfferHistoryResponse {
    pub offer_id: Uuid,
    pub unit_id: Uuid,
    pub outcome: String,
    pub offered_at: String,
    pub responded_at: Option<String>,
}
```

- [ ] **Step 2: Add route constants**

In `src/constant/constants.rs`, add:

```rust
pub const PATH_OFFER_RESPOND: &str = "/offers/:id/respond";
pub const PATH_OFFERS_PENDING: &str = "/offers/pending";
pub const PATH_DISPATCH_OFFERS: &str = "/dispatches/:id/offers";
```

- [ ] **Step 3: Create offer controller**

Create `src/controllers/offer_controller.rs`:

```rust
//! src/controllers/offer_controller.rs
//! HTTP handlers for offer endpoints.

use axum::{Json, Router, extract::Path, extract::State, routing::{get, post}};
use uuid::Uuid;

use crate::{
    constant::constants::{PATH_OFFER_RESPOND, PATH_OFFERS_PENDING, PATH_DISPATCH_OFFERS},
    core::{errors::AppError, require_role::{OnlyTowOperator, OnlyDispatcher, RequireRole}},
    dtos::offer_dto::{OfferRespondRequest, OfferRespondResponse, PendingOfferResponse, OfferHistoryResponse},
    services::offer_service::DynOfferService,
};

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
    Ok(Json(offers))
}

async fn list_dispatch_offers(
    _guard: RequireRole<OnlyDispatcher>,
    State(service): State<DynOfferService>,
    Path(id): Path<Uuid>,
) -> Result<Json<Vec<OfferHistoryResponse>>, AppError> {
    let offers = service.history_for_dispatch(id).await?;
    Ok(Json(offers))
}
```

- [ ] **Step 4: Add build_offer_service to wiring.rs**

In `src/core/wiring.rs`:

```rust
pub fn build_offer_service(pool: PgPool) -> DynOfferService {
    let offer_repo = Arc::new(PgOfferRepository::new(pool.clone()));
    let dispatch_repo = Arc::new(PgDispatchRepository::new(pool.clone()));
    let matching = build_matching_service(pool);
    Arc::new(OfferService::new(offer_repo, dispatch_repo, matching))
}
```

- [ ] **Step 5: Wire into main.rs — merge router + spawn expiration task**

In `src/main.rs`:

```rust
// After existing service builds:
let offer = build_offer_service(pool.clone());

// Spawn expiration task before building the router:
let expiry_service = offer.clone();
tokio::spawn(async move {
    let mut interval = tokio::time::interval(std::time::Duration::from_secs(5));
    loop {
        interval.tick().await;
        if let Err(e) = expiry_service.expire_stale().await {
            tracing::error!("offer expiration error: {e:?}");
        }
    }
});

// Merge offer router into api:
let api = dispatch_controller::router()
    .with_state(dispatch)
    .merge(tow_unit_controller::router().with_state(tow_unit))
    .merge(matching_controller::router().with_state(matching))
    .merge(offer_controller::router().with_state(offer));
```

- [ ] **Step 6: Register modules**

Add `pub mod offer_dto;` to `src/dtos/mod.rs`.
Add `pub mod offer_controller;` to `src/controllers/mod.rs`.

- [ ] **Step 7: Run tests**

Run: `cargo test --lib`
Expected: All tests pass.

- [ ] **Step 8: Commit**

```bash
git add src/dtos/offer_dto.rs src/dtos/mod.rs src/controllers/offer_controller.rs src/controllers/mod.rs src/constant/constants.rs src/core/wiring.rs src/main.rs
git commit -m "feat(offer): add offer endpoints, wiring, and expiration task"
```

---

### Task 6: Dispatch-to-Offer Integration

**Files:**
- Modify: `src/services/dispatch_service.rs` — call `OfferService::start_cycle` after creating a dispatch
- Modify: `src/core/wiring.rs` — inject `DynOfferService` into `DispatchService`

**Interfaces:**
- Consumes:
  - `DynOfferService::start_cycle(dispatch_id)` (Task 4)
  - `DispatchService` (existing)
- Produces:
  - Updated `DispatchService::create_dispatch` that auto-starts the offer cycle after creating the dispatch

- [ ] **Step 1: Write the failing test**

In `src/services/dispatch_service.rs`, add a test:

```rust
/// Scenario:
/// A dispatch is created successfully
/// Expectation:
/// start_cycle is called with the new dispatch's id
#[tokio::test]
async fn when_create_dispatch_should_start_offer_cycle() {
    // Setup: mock dispatch_repo.create returns a dispatch
    // Setup: mock vehicle_repo.upsert returns a vehicle
    // Setup: mock offer_service.start_cycle is called once with dispatch.id
    // Act: service.create_dispatch(...)
    // Assert: start_cycle was called
}
```

- [ ] **Step 2: Run test to verify it fails**

Run: `cargo test --lib dispatch_service::tests::when_create_dispatch_should_start_offer_cycle`
Expected: FAIL — `DispatchService` doesn't have `offer_service` field.

- [ ] **Step 3: Add DynOfferService to DispatchService**

Update `DispatchService`:

```rust
pub struct DispatchService {
    dispatch_repository: DynDispatchRepository,
    vehicle_repository: DynVehicleRepository,
    offer_service: Option<DynOfferService>,
}

impl DispatchService {
    pub fn new(
        dispatch_repository: DynDispatchRepository,
        vehicle_repository: DynVehicleRepository,
    ) -> Self {
        Self { dispatch_repository, vehicle_repository, offer_service: None }
    }

    pub fn with_offer_service(mut self, offer_service: DynOfferService) -> Self {
        self.offer_service = Some(offer_service);
        self
    }
}
```

At the end of `create_dispatch`, after the dispatch is created:

```rust
if let Some(ref offer_service) = self.offer_service {
    if let Err(e) = offer_service.start_cycle(dispatch.id).await {
        warn!("create_dispatch - offer cycle failed to start: {e:?}");
        // Don't fail the dispatch creation — the cycle can be retried
    }
}
```

- [ ] **Step 4: Update wiring to inject offer_service**

In `src/core/wiring.rs`, update `build_dispatch_service`:

```rust
pub fn build_dispatch_service(pool: PgPool) -> DynDispatchService {
    let dispatch_repo = Arc::new(PgDispatchRepository::new(pool.clone()));
    let vehicle_repo = Arc::new(PgVehicleRepository::new(pool.clone()));
    let offer_service = build_offer_service(pool);
    Arc::new(
        DispatchService::new(dispatch_repo, vehicle_repo)
            .with_offer_service(offer_service)
    )
}
```

Note: This creates a circular-ish dependency (dispatch → offer → matching). Since `OfferService` takes `DynMatchingService` (not dispatch), there is no actual cycle. The `build_dispatch_service` function builds both. Adjust `build_offer_service` to accept `pool` only and not call `build_matching_service` (factor the matching build inline or accept it as param).

- [ ] **Step 5: Run all tests**

Run: `cargo test --lib`
Expected: All tests pass. Existing dispatch tests still work because `offer_service` is `None` in those tests.

- [ ] **Step 6: Commit**

```bash
git add src/services/dispatch_service.rs src/core/wiring.rs
git commit -m "feat(offer): auto-start offer cycle on dispatch creation"
```

---

### Task 7: Frontend — MyServices Page

**Files:**
- Modify: `web/src/api.ts` — add `fetchPendingOffers`, `respondToOffer` functions
- Modify: `web/src/pages/MyServices.tsx` — functional page with pending offers + countdown
- Modify: `web/src/i18n.tsx` — add MyServices translations
- Modify: `web/src/styles.css` — add offer card styles

**Interfaces:**
- Consumes:
  - `GET /api/v1/offers/pending` → `PendingOfferResponse[]`
  - `POST /api/v1/offers/:id/respond` → `OfferRespondResponse`
  - `useAuth()` for the current user
- Produces:
  - Functional MyServices page with:
    - Pending offer card with 45s countdown timer
    - Accept / Reject buttons
    - Polling every 3 seconds
    - Card disappears on reject or timeout

- [ ] **Step 1: Add API functions**

In `web/src/api.ts`:

```typescript
export interface PendingOffer {
  offer_id: string;
  dispatch_id: string;
  offered_at: string;
  expires_at: string;
  unit_plate: string;
  incident_lat: number;
  incident_lon: number;
}

export interface OfferRespondResult {
  offer_id: string;
  outcome: string;
  dispatch_id: string;
}

export async function fetchPendingOffers(): Promise<PendingOffer[]> {
  return req<PendingOffer[]>("/offers/pending", {
    method: "GET",
    headers: { ...authHeaders() },
  });
}

export async function respondToOffer(
  offerId: string,
  action: "accept" | "reject"
): Promise<OfferRespondResult> {
  return req<OfferRespondResult>(`/offers/${offerId}/respond`, {
    method: "POST",
    headers: { "content-type": "application/json", ...authHeaders() },
    body: JSON.stringify({ action }),
  });
}
```

- [ ] **Step 2: Build the MyServices page**

Replace `web/src/pages/MyServices.tsx` with a functional page:

```tsx
import { useState, useEffect, useCallback } from "react";
import Header from "../components/Header";
import { useLang } from "../i18n";
import { fetchPendingOffers, respondToOffer, type PendingOffer } from "../api";

export default function MyServices() {
  const { t } = useLang();
  const [offers, setOffers] = useState<PendingOffer[]>([]);
  const [busy, setBusy] = useState<string | null>(null);
  const [msg, setMsg] = useState<{ kind: "ok" | "error"; text: string } | null>(null);

  const load = useCallback(async () => {
    try {
      const data = await fetchPendingOffers();
      setOffers(data);
    } catch {
      // silent — polling will retry
    }
  }, []);

  // Poll every 3 seconds
  useEffect(() => {
    load();
    const id = setInterval(load, 3000);
    return () => clearInterval(id);
  }, [load]);

  async function handleRespond(offerId: string, action: "accept" | "reject") {
    setBusy(offerId);
    setMsg(null);
    try {
      const result = await respondToOffer(offerId, action);
      if (action === "accept") {
        setMsg({ kind: "ok", text: t("ms.accepted") });
      }
      setOffers((prev) => prev.filter((o) => o.offer_id !== offerId));
    } catch (e) {
      setMsg({ kind: "error", text: e instanceof Error ? e.message : String(e) });
    } finally {
      setBusy(null);
    }
  }

  return (
    <div className="page-myservices">
      <Header tag="SERVICES" />
      <main>
        <div className="wrap" style={{ paddingTop: "2rem" }}>
          <h1>{t("ms.title")}</h1>
          <p className="sub">{t("ms.subtitle")}</p>

          {msg && <p className={`msg ${msg.kind}`}>{msg.text}</p>}

          {offers.length === 0 && <p className="empty">{t("ms.noOffers")}</p>}

          <div className="offer-list">
            {offers.map((offer) => (
              <OfferCard
                key={offer.offer_id}
                offer={offer}
                busy={busy === offer.offer_id}
                onRespond={handleRespond}
                t={t}
              />
            ))}
          </div>
        </div>
      </main>
    </div>
  );
}

function OfferCard({
  offer,
  busy,
  onRespond,
  t,
}: {
  offer: PendingOffer;
  busy: boolean;
  onRespond: (id: string, action: "accept" | "reject") => void;
  t: (key: string) => string;
}) {
  const [remaining, setRemaining] = useState(() => calcRemaining(offer.expires_at));

  useEffect(() => {
    const id = setInterval(() => {
      const r = calcRemaining(offer.expires_at);
      setRemaining(r);
    }, 1000);
    return () => clearInterval(id);
  }, [offer.expires_at]);

  if (remaining <= 0) return null;

  return (
    <div className="offer-card">
      <div className="offer-header">
        <span className="offer-timer">{remaining}s</span>
        <span className="offer-plate">{offer.unit_plate}</span>
      </div>
      <div className="offer-body">
        <p>{t("ms.dispatch")}: {offer.dispatch_id.slice(0, 8)}...</p>
        <p>{t("ms.location")}: {offer.incident_lat.toFixed(4)}, {offer.incident_lon.toFixed(4)}</p>
      </div>
      <div className="offer-actions">
        <button
          className="btn btn-primary"
          disabled={busy}
          onClick={() => onRespond(offer.offer_id, "accept")}
        >
          {t("ms.accept")}
        </button>
        <button
          className="btn btn-ghost"
          disabled={busy}
          onClick={() => onRespond(offer.offer_id, "reject")}
        >
          {t("ms.reject")}
        </button>
      </div>
    </div>
  );
}

function calcRemaining(expiresAt: string): number {
  return Math.max(0, Math.floor((new Date(expiresAt).getTime() - Date.now()) / 1000));
}
```

- [ ] **Step 3: Add translations**

In `web/src/i18n.tsx`, add to the Spanish and English translation objects:

```
"ms.title": "Mis Servicios" / "My Services"
"ms.subtitle": "Ofertas pendientes y servicios asignados" / "Pending offers and assigned services"
"ms.noOffers": "No hay ofertas pendientes" / "No pending offers"
"ms.accepted": "Servicio aceptado" / "Service accepted"
"ms.accept": "Aceptar" / "Accept"
"ms.reject": "Rechazar" / "Reject"
"ms.dispatch": "Despacho" / "Dispatch"
"ms.location": "Ubicación" / "Location"
```

- [ ] **Step 4: Add offer card styles**

In `web/src/styles.css`, add styles for `.offer-list`, `.offer-card`, `.offer-header`, `.offer-timer`, `.offer-actions`.

The card should use the existing design system (colors, border-radius, shadows from `.card` patterns if they exist). The timer should be prominent (large font, amber color when < 15s, red when < 5s).

- [ ] **Step 5: Test manually**

Start the dev server: `cd web && npm run dev`
Verify: MyServices page renders, shows "No pending offers" when no offers exist, polling runs without errors in console.

- [ ] **Step 6: Commit**

```bash
git add web/src/api.ts web/src/pages/MyServices.tsx web/src/i18n.tsx web/src/styles.css
git commit -m "feat(web): functional MyServices page with pending offers + countdown"
```

---

### Task 8: Integration Tests

**Files:**
- Create: `tests/offer_it.rs`

**Interfaces:**
- Consumes: All offer endpoints, auth endpoints, dispatch endpoints
- Produces: Integration test coverage for the full offer cycle

- [ ] **Step 1: Write the full-cycle integration test**

Create `tests/offer_it.rs`:

```rust
/// Scenario:
/// A driver creates a dispatch, the system auto-creates an offer to the best candidate,
/// the operator accepts
/// Expectation:
/// The dispatch transitions from requested → offered → assigned
#[tokio::test]
async fn full_cycle_accept() {
    // 1. Register a tow_operator and create a tow_unit linked to them
    // 2. Register a driver, login, create a dispatch
    // 3. GET /offers/pending as the operator — should see 1 offer
    // 4. POST /offers/:id/respond { "accept" } as the operator
    // 5. GET /dispatches/:id — status should be "assigned"
}
```

- [ ] **Step 2: Write the rejection flow test**

```rust
/// Scenario:
/// Operator rejects the offer
/// Expectation:
/// The next candidate gets an offer (or if none, cycle retries)
#[tokio::test]
async fn rejection_advances_to_next_candidate() {
    // 1. Create 2 tow_units
    // 2. Create dispatch → auto-offer to first candidate
    // 3. Operator rejects
    // 4. GET /offers/pending as second operator — should see offer
}
```

- [ ] **Step 3: Write the unauthorized test**

```rust
/// Scenario:
/// A driver tries to respond to an offer
/// Expectation:
/// 403 Forbidden
#[tokio::test]
async fn driver_cannot_respond_to_offer() {
    // Login as driver, POST /offers/:id/respond → 403
}
```

- [ ] **Step 4: Run integration tests**

Run: `cargo test --test offer_it`
Expected: All tests pass (requires a running test database).

- [ ] **Step 5: Commit**

```bash
git add tests/offer_it.rs
git commit -m "test(offer): integration tests for offer cycle"
```
