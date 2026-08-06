//! src/bin/simulator.rs
//! Fleet simulator: ~50 virtual tow units patrolling AMBA streets via OSRM,
//! accepting/rejecting offers, and driving to incidents.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::too_many_arguments, clippy::clone_on_ref_ptr)]
#![allow(missing_docs)]

use std::time::Duration;
use rand::{Rng, SeedableRng};
use rand::rngs::StdRng;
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
    let roll: f64 = rng.r#gen();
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
    #[allow(dead_code)]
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
#[allow(dead_code)]
struct TransitionBody { to: String }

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

        let (start_pos, tow_type, capabilities) = {
            let mut rng = rand::thread_rng();
            let start_idx = rng.gen_range(0..AMBA_POINTS.len());
            let start_pos = AMBA_POINTS[start_idx];
            let (tow_type, capabilities) = random_tow_config(&mut rng);
            (start_pos, tow_type, capabilities)
        };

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
    let mut rng = StdRng::from_entropy();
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
                (vec![from, to], 5000.0_f64)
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
                let roll: f64 = rng.r#gen();
                if roll < accept_rate {
                    // Accept
                    let _ = respond_offer(&client, &api_url, &token, offer.offer_id, "accept").await;
                    // Drive to incident
                    if let (Some(inc_lat), Some(inc_lon)) = (offer.incident_lat, offer.incident_lon) {
                        do_service(&client, &api_url, &osrm_url, &token, unit_id, (inc_lat, inc_lon), tick_ms, &mut interval, &mut rng).await;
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
    rng: &mut StdRng,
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

    // Simulate on_site delay (15-30 ticks)
    let on_site_delay = rng.gen_range(15..30);
    for _ in 0..on_site_delay {
        interval.tick().await;
    }

    // Drive to random delivery point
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
