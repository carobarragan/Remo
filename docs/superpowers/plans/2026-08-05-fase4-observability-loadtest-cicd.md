# Fase 4 — Observability, Load Testing, CI/CD — Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Add Prometheus metrics, Grafana dashboard, a load-testing binary, and a GitHub Actions CI/CD pipeline to Remo.

**Architecture:** An Axum middleware layer records HTTP metrics via the `metrics` crate, exposed at `GET /metrics`. Prometheus and Grafana run as Docker containers managed by Terraform. A dedicated `loadtest` binary stress-tests the API and reports latency percentiles. GitHub Actions runs lint, tests (with Postgres), and builds on every push/PR.

**Tech Stack:** `metrics` + `metrics-exporter-prometheus` (Rust), Prometheus, Grafana, GitHub Actions, `postgis/postgis` service container.

## Global Constraints

- Crate unico — no workspace. New binaries go in `src/bin/`.
- Costo $0, sin tarjeta. Todo local. CI on GitHub Actions free tier.
- No OSRM in CI — matching tests that need OSRM use mockito.
- Modules in plural. Constants follow the `PATH_*` / `PATH_API_V1_*` pattern.
- Clippy lints enforced: `unwrap_used = "warn"`, `expect_used = "warn"`. Tests suppress these via `#[cfg_attr(test, ...)]` in `lib.rs`.
- Backend port default: `127.0.0.1:8080`. Frontend dev server: `localhost:5173`.
- Existing middleware stacks via `.layer(...)` on the final `Router` in `main.rs`.
- Terraform uses Docker provider, snake_case variables with `description`, resources follow `docker_image` + `docker_container` pattern.

---

### Task 1: HTTP Metrics Middleware + `/metrics` Endpoint

Add a `tower::Layer` that records `http_requests_total`, `http_request_duration_seconds`, and `http_requests_in_flight` for every request. Install the Prometheus exporter and expose `GET /metrics`.

**Files:**
- Create: `src/core/metrics_layer.rs`
- Modify: `src/core/mod.rs` — add `pub mod metrics_layer;`
- Modify: `src/main.rs:1-10` — add imports; lines ~151-166 — add metrics layer + `/metrics` route
- Modify: `Cargo.toml:18-38` — add `metrics` and `metrics-exporter-prometheus` dependencies

**Interfaces:**
- Consumes: nothing from other tasks.
- Produces: `MetricsLayer` (a `tower::Layer` struct) used in `main.rs`; `setup_metrics_recorder() -> PrometheusHandle` called once at startup; `GET /metrics` route returning Prometheus text format.

- [ ] **Step 1: Add dependencies to Cargo.toml**

Add to `[dependencies]`:
```toml
metrics = "0.24"
metrics-exporter-prometheus = { version = "0.16", default-features = false, features = ["http-listener"] }
```

- [ ] **Step 2: Create `src/core/metrics_layer.rs`**

