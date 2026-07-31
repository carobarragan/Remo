# Matching de candidatos (primer slice) — Design

> Rebanada vertical del motor de matching (§5.1). Read-only: dado un dispatch, devuelve las
> unidades de grúa compatibles ordenadas por ETA. Documento: 30-jul-2026.

## Objetivo

Que un caller autenticado pida, para un dispatch existente, la lista de grúas que **sirven**
para ese vehículo, **ordenadas por tiempo estimado de llegada** (la mejor primero). Sin mutar
estado: la asignación real vive en el ciclo de ofertas (§5.2, Fase 2), que consumirá esta lista.

## Alcance

**Dentro:**
- Endpoint `GET /api/v1/dispatches/{id}/candidates`, con el `AccessScope` del caller.
- Filtro duro de compatibilidad: tipo de grúa + capacidades (§5.1, paso 5 del pipeline §5.5).
- ETA de los candidatos vía `RouteEngine` (placeholder haversine ya existente), en una sola
  llamada batch (§5.5, paso 6).
- Ranking por ETA ascendente.

**Fuera (difierido a la sesión de geo infra, §5.5):**
- Snap a la red vial (`OSRM /nearest`), zonas de cobertura (`PostGIS ST_Covers`), anillos de
  distancia expansivos (`Redis GEOSEARCH`), ETA real (`OSRM /table`), polyline del ganador.
- Scoring multi-factor (SLA contractual, carga del grúero, fairness) — §5.5. Hoy: solo ETA.
- Asignación / ciclo de ofertas (§5.2, Fase 2).

## Arquitectura

Rebanada vertical nueva siguiendo la arquitectura por capas de Remo (controller → service →
repositories, DI por trait). El servicio de matching **orquesta**: no persiste nada, reusa los
repositorios existentes (`dispatch`, `vehicle`, `tow_unit`) y el `RouteEngine`.

```
GET /api/v1/dispatches/{id}/candidates   (auth → AccessScope)
        │
        ▼
MatchingService::candidates(scope, dispatch_id)
   1. dispatch_repository.find_by_id(scope, id)   → dispatch (incident_lat/lon)   [NotFound si no visible]
   2. vehicle_repository.find_by_id(vehicle_id)   → vehicle → required_tow_types + capabilities_needed
   3. tow_unit_repository.find_available()        → unidades disponibles
   4. filtro puro: is_compatible(unit, required, needed)
   5. route_engine.etas(posiciones_compatibles, incidente)   (1 llamada batch)
   6. rank_candidates: zip(unidad, eta) ordenado por eta asc
        │
        ▼
Vec<CandidateResponse>   (mejor primero; [] si no hay compatibles)
```

El paso 5 respeta la regla del §5.5 ("una sola llamada batch, nunca N llamadas por candidato"):
la firma de `RouteEngine::etas(origins, destination)` ya es batch. Solo se piden ETAs de las
unidades **ya filtradas** por compatibilidad, no de toda la flota.

## Componentes

### `services/matching_service.rs`

```rust
#[cfg_attr(test, mockall::automock)]
#[async_trait]
pub trait MatchingServiceTrait: Send + Sync {
    /// Ranks the available tow units that fit a dispatch, closest ETA first.
    /// # Errors
    /// [`AppError::NotFound`] if the dispatch is not visible; [`AppError::Database`] on failure.
    async fn candidates(
        &self,
        scope: &AccessScope,
        dispatch_id: Uuid,
    ) -> Result<Vec<CandidateResponse>, AppError>;
}

pub type DynMatchingService = Arc<dyn MatchingServiceTrait + Send + Sync>;

pub struct MatchingService {
    dispatch_repository: DynDispatchRepository,
    vehicle_repository: DynVehicleRepository,
    tow_unit_repository: DynTowUnitRepository,
    route_engine: DynRouteEngine,
}
```

- `MatchingService::new(dispatch_repo, vehicle_repo, tow_unit_repo, route_engine)`.
- `candidates` orquesta los 6 pasos con `match` explícito (sin `?`), logs `info!` start/completed
  (con conteo de candidatos), `debug!` en el filtro, `error!` (`{e:?}`) en fallos de repo,
  `warn!` en los 4xx que se propagan.
- Funciones libres puras debajo del `impl` (mismo patrón que `build_new_vehicle` /
  `validate_transition` en `dispatch_service`), testeadas inline:

```rust
/// True when the unit's equipment and capabilities cover what the vehicle needs.
fn is_compatible(
    unit: &TowUnit,
    required_tow_types: &BTreeSet<TowType>,
    capabilities_needed: &BTreeSet<Capability>,
) -> bool {
    let type_ok = required_tow_types.contains(&unit.tow_type);
    let caps_ok = capabilities_needed
        .iter()
        .all(|needed| unit.capabilities.iter().any(|have| have == needed.as_str()));
    type_ok && caps_ok
}

/// Pairs each unit with its ETA and returns them sorted by ETA ascending.
fn rank_candidates(units: Vec<TowUnit>, etas: Vec<f64>) -> Vec<CandidateResponse> { /* … */ }
```

`is_compatible` compara `capabilities_needed` (`BTreeSet<Capability>`) contra
`unit.capabilities` (`Vec<String>`, texto canónico) vía `Capability::as_str`.

**Alineación por índice (invariante):** las posiciones que se pasan a `etas` se construyen
recorriendo las unidades compatibles en orden, así que `etas[i]` corresponde a `units[i]`.
`rank_candidates` depende de esa alineación antes de ordenar; el orden de las unidades
compatibles no debe alterarse entre el filtro y la llamada a `etas`.

