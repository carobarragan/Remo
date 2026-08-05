# Fase 3: Fleet Simulator + Live Tracking Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** A fleet simulator with ~50 tow units moving on real AMBA streets via OSRM, plus live SSE tracking on driver and dispatcher maps.

**Architecture:** Separate binary (`src/bin/simulator.rs`) acts as an API client — registers units, patrols, polls for offers, accepts/rejects, drives to incidents. The server adds a `tokio::broadcast` channel for position updates, exposed via two SSE endpoints. The frontend adds a `<LiveMap>` Leaflet component consuming SSE.

**Tech Stack:** Rust/Axum (SSE + broadcast channel), OSRM (Docker), reqwest (simulator HTTP client), Leaflet (frontend maps), EventSource (browser SSE).

## Global Constraints

- Rust edition 2024, Axum 0.7, tokio 1.x
- Follow existing patterns: explicit `match` over `?`, `#[instrument]` on repo methods, `AppError` for all errors
- All path constants in `src/constant/constants.rs`
- Traits in repositories/services use `#[cfg_attr(test, mockall::automock)]`
- Tests follow "Scenario/Expectation" doc comment convention
- Frontend: React + TS, existing `api.ts` pattern with `req<T>()` helper, existing Leaflet dependency
- OSRM files are gitignored (too large); a preparation script is provided

---

### Task 1: OSRM Infrastructure + OsrmRouteEngine

**Files:**
- Create: `docker-compose.yml`
- Create: `scripts/prepare-osrm.sh`
- Create: `data/osrm/.gitkeep` (the directory; actual OSRM files are gitignored)
- Modify: `.gitignore`
- Modify: `Cargo.toml` (add `reqwest`, `serde_json`)
- Modify: `src/core/config.rs` (add `osrm_url` field)
- Modify: `src/services/route_engine.rs` (add `route()` to trait, add `OsrmRouteEngine`)
- Modify: `src/core/wiring.rs` (wire `OsrmRouteEngine` when `OSRM_URL` is set)
- Test: `src/services/route_engine.rs` (unit tests in same file)

**Interfaces:**
- Consumes: existing `RouteEngine` trait, `Coord` model, `AppError`
- Produces:
  - `RouteEngine::route(&self, origin: Coord, destination: Coord) -> Result<Vec<Coord>, AppError>` (new trait method)
  - `OsrmRouteEngine::new(base_url: String) -> Self`
  - `Config::osrm_url: Option<String>`

- [ ] **Step 1: Add dependencies to Cargo.toml**

Add `reqwest` and `serde_json` to `[dependencies]`:

```toml
reqwest = { version = "0.12", features = ["json"] }
serde_json = "1"
```

- [ ] **Step 2: Add `osrm_url` to Config**

In `src/core/config.rs`, add the field to the `Config` struct:

```rust
/// OSRM base URL. When set, the server uses real road routing instead of haversine.
pub osrm_url: Option<String>,
```

And in `from_env()`, before the final `Ok(Self { ... })`:

```rust
let osrm_url = std::env::var("OSRM_URL").ok();
```

Include `osrm_url` in the returned struct.

- [ ] **Step 3: Add `route()` to the `RouteEngine` trait**

In `src/services/route_engine.rs`, add the method to the trait:

```rust
/// Returns a route (polyline) from origin to destination as a list of coordinates.
/// # Errors
/// [`AppError`] if the routing backend fails.
async fn route(&self, origin: Coord, destination: Coord) -> Result<Vec<Coord>, AppError>;
```

Implement it on `HaversineRouteEngine` as a straight line (two points):

```rust
async fn route(&self, origin: Coord, destination: Coord) -> Result<Vec<Coord>, AppError> {
    Ok(vec![origin, destination])
}
```

Update the `MockRouteEngine` by ensuring the `#[cfg_attr(test, mockall::automock)]` attribute picks up the new method.

- [ ] **Step 4: Write failing test for OsrmRouteEngine::etas**

In `src/services/route_engine.rs` tests module:

```rust
#[tokio::test]
async fn when_osrm_returns_valid_table_should_parse_etas() {
    let mut server = mockito::Server::new_async().await;
    let mock = server
        .mock("GET", mockito::Matcher::Regex(r"^/table/v1/driving/.*".to_string()))
        .with_status(200)
        .with_body(r#"{"durations":[[120.5],[240.1]],"code":"Ok"}"#)
        .create_async()
        .await;

    let engine = OsrmRouteEngine::new(server.url());
    let origin_near = Coord::new(-34.6100, -58.3816);
    let origin_far = Coord::new(-34.7000, -58.3816);
    let dest = Coord::new(-34.6037, -58.3816);

    let etas = engine.etas(&[origin_near, origin_far], dest).await.unwrap();

    assert_eq!(2, etas.len());
    assert!((120.5 - etas[0]).abs() < 0.01);
    assert!((240.1 - etas[1]).abs() < 0.01);
    mock.assert_async().await;
}
```

- [ ] **Step 5: Run test to verify it fails**

Run: `cargo test when_osrm_returns_valid_table -- --nocapture`
Expected: FAIL — `OsrmRouteEngine` does not exist yet.

- [ ] **Step 6: Implement OsrmRouteEngine**

In `src/services/route_engine.rs`, add `mockito` to `[dev-dependencies]` in `Cargo.toml`:

```toml
mockito = "1"
```

Then implement:

```rust
/// OSRM-backed route engine: real road ETAs and routes via a self-hosted OSRM instance.
pub struct OsrmRouteEngine {
    base_url: String,
    client: reqwest::Client,
}

impl OsrmRouteEngine {
    /// Creates a new engine pointing at the given OSRM base URL (e.g. `http://localhost:5000`).
    #[must_use]
    pub fn new(base_url: String) -> Self {
        Self {
            base_url: base_url.trim_end_matches('/').to_string(),
            client: reqwest::Client::new(),
        }
    }
}

#[async_trait]
impl RouteEngine for OsrmRouteEngine {
    async fn etas(&self, origins: &[Coord], destination: Coord) -> Result<Vec<f64>, AppError> {
        // Build coords string: each origin, then destination (last index)
        let coords: Vec<String> = origins
            .iter()
            .chain(std::iter::once(&destination))
            .map(|c| format!("{},{}", c.lon, c.lat))
            .collect();
        let coords_str = coords.join(";");
        let dest_idx = origins.len();
        let url = format!(
            "{}/table/v1/driving/{}?destinations={dest_idx}",
            self.base_url, coords_str
        );
        let resp: serde_json::Value = match self.client.get(&url).send().await {
            Ok(r) => match r.json().await {
                Ok(j) => j,
                Err(e) => return Err(AppError::Internal(format!("OSRM table parse error: {e}"))),
            },
            Err(e) => return Err(AppError::Internal(format!("OSRM table request error: {e}"))),
        };
        let durations = match resp["durations"].as_array() {
            Some(arr) => arr,
            None => return Err(AppError::Internal("OSRM table: missing durations".to_string())),
        };
        let mut etas = Vec::with_capacity(origins.len());
        for row in durations.iter().take(origins.len()) {
            let eta = match row.as_array().and_then(|r| r.first()).and_then(|v| v.as_f64()) {
                Some(val) => val,
                None => return Err(AppError::Internal("OSRM table: invalid duration value".to_string())),
            };
            etas.push(eta);
        }
        Ok(etas)
    }