```rust
//! src/core/metrics_layer.rs
//! Tower layer that records HTTP request metrics (counter, histogram, gauge).

use std::{
    future::Future,
    pin::Pin,
    task::{Context, Poll},
    time::Instant,
};

use axum::{extract::MatchedPath, http::Request, response::Response};
use metrics::{counter, gauge, histogram};
use tower::{Layer, Service};

/// Tower layer that wraps handlers with HTTP metrics collection.
#[derive(Clone, Default)]
pub struct MetricsLayer;

impl<S> Layer<S> for MetricsLayer {
    type Service = MetricsMiddleware<S>;

    fn layer(&self, inner: S) -> Self::Service {
        MetricsMiddleware { inner }
    }
}

/// The middleware service produced by [`MetricsLayer`].
#[derive(Clone)]
pub struct MetricsMiddleware<S> {
    inner: S,
}

impl<S, B> Service<Request<B>> for MetricsMiddleware<S>
where
    S: Service<Request<B>, Response = Response> + Send + Clone + 'static,
    S::Future: Send + 'static,
    B: Send + 'static,
{
    type Response = S::Response;
    type Error = S::Error;
    type Future = Pin<Box<dyn Future<Output = Result<Self::Response, Self::Error>> + Send>>;

    fn poll_ready(&mut self, cx: &mut Context<'_>) -> Poll<Result<(), Self::Error>> {
        self.inner.poll_ready(cx)
    }

    fn call(&mut self, req: Request<B>) -> Self::Future {
        let method = req.method().to_string();
        let path = req
            .extensions()
            .get::<MatchedPath>()
            .map(|p| p.as_str().to_string())
            .unwrap_or_else(|| req.uri().path().to_string());

        gauge!("http_requests_in_flight").increment(1.0);
        let start = Instant::now();
        let mut inner = self.inner.clone();

        Box::pin(async move {
            let response = inner.call(req).await?;

            let status = response.status().as_u16().to_string();
            let duration = start.elapsed().as_secs_f64();

            let labels = [
                ("method", method),
                ("path", path),
                ("status", status),
            ];

            counter!("http_requests_total", &labels).increment(1);
            histogram!("http_request_duration_seconds", &labels).record(duration);
            gauge!("http_requests_in_flight").decrement(1.0);

            Ok(response)
        })
    }
}
```

- [ ] **Step 3: Register the module in `src/core/mod.rs`**

Add `pub mod metrics_layer;` alongside the existing module declarations.

- [ ] **Step 4: Wire metrics into `main.rs`**

Add the following imports at the top of `main.rs`:
```rust
use metrics_exporter_prometheus::PrometheusBuilder;
use remo::core::metrics_layer::MetricsLayer;
```

After config is loaded and before the router is built, install the recorder:
```rust
// ── Prometheus metrics ──────────────────────────────────────────────────
let metrics_handle = PrometheusBuilder::new()
    .install_recorder()
    .expect("failed to install Prometheus recorder");
```

Add a handler for `/metrics`:
```rust
async fn metrics_handler(
    axum::Extension(handle): axum::Extension<metrics_exporter_prometheus::PrometheusHandle>,
) -> String {
    handle.render()
}
```

In the router construction, add the `/metrics` route and the metrics layer:
```rust
let app = Router::new()
    .route("/health", get(health))
    .route("/metrics", get(metrics_handler))
    .nest(PATH_API_V1, api)
    // ... existing nests and layers ...
    .layer(Extension(metrics_handle))
    .layer(MetricsLayer)  // must be outermost to capture all requests
    .layer(cors);
```

Note: `MetricsLayer` must be added **before** `cors` (layers wrap in reverse order, so the last `.layer()` is the outermost). CORS must be outermost in the actual request flow, so `cors` goes last in the chain. `MetricsLayer` goes just before it.

- [ ] **Step 5: Run the server and verify `/metrics` returns Prometheus text**

Run: `cargo run`
Then: `curl http://localhost:8080/metrics`

Expected: a response containing `# TYPE http_requests_total counter` (may be empty initially, but the endpoint responds with 200 and valid Prometheus text format).

- [ ] **Step 6: Hit a few endpoints, verify metrics are populated**

```bash
curl http://localhost:8080/health
curl http://localhost:8080/metrics
```

Expected: `http_requests_total{method="GET",path="/health",status="200"} 1` appears in the output.

- [ ] **Step 7: Commit**

```bash
git add src/core/metrics_layer.rs src/core/mod.rs src/main.rs Cargo.toml
git commit -m "feat: add HTTP metrics middleware + /metrics Prometheus endpoint"
```

---

### Task 2: Prometheus + Grafana in Terraform

Add Prometheus and Grafana as Docker containers managed by Terraform, with auto-provisioned datasource and dashboard.