### `dtos/matching_dto.rs`

```rust
/// A compatible tow unit ranked for a dispatch, with its estimated time of arrival.
#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct CandidateResponse {
    pub unit_id: Uuid,
    pub plate: String,
    pub tow_type: String,
    /// Estimated time of arrival in seconds (placeholder haversine engine for now, §5.5).
    pub eta_seconds: i64,
}

impl CandidateResponse {
    #[must_use]
    pub fn from_parts(unit: TowUnit, eta_seconds: f64) -> Self { /* redondea eta a i64 */ }
}
```

`eta_seconds` es `i64` (redondeado con `.round() as i64`): segundos enteros leen mejor en la
respuesta y el placeholder no justifica precisión sub-segundo.

### `controllers/matching_controller.rs`

- `router() -> Router<DynMatchingService>` con `GET PATH_DISPATCH_CANDIDATES`.
- Handler `list_candidates` con `#[utoipa::path]` (tag `dispatches`), extrae `Path<Uuid>` +
  `AuthUser`, deriva `scope`, delega en el servicio. Respuestas: `200` (lista), `404`
  (dispatch no visible), `500`.

### `constant/constants.rs`

```rust
/// Candidates route for a dispatch (axum capture syntax).
pub const PATH_DISPATCH_CANDIDATES: &str = "/dispatches/:id/candidates";
/// Full candidates path for the OpenAPI docs.
pub const PATH_API_V1_DISPATCH_CANDIDATES: &str = "/api/v1/dispatches/{id}/candidates";
```

### `core/wiring.rs`

```rust
/// Builds the matching graph (repositories + route engine → matching service) from the pool.
#[must_use]
pub fn build_matching_service(pool: PgPool) -> DynMatchingService {
    let dispatch_repo = Arc::new(PgDispatchRepository::new(pool.clone()));
    let vehicle_repo = Arc::new(PgVehicleRepository::new(pool.clone()));
    let tow_unit_repo = Arc::new(PgTowUnitRepository::new(pool));
    let route_engine = Arc::new(HaversineRouteEngine::default());
    Arc::new(MatchingService::new(dispatch_repo, vehicle_repo, tow_unit_repo, route_engine))
}
```

### `main.rs`

Merge del router de matching en `api`, junto a dispatch y tow-unit (todos comparten `/api/v1`):

```rust
let matching = build_matching_service(pool.clone());
let api = dispatch_controller::router().with_state(dispatch)
    .merge(tow_unit_controller::router().with_state(tow_unit))
    .merge(matching_controller::router().with_state(matching));
```

### Registro de módulos

`services/mod.rs`, `dtos/mod.rs`, `controllers/mod.rs` agregan el módulo nuevo (orden alfabético,
conservar `// End of File`).

## Errores y bordes

| Caso | Resultado |
|---|---|
| Dispatch inexistente o no visible para el scope | `AppError::NotFound` (propagado por `find_by_id` con scope) |
| Vehículo faltante (no debería por la FK) | `AppError::NotFound` propagado |
| Cero unidades compatibles | **`200 OK` con `[]`** — "no hay grúa" es respuesta válida, no fallo |
| `incident_lat`/`incident_lon` en `None` (dato viejo pre-migración) | `AppError::Internal("dispatch sin ubicación de incidente")` — el alta nuevo siempre las setea |
| Fallo de repo / route engine | se propaga el `AppError` con `error!` (`{e:?}`) |

## Testing

**Unit — `matching_service.rs`** (inline, `mockall` sobre los 3 repos + `MockRouteEngine`):
- `when_candidates_should_rank_by_eta` — dos flatbed compatibles, la más cercana primero.
- `when_unit_is_incompatible_should_be_filtered_out` — tow_type que no sirve queda afuera.
- `when_capability_missing_should_be_filtered_out` — EV que necesita `ev_certified`, unidad sin
  esa capacidad → afuera.
- `when_no_compatible_units_should_return_empty` — `[]`.
- `when_dispatch_not_visible_should_propagate_not_found`.
- `when_dispatch_has_no_location_should_be_internal_error`.
- `is_compatible` y `rank_candidates` con casos puros directos.

**Unit — `matching_controller.rs`** (`MockMatchingServiceTrait`):
- `when_listing_candidates_should_return_ok` — 200 con lista.
- `when_dispatch_missing_should_return_not_found` — 404 propagado.

**Integración — `tests/matching_it.rs`** (fakes en memoria, auth real; reusa el patrón de
`dispatch_it`): incidente en Obelisco (`-34.6037, -58.3816`), dos grúas flatbed a distinta
distancia → la cercana primero; una `wheel_lift` para un EV AWD → filtrada. Round-trip HTTP:
crear dispatch → pedir candidatos → verificar orden y filtrado.

## Gate de calidad

`cargo fmt --all -- --check`, `cargo clippy --all-targets -- -D warnings` y `cargo test` verdes.
Doc comments ≤ 2 líneas (las secciones `# Errors` no cuentan). Cada `.rs` abre con dos `//!`
(ruta + descripción) y cierra con `// End of File`.

## Notas de continuidad

- `RouteEngine` es un port: cuando llegue OSRM (§5.6), se agrega `OsrmRouteEngine` y se cambia
  `HaversineRouteEngine::default()` por él en `wiring.rs` — el matching no se toca.
- El ranking read-only es la entrada del ciclo de ofertas (§5.2): `Vec<CandidateResponse>` en
  orden es exactamente lo que ese ciclo va a recorrer.
- Git: el repo aún no está inicializado; los `git commit` son opcionales.

<!-- End of File -->