    async fn route(&self, origin: Coord, destination: Coord) -> Result<Vec<Coord>, AppError> {
        let url = format!(
            "{}/route/v1/driving/{},{};{},{}?geometries=geojson&overview=full",
            self.base_url, origin.lon, origin.lat, destination.lon, destination.lat
        );
        let resp: serde_json::Value = match self.client.get(&url).send().await {
            Ok(r) => match r.json().await {
                Ok(j) => j,
                Err(e) => return Err(AppError::Internal(format!("OSRM route parse error: {e}"))),
            },
            Err(e) => return Err(AppError::Internal(format!("OSRM route request error: {e}"))),
        };
        let coords = match resp["routes"][0]["geometry"]["coordinates"].as_array() {
            Some(arr) => arr,
            None => return Err(AppError::Internal("OSRM route: missing coordinates".to_string())),
        };
        let polyline: Vec<Coord> = coords
            .iter()
            .filter_map(|pair| {
                let arr = pair.as_array()?;
                let lon = arr.first()?.as_f64()?;
                let lat = arr.get(1)?.as_f64()?;
                Some(Coord::new(lat, lon))
            })
            .collect();
        match polyline.is_empty() {
            true => Err(AppError::Internal("OSRM route: empty polyline".to_string())),
            false => Ok(polyline),
        }
    }
}
```

- [ ] **Step 7: Run test to verify it passes**

Run: `cargo test when_osrm_returns_valid_table -- --nocapture`
Expected: PASS

- [ ] **Step 8: Write test for OsrmRouteEngine::route**

```rust
#[tokio::test]
async fn when_osrm_returns_valid_route_should_parse_polyline() {
    let mut server = mockito::Server::new_async().await;
    let mock = server
        .mock("GET", mockito::Matcher::Regex(r"^/route/v1/driving/.*".to_string()))
        .with_status(200)
        .with_body(r#"{"routes":[{"geometry":{"coordinates":[[-58.38,−34.60],[-58.39,−34.61],[-58.40,−34.62]],"type":"LineString"}}],"code":"Ok"}"#)
        .create_async()
        .await;

    let engine = OsrmRouteEngine::new(server.url());
    let origin = Coord::new(-34.60, -58.38);
    let dest = Coord::new(-34.62, -58.40);

    let polyline = engine.route(origin, dest).await.unwrap();

    assert_eq!(3, polyline.len());
    assert!((polyline[0].lat - (-34.60)).abs() < 0.01);
    mock.assert_async().await;
}
```

- [ ] **Step 9: Run test to verify it passes**

Run: `cargo test when_osrm_returns_valid_route -- --nocapture`
Expected: PASS

- [ ] **Step 10: Wire OsrmRouteEngine in wiring.rs**

Modify `build_matching_service` in `src/core/wiring.rs` to accept an optional OSRM URL:

```rust
pub fn build_matching_service_with_osrm(pool: PgPool, osrm_url: Option<String>) -> DynMatchingService {
    let dispatch_repo = Arc::new(PgDispatchRepository::new(pool.clone()));
    let vehicle_repo = Arc::new(PgVehicleRepository::new(pool.clone()));
    let tow_unit_repo = Arc::new(PgTowUnitRepository::new(pool));
    let route_engine: DynRouteEngine = match osrm_url {
        Some(url) => Arc::new(OsrmRouteEngine::new(url)),
        None => Arc::new(HaversineRouteEngine::default()),
    };
    Arc::new(MatchingService::new(dispatch_repo, vehicle_repo, tow_unit_repo, route_engine))
}
```

Update `build_matching_service` to call this with `None`, and update `main.rs` to pass `config.osrm_url` where the matching service is built. Also update `build_offer_service` to accept and forward the OSRM URL.

- [ ] **Step 11: Fix all tests that mock RouteEngine to include new `route()` method**

In `src/services/matching_service.rs` tests, add `mock_engine.expect_route().return_once(...)` stubs where needed so they compile. The matching service doesn't call `route()`, so these just need to exist.

- [ ] **Step 12: Create docker-compose.yml**

```yaml
services:
  osrm:
    image: osrm/osrm-backend:latest
    volumes:
      - ./data/osrm:/data
    ports:
      - "5000:5000"
    command: osrm-routed --algorithm mld /data/argentina-amba.osrm
```

- [ ] **Step 13: Create scripts/prepare-osrm.sh**

```bash
#!/usr/bin/env bash
set -euo pipefail

DATA_DIR="$(cd "$(dirname "$0")/../data/osrm" && pwd)"
AMBA_BBOX="-59.0,-35.0,-58.0,-34.3"
PROFILE="/opt/car.lua"

echo "==> Downloading Argentina extract from Geofabrik..."
wget -N -P "$DATA_DIR" https://download.geofabrik.de/south-america/argentina-latest.osm.pbf

echo "==> Clipping to AMBA bounding box..."
osmium extract -b "$AMBA_BBOX" "$DATA_DIR/argentina-latest.osm.pbf" -o "$DATA_DIR/amba.osm.pbf" --overwrite

echo "==> Running osrm-extract..."
docker run --rm -v "$DATA_DIR:/data" osrm/osrm-backend osrm-extract -p "$PROFILE" /data/amba.osm.pbf

echo "==> Running osrm-partition..."
docker run --rm -v "$DATA_DIR:/data" osrm/osrm-backend osrm-partition /data/amba.osrm

echo "==> Running osrm-customize..."
docker run --rm -v "$DATA_DIR:/data" osrm/osrm-backend osrm-customize /data/amba.osrm

echo "==> Done. Start OSRM with: docker compose up osrm"
```

- [ ] **Step 14: Update .gitignore**

Add:
```
data/osrm/*.osm.pbf
data/osrm/*.osrm*
```

- [ ] **Step 15: Run full test suite**

Run: `cargo test`
Expected: All existing + new tests pass.

- [ ] **Step 16: Commit**

```bash
git add -A
git commit -m "feat: add OSRM infrastructure + OsrmRouteEngine with route() method"
```

---

### Task 2: Position Broadcast Channel + Update Endpoint

**Files:**
- Create: `src/models/position_models.rs`
- Modify: `src/models/mod.rs` (add `position_models` module)
- Modify: `src/constant/constants.rs` (add `PATH_TOW_UNIT_POSITION`)
- Modify: `src/repositories/tow_unit_repository.rs` (add `update_position`)
- Modify: `src/services/tow_unit_service.rs` (add `update_position`)
- Modify: `src/controllers/tow_unit_controller.rs` (add PUT endpoint, inject broadcast sender)
- Modify: `src/main.rs` (create broadcast channel, pass to router)
- Test: unit tests in modified files

**Interfaces:**
- Consumes: `TowUnitRepository`, `TowUnitServiceTrait`, `DynTowUnitService`
- Produces:
  - `PositionUpdate { unit_id: Uuid, lat: f64, lon: f64, timestamp: String }` (Clone + Serialize)
  - `TowUnitRepository::update_position(id: Uuid, lat: f64, lon: f64) -> Result<(), AppError>`
  - `TowUnitServiceTrait::update_position(id: Uuid, lat: f64, lon: f64) -> Result<(), AppError>`
  - `PUT /api/v1/tow-units/:id/position` endpoint
  - `tokio::sync::broadcast::Sender<PositionUpdate>` shared via Axum state

- [ ] **Step 1: Create PositionUpdate model**

Create `src/models/position_models.rs`:

```rust
//! src/models/position_models.rs
//! Position update broadcast model for live tracking.

use serde::Serialize;
use uuid::Uuid;

/// A position update published to the broadcast channel for SSE consumers.
#[derive(Debug, Clone, Serialize)]
pub struct PositionUpdate {
    /// The tow unit that moved.
    pub unit_id: Uuid,
    /// New latitude.
    pub lat: f64,
    /// New longitude.
    pub lon: f64,
    /// ISO-8601 timestamp of the update.
    pub timestamp: String,
}

// End of File
```

Add `pub mod position_models;` to `src/models/mod.rs`.

- [ ] **Step 2: Add path constant**

In `src/constant/constants.rs`:

```rust
/// Position update route for a tow unit (axum capture syntax).
pub const PATH_TOW_UNIT_POSITION: &str = "/tow-units/:id/position";
```

- [ ] **Step 3: Write failing test for update_position in repository**

In `src/repositories/tow_unit_repository.rs` tests:

```rust
#[tokio::test]
async fn when_update_position_should_change_lat_lon() {
    let pool = test_pool().await;
    let repo = PgTowUnitRepository::new(pool);
    // This test will verify the method signature compiles
    let result = repo.update_position(Uuid::new_v4(), -34.6, -58.4).await;
    // Non-existent ID returns Ok (UPDATE ... WHERE id = ... affects 0 rows, which is fine)
    assert!(result.is_ok());
}
```

- [ ] **Step 4: Implement update_position in repository**

Add to the `TowUnitRepository` trait:

```rust
/// Updates the position of a tow unit.
/// # Errors
/// [`AppError::Database`] on query failure.
async fn update_position(&self, id: Uuid, lat: f64, lon: f64) -> Result<(), AppError>;
```

Implement on `PgTowUnitRepository`:

```rust
#[instrument(skip(self))]
async fn update_position(&self, id: Uuid, lat: f64, lon: f64) -> Result<(), AppError> {
    let sql = "UPDATE tow_unit SET lat = $1, lon = $2, dttm_updated = now() WHERE id = $3";
    let args = match Args::new()
        .add(lat)
        .add(lon)
        .add(id)
        .build()
    {
        Ok(args) => args,
        Err(e) => return Err(e),
    };
    self.executor.execute(sql, args).await
}
```

- [ ] **Step 5: Add update_position to TowUnitServiceTrait**

In `src/services/tow_unit_service.rs`, add to the trait:

```rust
/// Updates the position of a tow unit.
/// # Errors
/// [`AppError::Database`] on failure.
async fn update_position(&self, id: Uuid, lat: f64, lon: f64) -> Result<(), AppError>;
```

Implement on `TowUnitService`:

```rust
async fn update_position(&self, id: Uuid, lat: f64, lon: f64) -> Result<(), AppError> {
    self.tow_unit_repository.update_position(id, lat, lon).await
}
```

- [ ] **Step 6: Add PUT endpoint to tow_unit_controller**

Add a request DTO in `src/dtos/tow_unit_dto.rs`:

```rust
/// Body for `PUT /tow-units/:id/position`.
#[derive(Debug, Deserialize, ToSchema)]
pub struct UpdatePositionRequest {
    /// New latitude.
    pub lat: f64,
    /// New longitude.
    pub lon: f64,
}
```

In `src/controllers/tow_unit_controller.rs`, the position endpoint needs both the `DynTowUnitService` and the broadcast `Sender`. Use a combined state struct:

```rust
/// Shared state for tow-unit routes that need the broadcast channel.
#[derive(Clone)]
pub struct TowUnitState {
    pub service: DynTowUnitService,
    pub position_tx: tokio::sync::broadcast::Sender<PositionUpdate>,
}
```

Update the router to use `TowUnitState` instead of `DynTowUnitService`:

```rust
pub fn router() -> Router<TowUnitState> {
    Router::new()
        .route(PATH_TOW_UNITS, post(register_tow_unit))
        .route(PATH_TOW_UNIT_POSITION, put(update_position))
}
```

Add the handler:

```rust
async fn update_position(
    _guard: RequireRole<OnlyTowOperator>,
    State(state): State<TowUnitState>,
    Path(id): Path<Uuid>,
    Json(body): Json<UpdatePositionRequest>,
) -> Result<StatusCode, AppError> {
    state.service.update_position(id, body.lat, body.lon).await?;
    let update = PositionUpdate {
        unit_id: id,
        lat: body.lat,
        lon: body.lon,
        timestamp: chrono::Utc::now().to_rfc3339(),
    };
    // Best-effort broadcast; if no subscribers, the send fails silently
    let _ = state.position_tx.send(update);
    Ok(StatusCode::OK)
}
```

Update `register_tow_unit` to extract `State(state): State<TowUnitState>` and use `state.service`.

- [ ] **Step 7: Update main.rs to create broadcast channel and pass TowUnitState**

In `src/main.rs`:

```rust
use tokio::sync::broadcast;
use remo::models::position_models::PositionUpdate;
use remo::controllers::tow_unit_controller::TowUnitState;

// After building services:
let (position_tx, _) = broadcast::channel::<PositionUpdate>(256);

let tow_unit_state = TowUnitState {
    service: tow_unit,
    position_tx: position_tx.clone(),
};
```

Update the router merge to use `tow_unit_state`:

```rust
.merge(tow_unit_controller::router().with_state(tow_unit_state))
```

Keep `position_tx` for the SSE endpoints in Task 3.

- [ ] **Step 8: Fix tests that use TowUnitRepository mock to include update_position**

Add `mock.expect_update_position()` stubs in any test file that mocks `TowUnitRepository`. Also add `update_position` to any manual trait implementations in integration tests (e.g. `matching_it.rs` if it has a `TowUnitRepository` stub).

- [ ] **Step 9: Run full test suite**

Run: `cargo test`
Expected: All tests pass.

- [ ] **Step 10: Commit**

```bash
git add -A
git commit -m "feat: add position broadcast channel + PUT /tow-units/:id/position endpoint"
```

---

### Task 3: SSE Endpoints (dispatch tracking + fleet positions)

**Files:**
- Create: `src/controllers/tracking_controller.rs`
- Modify: `src/controllers/mod.rs` (add `tracking_controller`)
- Modify: `src/constant/constants.rs` (add tracking path constants)
- Modify: `src/main.rs` (mount tracking routes)
- Test: unit tests in `tracking_controller.rs`

**Interfaces:**
- Consumes: `broadcast::Sender<PositionUpdate>`, `DynDispatchService` (to look up dispatch), `RequireRole`
- Produces:
  - `GET /api/v1/dispatches/:id/track` — SSE stream filtered to assigned unit
  - `GET /api/v1/fleet/positions` — SSE stream of all positions

- [ ] **Step 1: Add dependencies**

In `Cargo.toml`, add:

```toml
tokio-stream = "0.1"
```

Ensure `axum` has the `sse` feature. Check current features — if not present, add:

```toml
axum = { version = "0.7", features = ["macros"] }
```

The `sse` module is included by default in axum 0.7, so no extra feature flag needed.

- [ ] **Step 2: Add path constants**

In `src/constant/constants.rs`:

```rust
/// SSE tracking route for a dispatch (axum capture syntax).
pub const PATH_DISPATCH_TRACK: &str = "/dispatches/:id/track";

/// SSE fleet positions route.
pub const PATH_FLEET_POSITIONS: &str = "/fleet/positions";
```

- [ ] **Step 3: Create tracking_controller.rs**

Create `src/controllers/tracking_controller.rs`:

```rust
//! src/controllers/tracking_controller.rs
//! SSE endpoints for live position tracking.

use std::convert::Infallible;
use std::time::Duration;

use axum::{
    Router,
    extract::{Path, State},
    response::sse::{Event, KeepAlive, Sse},
    routing::get,
};
use tokio::sync::broadcast;
use tokio_stream::StreamExt;
use tokio_stream::wrappers::BroadcastStream;
use uuid::Uuid;

use crate::{
    constant::constants::{PATH_DISPATCH_TRACK, PATH_FLEET_POSITIONS},
    core::{
        errors::AppError,
        require_role::{DriverOrDispatcher, OnlyDispatcher, RequireRole},
    },
    models::position_models::PositionUpdate,
    services::dispatch_service::DynDispatchService,
};

/// Shared state for tracking routes.
#[derive(Clone)]
pub struct TrackingState {
    /// Broadcast sender to subscribe for position updates.
    pub position_tx: broadcast::Sender<PositionUpdate>,
    /// Dispatch service to look up dispatch details.
    pub dispatch_service: DynDispatchService,
}

/// Mounts the tracking routes.
pub fn router() -> Router<TrackingState> {
    Router::new()
        .route(PATH_DISPATCH_TRACK, get(track_dispatch))
        .route(PATH_FLEET_POSITIONS, get(fleet_positions))
}

/// SSE stream for a single dispatch: emits only positions of the assigned tow unit.
async fn track_dispatch(
    _guard: RequireRole<DriverOrDispatcher>,
    State(state): State<TrackingState>,
    Path(dispatch_id): Path<Uuid>,
) -> Result<Sse<impl tokio_stream::Stream<Item = Result<Event, Infallible>>>, AppError> {
    // Look up the dispatch to find the assigned unit
    let scope = _guard.scope();
    let dispatch = state.dispatch_service.get_dispatch(&scope, dispatch_id).await?;
    let assigned_unit_id = match dispatch.assigned_unit_id {
        Some(id) => id,
        None => return Err(AppError::BadRequest("dispatch has no assigned unit".to_string())),
    };

    let rx = state.position_tx.subscribe();
    let stream = BroadcastStream::new(rx)
        .filter_map(move |result| match result {
            Ok(update) if update.unit_id == assigned_unit_id => {
                let data = serde_json::to_string(&update).unwrap_or_default();
                Some(Ok(Event::default().data(data)))
            }
            _ => None,
        });

    Ok(Sse::new(stream).keep_alive(KeepAlive::new().interval(Duration::from_secs(15))))
}

/// SSE stream for all fleet positions (dispatcher only).
async fn fleet_positions(
    _guard: RequireRole<OnlyDispatcher>,
    State(state): State<TrackingState>,
) -> Sse<impl tokio_stream::Stream<Item = Result<Event, Infallible>>> {
    let rx = state.position_tx.subscribe();
    let stream = BroadcastStream::new(rx)
        .filter_map(|result| match result {
            Ok(update) => {
                let data = serde_json::to_string(&update).unwrap_or_default();
                Some(Ok(Event::default().data(data)))
            }
            _ => None,
        });

    Sse::new(stream).keep_alive(KeepAlive::new().interval(Duration::from_secs(15)))
}

// End of File
```

Add `pub mod tracking_controller;` to `src/controllers/mod.rs`.

- [ ] **Step 4: Note on `dispatch.assigned_unit_id`**

The `track_dispatch` handler needs access to the raw `assigned_unit_id` field. Check that `DispatchResponse` includes this field. If it does (it was added in the offer cycle work), use it. If the dispatch service returns `DispatchResponse` (which serializes the id), parse the UUID from it. If only the `Dispatch` model has it, add a method to the dispatch service that returns the raw `Dispatch` for internal use, or extract the field from `DispatchResponse`.

Based on the current code, `DispatchResponse` is built via `from_parts(dispatch, vehicle)`. The `assigned_unit_id` should be in the response. Verify and adjust the handler to match the actual field name.

- [ ] **Step 5: Mount tracking routes in main.rs**

In `src/main.rs`, after creating the broadcast channel:

```rust
use remo::controllers::tracking_controller::{self, TrackingState};

let tracking_state = TrackingState {
    position_tx: position_tx.clone(),
    dispatch_service: dispatch.clone(),
};
```

Add to the API router:

```rust
.merge(tracking_controller::router().with_state(tracking_state))
```

- [ ] **Step 6: Run full test suite**

Run: `cargo test`
Expected: All tests pass. (SSE endpoints are hard to unit-test directly; they'll be tested via integration in Task 5.)

- [ ] **Step 7: Commit**

```bash
git add -A
git commit -m "feat: add SSE endpoints for dispatch tracking and fleet positions"
```

---

### Task 4: Fleet Simulator Binary

**Files:**
- Create: `src/bin/simulator.rs`
- Modify: `Cargo.toml` (add `[[bin]]` section, add `rand` dependency)

**Interfaces:**
- Consumes: Server REST API (`POST /auth/register`, `POST /auth/login`, `POST /tow-units`, `PUT /tow-units/:id/position`, `GET /offers/pending`, `POST /offers/:id/respond`, `POST /dispatches/:id/transitions`), OSRM API (`GET /route/v1/driving/...`)
- Produces: a standalone binary (`cargo run --bin simulator`) that drives 50 virtual tow units

- [ ] **Step 1: Add rand dependency and bin target**

In `Cargo.toml`, add:

```toml
rand = "0.8"
```

Add the binary target:

```toml
[[bin]]
name = "remo"
path = "src/main.rs"

[[bin]]
name = "simulator"
path = "src/bin/simulator.rs"
```

- [ ] **Step 2: Create the simulator binary — config + AMBA points**

Create `src/bin/simulator.rs` with the configuration and coordinate pool:

```rust
//! src/bin/simulator.rs
//! Fleet simulator: ~50 virtual tow units patrolling AMBA streets via OSRM,
//! accepting/rejecting offers, and driving to incidents.

use std::time::Duration;
use rand::Rng;
use reqwest::Client;
use serde::{Deserialize, Serialize};
use tokio::time;
use uuid::Uuid;

/// Simulator configuration from env vars.
struct SimConfig {
    api_url: String,
    osrm_url: String,
    unit_count: usize,
    tick_ms: u64,
    accept_rate: f64,
    reject_rate: f64,
}

impl SimConfig {
    fn from_env() -> Self {
        Self {
            api_url: std::env::var("REMO_API_URL")
                .unwrap_or_else(|_| "http://127.0.0.1:8080".to_string()),
            osrm_url: std::env::var("REMO_OSRM_URL")
                .unwrap_or_else(|_| "http://127.0.0.1:5000".to_string()),
            unit_count: std::env::var("SIM_UNIT_COUNT")
                .ok().and_then(|v| v.parse().ok()).unwrap_or(50),
            tick_ms: std::env::var("SIM_TICK_INTERVAL_MS")
                .ok().and_then(|v| v.parse().ok()).unwrap_or(2000),
            accept_rate: std::env::var("SIM_ACCEPT_RATE")
                .ok().and_then(|v| v.parse().ok()).unwrap_or(0.80),
            reject_rate: std::env::var("SIM_REJECT_RATE")
                .ok().and_then(|v| v.parse().ok()).unwrap_or(0.15),
        }
    }
}

/// Real AMBA coordinates for spawn and patrol.
const AMBA_POINTS: &[(f64, f64)] = &[
    (-34.6037, -58.3816), // Obelisco
    (-34.5925, -58.3747), // Retiro
    (-34.6275, -58.3814), // Constitución
    (-34.6622, -58.3653), // Avellaneda
    (-34.6986, -58.3925), // Lanús
    (-34.7612, -58.3997), // Lomas de Zamora
    (-34.4708, -58.5278), // San Isidro
    (-34.4260, -58.5797), // Tigre
    (-34.5747, -58.5378), // San Martín
    (-34.6534, -58.6198), // Morón
    (-34.6393, -58.5628), // Ramos Mejía
    (-34.6345, -58.4631), // Flores
    (-34.5625, -58.4564), // Belgrano
    (-34.5802, -58.4248), // Palermo
    (-34.6186, -58.4371), // Caballito
    (-34.6451, -58.3855), // Barracas
    (-34.6353, -58.3631), // La Boca
    (-34.7203, -58.2535), // Quilmes
    (-34.5263, -58.4809), // Vicente López
    (-34.8537, -58.5228), // Ezeiza
];

/// Tow types with realistic distribution.
fn random_tow_config(rng: &mut impl Rng) -> (&'static str, Vec<&'static str>) {
    let roll: f64 = rng.gen();
    match roll {
        r if r < 0.60 => ("flatbed", vec![]),
        r if r < 0.85 => ("hook", vec![]),
        r if r < 0.95 => ("heavy_duty", vec![]),
        _ => ("flatbed", vec!["ev_certified"]),
    }
}

// API response types
#[derive(Deserialize)]
struct TokenResponse { token: String }

#[derive(Deserialize)]
struct UnitResponse { id: Uuid }

#[derive(Deserialize)]
struct PendingOffer {
    offer_id: Uuid,
    dispatch_id: Uuid,
    incident_lat: Option<f64>,
    incident_lon: Option<f64>,
}

#[derive(Serialize)]
struct RegisterBody { email: String, password: String, role: String }

#[derive(Serialize)]
struct LoginBody { email: String, password: String }

#[derive(Serialize)]
struct CreateUnitBody {
    plate: String,
    tow_type: String,
    capabilities: Vec<String>,
    lat: f64,
    lon: f64,
}

#[derive(Serialize)]
struct PositionBody { lat: f64, lon: f64 }

#[derive(Serialize)]
struct RespondBody { action: String }

#[derive(Serialize)]
struct TransitionBody { to: String }
```

- [ ] **Step 3: Add OSRM route fetching and polyline interpolation**

Continue in `simulator.rs`:

```rust
#[derive(Deserialize)]
struct OsrmRoute {
    routes: Vec<OsrmRouteEntry>,
}

#[derive(Deserialize)]
struct OsrmRouteEntry {
    geometry: OsrmGeometry,
    distance: f64, // meters
}

#[derive(Deserialize)]
struct OsrmGeometry {
    coordinates: Vec<Vec<f64>>,
}

/// Fetches a route from OSRM and returns the polyline as (lat, lon) pairs.
async fn fetch_route(client: &Client, osrm_url: &str, from: (f64, f64), to: (f64, f64)) -> Option<(Vec<(f64, f64)>, f64)> {
    let url = format!(
        "{}/route/v1/driving/{},{};{},{}?geometries=geojson&overview=full",
        osrm_url, from.1, from.0, to.1, to.0
    );
    let resp: OsrmRoute = client.get(&url).send().await.ok()?.json().await.ok()?;
    let entry = resp.routes.into_iter().next()?;
    let points: Vec<(f64, f64)> = entry.geometry.coordinates
        .iter()
        .map(|c| (c[1], c[0])) // GeoJSON is [lon, lat]
        .collect();
    Some((points, entry.distance))
}

/// Interpolates position along a polyline given progress [0.0, 1.0].
fn interpolate(polyline: &[(f64, f64)], progress: f64) -> (f64, f64) {
    if polyline.len() < 2 || progress <= 0.0 {
        return polyline[0];
    }
    if progress >= 1.0 {
        return *polyline.last().unwrap();
    }
    // Compute cumulative distances
    let mut dists: Vec<f64> = vec![0.0];
    let mut total = 0.0;
    for i in 1..polyline.len() {
        let dlat = polyline[i].0 - polyline[i - 1].0;
        let dlon = polyline[i].1 - polyline[i - 1].1;
        let d = (dlat * dlat + dlon * dlon).sqrt();
        total += d;
        dists.push(total);
    }
    let target = progress * total;
    for i in 1..dists.len() {
        if dists[i] >= target {
            let seg_progress = (target - dists[i - 1]) / (dists[i] - dists[i - 1]);
            let lat = polyline[i - 1].0 + (polyline[i].0 - polyline[i - 1].0) * seg_progress;
            let lon = polyline[i - 1].1 + (polyline[i].1 - polyline[i - 1].1) * seg_progress;
            return (lat, lon);
        }
    }
    *polyline.last().unwrap()
}
```

- [ ] **Step 4: Add unit registration and the main function**

Continue in `simulator.rs`:

```rust
/// Registers a simulated operator and tow unit, returns (unit_id, token).
async fn register_unit(
    client: &Client,
    config: &SimConfig,
    index: usize,
    start_pos: (f64, f64),
    tow_type: &str,
    capabilities: &[&str],
) -> Option<(Uuid, String)> {
    let email = format!("sim-operator-{}@remo.test", index);
    let password = "sim-password-1234".to_string();

    // Register (ignore conflict if already exists)
    let _ = client
        .post(format!("{}/api/v1/auth/register", config.api_url))
        .json(&RegisterBody { email: email.clone(), password: password.clone(), role: "tow_operator".to_string() })
        .send()
        .await;

    // Login
    let token_resp: TokenResponse = client
        .post(format!("{}/api/v1/auth/login", config.api_url))
        .json(&LoginBody { email, password })
        .send()
        .await.ok()?
        .json()
        .await.ok()?;

    let plate = format!("SIM{:03}", index);
    // Register unit
    let unit_resp: UnitResponse = client
        .post(format!("{}/api/v1/tow-units", config.api_url))
        .bearer_auth(&token_resp.token)
        .json(&CreateUnitBody {
            plate,
            tow_type: tow_type.to_string(),
            capabilities: capabilities.iter().map(|s| s.to_string()).collect(),
            lat: start_pos.0,
            lon: start_pos.1,
        })
        .send()
        .await.ok()?
        .json()
        .await.ok()?;

    Some((unit_resp.id, token_resp.token))
}

#[tokio::main]
async fn main() {
    let _ = dotenvy::dotenv();
    tracing_subscriber::fmt::init();

    let config = SimConfig::from_env();
    let client = Client::new();

    println!("==> Registering {} simulated tow units...", config.unit_count);

    let mut handles = Vec::new();
    for i in 0..config.unit_count {
        let client = client.clone();
        let api_url = config.api_url.clone();
        let osrm_url = config.osrm_url.clone();
        let tick_ms = config.tick_ms;
        let accept_rate = config.accept_rate;
        let reject_rate = config.reject_rate;

        let mut rng = rand::thread_rng();
        let start_idx = rng.gen_range(0..AMBA_POINTS.len());
        let start_pos = AMBA_POINTS[start_idx];
        let (tow_type, capabilities) = random_tow_config(&mut rng);

        let unit = register_unit(&client, &config, i, start_pos, tow_type, &capabilities).await;
        let (unit_id, token) = match unit {
            Some(u) => u,
            None => {
                eprintln!("Failed to register unit {i}, skipping");
                continue;
            }
        };
        println!("  Unit {i}: {unit_id} ({tow_type}) at {:?}", start_pos);

        let handle = tokio::spawn(async move {
            unit_loop(client, api_url, osrm_url, unit_id, token, tick_ms, accept_rate, reject_rate).await;
        });
        handles.push(handle);
    }

    println!("==> All units patrolling. Press Ctrl+C to stop.");
    // Wait forever (or until Ctrl+C)
    tokio::signal::ctrl_c().await.ok();
}
```

- [ ] **Step 5: Implement the unit loop (patrol + offer handling + service)**

Continue in `simulator.rs`:

```rust
async fn unit_loop(
    client: Client,
    api_url: String,
    osrm_url: String,
    unit_id: Uuid,
    token: String,
    tick_ms: u64,
    accept_rate: f64,
    reject_rate: f64,
) {
    let mut rng = rand::thread_rng();
    let mut interval = time::interval(Duration::from_millis(tick_ms));

    loop {
        // === PATROL MODE ===
        let from_idx = rng.gen_range(0..AMBA_POINTS.len());
        let mut to_idx = rng.gen_range(0..AMBA_POINTS.len());
        while to_idx == from_idx {
            to_idx = rng.gen_range(0..AMBA_POINTS.len());
        }
        let from = AMBA_POINTS[from_idx];
        let to = AMBA_POINTS[to_idx];

        let route = match fetch_route(&client, &osrm_url, from, to).await {
            Some(r) => r,
            None => {
                // Fallback: straight line
                (vec![from, to], 5000.0)
            }
        };
        let (polyline, distance_m) = route;
        // Assume ~40 km/h average speed
        let duration_secs = distance_m / (40.0 * 1000.0 / 3600.0);
        let total_ticks = (duration_secs * 1000.0 / tick_ms as f64).max(1.0) as u64;
        let mut tick_count: u64 = 0;

        loop {
            interval.tick().await;
            tick_count += 1;
            let progress = (tick_count as f64 / total_ticks as f64).min(1.0);
            let (lat, lon) = interpolate(&polyline, progress);

            // Update position
            let _ = client
                .put(format!("{}/api/v1/tow-units/{}/position", api_url, unit_id))
                .bearer_auth(&token)
                .json(&PositionBody { lat, lon })
                .send()
                .await;

            // Check for pending offers
            if let Some(offer) = check_pending_offer(&client, &api_url, &token).await {
                let roll: f64 = rng.gen();
                if roll < accept_rate {
                    // Accept
                    let _ = respond_offer(&client, &api_url, &token, offer.offer_id, "accept").await;
                    // Drive to incident
                    if let (Some(lat), Some(lon)) = (offer.incident_lat, offer.incident_lon) {
                        do_service(&client, &api_url, &osrm_url, &token, unit_id, (lat, lon), tick_ms, &mut interval).await;
                    }
                    break; // Back to patrol
                } else if roll < accept_rate + reject_rate {
                    // Reject
                    let _ = respond_offer(&client, &api_url, &token, offer.offer_id, "reject").await;
                }
                // Otherwise: let it expire
            }

            if progress >= 1.0 {
                break; // Pick new patrol route
            }
        }
    }
}

async fn check_pending_offer(client: &Client, api_url: &str, token: &str) -> Option<PendingOffer> {
    let offers: Vec<PendingOffer> = client
        .get(format!("{}/api/v1/offers/pending", api_url))
        .bearer_auth(token)
        .send()
        .await.ok()?
        .json()
        .await.ok()?;
    offers.into_iter().next()
}

async fn respond_offer(client: &Client, api_url: &str, token: &str, offer_id: Uuid, action: &str) -> Option<()> {
    client
        .post(format!("{}/api/v1/offers/{}/respond", api_url, offer_id))
        .bearer_auth(token)
        .json(&RespondBody { action: action.to_string() })
        .send()
        .await.ok()?;
    Some(())
}

async fn do_service(
    client: &Client,
    api_url: &str,
    osrm_url: &str,
    token: &str,
    unit_id: Uuid,
    incident: (f64, f64),
    tick_ms: u64,
    interval: &mut time::Interval,
) {
    // Get current position from last known (just use incident as approx start for route)
    // Drive to incident
    let current = AMBA_POINTS[0]; // Approximate — in a real impl, track last known position
    if let Some((polyline, distance_m)) = fetch_route(client, osrm_url, current, incident).await {
        let duration_secs = distance_m / (40.0 * 1000.0 / 3600.0);
        let total_ticks = (duration_secs * 1000.0 / tick_ms as f64).max(1.0) as u64;
        for tick in 0..=total_ticks {
            interval.tick().await;
            let progress = tick as f64 / total_ticks as f64;
            let (lat, lon) = interpolate(&polyline, progress);
            let _ = client
                .put(format!("{}/api/v1/tow-units/{}/position", api_url, unit_id))
                .bearer_auth(token)
                .json(&PositionBody { lat, lon })
                .send()
                .await;
        }
    }

    // Simulate on_site delay (30-60s)
    let on_site_delay = rand::thread_rng().gen_range(15..30);
    for _ in 0..on_site_delay {
        interval.tick().await;
    }

    // Drive to random delivery point
    let mut rng = rand::thread_rng();
    let dest_idx = rng.gen_range(0..AMBA_POINTS.len());
    let dest = AMBA_POINTS[dest_idx];
    if let Some((polyline, distance_m)) = fetch_route(client, osrm_url, incident, dest).await {
        let duration_secs = distance_m / (40.0 * 1000.0 / 3600.0);
        let total_ticks = (duration_secs * 1000.0 / tick_ms as f64).max(1.0) as u64;
        for tick in 0..=total_ticks {
            interval.tick().await;
            let progress = tick as f64 / total_ticks as f64;
            let (lat, lon) = interpolate(&polyline, progress);
            let _ = client
                .put(format!("{}/api/v1/tow-units/{}/position", api_url, unit_id))
                .bearer_auth(token)
                .json(&PositionBody { lat, lon })
                .send()
                .await;
        }
    }
}
```

- [ ] **Step 6: Verify it compiles**

Run: `cargo build --bin simulator`
Expected: Compiles without errors.

- [ ] **Step 7: Commit**

```bash
git add -A
git commit -m "feat: add fleet simulator binary with OSRM patrol and offer handling"
```

---

### Task 5: Frontend — LiveMap Component + Driver and Dispatcher Views

**Files:**
- Create: `web/src/components/LiveMap.tsx`
- Modify: `web/src/pages/MyServices.tsx` (add LiveMap for active dispatches)
- Modify: `web/src/pages/Console.tsx` (add LiveMap for fleet overview)
- Modify: `web/src/api.ts` (add SSE URL helper)
- Modify: `web/src/styles.css` (add LiveMap styles)

**Interfaces:**
- Consumes: SSE endpoints `GET /api/v1/dispatches/:id/track`, `GET /api/v1/fleet/positions`
- Produces: `<LiveMap>` component with real-time tow unit markers on Leaflet

- [ ] **Step 1: Add SSE URL helpers to api.ts**

In `web/src/api.ts`:

```typescript
/** SSE URL for tracking a dispatch's assigned tow unit. */
export function trackDispatchUrl(dispatchId: string): string {
  return `${BASE}/dispatches/${dispatchId}/track`;
}

/** SSE URL for all fleet positions (dispatcher). */
export function fleetPositionsUrl(): string {
  return `${BASE}/fleet/positions`;
}
```

- [ ] **Step 2: Create LiveMap component**

Create `web/src/components/LiveMap.tsx`:

```tsx
import { useEffect, useRef } from "react";
import L from "leaflet";
import "leaflet/dist/leaflet.css";
import { getToken } from "../api";

interface LiveMapProps {
  /** SSE endpoint URL for position updates */
  sseUrl: string;
  /** Optional fixed marker (e.g. incident location) */
  fixedMarker?: { lat: number; lon: number; label?: string };
  /** Map height in pixels */
  height?: number;
}

// Fix Leaflet default icon paths (bundler issue)
delete (L.Icon.Default.prototype as any)._getIconUrl;
L.Icon.Default.mergeOptions({
  iconRetinaUrl: "https://unpkg.com/leaflet@1.9.4/dist/images/marker-icon-2x.png",
  iconUrl: "https://unpkg.com/leaflet@1.9.4/dist/images/marker-icon.png",
  shadowUrl: "https://unpkg.com/leaflet@1.9.4/dist/images/marker-shadow.png",
});

const UNIT_ICON = L.divIcon({
  className: "live-map-unit-marker",
  html: '<div class="unit-dot"></div>',
  iconSize: [14, 14],
  iconAnchor: [7, 7],
});

const INCIDENT_ICON = L.divIcon({
  className: "live-map-incident-marker",
  html: '<div class="incident-dot"></div>',
  iconSize: [16, 16],
  iconAnchor: [8, 8],
});

export default function LiveMap({ sseUrl, fixedMarker, height = 400 }: LiveMapProps) {
  const containerRef = useRef<HTMLDivElement>(null);
  const mapRef = useRef<L.Map | null>(null);
  const markersRef = useRef<Map<string, L.Marker>>(new Map());

  useEffect(() => {
    if (!containerRef.current || mapRef.current) return;

    const map = L.map(containerRef.current).setView(
      fixedMarker ? [fixedMarker.lat, fixedMarker.lon] : [-34.6037, -58.3816],
      12
    );
    L.tileLayer("https://{s}.tile.openstreetmap.org/{z}/{x}/{y}.png", {
      attribution: "&copy; OpenStreetMap contributors",
    }).addTo(map);

    if (fixedMarker) {
      L.marker([fixedMarker.lat, fixedMarker.lon], { icon: INCIDENT_ICON })
        .addTo(map)
        .bindPopup(fixedMarker.label ?? "Incident");
    }

    mapRef.current = map;

    return () => {
      map.remove();
      mapRef.current = null;
    };
  }, [fixedMarker?.lat, fixedMarker?.lon]);

  useEffect(() => {
    const token = getToken();
    // EventSource doesn't support auth headers natively; use a polyfill pattern
    // For now, pass token as query param (server must accept it)
    const url = token ? `${sseUrl}?token=${encodeURIComponent(token)}` : sseUrl;
    const es = new EventSource(url);

    es.onmessage = (event) => {
      try {
        const data = JSON.parse(event.data) as {
          unit_id: string;
          lat: number;
          lon: number;
        };
        const map = mapRef.current;
        if (!map) return;

        const existing = markersRef.current.get(data.unit_id);
        if (existing) {
          existing.setLatLng([data.lat, data.lon]);
        } else {
          const marker = L.marker([data.lat, data.lon], { icon: UNIT_ICON })
            .addTo(map)
            .bindPopup(`Unit ${data.unit_id.slice(0, 8)}`);
          markersRef.current.set(data.unit_id, marker);
        }
      } catch {
        // Ignore malformed events
      }
    };

    return () => {
      es.close();
      // Clean up markers
      markersRef.current.forEach((m) => m.remove());
      markersRef.current.clear();
    };
  }, [sseUrl]);

  return <div ref={containerRef} className="live-map" style={{ height }} />;
}
```

**Note on auth:** `EventSource` doesn't support custom headers. The simplest approach is to pass the JWT as a query parameter. The server must be updated to accept `?token=` in addition to the `Authorization` header for SSE endpoints. Add this to the tracking controller: extract the token from query params if the header is missing. This is a common pattern for SSE auth.

- [ ] **Step 3: Add LiveMap styles**

In `web/src/styles.css`:

```css
/* LiveMap */
.live-map { border-radius: 8px; overflow: hidden; border: 1px solid var(--border, #333); }
.live-map-unit-marker .unit-dot {
  width: 14px; height: 14px; border-radius: 50%;
  background: var(--accent, #6c63ff); border: 2px solid #fff;
  box-shadow: 0 0 6px rgba(108, 99, 255, 0.5);
}
.live-map-incident-marker .incident-dot {
  width: 16px; height: 16px; border-radius: 50%;
  background: #e53e3e; border: 2px solid #fff;
  box-shadow: 0 0 6px rgba(229, 62, 62, 0.5);
}
```

- [ ] **Step 4: Add LiveMap to MyServices (driver view)**

In `web/src/pages/MyServices.tsx`, import `LiveMap` and `trackDispatchUrl`:

```tsx
import LiveMap from "../components/LiveMap";
import { trackDispatchUrl } from "../api";
```

When the dispatch status is `assigned`, `on_route`, `on_site`, or `towing`, render the map below the dispatch card:

```tsx
{["assigned", "on_route", "on_site", "towing"].includes(dispatch.status) && (
  <LiveMap
    sseUrl={trackDispatchUrl(dispatch.id)}
    fixedMarker={dispatch.incident_lat && dispatch.incident_lon ? {
      lat: dispatch.incident_lat,
      lon: dispatch.incident_lon,
      label: "Your location"
    } : undefined}
    height={350}
  />
)}
```

Adjust to match the actual field names in the dispatch response.

- [ ] **Step 5: Add LiveMap to Console (dispatcher view)**

In `web/src/pages/Console.tsx`, import `LiveMap` and `fleetPositionsUrl`:

```tsx
import LiveMap from "../components/LiveMap";
import { fleetPositionsUrl } from "../api";
```

Add the map above the dispatches table, inside the existing layout:

```tsx
<div className="panel">
  <div className="panel-h"><h2>Fleet Map</h2></div>
  <LiveMap sseUrl={fleetPositionsUrl()} height={400} />
</div>
```

- [ ] **Step 6: Verify frontend compiles**

Run: `cd web && npm run build`
Expected: Build succeeds.

- [ ] **Step 7: Commit**

```bash
git add -A
git commit -m "feat: add LiveMap component with SSE tracking for driver and dispatcher views"
```

---

### Task 6: SSE Auth via Query Parameter + Integration Smoke Test

**Files:**
- Modify: `src/controllers/tracking_controller.rs` (accept `?token=` query param)
- Modify: `src/core/auth_user.rs` (extract token from query if header missing)

**Interfaces:**
- Consumes: existing JWT verification, `AuthState`
- Produces: SSE endpoints accept `?token=<jwt>` as auth fallback

- [ ] **Step 1: Update auth extraction to support query param**

In `src/core/auth_user.rs`, find where the Bearer token is extracted from the `Authorization` header. Add a fallback to check for a `token` query parameter:

```rust
// After trying to extract from Authorization header:
// Fallback: check query parameter (needed for EventSource which can't set headers)
let token = match auth_header_token {
    Some(t) => t,
    None => {
        // Try query param ?token=...
        let uri = parts.uri.query().unwrap_or("");
        let token_param = uri.split('&')
            .find_map(|pair| {
                let mut kv = pair.splitn(2, '=');
                match (kv.next(), kv.next()) {
                    (Some("token"), Some(v)) => Some(v.to_string()),
                    _ => None,
                }
            });
        match token_param {
            Some(t) => t,
            None => return Err(/* existing unauthorized error */),
        }
    }
};
```

Review the existing `auth_user.rs` implementation to integrate this correctly with the existing extraction pattern.

- [ ] **Step 2: Manual integration test**

Start the full stack:
1. `docker compose up osrm` (after running `scripts/prepare-osrm.sh`)
2. `cargo run` (server)
3. `cargo run --bin simulator -- --unit-count 3` (3 units for testing)
4. `cd web && npm run dev` (frontend)

Test:
- Log in as driver, create a dispatch, verify SSE tracking shows the grúa moving on the map
- Log in as dispatcher, verify the fleet map shows all units moving
- Verify the simulator accepts/rejects offers and drives to incidents

- [ ] **Step 3: Run full test suite**

Run: `cargo test && cd web && npm run build`
Expected: All tests pass, frontend builds.

- [ ] **Step 4: Commit**

```bash
git add -A
git commit -m "feat: add SSE auth via query param for EventSource compatibility"
```