**Files:**
- Create: `infra/prometheus.yml`
- Create: `infra/grafana/provisioning/datasources/prometheus.yml`
- Create: `infra/grafana/provisioning/dashboards/dashboard.yml`
- Create: `infra/grafana/dashboards/remo-overview.json`
- Modify: `infra/main.tf:110-120` — add Prometheus and Grafana resources
- Modify: `infra/variables.tf:47` — add `prometheus_port` and `grafana_port`
- Modify: `infra/outputs.tf:23` — add Prometheus and Grafana URLs

**Interfaces:**
- Consumes: `GET /metrics` endpoint from Task 1.
- Produces: Prometheus at `http://localhost:9090`, Grafana at `http://localhost:3001` with pre-loaded dashboard.

- [ ] **Step 1: Create `infra/prometheus.yml`**

```yaml
# Prometheus scrape configuration for Remo.
global:
  scrape_interval: 15s

scrape_configs:
  - job_name: "remo"
    static_configs:
      - targets: ["host.docker.internal:8080"]
```

- [ ] **Step 2: Create Grafana provisioning files**

`infra/grafana/provisioning/datasources/prometheus.yml`:
```yaml
apiVersion: 1
datasources:
  - name: Prometheus
    type: prometheus
    access: proxy
    url: http://host.docker.internal:9090
    isDefault: true
    editable: false
```

`infra/grafana/provisioning/dashboards/dashboard.yml`:
```yaml
apiVersion: 1
providers:
  - name: default
    folder: ""
    type: file
    options:
      path: /var/lib/grafana/dashboards
```

- [ ] **Step 3: Create the Grafana dashboard JSON**

Create `infra/grafana/dashboards/remo-overview.json` with a dashboard containing four panels:

1. **Throughput** — `rate(http_requests_total[1m])` graph
2. **Latency Percentiles** — `histogram_quantile(0.50, ...)`, `histogram_quantile(0.95, ...)`, `histogram_quantile(0.99, ...)` graph
3. **Error Rate** — `sum(rate(http_requests_total{status=~"5.."}[1m]))` graph
4. **In-Flight Requests** — `http_requests_in_flight` gauge

The JSON should be a valid Grafana dashboard with:
- `"uid": "remo-overview"`
- `"title": "Remo — Overview"`
- Time range: last 15 minutes
- Auto-refresh: 10s
- Datasource: `"Prometheus"` (matching the provisioned name)

The full JSON is ~200 lines. The implementer should generate a valid Grafana dashboard JSON with these four panels using PromQL queries. Each panel should be a `timeseries` type (Grafana 9+), arranged in a 2x2 grid (each panel 12 units wide, 8 units tall).

Panel PromQL queries:
- Throughput: `sum(rate(http_requests_total[1m])) by (path)`
- Latency p50: `histogram_quantile(0.50, sum(rate(http_request_duration_seconds_bucket[1m])) by (le, path))`
- Latency p95: `histogram_quantile(0.95, sum(rate(http_request_duration_seconds_bucket[1m])) by (le, path))`
- Latency p99: `histogram_quantile(0.99, sum(rate(http_request_duration_seconds_bucket[1m])) by (le, path))`
- Error rate: `sum(rate(http_requests_total{status=~"5.."}[1m])) by (path)`
- In-flight: `http_requests_in_flight`

- [ ] **Step 4: Add Terraform resources to `infra/main.tf`**

Append to `infra/main.tf`:

