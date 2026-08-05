# Fase 4 — Observabilidad, Load Testing, CI/CD

> Sistema de despacho de gruas Remo.
> Fase 4 del roadmap definido en `docs/ANALISIS.md` seccion 10.

---

## 1. Objetivo

Cerrar las tres patas que convierten un proyecto funcional en un proyecto
profesional de portfolio:

1. **Observabilidad** — metricas HTTP en Prometheus + dashboard Grafana
   pre-provisionado, todo local en contenedores Docker gestionados por Terraform.
2. **Load testing** — binario Rust dedicado que dispara 200 dispatches
   concurrentes y reporta latencias p50/p95/p99/max.
3. **CI/CD** — GitHub Actions pipeline completo: lint, test (unit +
   integration con Postgres), build backend + frontend, release artifacts.

El resultado visible: screenshots del dashboard Grafana bajo carga para el
portfolio, y un badge verde de CI en el README.

---

## 2. Restricciones

- **Costo $0, sin tarjeta.** Todo corre local. CI corre en GitHub Actions
  free tier (2000 min/mes en repos publicos).
- **Sin OSRM en CI.** El extract de AMBA pesa ~500 MB y el build del grafo
  tarda minutos. Los tests de matching que requieren OSRM ya usan mockito
  contra un mock server.
- **Sin OpenTelemetry full stack.** Jaeger + collector + traces es
  sobreingenieria para un proyecto local. `tracing` ya existe para logs
  estructurados; las metricas van por separado con el crate `metrics`.
- **Crate unico.** El load test es `src/bin/loadtest.rs`, igual que el
  simulador es `src/bin/simulator.rs`. No se agrega un workspace.

---

## 3. Observabilidad

### 3.1 Metricas en el backend

Se usa el crate `metrics` con `metrics-exporter-prometheus`.

**Endpoint expuesto:** `GET /metrics` (fuera de `/api/v1`, sin auth).

**Metricas a exponer:**

| Metrica | Tipo | Descripcion |
|---------|------|-------------|
| `http_requests_total` | Counter | Total de requests, labels: `method`, `path`, `status` |
| `http_request_duration_seconds` | Histogram | Latencia por request, labels: `method`, `path` |
| `http_requests_in_flight` | Gauge | Requests concurrentes en curso |
| `dispatches_active` | Gauge | Dispatches en estado live (requested..towing) |
| `offers_pending` | Gauge | Ofertas pendientes de respuesta |

**Implementacion:** un middleware Axum (`tower::Layer`) que intercepta
cada request, mide duracion, e incrementa contadores. Se registra en
`main.rs` como capa del router, igual que CORS o rate limiting.

No se instrumenta cada servicio individualmente — las metricas HTTP cubren
el 90% de lo que un reviewer de portfolio quiere ver en el dashboard.

### 3.2 Prometheus

Contenedor Docker gestionado por Terraform (provider de Docker, igual que
Postgres y Redis en `infra/main.tf`).

- Imagen: `prom/prometheus:latest`
- Puerto: 9090
- Configuracion: `infra/prometheus.yml` con scrape del backend cada 15s
- Scrape target: `host.docker.internal:<backend_port>/metrics` (el backend
  corre fuera de Docker)

### 3.3 Grafana

Contenedor Docker gestionado por Terraform.

- Imagen: `grafana/grafana:latest`
- Puerto: 3001 (no 3000 para no chocar con el frontend Vite)
- Datasource: Prometheus, pre-provisionado via archivos YAML
- Dashboard: un JSON pre-provisionado con:
  - Throughput (req/s)
  - Latencia p50/p95/p99 (histograma)
  - Tasa de errores (4xx, 5xx)
  - Dispatches activos y ofertas pendientes
- Provisioning via volumenes montados en `/etc/grafana/provisioning/`

### 3.4 Archivos nuevos

```
infra/
  prometheus.yml              # scrape config
  grafana/
    provisioning/
      datasources/
        prometheus.yml        # datasource auto-config
      dashboards/
        dashboard.yml         # dashboard provider config
    dashboards/
      remo-overview.json      # dashboard JSON
```

`infra/main.tf` se extiende con los recursos `docker_image` y
`docker_container` de Prometheus y Grafana.

---

## 4. Load Testing

### 4.1 Binario `loadtest`

Archivo: `src/bin/loadtest.rs`

Un binario Rust dedicado que:

1. **Setup**: registra N operadores (register + login + create tow unit),
   coloca cada unidad en una posicion aleatoria dentro de AMBA
