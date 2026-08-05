# Offer Cycle — Design Spec

**Date:** 2026-08-03
**Branch:** TBD (new branch from main)
**Status:** Approved
**Phase:** Fase 2 (ANALISIS.md §10)

## Problem

Dispatches currently stop at the matching step — the system ranks candidate tow units but never offers the job to an operator. There is no way for a tow operator to accept or reject a service, no timeout mechanism, and no reasignment when an operator declines.

## Solution

A complete offer cycle: when a dispatch is created, the system automatically offers the job to the best candidate. The operator has 45 seconds to accept or reject. On rejection or timeout, the system advances to the next candidate. After exhausting all candidates, it retries the matching up to 3 times. If all retries fail, the dispatch enters an `unserviceable` state for dispatcher intervention.

## Decisions

| Decision | Choice | Rationale |
|---|---|---|
| Timeout mechanism | Tokio periodic task (5s interval) | Simplest, no dependencies, 5s delay irrelevant vs 45s TTL |
| Exhausted candidates | Retry matching x3, then `unserviceable` | Balance between automation and not leaving driver waiting forever |
| Cycle trigger | Automatic on dispatch creation | What someone stranded expects; dispatcher can cancel |
| Operator response | REST endpoint + MyServices UI | Closes the full loop: driver requests → operator accepts |

## Data Model

### Table: `offer`

```sql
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
```

`outcome` values: `pending`, `accepted`, `rejected`, `expired`.

Constraint: a dispatch has at most one offer with `outcome = 'pending'` at any time.

### Table: `offer_cycle`

```sql
CREATE TABLE offer_cycle (
    dispatch_id UUID PRIMARY KEY REFERENCES dispatch(id),
    attempt     INT NOT NULL DEFAULT 1,
    candidates  UUID[] NOT NULL DEFAULT '{}',
    position    INT NOT NULL DEFAULT 0,
    started_at  TIMESTAMPTZ NOT NULL DEFAULT now()
);
```

Tracks the cycle state per dispatch: which attempt (max 3), the ordered candidate list, and the current position in the list.

### New dispatch states

Added to `DispatchStatus` enum:
- `offered` — an offer is pending to an operator
- `assigned` — an operator accepted the offer
- `unserviceable` — all 3 retry attempts exhausted, no operator available (terminal)

### Transitions

| From | To | Who | Condition |
|---|---|---|---|
| `requested` | `offered` | system | Candidate found, offer created |
| `offered` | `offered` | system | Reject/timeout, next candidate available |
| `offered` | `assigned` | `tow_operator` | Accepts the offer |
| `offered` | `requested` | system | Candidates exhausted, attempt < 3, retry |
| `offered` | `unserviceable` | system | Candidates exhausted, attempt = 3 |
| any non-terminal | `cancelled` | `driver`, `dispatcher` | Existing rule unchanged |

### Key invariant

A dispatch has at most one offer with `outcome = 'pending'` at any time. Enforced via the concurrency-safe UPDATE pattern (see Concurrency section).

## Flow

### Dispatch creation triggers the cycle

```
POST /dispatches
  → DispatchService::create()
      → saves dispatch as "requested"
      → calls OfferService::start_cycle(dispatch_id)
          → MatchingService::candidates() returns ranked list
          → saves offer_cycle { attempt: 1, candidates: [...], position: 0 }
          → creates Offer to first candidate (expires_at = now + 45s)
          → dispatch transitions to "offered"
```

### Operator responds

```
POST /api/v1/offers/:id/respond { "action": "accept" | "reject" }
  → OfferService::respond(offer_id, user_id, action)
      → validates: offer belongs to this operator's unit, is pending, not expired
      → ACCEPT:
          → UPDATE offer SET outcome='accepted' WHERE id=$1 AND outcome='pending'
          → if rows affected: dispatch → "assigned"
          → if no rows: offer already processed (expired by task), return 409
      → REJECT:
          → UPDATE offer SET outcome='rejected' WHERE id=$1 AND outcome='pending'
          → if rows affected: advance_to_next(dispatch_id)
          → if no rows: already processed, return 409
```

### Advance to next candidate

```
advance_to_next(dispatch_id):
  → offer_cycle.position += 1
  → position < candidates.len()?
      → YES: create Offer to next candidate, dispatch stays "offered"
      → NO: attempt < 3?
          → YES: attempt += 1, re-run matching, position = 0, offer first
          → NO: dispatch → "unserviceable"
```

### Periodic expiration task (every 5s)

```
tokio::spawn loop (5s interval):
  → SELECT * FROM offer WHERE outcome = 'pending' AND expires_at < now()
  → for each:
      → UPDATE offer SET outcome='expired' WHERE id=$1 AND outcome='pending'
      → if rows affected: advance_to_next(dispatch_id)
```