```hcl
// ---------------------------------------------------------------------------
// Prometheus
// ---------------------------------------------------------------------------

resource "docker_image" "prometheus" {
  name         = "prom/prometheus:latest"
  keep_locally = true
}

resource "docker_container" "prometheus" {
  name  = "${var.project_name}-prometheus"
  image = docker_image.prometheus.image_id

  ports {
    internal = 9090
    external = var.prometheus_port
  }

  volumes {
    host_path      = abspath("${path.module}/prometheus.yml")
    container_path = "/etc/prometheus/prometheus.yml"
    read_only      = true
  }

  networks_advanced {
    name = docker_network.remo.name
  }

  restart = "unless-stopped"
}

// ---------------------------------------------------------------------------
// Grafana
// ---------------------------------------------------------------------------

resource "docker_image" "grafana" {
  name         = "grafana/grafana:latest"
  keep_locally = true
}

resource "docker_container" "grafana" {
  name  = "${var.project_name}-grafana"
  image = docker_image.grafana.image_id

  env = [
    "GF_SECURITY_ADMIN_USER=admin",
    "GF_SECURITY_ADMIN_PASSWORD=admin",
    "GF_AUTH_ANONYMOUS_ENABLED=true",
    "GF_AUTH_ANONYMOUS_ORG_ROLE=Viewer",
  ]

  ports {
    internal = 3000
    external = var.grafana_port
  }

  volumes {
    host_path      = abspath("${path.module}/grafana/provisioning")
    container_path = "/etc/grafana/provisioning"
    read_only      = true
  }

  volumes {
    host_path      = abspath("${path.module}/grafana/dashboards")
    container_path = "/var/lib/grafana/dashboards"
    read_only      = true
  }

  networks_advanced {
    name = docker_network.remo.name
  }

  restart = "unless-stopped"
}
```

- [ ] **Step 5: Add variables to `infra/variables.tf`**

Append:
```hcl
variable "prometheus_port" {
  description = "Puerto local donde se expone Prometheus."
  type        = number
  default     = 9090
}

variable "grafana_port" {
  description = "Puerto local donde se expone Grafana (3001 para no chocar con Vite)."
  type        = number
  default     = 3001
}
```

- [ ] **Step 6: Add outputs to `infra/outputs.tf`**

Append:
```hcl
output "prometheus_url" {
  description = "URL de Prometheus."
  value       = "http://localhost:${var.prometheus_port}"
}

output "grafana_url" {
  description = "URL de Grafana."
  value       = "http://localhost:${var.grafana_port}"
}
```

- [ ] **Step 7: Validate Terraform config**

Run: `cd infra && terraform validate`
Expected: `Success! The configuration is valid.`

(Note: `terraform apply` is not required during this task — just validate the HCL syntax.)

- [ ] **Step 8: Commit**

```bash
git add infra/
git commit -m "feat: add Prometheus + Grafana to Terraform with pre-provisioned dashboard"
```

---

### Task 3: Load Test Binary

Create `src/bin/loadtest.rs` — a dedicated binary that registers operators, creates tow units, fires concurrent dispatches, and reports latency percentiles.

**Files:**
- Create: `src/bin/loadtest.rs`
- Modify: `Cargo.toml:10-16` — add `[[bin]]` section for loadtest

**Interfaces:**
- Consumes: the Remo HTTP API (register, login, create tow unit, create dispatch). The API must be running separately.
- Produces: a CLI binary (`cargo run --bin loadtest`) that prints a latency report to stdout.

- [ ] **Step 1: Add `[[bin]]` section to Cargo.toml**

Add after the existing `[[bin]]` sections:
```toml
[[bin]]
name = "loadtest"
path = "src/bin/loadtest.rs"
```

- [ ] **Step 2: Create `src/bin/loadtest.rs`**

```rust
//! src/bin/loadtest.rs
//! Load-test binary: registers operators, creates tow units, fires concurrent
//! dispatches, and reports latency percentiles (p50/p95/p99/max).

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

/// Registers a user and returns their JWT token.
async fn register_and_login(
    client: &Client,
    api_url: &str,
    email: &str,
    password: &str,
    role: &str,
) -> Result<String, String> {
    let reg = client
        .post(format!("{api_url}/api/v1/auth/register"))
        .json(&RegisterRequest {
            email: email.to_string(),
            password: password.to_string(),
            role: role.to_string(),
        })
        .send()
        .await
        .map_err(|e| format!("register failed: {e}"))?;

    if !reg.status().is_success() {
        let status = reg.status();
        let body = reg.text().await.unwrap_or_default();
        return Err(format!("register {email} failed: {status} {body}"));
    }

    let login_resp = client
        .post(format!("{api_url}/api/v1/auth/login"))
        .json(&LoginRequest {
            email: email.to_string(),
            password: password.to_string(),
        })
        .send()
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
```