2. **Warmup**: actualiza posiciones de todas las unidades para que el
   matching las encuentre
3. **Load phase**: dispara M dispatches concurrentes (default 200), cada
   uno con coordenadas aleatorias dentro de AMBA
4. **Medicion**: por cada dispatch mide el tiempo end-to-end (create
   dispatch -> response)
5. **Reporte**: imprime tabla con p50, p95, p99, max, min, media,
   throughput (req/s), errores

### 4.2 Configuracion via env vars

| Variable | Default | Descripcion |
|----------|---------|-------------|
| `LOADTEST_API_URL` | `http://localhost:3000` | URL del backend |
| `LOADTEST_UNITS` | `50` | Unidades a registrar en setup |
| `LOADTEST_DISPATCHES` | `200` | Dispatches concurrentes a disparar |
| `LOADTEST_CONCURRENCY` | `20` | Requests simultaneos max (semaforo) |

### 4.3 Output de ejemplo

```
=== Remo Load Test Results ===
Dispatches:   200
Concurrency:  20
Duration:     12.4s
Throughput:   16.1 req/s

Latency (ms):
  p50:    340
  p95:    890
  p99:   1240
  max:   1850

Errors: 0 (0.0%)
```

### 4.4 Dependencias adicionales

- `tokio::sync::Semaphore` para limitar concurrencia (ya disponible en
  tokio con feature "full")
- Reutiliza `reqwest` (ya en Cargo.toml)
- No se agrega k6, Gatling, ni ningun tooling externo

---

## 5. CI/CD (GitHub Actions)

### 5.1 Estructura del workflow

Archivo: `.github/workflows/ci.yml`

Dos jobs paralelos:

```
ci.yml
  |
  +-- backend (ubuntu-latest)
  |     services: postgres (postgis/postgis:17-3.5)
  |     steps: checkout -> rust toolchain -> clippy -> test -> build --release
  |
  +-- frontend (ubuntu-latest)
        steps: checkout -> node setup -> npm ci -> npm run build
```

### 5.2 Job: backend

**Trigger:** push a `main`, pull requests a `main`.

**Service container:**
- Imagen: `postgis/postgis:17-3.5` (misma version que usa el proyecto)
- Puerto: 5432
- Variables: `POSTGRES_DB=remo_test`, `POSTGRES_USER=remo`,
  `POSTGRES_PASSWORD=remo`

**Steps:**
1. `actions/checkout@v4`
2. Instalar Rust stable via `dtolnay/rust-toolchain@stable` con
   component `clippy`
3. Cache de `~/.cargo` y `target/` via `actions/cache@v4`
4. `cargo clippy -- -D warnings`
5. `cargo test` (unit + integration; `DATABASE_URL` apunta al service
   container)
6. `cargo build --release`
7. Upload de binarios como artifacts (`actions/upload-artifact@v4`)

**Variables de entorno del job:**
- `DATABASE_URL=postgres://remo:remo@localhost:5432/remo_test`
- `JWT_SECRET=ci-test-secret`
- `OSRM_URL=http://localhost:5000` (los tests que lo usan estan mockeados)

### 5.3 Job: frontend

**Steps:**
1. `actions/checkout@v4`
2. Node 20 via `actions/setup-node@v4`
3. `npm ci` en `web/`
4. `npm run build` en `web/`

### 5.4 Release (opcional, en push a main)

Un tercer job `release` que corre solo en push a `main` (no en PRs):
- Descarga artifacts del job `backend`
- Crea un GitHub Release con los binarios adjuntos via `softprops/action-gh-release`
- Tag basado en el hash corto del commit (no hay versionado semantico todavia)

---

## 6. Cambios en infra/main.tf

Se agregan al Terraform existente:

- `docker_image.prometheus` + `docker_container.prometheus`
- `docker_image.grafana` + `docker_container.grafana`
- Variables nuevas en `variables.tf`: `prometheus_port` (default 9090),
  `grafana_port` (default 3001)
- Outputs nuevos: URLs de Prometheus y Grafana

---

## 7. Fuera de alcance

| Item | Motivo |
|------|--------|
| OpenTelemetry / Jaeger / tracing distribuido | Sobreingenieria para local |
| Deploy a nube | Restriccion $0 del proyecto |
| OSRM en CI | Extract pesado, tests ya mockeados |
| Alertas de Prometheus | Sin sentido en local |
| Versionado semantico | Prematuro, no hay releases reales |
| Metricas de negocio avanzadas | Las 5 metricas HTTP + 2 gauges de dominio alcanzan |