## Concurrency

The operator might respond at the exact moment the expiration task fires. Resolved with an atomic UPDATE:

```sql
UPDATE offer SET outcome = $1, responded_at = now()
WHERE id = $2 AND outcome = 'pending'
RETURNING id
```

If the UPDATE affects 0 rows, someone else already processed the offer — the caller ignores it. No locks, no race conditions. The `outcome = 'pending'` predicate acts as an optimistic lock.

## Endpoints

| Endpoint | Method | Policy | Description |
|---|---|---|---|
| `POST /api/v1/offers/:id/respond` | POST | `OnlyTowOperator` | Accept or reject a pending offer |
| `GET /api/v1/offers/pending` | GET | `OnlyTowOperator` | List pending offers for the logged-in operator |
| `GET /api/v1/dispatches/:id/offers` | GET | `OnlyDispatcher` | List offer history for a dispatch |

### Request/Response DTOs

**POST /offers/:id/respond:**
```json
// Request
{ "action": "accept" }  // or "reject"

// Response (200)
{ "offer_id": "uuid", "outcome": "accepted", "dispatch_id": "uuid" }

// Response (409) — already processed
{ "error": "offer already processed" }

// Response (403) — not your offer
{ "error": "forbidden" }
```

**GET /offers/pending:**
```json
// Response (200)
[
  {
    "offer_id": "uuid",
    "dispatch_id": "uuid",
    "offered_at": "2026-08-03T...",
    "expires_at": "2026-08-03T...",
    "vehicle": { "plate": "AB123CD", "class": "car", ... },
    "incident_lat": -34.6,
    "incident_lon": -58.4,
    "estimated_distance_km": 3.2
  }
]
```

## Frontend — MyServices

The placeholder page becomes functional:

- **Pending offer card:** countdown timer (45s), vehicle info, distance, Accept/Reject buttons
- **Assigned services list:** services where the operator is assigned (status: assigned, en_route, etc.)
- **Polling:** `GET /offers/pending` every 3 seconds to detect new offers (SSE comes in Fase 3)
- **On accept:** redirect to service detail or show confirmation
- **On reject:** card disappears, no action needed
- **On timeout:** card disappears automatically when countdown reaches 0

## Expiration Task Setup

In `main.rs`, after building the app:

```rust
let offer_service = build_offer_service(pool.clone());
tokio::spawn(async move {
    let mut interval = tokio::time::interval(Duration::from_secs(5));
    loop {
        interval.tick().await;
        if let Err(e) = offer_service.expire_stale().await {
            tracing::error!("offer expiration error: {e:?}");
        }
    }
});
```

The task runs independently of request handling. Errors are logged but don't crash the server.

## Architecture — New Files

| File | Responsibility |
|---|---|
| `src/models/offer_models.rs` | `Offer`, `OfferCycle`, `NewOffer` structs |
| `src/enums/offer_outcome_enum.rs` | `OfferOutcome { Pending, Accepted, Rejected, Expired }` |
| `src/repositories/offer_repository.rs` | CRUD for `offer` and `offer_cycle` tables |
| `src/services/offer_service.rs` | `start_cycle`, `respond`, `advance_to_next`, `expire_stale` |
| `src/dtos/offer_dto.rs` | `OfferRespondRequest`, `OfferResponse`, `PendingOfferResponse` |
| `src/controllers/offer_controller.rs` | HTTP handlers for the 3 endpoints |
| `web/src/pages/MyServices.tsx` | Functional page with pending offers + assigned services |

## State: `unserviceable`

Terminal state reached when 3 retry attempts are exhausted. The dispatcher sees these dispatches in the console and can cancel or create a new dispatch with adjusted parameters. Manual intervention logic is NOT in scope for this phase — just the state and its visibility.

## Testing

### Unit tests

- `OfferService::start_cycle` — creates cycle + first offer, dispatch → "offered"
- `OfferService::respond` accept — offer accepted, dispatch → "assigned"
- `OfferService::respond` reject — offer rejected, advances to next
- `OfferService::respond` on expired offer — returns Conflict
- `OfferService::expire_stale` — expires pending offers past TTL
- `advance_to_next` — exhausts candidates, retries, eventually → "unserviceable"
- Concurrency: respond + expire on same offer — only one succeeds

### Integration tests

- Full cycle: create dispatch → offer auto-created → operator accepts → dispatch "assigned"
- Rejection flow: create dispatch → operator rejects → next candidate gets offer
- Exhaustion flow: all candidates reject → 3 retries → "unserviceable"
- Unauthorized: driver tries to respond to offer → 403

## Non-goals

- SSE/WebSocket for real-time offer notifications (Fase 3)
- Dispatcher manual intervention on `unserviceable` dispatches
- Operator location tracking or proximity verification
- Offer prioritization based on operator history/rating