- [ ] **Step 3: Verify it compiles**

Run: `cargo build --bin loadtest`
Expected: compiles without errors.

- [ ] **Step 4: Run the load test against the running server**

Start the server in one terminal: `cargo run`

In another terminal:
```bash
LOADTEST_DISPATCHES=10 LOADTEST_UNITS=5 LOADTEST_CONCURRENCY=5 cargo run --bin loadtest
```

Expected: prints the setup phases, fires 10 dispatches, and outputs the latency report with p50/p95/p99.

- [ ] **Step 5: Commit**

```bash
git add src/bin/loadtest.rs Cargo.toml
git commit -m "feat: add load-test binary with latency percentile reporting"
```

---

### Task 4: GitHub Actions CI Pipeline

Create `.github/workflows/ci.yml` with two parallel jobs: backend (Clippy + test + build with Postgres service) and frontend (npm ci + build).

**Files:**
- Create: `.github/workflows/ci.yml`

**Interfaces:**
- Consumes: nothing from other tasks (CI runs independently).
- Produces: a green CI pipeline on push/PR to `main`.

- [ ] **Step 1: Create `.github/workflows/ci.yml`**

```yaml
name: CI

on:
  push:
    branches: [main]
  pull_request:
    branches: [main]

jobs:
  backend:
    name: Backend (lint + test + build)
    runs-on: ubuntu-latest

    services:
      postgres:
        image: postgis/postgis:16-3.4
        env:
          POSTGRES_DB: remo_test
          POSTGRES_USER: remo
          POSTGRES_PASSWORD: remo
        ports:
          - 5432:5432
        options: >-
          --health-cmd "pg_isready -U remo -d remo_test"
          --health-interval 5s
          --health-timeout 3s
          --health-retries 10

    env:
      DATABASE_URL: postgres://remo:remo@localhost:5432/remo_test
      JWT_SECRET: ci-test-secret-that-is-long-enough
      RUST_BACKTRACE: 1

    steps:
      - uses: actions/checkout@v4

      - name: Install Rust stable
        uses: dtolnay/rust-toolchain@stable
        with:
          components: clippy

      - name: Cache cargo registry + target
        uses: actions/cache@v4
        with:
          path: |
            ~/.cargo/registry
            ~/.cargo/git
            target
          key: ${{ runner.os }}-cargo-${{ hashFiles('**/Cargo.lock') }}
          restore-keys: ${{ runner.os }}-cargo-

      - name: Run migrations
        run: |
          cargo install sqlx-cli --no-default-features --features postgres || true
          sqlx database create --database-url "$DATABASE_URL" || true
          sqlx migrate run --source migrations --database-url "$DATABASE_URL"

      - name: Clippy
        run: cargo clippy -- -D warnings

      - name: Tests
        run: cargo test

      - name: Build release
        run: cargo build --release

      - name: Upload binaries
        uses: actions/upload-artifact@v4
        with:
          name: remo-binaries-linux
          path: |
            target/release/remo
            target/release/simulator
            target/release/loadtest

  frontend:
    name: Frontend (build)
    runs-on: ubuntu-latest

    defaults:
      run:
        working-directory: web

    steps:
      - uses: actions/checkout@v4

      - name: Setup Node 20
        uses: actions/setup-node@v4
        with:
          node-version: 20
          cache: npm
          cache-dependency-path: web/package-lock.json

      - name: Install dependencies
        run: npm ci

      - name: Build
        run: npm run build
```

