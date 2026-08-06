//! src/bin/loadtest.rs
//! Load-test binary: registers operators, creates tow units, fires concurrent
//! dispatches, and reports latency percentiles (p50/p95/p99/max).

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::clone_on_ref_ptr)]

use std::sync::Arc;
use std::time::{Duration, Instant};

use reqwest::Client;
use serde::{Deserialize, Serialize};
use tokio::sync::Semaphore;

// ── Config ──────────────────────────────────────────────────────────────────

struct LoadTestConfig {
    api_url: String,
    units: usize,
    dispatches: usize,
    concurrency: usize,
}

impl LoadTestConfig {
    fn from_env() -> Self {
        Self {
            api_url: std::env::var("LOADTEST_API_URL")
                .unwrap_or_else(|_| "http://localhost:8080".to_string()),
            units: std::env::var("LOADTEST_UNITS")
                .ok()
                .and_then(|v| v.parse().ok())
                .unwrap_or(50),
            dispatches: std::env::var("LOADTEST_DISPATCHES")
                .ok()
                .and_then(|v| v.parse().ok())
                .unwrap_or(200),
            concurrency: std::env::var("LOADTEST_CONCURRENCY")
                .ok()
                .and_then(|v| v.parse().ok())
                .unwrap_or(20),
        }
    }
}

// ── API types ───────────────────────────────────────────────────────────────

#[derive(Serialize)]
struct RegisterRequest {
    email: String,
    password: String,
    role: String,
}

#[derive(Serialize)]
struct LoginRequest {
    email: String,
    password: String,
}

#[derive(Deserialize)]
struct TokenResponse {
    token: String,
}

#[derive(Serialize)]
struct CreateTowUnitRequest {
    plate: String,
    tow_type: String,
    capabilities: Vec<String>,
    lat: f64,
    lon: f64,
}

#[derive(Serialize)]
struct CreateDispatchRequest {
    plate: String,
    class: String,
    fuel: String,
    drivetrain: String,
    transmission: String,
    low_clearance: bool,
    incident_lat: f64,
    incident_lon: f64,
}

// ── Helpers ─────────────────────────────────────────────────────────────────

/// AMBA bounding box for random coordinates.
const AMBA_LAT_MIN: f64 = -34.75;
const AMBA_LAT_MAX: f64 = -34.45;
const AMBA_LON_MIN: f64 = -58.65;
const AMBA_LON_MAX: f64 = -58.25;

fn random_lat() -> f64 {
    use rand::Rng;
    let mut rng = rand::thread_rng();
    rng.gen_range(AMBA_LAT_MIN..AMBA_LAT_MAX)
}

fn random_lon() -> f64 {
    use rand::Rng;
    let mut rng = rand::thread_rng();
    rng.gen_range(AMBA_LON_MIN..AMBA_LON_MAX)
}

/// Sends a request, retrying up to 3 times on 429 (rate limit).
async fn send_with_retry(
    builder: reqwest::RequestBuilder,
) -> Result<reqwest::Response, reqwest::Error> {
    // clone the builder for retries — RequestBuilder is not Clone,
    // so we use try_clone() which works for bodies that are cloneable.
    let mut attempt = 0;
    loop {
        let req = builder
            .try_clone()
            .expect("request must be cloneable")
            .send()
            .await?;
        if req.status().as_u16() != 429 || attempt >= 3 {
            return Ok(req);
        }
        attempt += 1;
        tokio::time::sleep(std::time::Duration::from_secs(2)).await;
    }
}

/// Registers a user and returns their JWT token.
async fn register_and_login(
    client: &Client,
    api_url: &str,
    email: &str,
    password: &str,
    role: &str,
) -> Result<String, String> {
    let reg = send_with_retry(
        client
            .post(format!("{api_url}/api/v1/auth/register"))
            .json(&RegisterRequest {
                email: email.to_string(),
                password: password.to_string(),
                role: role.to_string(),
            }),
    )
    .await
    .map_err(|e| format!("register failed: {e}"))?;

    if !reg.status().is_success() && reg.status().as_u16() != 409 {
        let status = reg.status();
        let body = reg.text().await.unwrap_or_default();
        return Err(format!("register {email} failed: {status} {body}"));
    }

    let login_resp = send_with_retry(
        client
            .post(format!("{api_url}/api/v1/auth/login"))
            .json(&LoginRequest {
                email: email.to_string(),
                password: password.to_string(),
            }),
    )
    .await
    .map_err(|e| format!("login failed: {e}"))?;

    if !login_resp.status().is_success() {
        let status = login_resp.status();
        let body = login_resp.text().await.unwrap_or_default();
        return Err(format!("login {email} failed: {status} {body}"));
    }

    let token: TokenResponse = login_resp
        .json()
        .await
        .map_err(|e| format!("parse token: {e}"))?;

    Ok(token.token)
}

/// Generates a unique Argentine plate: LT + 3 digits + 2 alpha chars.
fn gen_plate(index: usize) -> String {
    let num = index % 1000;
    let a = (b'A' + ((index / 1000) % 26) as u8) as char;
    let b = (b'A' + ((index / 26000) % 26) as u8) as char;
    format!("LT{num:03}{a}{b}")
}

// ── Main ────────────────────────────────────────────────────────────────────

