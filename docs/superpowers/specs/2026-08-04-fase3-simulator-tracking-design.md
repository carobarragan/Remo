# Fase 3 — Fleet Simulator + Live Tracking (SSE)

**Date:** 2026-08-04
**Branch:** TBD (new branch from main)
**Status:** Approved
**Phase:** Fase 3 (ANALISIS.md SS10)

## Problem

The system can create dispatches, match candidates, and run offer cycles, but there is no way to demonstrate it working end-to-end. Without simulated fleet movement and live tracking, the project is invisible: a set of APIs nobody can watch in action.

## Solution

Two pieces that together make Remo demonstrable:

1. **Fleet simulator** — a separate binary (`src/bin/simulator.rs`) that creates ~50 virtual tow units moving along real AMBA streets via OSRM, accepting and rejecting offers with configurable probabilities.
2. **Live tracking via SSE** — the driver sees their assigned tow unit moving on a map in real time; the dispatcher sees all fleet positions on a console map.

## Decisions

| Decision | Choice | Rationale |
|---|---|---|
| OSRM setup | Self-hosted via Docker, AMBA extract | Real street movement, deterministic, free. See ANALISIS.md 5.6 |
| Simulator architecture | Separate binary, client of the API | Simulates real operator behavior; clean separation; testable independently |
| Position distribution | Tokio broadcast channel (in-memory) | 50 units at 1 update/2s = 25 msg/s. No need for Redis at this scale |
| SSE vs WebSocket | SSE | Unidirectional (server to client), simpler, sufficient for position updates |
| Map library | Leaflet (already in project) | Already installed, works well for this use case |
| OSRM algorithm | MLD | Supports traffic profile updates later; recommended by ANALISIS.md |

## 1. OSRM Infrastructure

### Docker container

Added to `docker-compose.yml`:

```yaml
osrm:
  image: osrm/osrm-backend:latest
  volumes:
    - ./data/osrm:/data
  ports:
    - "5000:5000"
  command: osrm-routed --algorithm mld /data/argentina-amba.osrm
```

### Graph preparation

A script `scripts/prepare-osrm.sh` that:

1. Downloads the Argentina extract from Geofabrik
2. Clips to the AMBA bounding box with `osmium`
3. Runs `osrm-extract` with the car profile
4. Runs `osrm-partition` + `osrm-customize` (MLD algorithm)
5. Outputs files to `data/osrm/`

Run once. Generated files (~500MB+) are gitignored.

### OsrmRouteEngine

A new implementation of the existing `RouteEngine` trait:

- `etas()` calls `GET http://osrm:5000/table/v1/driving/{coords}` (one call for N origins to 1 destination)
- `route()` is a **new method added to the `RouteEngine` trait** (not just `OsrmRouteEngine`). It calls `GET http://osrm:5000/route/v1/driving/{origin};{destination}?geometries=geojson` and returns a polyline (`Vec<Coord>`). The `HaversineRouteEngine` implements it by returning a straight line between origin and destination (two points).

The `HaversineRouteEngine` remains as fallback for tests and environments without OSRM.

**Config:** `OSRM_URL` env var (default `http://127.0.0.1:5000`).

## 2. Fleet Simulator

Binary: `src/bin/simulator.rs`. Run with `cargo run --bin simulator`.

### Configuration (env vars)

| Var | Default | Description |
|---|---|---|
| `REMO_API_URL` | `http://127.0.0.1:8080` | Server base URL |
| `REMO_OSRM_URL` | `http://127.0.0.1:5000` | OSRM base URL |
| `SIM_UNIT_COUNT` | `50` | Number of virtual tow units |
| `SIM_TICK_INTERVAL_MS` | `2000` | Position update interval |
| `SIM_ACCEPT_RATE` | `0.80` | Probability of accepting an offer |
| `SIM_REJECT_RATE` | `0.15` | Probability of rejecting (remainder = expire) |