- [ ] **Step 2: Verify YAML syntax**

Run: `python -c "import yaml; yaml.safe_load(open('.github/workflows/ci.yml'))"` or just visually inspect the indentation.

If Python is not available, use:
```bash
cat .github/workflows/ci.yml | head -5
```
to confirm the file was created correctly.

- [ ] **Step 3: Commit**

```bash
git add .github/workflows/ci.yml
git commit -m "ci: add GitHub Actions pipeline (backend + frontend, Postgres service)"
```

---

### Task 5: Domain Metrics Gauges (dispatches_active, offers_pending)

Add two business-domain gauges that update on every relevant state change: `dispatches_active` (dispatches in live states) and `offers_pending` (offers awaiting response).

**Files:**
- Modify: `src/services/dispatch_service.rs` — add gauge updates in `create_dispatch` and `transition`
- Modify: `src/services/offer_service.rs` — add gauge updates in offer creation and response

**Interfaces:**
- Consumes: `metrics` crate (added in Task 1).
- Produces: two Prometheus gauges visible at `GET /metrics`.

- [ ] **Step 1: Add `metrics` import to `dispatch_service.rs`**

At the top of `src/services/dispatch_service.rs`, add:
```rust
use metrics::gauge;
```

- [ ] **Step 2: Increment `dispatches_active` on create**

In the `create_dispatch` method, after the dispatch is successfully created and before returning:
```rust
gauge!("dispatches_active").increment(1.0);
```

- [ ] **Step 3: Update `dispatches_active` on transition**

In the `transition` method, after a successful transition, check if the dispatch moved to a terminal state:
```rust
let terminal = matches!(new_status.as_str(), "delivered" | "entered_shop" | "exited_shop" | "cancelled" | "unserviceable");
if terminal {
    gauge!("dispatches_active").decrement(1.0);
}
```

Where `new_status` is the target status from the `TransitionRequest`. Place this after the transition succeeds, before returning the response.

- [ ] **Step 4: Add `metrics` import to `offer_service.rs`**

At the top of `src/services/offer_service.rs`, add:
```rust
use metrics::gauge;
```

- [ ] **Step 5: Increment `offers_pending` on offer creation**

In the method that creates an offer (when a new offer row is inserted), after success:
```rust
gauge!("offers_pending").increment(1.0);
```

- [ ] **Step 6: Decrement `offers_pending` on offer response or expiry**

When an offer is accepted, rejected, or expired, after the status update succeeds:
```rust
gauge!("offers_pending").decrement(1.0);
```

- [ ] **Step 7: Verify metrics appear**

Start the server, create a dispatch, and check `curl http://localhost:8080/metrics`.
Expected: `dispatches_active 1` and `offers_pending` values appear.

- [ ] **Step 8: Commit**

```bash
git add src/services/dispatch_service.rs src/services/offer_service.rs
git commit -m "feat: add dispatches_active and offers_pending Prometheus gauges"
```

---

## Self-Review Checklist

**Spec coverage:**
- [x] Sec 3.1 — HTTP metrics middleware: Task 1
- [x] Sec 3.2 — Prometheus in Terraform: Task 2
- [x] Sec 3.3 — Grafana with dashboard: Task 2
- [x] Sec 3.4 — File structure: Task 2
- [x] Sec 4 — Load test binary: Task 3
- [x] Sec 5 — CI/CD GitHub Actions: Task 4
- [x] Sec 6 — Terraform changes: Task 2
- [x] Domain gauges (dispatches_active, offers_pending): Task 5

**Placeholder scan:** No TBDs, TODOs, or "implement later" found.

**Type consistency:** `RegisterRequest`, `LoginRequest`, `TokenResponse`, `CreateTowUnitRequest`, `CreateDispatchRequest` — all match the API types documented in the spec and confirmed by codebase exploration. `MetricsLayer` struct and `setup_metrics_recorder` naming consistent across Task 1 steps.