#[tokio::main]
async fn main() {
    let cfg = LoadTestConfig::from_env();
    let client = Client::builder()
        .timeout(Duration::from_secs(30))
        .build()
        .expect("failed to build HTTP client");

    println!("=== Remo Load Test ===");
    println!(
        "Target:      {}\nUnits:       {}\nDispatches:  {}\nConcurrency: {}\n",
        cfg.api_url, cfg.units, cfg.dispatches, cfg.concurrency
    );

    // ── Phase 1: Setup — register dispatcher ────────────────────────────────
    print!("Registering dispatcher... ");
    let dispatcher_token = match register_and_login(
        &client,
        &cfg.api_url,
        "lt-dispatcher@loadtest.local",
        "LoadTest1234",
        "dispatcher",
    )
    .await
    {
        Ok(t) => { println!("ok"); t }
        Err(e) => { eprintln!("FATAL: {e}"); std::process::exit(1); }
    };

    // ── Phase 2: Setup — register operators + create tow units ──────────────
    print!("Registering {} operators + tow units... ", cfg.units);
    for i in 0..cfg.units {
        let email = format!("lt-op-{i}@loadtest.local");
        let token = match register_and_login(&client, &cfg.api_url, &email, "LoadTest1234", "tow_operator").await {
            Ok(t) => t,
            Err(e) => { eprintln!("\nFATAL: operator {i}: {e}"); std::process::exit(1); }
        };

        let resp = client
            .post(format!("{}/api/v1/tow-units", cfg.api_url))
            .bearer_auth(&token)
            .json(&CreateTowUnitRequest {
                plate: gen_plate(i),
                tow_type: "flatbed".to_string(),
                capabilities: vec![],
                lat: random_lat(),
                lon: random_lon(),
            })
            .send()
            .await;

        match resp {
            Ok(r) if r.status().is_success() => {}
            Ok(r) => {
                let body = r.text().await.unwrap_or_default();
                eprintln!("\nWARN: tow unit {i}: {body}");
            }
            Err(e) => { eprintln!("\nFATAL: tow unit {i}: {e}"); std::process::exit(1); }
        }
    }
    println!("ok");

    // ── Phase 3: Load — fire dispatches ─────────────────────────────────────
    println!("Firing {} dispatches (concurrency={})...", cfg.dispatches, cfg.concurrency);
    let semaphore = Arc::new(Semaphore::new(cfg.concurrency));
    let client = Arc::new(client);
    let api_url = Arc::new(cfg.api_url.clone());
    let token = Arc::new(dispatcher_token);

    let mut handles = Vec::with_capacity(cfg.dispatches);

    let global_start = Instant::now();

    for i in 0..cfg.dispatches {
        let sem = semaphore.clone();
        let cli = client.clone();
        let url = api_url.clone();
        let tok = token.clone();

        handles.push(tokio::spawn(async move {
            let _permit = sem.acquire().await.expect("semaphore closed");
            let start = Instant::now();

            let result = cli
                .post(format!("{}/api/v1/dispatches", url))
                .bearer_auth(tok.as_str())
                .json(&CreateDispatchRequest {
                    plate: gen_plate(10_000 + i),
                    class: "car".to_string(),
                    fuel: "combustion".to_string(),
                    drivetrain: "fwd".to_string(),
                    transmission: "manual".to_string(),
                    low_clearance: false,
                    incident_lat: random_lat(),
                    incident_lon: random_lon(),
                })
                .send()
                .await;

            let elapsed = start.elapsed();
            let ok = match result {
                Ok(r) => r.status().is_success() || r.status().as_u16() == 201,
                Err(_) => false,
            };
            (elapsed, ok)
        }));
    }

    let mut latencies: Vec<Duration> = Vec::with_capacity(cfg.dispatches);
    let mut errors = 0u64;

    for handle in handles {
        match handle.await {
            Ok((dur, true)) => latencies.push(dur),
            Ok((dur, false)) => { latencies.push(dur); errors += 1; }
            Err(_) => errors += 1,
        }
    }

    let total_duration = global_start.elapsed();

    // ── Phase 4: Report ─────────────────────────────────────────────────────
    latencies.sort();

    let count = latencies.len();
    if count == 0 {
        eprintln!("No successful requests.");
        std::process::exit(1);
    }

    let p = |pct: f64| -> Duration {
        let idx = ((pct / 100.0) * count as f64).ceil() as usize;
        latencies[idx.min(count) - 1]
    };

    let sum: Duration = latencies.iter().sum();
    let mean = sum / count as u32;
    let throughput = cfg.dispatches as f64 / total_duration.as_secs_f64();

    println!("\n=== Remo Load Test Results ===");
    println!("Dispatches:   {}", cfg.dispatches);
    println!("Concurrency:  {}", cfg.concurrency);
    println!("Duration:     {:.1}s", total_duration.as_secs_f64());
    println!("Throughput:   {throughput:.1} req/s");
    println!();
    println!("Latency (ms):");
    println!("  min:    {:>6}", latencies[0].as_millis());
    println!("  mean:   {:>6}", mean.as_millis());
    println!("  p50:    {:>6}", p(50.0).as_millis());
    println!("  p95:    {:>6}", p(95.0).as_millis());
    println!("  p99:    {:>6}", p(99.0).as_millis());
    println!("  max:    {:>6}", latencies[count - 1].as_millis());
    println!();
    println!(
        "Errors: {} ({:.1}%)",
        errors,
        errors as f64 / cfg.dispatches as f64 * 100.0
    );
}

// End of File