### Startup

1. Registers one `tow_operator` user per simulated unit via `POST /auth/register`
2. Logs in each to get a JWT
3. Registers a tow unit per operator via `POST /tow-units` with:
   - Random position from a pool of ~20 real AMBA coordinates
   - Realistic type distribution: ~60% flatbed, ~25% hook, ~10% heavy, ~5% ev_certified
4. Spawns one Tokio task per unit

### Unit lifecycle (per Tokio task)

```
[Patrol] --> [Offer received?] --yes--> [Decide] --accept--> [Drive to incident]
   ^              |                        |                        |
   |              no                     reject/                    v
   |              |                      expire              [on_site -> towing -> delivered]
   |              v                        |                        |
   +----<-- [Continue patrol]    [Continue patrol] <----------------+
```

**Patrol mode:**
- Pick two random points from the AMBA coordinate pool
- Request route from OSRM (`/route/v1/driving/...?geometries=geojson`)
- Decode the polyline into a list of coordinates
- Interpolate position along the polyline based on elapsed time and assumed speed (~40 km/h)
- Every tick, send current position via `PUT /tow-units/{id}/position`
- When route ends, pick a new random pair

**Offer polling:**
- Every tick, check for pending offers via `GET /offers/pending` (new endpoint, returns the operator's current pending offer if any)
- On receiving an offer, roll against `SIM_ACCEPT_RATE` / `SIM_REJECT_RATE`:
  - Accept: `POST /offers/{id}/respond` with `action: "accept"`
  - Reject: `POST /offers/{id}/respond` with `action: "reject"`
  - Otherwise: do nothing (let it expire)

**Service mode (after accepting):**
- Request route from OSRM to the incident location
- Interpolate along route, updating position each tick
- On arrival (within ~50m of destination), transition through states with configurable delays:
  - `on_route` (already set by accept) -> wait at site ~30-60s -> `on_site`
  - `on_site` -> wait ~60-120s (simulating hookup) -> `towing`
  - `towing` -> pick random destination, drive there -> `delivered`
- After `delivered`, return to patrol mode

### AMBA coordinate pool (~20 points)

Real locations distributed across the metro area:

| Name | Lat | Lon |
|---|---|---|
| Obelisco | -34.6037 | -58.3816 |
| Retiro | -34.5925 | -58.3747 |
| Constitución | -34.6275 | -58.3814 |
| Avellaneda | -34.6622 | -58.3653 |
| Lanús | -34.6986 | -58.3925 |
| Lomas de Zamora | -34.7612 | -58.3997 |
| San Isidro | -34.4708 | -58.5278 |
| Tigre | -34.4260 | -58.5797 |
| San Martín | -34.5747 | -58.5378 |
| Morón | -34.6534 | -58.6198 |
| Ramos Mejía | -34.6393 | -58.5628 |
| Flores | -34.6345 | -58.4631 |
| Belgrano | -34.5625 | -58.4564 |
| Palermo | -34.5802 | -58.4248 |
| Caballito | -34.6186 | -58.4371 |
| Barracas | -34.6451 | -58.3855 |
| La Boca | -34.6353 | -58.3631 |
| Quilmes | -34.7203 | -58.2535 |
| Vicente López | -34.5263 | -58.4809 |
| Ezeiza | -34.8537 | -58.5228 |

## 3. Position Broadcast Channel

### Server-side channel

A `tokio::sync::broadcast::channel<PositionUpdate>` created at startup in the wiring layer and shared via Axum state.

```rust
#[derive(Debug, Clone, Serialize)]
pub struct PositionUpdate {
    pub unit_id: Uuid,
    pub lat: f64,
    pub lon: f64,
    pub timestamp: String,
}
```

Buffer size: 256 messages. At 25 msg/s, this gives ~10s of buffer for slow consumers before they start dropping (acceptable for live tracking).

### New endpoint: `PUT /api/v1/tow-units/{id}/position`

- Auth: `tow_operator` (the unit's owner)
- Body: `{ "lat": f64, "lon": f64 }`
- Action: updates lat/lon in the `tow_unit` table + publishes to the broadcast channel
- Response: `200 OK`

### New repository method

`TowUnitRepository::update_position(id: Uuid, lat: f64, lon: f64) -> Result<(), AppError>`

Updates `lat`, `lon`, and `dttm_updated` on the `tow_unit` row.

## 4. SSE Endpoints

### `GET /api/v1/dispatches/{id}/track`

- Auth: `driver` or `dispatcher` (verifies dispatch is visible to the caller)
- Precondition: dispatch must have `assigned_unit_id` set and status in `[assigned, on_route, on_site, towing]`
- Subscribes to the broadcast channel, filters events where `unit_id == dispatch.assigned_unit_id`
- Emits SSE events:
  ```
  data: {"unit_id":"...","lat":-34.6037,"lon":-58.3816,"timestamp":"..."}
  ```
- Heartbeat: `:keep-alive\n\n` every 15 seconds
- Closes when dispatch reaches a terminal state (`delivered`, `cancelled`, `unserviceable`)

### `GET /api/v1/fleet/positions`

- Auth: `dispatcher` only
- Subscribes to the broadcast channel, no filter (all positions)
- Same event format as above
- Heartbeat: same 15s interval
- No auto-close (dispatcher keeps watching)

### Dependencies

Add `axum` feature `sse` (if not already included) and `tokio-stream` for stream adapters.

## 5. Frontend

### Shared component: `<LiveMap>`

A reusable Leaflet map component that:
- Takes an SSE URL and an optional fixed marker (incident location)
- Creates an `EventSource` connection
- Maintains a `Map<unit_id, Marker>` of tow unit markers
- On each SSE event, updates (or creates) the marker at the new position
- Cleans up the EventSource on unmount

### Driver view (MyServices page)

When a dispatch has status `assigned` / `on_route` / `on_site` / `towing`:
- Shows `<LiveMap>` with:
  - SSE URL: `/api/v1/dispatches/{dispatch_id}/track`
  - Fixed marker at the incident location
  - Single moving marker for the assigned tow unit
- When dispatch reaches `delivered`, shows a completion message

### Dispatcher view (Console page)

Above the dispatches table:
- Shows `<LiveMap>` with:
  - SSE URL: `/api/v1/fleet/positions`
  - No fixed marker
  - One marker per active tow unit, colored by status:
    - Green: available
    - Amber: in_service
    - Gray: off_shift
  - Tooltip on click: plate + status

### CSS

Minimal additions:
- `.live-map` container with fixed height (~400px)
- Marker color classes (`.marker-available`, `.marker-in-service`, `.marker-off-shift`)

## Testing

### Unit tests
- `OsrmRouteEngine`: mock HTTP responses from OSRM, verify polyline decoding and ETA extraction
- `PositionUpdate` broadcast: verify publish/subscribe filtering
- SSE endpoints: verify auth, verify correct filtering by dispatch/unit

### Integration tests
- Simulator startup: verify units register and begin patrolling (can run with 2-3 units in test mode)
- Position update + SSE receive: send a position update, verify an SSE client receives it

### Manual QA
- Start OSRM + server + simulator
- Log in as driver, create a dispatch, watch the grúa arrive on the map
- Log in as dispatcher, see all 50 grúas moving on the console map
- Record the 90-second demo video

## Out of scope

| Item | Reason |
|---|---|
| Redis for positions | Broadcast channel sufficient at this scale |
| MapLibre migration | Leaflet already works |
| Polyline display on map | Nice-to-have, not needed for tracking |
| Multiple simultaneous dispatches per driver | Current model is one at a time |
| Simulator persistence (resume after restart) | Re-registers on startup, stateless is fine |
