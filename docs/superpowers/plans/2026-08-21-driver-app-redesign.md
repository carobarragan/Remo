# Driver App Redesign — Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Replace the monolithic `RequestTow.tsx` with 6 focused driver pages connected by `DriverContext`, backed by new vehicle CRUD, my-active dispatch, delivery codes, and offer status endpoints.

**Architecture:** Linear driver flow through separate routes (`/home` -> `/request/chat` -> `/request/search` -> `/tracking/:id` -> `/delivery/:id` -> `/review/:id`). Shared state via React Context. Backend follows Rust/Axum layered pattern: Controller -> Service (trait+DI) -> Repository.

**Tech Stack:** Rust/Axum, SQLx, PostgreSQL, React 18, TypeScript, Leaflet, Framer Motion, CSS custom properties

**Spec:** `docs/superpowers/specs/2026-08-21-driver-app-redesign-design.md`

## Global Constraints

- No `if` statements in Rust services/controllers — use `match` always
- Service pattern: `#[cfg_attr(test, mockall::automock)]` trait + `DynAlias` + struct with DI
- Test naming: `when_{condition}_should_{expectation}` with `/// Scenario:` / `/// Expectation:` doc comments
- SQL uses `Args::new().push(...).build()` pattern with match on build result
- Frontend: dark theme, orange accent (#D4890A / #F5A623), fonts: DM Sans, Syne, Geist Mono
- i18n: Spanish (es) primary, English (en) secondary, namespace `dr.*`
- All new backend endpoints require unit tests with mocks

---

### Task 1: Vehicle CRUD Backend

**Files:**
- Create: `src/models/vehicle_owner_models.rs`
- Create: `src/repositories/vehicle_owner_repository.rs`
- Create: `src/services/vehicle_owner_service.rs`
- Create: `src/controllers/vehicle_owner_controller.rs`
- Create: `src/dtos/vehicle_owner_dto.rs`
- Create: `src/stub/vehicle_owner_stub.rs`
- Create: `migrations/0014_create_user_vehicle.sql`
- Modify: `src/models/mod.rs`
- Modify: `src/repositories/mod.rs`
- Modify: `src/services/mod.rs`
- Modify: `src/controllers/mod.rs`
- Modify: `src/dtos/mod.rs`
- Modify: `src/stub/mod.rs`
- Modify: `src/core/wiring.rs`
- Modify: `src/main.rs`
- Modify: `src/constant/constants.rs`

**Interfaces:**
- Produces: `VehicleOwnerServiceTrait::list_by_user(user_id: Uuid) -> Result<Vec<UserVehicleResponse>, AppError>`
- Produces: `VehicleOwnerServiceTrait::create(user_id: Uuid, request: &CreateUserVehicleRequest) -> Result<UserVehicleResponse, AppError>`
- Produces: `GET /vehicles/mine` handler, `POST /vehicles` handler
- Produces: `DynVehicleOwnerService` type alias

- [ ] **Step 1: Write migration**

Create `migrations/0014_create_user_vehicle.sql`:

```sql
CREATE TABLE IF NOT EXISTS user_vehicle (
    id            uuid        PRIMARY KEY DEFAULT gen_random_uuid(),
    user_id       uuid        NOT NULL REFERENCES app_user(id),
    plate         text        NOT NULL,
    vehicle_class text        NOT NULL,
    fuel          text        NOT NULL DEFAULT 'nafta',
    transmission  text        NOT NULL DEFAULT 'manual',
    is_default    boolean     NOT NULL DEFAULT true,
    dttm_created  timestamptz NOT NULL DEFAULT now()
);
CREATE INDEX IF NOT EXISTS idx_user_vehicle_user_id ON user_vehicle (user_id);
```

- [ ] **Step 2: Write model**

Create `src/models/vehicle_owner_models.rs`:

```rust
//! src/models/vehicle_owner_models.rs
//! Row of the `user_vehicle` table: a vehicle associated with a user.

use chrono::{DateTime, Utc};
use sqlx::FromRow;
use uuid::Uuid;

/// A user's associated vehicle.
#[derive(Debug, Clone, FromRow)]
pub struct UserVehicle {
    pub id: Uuid,
    pub user_id: Uuid,
    pub plate: String,
    pub vehicle_class: String,
    pub fuel: String,
    pub transmission: String,
    pub is_default: bool,
    pub dttm_created: DateTime<Utc>,
}

// End of File
```

Add `pub mod vehicle_owner_models;` to `src/models/mod.rs`.

- [ ] **Step 3: Write DTO**

Create `src/dtos/vehicle_owner_dto.rs`:

```rust
//! src/dtos/vehicle_owner_dto.rs
//! Request/response types for the user vehicle resource.

use serde::{Deserialize, Serialize};
use utoipa::ToSchema;
use uuid::Uuid;

use crate::models::vehicle_owner_models::UserVehicle;

#[derive(Debug, Deserialize, ToSchema)]
pub struct CreateUserVehicleRequest {
    pub plate: String,
    pub vehicle_class: String,
    #[serde(default = "default_fuel")]
    pub fuel: String,
    #[serde(default = "default_transmission")]
    pub transmission: String,
}

fn default_fuel() -> String { "nafta".to_string() }
fn default_transmission() -> String { "manual".to_string() }

#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct UserVehicleResponse {
    pub id: Uuid,
    pub plate: String,
    pub vehicle_class: String,
    pub fuel: String,
    pub transmission: String,
    pub is_default: bool,
}

impl From<UserVehicle> for UserVehicleResponse {
    fn from(v: UserVehicle) -> Self {
        Self {
            id: v.id,
            plate: v.plate,
            vehicle_class: v.vehicle_class,
            fuel: v.fuel,
            transmission: v.transmission,
            is_default: v.is_default,
        }
    }
}

// End of File
```

Add `pub mod vehicle_owner_dto;` to `src/dtos/mod.rs`.

- [ ] **Step 4: Write stub**

Create `src/stub/vehicle_owner_stub.rs`:

```rust
//! src/stub/vehicle_owner_stub.rs

use chrono::Utc;
use uuid::Uuid;

use crate::dtos::vehicle_owner_dto::{CreateUserVehicleRequest, UserVehicleResponse};
use crate::models::vehicle_owner_models::UserVehicle;

pub fn make_user_vehicle() -> UserVehicle {
    UserVehicle {
        id: Uuid::new_v4(),
        user_id: Uuid::new_v4(),
        plate: "ISH345".to_string(),
        vehicle_class: "car".to_string(),
        fuel: "nafta".to_string(),
        transmission: "manual".to_string(),
        is_default: true,
        dttm_created: Utc::now(),
    }
}

pub fn make_user_vehicle_response() -> UserVehicleResponse {
    UserVehicleResponse::from(make_user_vehicle())
}

pub fn make_create_user_vehicle_request() -> CreateUserVehicleRequest {
    CreateUserVehicleRequest {
        plate: "ISH345".to_string(),
        vehicle_class: "car".to_string(),
        fuel: "nafta".to_string(),
        transmission: "manual".to_string(),
    }
}

// End of File
```

Add `pub mod vehicle_owner_stub;` to `src/stub/mod.rs`.

- [ ] **Step 5: Write repository with tests**

Create `src/repositories/vehicle_owner_repository.rs`:

```rust
//! src/repositories/vehicle_owner_repository.rs

use async_trait::async_trait;
use std::sync::Arc;
use uuid::Uuid;

use crate::core::db::PgExecutor;
use crate::core::errors::AppError;
use crate::core::query::Args;
use crate::models::vehicle_owner_models::UserVehicle;

const SELECT_FIELDS: &str =
    "id, user_id, plate, vehicle_class, fuel, transmission, is_default, dttm_created";

#[cfg_attr(test, mockall::automock)]
#[async_trait]
pub trait VehicleOwnerRepository: Send + Sync {
    async fn find_by_user(&self, user_id: Uuid) -> Result<Vec<UserVehicle>, AppError>;
    async fn create(&self, user_id: Uuid, plate: &str, vehicle_class: &str, fuel: &str, transmission: &str) -> Result<UserVehicle, AppError>;
}

pub type DynVehicleOwnerRepository = Arc<dyn VehicleOwnerRepository + Send + Sync>;

pub struct PgVehicleOwnerRepository {
    executor: PgExecutor,
}

impl PgVehicleOwnerRepository {
    #[must_use]
    pub fn new(pool: sqlx::PgPool) -> Self {
        Self { executor: PgExecutor::new(pool) }
    }
}

#[async_trait]
impl VehicleOwnerRepository for PgVehicleOwnerRepository {
    async fn find_by_user(&self, user_id: Uuid) -> Result<Vec<UserVehicle>, AppError> {
        let sql = format!("SELECT {SELECT_FIELDS} FROM user_vehicle WHERE user_id = $1 ORDER BY is_default DESC, dttm_created DESC");
        let args = match Args::new().push(user_id).build() {
            Ok(args) => args,
            Err(e) => return Err(e),
        };
        self.executor.fetch_all(&sql, args).await
    }

    async fn create(&self, user_id: Uuid, plate: &str, vehicle_class: &str, fuel: &str, transmission: &str) -> Result<UserVehicle, AppError> {
        let sql = format!(
            "INSERT INTO user_vehicle (id, user_id, plate, vehicle_class, fuel, transmission) \
             VALUES ($1, $2, $3, $4, $5, $6) \
             RETURNING {SELECT_FIELDS}"
        );
        let args = match Args::new()
            .push(Uuid::new_v4())
            .push(user_id)
            .push(plate.to_uppercase())
            .push(vehicle_class.to_string())
            .push(fuel.to_string())
            .push(transmission.to_string())
            .build()
        {
            Ok(args) => args,
            Err(e) => return Err(e),
        };
        self.executor.fetch_one(&sql, args).await
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Scenario:
    /// The mocked repository is asked to list vehicles for a user
    /// Expectation:
    /// Returns the expected list
    #[tokio::test]
    async fn when_find_by_user_should_return_vehicles() {
        let mut mock = MockVehicleOwnerRepository::new();
        let user_id = Uuid::new_v4();
        mock.expect_find_by_user()
            .return_once(|_| Ok(vec![]));
        let result = mock.find_by_user(user_id).await.unwrap();
        assert!(result.is_empty());
    }

    /// Scenario:
    /// The mocked repository creates a vehicle for a user
    /// Expectation:
    /// Returns a vehicle with the given plate
    #[tokio::test]
    async fn when_create_should_return_vehicle() {
        let mut mock = MockVehicleOwnerRepository::new();
        mock.expect_create()
            .return_once(|_, _, _, _, _| Ok(crate::stub::vehicle_owner_stub::make_user_vehicle()));
        let result = mock.create(Uuid::new_v4(), "ISH345", "car", "nafta", "manual").await.unwrap();
        assert_eq!("ISH345", result.plate);
    }
}

// End of File
```

Add `pub mod vehicle_owner_repository;` to `src/repositories/mod.rs`.

- [ ] **Step 6: Write service with tests**

Create `src/services/vehicle_owner_service.rs`:

```rust
//! src/services/vehicle_owner_service.rs

use async_trait::async_trait;
use std::sync::Arc;
use tracing::info;
use uuid::Uuid;

use crate::core::errors::AppError;
use crate::dtos::vehicle_owner_dto::{CreateUserVehicleRequest, UserVehicleResponse};
use crate::repositories::vehicle_owner_repository::DynVehicleOwnerRepository;

#[cfg_attr(test, mockall::automock)]
#[async_trait]
pub trait VehicleOwnerServiceTrait: Send + Sync {
    async fn list_by_user(&self, user_id: Uuid) -> Result<Vec<UserVehicleResponse>, AppError>;
    async fn create(&self, user_id: Uuid, request: &CreateUserVehicleRequest) -> Result<UserVehicleResponse, AppError>;
}

pub type DynVehicleOwnerService = Arc<dyn VehicleOwnerServiceTrait + Send + Sync>;

pub struct VehicleOwnerService {
    repository: DynVehicleOwnerRepository,
}

impl VehicleOwnerService {
    #[must_use]
    pub fn new(repository: DynVehicleOwnerRepository) -> Self {
        Self { repository }
    }
}

#[async_trait]
impl VehicleOwnerServiceTrait for VehicleOwnerService {
    async fn list_by_user(&self, user_id: Uuid) -> Result<Vec<UserVehicleResponse>, AppError> {
        info!(%user_id, "list_by_user - start");
        let vehicles = self.repository.find_by_user(user_id).await?;
        let results: Vec<UserVehicleResponse> = vehicles.into_iter().map(UserVehicleResponse::from).collect();
        info!(%user_id, count = results.len(), "list_by_user - completed");
        Ok(results)
    }

    async fn create(&self, user_id: Uuid, request: &CreateUserVehicleRequest) -> Result<UserVehicleResponse, AppError> {
        info!(%user_id, plate = %request.plate, "create_vehicle - start");
        let vehicle = self.repository.create(user_id, &request.plate, &request.vehicle_class, &request.fuel, &request.transmission).await?;
        info!(%user_id, id = %vehicle.id, "create_vehicle - completed");
        Ok(UserVehicleResponse::from(vehicle))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::repositories::vehicle_owner_repository::MockVehicleOwnerRepository;
    use crate::stub::vehicle_owner_stub::{make_user_vehicle, make_create_user_vehicle_request};

    /// Scenario:
    /// A user lists their vehicles
    /// Expectation:
    /// Returns the list from the repository
    #[tokio::test]
    async fn when_list_by_user_should_return_vehicles() {
        let mut mock = MockVehicleOwnerRepository::new();
        mock.expect_find_by_user()
            .return_once(|_| Ok(vec![make_user_vehicle()]));
        let service = VehicleOwnerService::new(Arc::new(mock));
        let result = service.list_by_user(Uuid::new_v4()).await.unwrap();
        assert_eq!(1, result.len());
    }

    /// Scenario:
    /// A user creates a vehicle
    /// Expectation:
    /// Returns the created vehicle response
    #[tokio::test]
    async fn when_create_should_return_response() {
        let mut mock = MockVehicleOwnerRepository::new();
        mock.expect_create()
            .return_once(|_, _, _, _, _| Ok(make_user_vehicle()));
        let service = VehicleOwnerService::new(Arc::new(mock));
        let request = make_create_user_vehicle_request();
        let result = service.create(Uuid::new_v4(), &request).await.unwrap();
        assert_eq!("ISH345", result.plate);
    }
}

// End of File
```

Add `pub mod vehicle_owner_service;` to `src/services/mod.rs`.

- [ ] **Step 7: Write controller with tests**

Create `src/controllers/vehicle_owner_controller.rs`:

```rust
//! src/controllers/vehicle_owner_controller.rs

use axum::{Json, Router, extract::State, http::StatusCode, routing::{get, post}};

use crate::{
    constant::constants::{PATH_API_V1_VEHICLES_MINE, PATH_VEHICLES, PATH_VEHICLES_MINE},
    core::{errors::AppError, require_role::{DriverOrDispatcher, RequireRole}},
    dtos::vehicle_owner_dto::{CreateUserVehicleRequest, UserVehicleResponse},
    services::vehicle_owner_service::DynVehicleOwnerService,
};

pub fn router() -> Router<DynVehicleOwnerService> {
    Router::new()
        .route(PATH_VEHICLES_MINE, get(list_mine))
        .route(PATH_VEHICLES, post(create_vehicle))
}

#[utoipa::path(
    get,
    path = PATH_API_V1_VEHICLES_MINE,
    responses(
        (status = OK, body = Vec<UserVehicleResponse>, description = "User's vehicles"),
    ),
    tag = "vehicles"
)]
pub async fn list_mine(
    State(service): State<DynVehicleOwnerService>,
    guard: RequireRole<DriverOrDispatcher>,
) -> Result<Json<Vec<UserVehicleResponse>>, AppError> {
    match service.list_by_user(guard.user_id).await {
        Ok(vehicles) => Ok(Json(vehicles)),
        Err(e) => Err(e),
    }
}

#[utoipa::path(
    post,
    path = PATH_API_V1_VEHICLES_MINE,
    request_body = CreateUserVehicleRequest,
    responses(
        (status = CREATED, body = UserVehicleResponse, description = "Vehicle associated"),
    ),
    tag = "vehicles"
)]
pub async fn create_vehicle(
    State(service): State<DynVehicleOwnerService>,
    guard: RequireRole<DriverOrDispatcher>,
    Json(request): Json<CreateUserVehicleRequest>,
) -> Result<(StatusCode, Json<UserVehicleResponse>), AppError> {
    match service.create(guard.user_id, &request).await {
        Ok(response) => Ok((StatusCode::CREATED, Json(response))),
        Err(e) => Err(e),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::enums::role_enum::Role;
    use crate::services::vehicle_owner_service::MockVehicleOwnerServiceTrait;
    use crate::stub::vehicle_owner_stub::{make_user_vehicle_response, make_create_user_vehicle_request};
    use axum::response::IntoResponse;
    use std::sync::Arc;
    use uuid::Uuid;

    /// Scenario:
    /// A driver lists their vehicles
    /// Expectation:
    /// Returns 200 OK
    #[tokio::test]
    async fn when_list_mine_should_return_ok() {
        let mut mock = MockVehicleOwnerServiceTrait::new();
        mock.expect_list_by_user()
            .return_once(|_| Ok(vec![make_user_vehicle_response()]));
        let response = list_mine(State(Arc::new(mock)), stub_auth()).await.into_response();
        assert_eq!(StatusCode::OK, response.status());
    }

    /// Scenario:
    /// A driver creates a vehicle
    /// Expectation:
    /// Returns 201 Created
    #[tokio::test]
    async fn when_create_vehicle_should_return_created() {
        let mut mock = MockVehicleOwnerServiceTrait::new();
        mock.expect_create()
            .return_once(|_, _| Ok(make_user_vehicle_response()));
        let response = create_vehicle(
            State(Arc::new(mock)),
            stub_auth(),
            Json(make_create_user_vehicle_request()),
        )
        .await
        .into_response();
        assert_eq!(StatusCode::CREATED, response.status());
    }

    fn stub_auth() -> RequireRole<DriverOrDispatcher> {
        RequireRole::stub(Uuid::new_v4(), vec![Role::Driver])
    }
}

// End of File
```

Add `pub mod vehicle_owner_controller;` to `src/controllers/mod.rs`.

- [ ] **Step 8: Add constants**

Add to `src/constant/constants.rs`:

```rust
pub const PATH_VEHICLES: &str = "/vehicles";
pub const PATH_VEHICLES_MINE: &str = "/vehicles/mine";
pub const PATH_API_V1_VEHICLES_MINE: &str = "/api/v1/vehicles/mine";
```

- [ ] **Step 9: Wire into main.rs**

Add to `src/core/wiring.rs`:

```rust
pub fn build_vehicle_owner_service(pool: PgPool) -> DynVehicleOwnerService {
    let repo = Arc::new(PgVehicleOwnerRepository::new(pool));
    Arc::new(VehicleOwnerService::new(repo))
}
```

Wire into `main.rs`: build service, add `.merge(vehicle_owner_controller::router().with_state(vehicle_owner_service))` to the router.

- [ ] **Step 10: Run tests**

Run: `cargo test`
Expected: All existing + new tests pass.

- [ ] **Step 11: Commit**

```bash
git add -A src/models/vehicle_owner_models.rs src/repositories/vehicle_owner_repository.rs src/services/vehicle_owner_service.rs src/controllers/vehicle_owner_controller.rs src/dtos/vehicle_owner_dto.rs src/stub/vehicle_owner_stub.rs migrations/0014_create_user_vehicle.sql src/models/mod.rs src/repositories/mod.rs src/services/mod.rs src/controllers/mod.rs src/dtos/mod.rs src/stub/mod.rs src/core/wiring.rs src/main.rs src/constant/constants.rs
git commit -m "feat: add vehicle CRUD for driver app (user_vehicle table + endpoints)"
```

---

### Task 2: my-active Dispatch Endpoint

**Files:**
- Modify: `src/repositories/dispatch_repository.rs`
- Modify: `src/services/dispatch_service.rs`
- Modify: `src/controllers/dispatch_controller.rs`
- Modify: `src/constant/constants.rs`

**Interfaces:**
- Consumes: `DispatchRepository`, `DispatchServiceTrait`, existing patterns
- Produces: `DispatchServiceTrait::find_active_for_driver(user_id: Uuid) -> Result<Option<DispatchResponse>, AppError>`
- Produces: `GET /dispatches/my-active` handler

- [ ] **Step 1: Add repository method**

Add to `DispatchRepository` trait in `src/repositories/dispatch_repository.rs`:

```rust
async fn find_active_for_driver(&self, user_id: Uuid) -> Result<Option<Dispatch>, AppError>;
```

Implement:

```rust
async fn find_active_for_driver(&self, user_id: Uuid) -> Result<Option<Dispatch>, AppError> {
    let sql = format!(
        "SELECT {SELECT_FIELDS_ENRICHED} FROM dispatch d \
         JOIN vehicle_owner vo ON vo.vehicle_id = d.vehicle_id \
         {ENRICHED_JOINS} \
         WHERE vo.user_id = $1 \
           AND d.status NOT IN ('cancelled', 'unserviceable', 'exited_shop') \
         ORDER BY d.dttm_updated DESC \
         LIMIT 1"
    );
    let args = match Args::new().push(user_id).build() {
        Ok(args) => args,
        Err(e) => return Err(e),
    };
    self.executor.fetch_optional(&sql, args).await
}
```

- [ ] **Step 2: Add service method**

Add to `DispatchServiceTrait` trait:

```rust
async fn find_active_for_driver(&self, user_id: Uuid) -> Result<Option<DispatchResponse>, AppError>;
```

Implement in `DispatchService`:

```rust
async fn find_active_for_driver(&self, user_id: Uuid) -> Result<Option<DispatchResponse>, AppError> {
    info!(%user_id, "find_active_for_driver - start");
    let dispatch = self.dispatch_repository.find_active_for_driver(user_id).await?;
    let result = match dispatch {
        Some(d) => {
            let vehicle = self.vehicle_repository.find_by_id(d.vehicle_id).await?;
            Some(DispatchResponse::from_parts(d, vehicle))
        }
        None => None,
    };
    info!(%user_id, found = result.is_some(), "find_active_for_driver - completed");
    Ok(result)
}
```

- [ ] **Step 3: Add controller handler**

Add constant to `constants.rs`:

```rust
pub const PATH_DISPATCHES_MY_ACTIVE: &str = "/dispatches/my-active";
pub const PATH_API_V1_DISPATCHES_MY_ACTIVE: &str = "/api/v1/dispatches/my-active";
```

Add route in `dispatch_controller.rs` router (BEFORE `:id` route):

```rust
.route(PATH_DISPATCHES_MY_ACTIVE, get(my_active))
```

Add handler:

```rust
async fn my_active(
    guard: RequireRole<DriverOrDispatcher>,
    State(service): State<DynDispatchService>,
) -> Result<Json<Option<DispatchResponse>>, AppError> {
    let dispatch = service.find_active_for_driver(guard.user_id).await?;
    Ok(Json(dispatch))
}
```

- [ ] **Step 4: Write tests**

Add to `dispatch_controller.rs` tests:

```rust
/// Scenario:
/// A driver checks for an active dispatch and has one
/// Expectation:
/// Returns 200 OK with the dispatch
#[tokio::test]
async fn when_my_active_has_dispatch_should_return_ok() {
    let mut mock = MockDispatchServiceTrait::new();
    mock.expect_find_active_for_driver()
        .return_once(|_| Ok(Some(make_dispatch_response())));
    let response = my_active(stub_driver_auth(), State(Arc::new(mock)))
        .await
        .into_response();
    assert_eq!(StatusCode::OK, response.status());
}

/// Scenario:
/// A driver checks for an active dispatch and has none
/// Expectation:
/// Returns 200 OK with null
#[tokio::test]
async fn when_my_active_no_dispatch_should_return_ok_null() {
    let mut mock = MockDispatchServiceTrait::new();
    mock.expect_find_active_for_driver()
        .return_once(|_| Ok(None));
    let response = my_active(stub_driver_auth(), State(Arc::new(mock)))
        .await
        .into_response();
    assert_eq!(StatusCode::OK, response.status());
}
```

Add `stub_driver_auth` helper if not already present:

```rust
fn stub_driver_auth() -> RequireRole<DriverOrDispatcher> {
    RequireRole::stub(Uuid::new_v4(), vec![Role::Driver])
}
```

- [ ] **Step 5: Run tests and commit**

Run: `cargo test`

```bash
git add src/repositories/dispatch_repository.rs src/services/dispatch_service.rs src/controllers/dispatch_controller.rs src/constant/constants.rs
git commit -m "feat: add GET /dispatches/my-active endpoint for driver app"
```

---

### Task 3: Delivery Code + DispatchResponse Additions

**Files:**
- Create: `migrations/0015_add_delivery_code.sql`
- Modify: `src/models/dispatch_models.rs`
- Modify: `src/dtos/dispatch_dto.rs`
- Modify: `src/repositories/dispatch_repository.rs`
- Modify: `src/stub/dispatch_stub.rs`

**Interfaces:**
- Produces: `delivery_code: Option<String>` on `Dispatch` model and `DispatchResponse`
- Produces: `assigned_operator_name: Option<String>` on `Dispatch` model and `DispatchResponse`
- Produces: `assigned_unit_tow_type: Option<String>` on `Dispatch` model and `DispatchResponse`

- [ ] **Step 1: Write migration**

Create `migrations/0015_add_delivery_code.sql`:

```sql
ALTER TABLE dispatch ADD COLUMN IF NOT EXISTS delivery_code VARCHAR(4);
```

- [ ] **Step 2: Update Dispatch model**

Add to `Dispatch` struct in `src/models/dispatch_models.rs`:

```rust
#[sqlx(default)]
pub delivery_code: Option<String>,
#[sqlx(default)]
pub assigned_operator_name: Option<String>,
#[sqlx(default)]
pub assigned_unit_tow_type: Option<String>,
```

- [ ] **Step 3: Update SELECT_FIELDS_ENRICHED**

In `src/repositories/dispatch_repository.rs`, update:

```rust
const SELECT_FIELDS_ENRICHED: &str =
    "d.id, d.vehicle_id, d.status, d.incident_lat, d.incident_lon, d.assigned_unit_id, d.photos, d.delivery_code, d.dttm_created, d.dttm_updated, \
     tu.plate AS assigned_unit_plate, tu.tow_type AS assigned_unit_tow_type, \
     au.email AS assigned_operator_email, au.email AS assigned_operator_name";
```

Note: Using `au.email` as `assigned_operator_name` for now. When `app_user` gets a `name` column, change to `au.name`.

Also update `SELECT_FIELDS` to include `delivery_code`:

```rust
const SELECT_FIELDS: &str =
    "id, vehicle_id, status, incident_lat, incident_lon, assigned_unit_id, photos, delivery_code, dttm_created, dttm_updated";
```

- [ ] **Step 4: Update DispatchResponse**

Add to `DispatchResponse` struct in `src/dtos/dispatch_dto.rs`:

```rust
#[serde(skip_serializing_if = "Option::is_none")]
pub delivery_code: Option<String>,
#[serde(skip_serializing_if = "Option::is_none")]
pub assigned_operator_name: Option<String>,
#[serde(skip_serializing_if = "Option::is_none")]
pub assigned_unit_tow_type: Option<String>,
```

Update `from_parts`:

```rust
delivery_code: dispatch.delivery_code,
assigned_operator_name: dispatch.assigned_operator_name,
assigned_unit_tow_type: dispatch.assigned_unit_tow_type,
```

- [ ] **Step 5: Generate delivery_code on dispatch creation**

In `src/repositories/dispatch_repository.rs`, update the `create` method INSERT to include `delivery_code`:

```rust
use rand::Rng;

// Inside create method, before building args:
let code = format!("{:04}", rand::thread_rng().gen_range(0..10000));

// Add to INSERT columns and values:
// ... delivery_code = $7 ...
// .push(code)
```

Update the INSERT SQL to include the new column and RETURNING clause.

- [ ] **Step 6: Update stubs**

Update `make_dispatch` in `src/stub/dispatch_stub.rs` to include the new fields with default `None` values.

- [ ] **Step 7: Run tests and commit**

Run: `cargo test`

```bash
git add migrations/0015_add_delivery_code.sql src/models/dispatch_models.rs src/dtos/dispatch_dto.rs src/repositories/dispatch_repository.rs src/stub/dispatch_stub.rs
git commit -m "feat: add delivery_code + operator name/tow_type to dispatch response"
```

---

### Task 4: Offers Status Endpoint

**Files:**
- Modify: `src/repositories/offer_repository.rs`
- Modify: `src/services/offer_service.rs`
- Modify: `src/controllers/dispatch_controller.rs` (or new `offer_status_controller.rs`)
- Modify: `src/dtos/offer_dto.rs`
- Modify: `src/constant/constants.rs`

**Interfaces:**
- Produces: `GET /dispatches/:id/offers/status` returning `Vec<OfferStatusResponse>` with `{ operator_name, status }`

- [ ] **Step 1: Add DTO**

Add to `src/dtos/offer_dto.rs`:

```rust
#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct OfferStatusResponse {
    pub operator_name: String,
    pub unit_plate: String,
    pub tow_type: String,
    pub status: String,
    pub offered_at: DateTime<Utc>,
}
```

- [ ] **Step 2: Add repository method**

Add to `OfferRepository` trait:

```rust
async fn find_offers_with_operators(&self, dispatch_id: Uuid) -> Result<Vec<OfferWithOperator>, AppError>;
```

Add model struct (in `src/models/offer_models.rs`):

```rust
#[derive(Debug, Clone, FromRow)]
pub struct OfferWithOperator {
    pub offer_id: Uuid,
    pub operator_name: String,
    pub unit_plate: String,
    pub tow_type: String,
    pub outcome: String,
    pub offered_at: DateTime<Utc>,
}
```

Implement with JOIN query:

```rust
async fn find_offers_with_operators(&self, dispatch_id: Uuid) -> Result<Vec<OfferWithOperator>, AppError> {
    let sql =
        "SELECT o.id AS offer_id, au.email AS operator_name, tu.plate AS unit_plate, \
                tu.tow_type, o.outcome, o.offered_at \
         FROM offer o \
         JOIN tow_unit tu ON tu.id = o.unit_id \
         LEFT JOIN app_user au ON au.id = tu.operator_user_id \
         WHERE o.dispatch_id = $1 \
         ORDER BY o.offered_at ASC"
        .to_string();
    let args = match Args::new().push(dispatch_id).build() {
        Ok(args) => args,
        Err(e) => return Err(e),
    };
    self.executor.fetch_all(&sql, args).await
}
```

- [ ] **Step 3: Add service method**

Add to `OfferServiceTrait`:

```rust
async fn list_offer_statuses(&self, dispatch_id: Uuid) -> Result<Vec<OfferStatusResponse>, AppError>;
```

Implement:

```rust
async fn list_offer_statuses(&self, dispatch_id: Uuid) -> Result<Vec<OfferStatusResponse>, AppError> {
    info!(%dispatch_id, "list_offer_statuses - start");
    let offers = self.offer_repository.find_offers_with_operators(dispatch_id).await?;
    let results: Vec<OfferStatusResponse> = offers.into_iter().map(|o| OfferStatusResponse {
        operator_name: o.operator_name,
        unit_plate: o.unit_plate,
        tow_type: o.tow_type,
        status: o.outcome,
        offered_at: o.offered_at,
    }).collect();
    info!(%dispatch_id, count = results.len(), "list_offer_statuses - completed");
    Ok(results)
}
```

- [ ] **Step 4: Add controller handler**

Add constant:

```rust
pub const PATH_DISPATCH_OFFERS_STATUS: &str = "/dispatches/:id/offers/status";
pub const PATH_API_V1_DISPATCH_OFFERS_STATUS: &str = "/api/v1/dispatches/{id}/offers/status";
```

Add route and handler to `dispatch_controller.rs`:

```rust
.route(PATH_DISPATCH_OFFERS_STATUS, get(list_offer_statuses))
```

This handler needs both `DynDispatchService` and `DynOfferService`. Since the dispatch controller currently only takes `DynDispatchService`, the simplest approach is to add this route to the offer-related section or use the offer service via the dispatch service (which already has `with_offer_service`). Follow existing patterns — check how offers are accessed in the codebase and mirror that approach.

- [ ] **Step 5: Write tests and commit**

Add unit tests for the handler with mock. Run `cargo test`.

```bash
git add src/repositories/offer_repository.rs src/services/offer_service.rs src/controllers/dispatch_controller.rs src/dtos/offer_dto.rs src/models/offer_models.rs src/constant/constants.rs
git commit -m "feat: add GET /dispatches/:id/offers/status with operator names"
```

---

### Task 5: Frontend API Layer + i18n + DriverContext + Routing

**Files:**
- Create: `web/src/api/vehicle.api.ts`
- Create: `web/src/contexts/DriverContext.tsx`
- Modify: `web/src/api/dispatch.api.ts`
- Modify: `web/src/api/index.ts`
- Modify: `web/src/i18n/es.ts`
- Modify: `web/src/i18n/en.ts`
- Modify: `web/src/App.tsx`
- Modify: `web/src/auth.tsx` (roleHome change)

**Interfaces:**
- Produces: `fetchMyActive() -> Promise<DispatchResponse | null>`
- Produces: `fetchMyVehicles() -> Promise<UserVehicleResponse[]>`
- Produces: `createVehicle(body) -> Promise<UserVehicleResponse>`
- Produces: `fetchOffersStatus(dispatchId) -> Promise<OfferStatusResponse[]>`
- Produces: `DriverProvider` component, `useDriver()` hook
- Produces: All `dr.*` i18n keys

- [ ] **Step 1: Create vehicle API**

Create `web/src/api/vehicle.api.ts`:

```typescript
import { req, authHeaders } from "./client";

export interface UserVehicleResponse {
  id: string;
  plate: string;
  vehicle_class: string;
  fuel: string;
  transmission: string;
  is_default: boolean;
}

export interface CreateVehicleBody {
  plate: string;
  vehicle_class: string;
  fuel?: string;
  transmission?: string;
}

export async function fetchMyVehicles(): Promise<UserVehicleResponse[]> {
  return req<UserVehicleResponse[]>("/vehicles/mine", {
    method: "GET",
    headers: { ...authHeaders() },
  });
}

export async function createVehicle(body: CreateVehicleBody): Promise<UserVehicleResponse> {
  return req<UserVehicleResponse>("/vehicles", {
    method: "POST",
    headers: { "content-type": "application/json", ...authHeaders() },
    body: JSON.stringify(body),
  });
}
```

- [ ] **Step 2: Add dispatch API functions**

Add to `web/src/api/dispatch.api.ts`:

```typescript
export interface OfferStatusResponse {
  operator_name: string;
  unit_plate: string;
  tow_type: string;
  status: string;
  offered_at: number;
}

export async function fetchMyActive(): Promise<DispatchResponse | null> {
  return req<DispatchResponse | null>("/dispatches/my-active", {
    method: "GET",
    headers: { ...authHeaders() },
  });
}

export async function fetchOffersStatus(dispatchId: string): Promise<OfferStatusResponse[]> {
  return req<OfferStatusResponse[]>(`/dispatches/${dispatchId}/offers/status`, {
    method: "GET",
    headers: { ...authHeaders() },
  });
}
```

Update `web/src/api/index.ts` to export new functions and types.

- [ ] **Step 3: Add i18n keys**

Add `dr.*` namespace to both `web/src/i18n/es.ts` and `web/src/i18n/en.ts`:

```typescript
// es.ts additions
"dr.greeting": "Hola",
"dr.needTow": "Necesitas una grua?",
"dr.requestNow": "Pedir grua ahora",
"dr.talkToRemo": "Hablar con Remo",
"dr.sos": "SOS",
"dr.previousServices": "Servicios anteriores",
"dr.noVehicle": "Agrega tu vehiculo para empezar",
"dr.addVehicle": "Agregar vehiculo",
"dr.change": "Cambiar",
// chat
"dr.chat.title": "Asistente Remo",
"dr.chat.online": "En linea",
"dr.chat.quickNoStart": "Se apago y no arranca",
"dr.chat.quickFlat": "Rueda pinchada",
"dr.chat.quickCrash": "Tuve un choque",
"dr.chat.quickOther": "Otra cosa",
"dr.chat.inputPlaceholder": "Escribi o manda una foto...",
"dr.chat.requestTow": "Pedir la grua",
"dr.chat.howMuch": "Cuanto sale?",
// search
"dr.search.title": "Buscando grua",
"dr.search.notified": "Avisamos a {n} gruas cerca tuyo",
"dr.search.subtitle": "Normalmente una acepta en menos de 3 minutos.",
"dr.search.statusPending": "Avisada",
"dr.search.statusViewing": "Viendo la oferta",
"dr.search.meanwhile": "Mientras tanto",
"dr.search.tip": "Quedate dentro del auto con el cinturon puesto si estas en la banquina de una ruta rapida.",
"dr.search.talkOperator": "Hablar con un operador",
"dr.search.cancel": "Cancelar pedido",
"dr.search.allBusy": "Las gruas cercanas estan ocupadas",
"dr.search.expand": "Ampliar zona",
// tracking
"dr.track.onRoute": "En camino",
"dr.track.onSite": "En sitio",
"dr.track.assigned": "Asignada",
"dr.track.eta": "minutos para que llegue",
"dr.track.share": "Compartir viaje con alguien",
"dr.track.destination": "Destino",
"dr.track.chat": "Chat",
// delivery
"dr.delivery.arrived": "La grua llego",
"dr.delivery.atLocation": "esta en el lugar",
"dr.delivery.codeInstruction": "Decile este numero al gruero antes de que cargue el auto.",
"dr.delivery.photosTitle": "Fotos antes de cargar",
"dr.delivery.call": "Llamar a",
"dr.delivery.inTransit": "En traslado",
"dr.delivery.kmToShop": "km hasta el taller",
"dr.delivery.loadedAt": "Cargado en",
"dr.delivery.arrivalAt": "Llegada a",
"dr.delivery.estimated": "Estimado",
// review
"dr.review.completed": "Servicio terminado",
"dr.review.atShop": "Tu auto esta en el taller",
"dr.review.howWas": "Como estuvo",
"dr.review.tagFast": "Llego rapido",
"dr.review.tagCareful": "Cuido el auto",
"dr.review.tagFriendly": "Muy amable",
"dr.review.serviceDetail": "Detalle del servicio",
"dr.review.distance": "Traslado",
"dr.review.insurance": "Cubre",
"dr.review.youPay": "Pagas",
"dr.review.send": "Enviar",
"dr.review.downloadReceipt": "Descargar comprobante",
```

Add equivalent English translations in `en.ts`.

- [ ] **Step 4: Create DriverContext**

Create `web/src/contexts/DriverContext.tsx`:

```typescript
import { createContext, useContext, useState, useEffect, useCallback, type ReactNode } from "react";
import { useNavigate, useLocation } from "react-router-dom";
import {
  fetchMyActive,
  fetchMyVehicles,
  type DispatchResponse,
  type UserVehicleResponse,
} from "../api";

interface DriverCtx {
  dispatch: DispatchResponse | null;
  vehicle: UserVehicleResponse | null;
  vehicles: UserVehicleResponse[];
  loading: boolean;
  setDispatch: (d: DispatchResponse | null) => void;
  setVehicle: (v: UserVehicleResponse) => void;
  refreshVehicles: () => Promise<void>;
}

const Ctx = createContext<DriverCtx | null>(null);

const STATUS_ROUTE: Record<string, (id: string) => string> = {
  requested: () => "/request/search",
  offered: () => "/request/search",
  assigned: (id) => `/tracking/${id}`,
  on_route: (id) => `/tracking/${id}`,
  on_site: (id) => `/delivery/${id}`,
  towing: (id) => `/delivery/${id}`,
  delivered: (id) => `/delivery/${id}`,
  entered_shop: (id) => `/review/${id}`,
  exited_shop: (id) => `/review/${id}`,
};

export function DriverProvider({ children }: { children: ReactNode }) {
  const [dispatch, setDispatch] = useState<DispatchResponse | null>(null);
  const [vehicle, setVehicle] = useState<UserVehicleResponse | null>(null);
  const [vehicles, setVehicles] = useState<UserVehicleResponse[]>([]);
  const [loading, setLoading] = useState(true);
  const nav = useNavigate();
  const location = useLocation();

  const refreshVehicles = useCallback(async () => {
    try {
      const v = await fetchMyVehicles();
      setVehicles(v);
      const defaultV = v.find((x) => x.is_default) ?? v[0] ?? null;
      setVehicle(defaultV);
    } catch { /* ignore */ }
  }, []);

  useEffect(() => {
    (async () => {
      try {
        const [active] = await Promise.all([fetchMyActive(), refreshVehicles()]);
        setDispatch(active);
        if (active && location.pathname === "/home") {
          const routeFn = STATUS_ROUTE[active.status];
          if (routeFn) nav(routeFn(active.id), { replace: true });
        }
      } catch { /* ignore */ }
      finally { setLoading(false); }
    })();
  }, []);

  return (
    <Ctx.Provider value={{ dispatch, vehicle, vehicles, loading, setDispatch, setVehicle, refreshVehicles }}>
      {children}
    </Ctx.Provider>
  );
}

export function useDriver(): DriverCtx {
  const ctx = useContext(Ctx);
  if (!ctx) throw new Error("useDriver must be used within DriverProvider");
  return ctx;
}
```

- [ ] **Step 5: Update App.tsx routing**

Add new routes wrapped in `DriverProvider`:

```tsx
import { DriverProvider } from "./contexts/DriverContext";
import DriverHome from "./pages/DriverHome";
import DriverChat from "./pages/DriverChat";
import DriverSearch from "./pages/DriverSearch";
import DriverTracking from "./pages/DriverTracking";
import DriverDelivery from "./pages/DriverDelivery";
import DriverReview from "./pages/DriverReview";

// Inside Routes:
<Route path="/home" element={
  <RoleGuard roles={["driver"]}>
    <DriverProvider>
      <DriverHome />
    </DriverProvider>
  </RoleGuard>
} />
<Route path="/request/chat" element={
  <RoleGuard roles={["driver"]}>
    <DriverProvider>
      <DriverChat />
    </DriverProvider>
  </RoleGuard>
} />
<Route path="/request/search" element={
  <RoleGuard roles={["driver"]}>
    <DriverProvider>
      <DriverSearch />
    </DriverProvider>
  </RoleGuard>
} />
<Route path="/tracking/:id" element={
  <RoleGuard roles={["driver", "dispatcher"]}>
    <DriverProvider>
      <DriverTracking />
    </DriverProvider>
  </RoleGuard>
} />
<Route path="/delivery/:id" element={
  <RoleGuard roles={["driver"]}>
    <DriverProvider>
      <DriverDelivery />
    </DriverProvider>
  </RoleGuard>
} />
<Route path="/review/:id" element={
  <RoleGuard roles={["driver"]}>
    <DriverProvider>
      <DriverReview />
    </DriverProvider>
  </RoleGuard>
} />
```

Update `roleHome()` in `web/src/auth.tsx`:

```typescript
if (r.includes("driver")) return "/home";
```

- [ ] **Step 6: Verify TypeScript compiles**

Run: `cd web && npx tsc --noEmit`

- [ ] **Step 7: Commit**

```bash
git add web/src/api/vehicle.api.ts web/src/api/dispatch.api.ts web/src/api/index.ts web/src/contexts/DriverContext.tsx web/src/App.tsx web/src/auth.tsx web/src/i18n/es.ts web/src/i18n/en.ts
git commit -m "feat: add driver frontend foundation (API, context, routing, i18n)"
```

---

### Task 6: DriverHome + driver.css Base

**Files:**
- Create: `web/src/pages/DriverHome.tsx`
- Create: `web/src/styles/driver.css`
- Modify: `web/src/index.css` (import driver.css)

**Interfaces:**
- Consumes: `useDriver()` from DriverContext, `fetchMyHistory()`, `useLang()`, `useNavigate()`
- Produces: `/home` page component

- [ ] **Step 1: Create driver.css with base styles**

Create `web/src/styles/driver.css` with styles for all driver pages. Use CSS custom properties from `tokens.css`. Mobile-first (320px base). Key class prefixes:

- `.dr-` — shared driver layout
- `.dr-home-` — home page
- `.dr-chat-` — chat page
- `.dr-search-` — search page
- `.dr-track-` — tracking page
- `.dr-delivery-` — delivery page
- `.dr-review-` — review page

Include: status dots (`.dr-dot--green`, `.dr-dot--orange`, `.dr-dot--red`), large KPI text (`.dr-kpi`), progress bar (`.dr-progress`), card styles (`.dr-card`), CTA buttons (`.dr-cta`, `.dr-cta--secondary`), SOS button (`.dr-sos`).

- [ ] **Step 2: Create DriverHome component**

Create `web/src/pages/DriverHome.tsx`:

```tsx
import { useEffect, useState } from "react";
import { useNavigate } from "react-router-dom";
import { useLang } from "../i18n";
import { useDriver } from "../contexts/DriverContext";
import { useAuth } from "../auth";
import { fetchMyHistory, createVehicle, type DispatchResponse, type CreateVehicleBody } from "../api";

export default function DriverHome() {
  const { t } = useLang();
  const nav = useNavigate();
  const { user } = useAuth();
  const { vehicle, vehicles, loading, refreshVehicles } = useDriver();
  const [history, setHistory] = useState<DispatchResponse[]>([]);

  // Vehicle registration form state
  const [showForm, setShowForm] = useState(false);
  const [plate, setPlate] = useState("");
  const [vClass, setVClass] = useState("car");
  const [fuel, setFuel] = useState("nafta");
  const [trans, setTrans] = useState("manual");
  const [saving, setSaving] = useState(false);

  useEffect(() => {
    fetchMyHistory().then(setHistory).catch(() => {});
  }, []);

  async function handleAddVehicle() {
    setSaving(true);
    try {
      await createVehicle({ plate, vehicle_class: vClass, fuel, transmission: trans });
      await refreshVehicles();
      setShowForm(false);
    } catch { /* toast error */ }
    finally { setSaving(false); }
  }

  const greeting = user?.userId ? `${t("dr.greeting")}` : "";

  return (
    <div className="dr-page dr-home">
      <header className="dr-header">
        <span className="dr-logo">REMO</span>
        <button className="dr-sos">{t("dr.sos")}</button>
      </header>

      <main className="dr-home-main">
        <p className="dr-home-greeting">{greeting}</p>
        <h1 className="dr-home-headline">{t("dr.needTow")}</h1>

        {vehicle ? (
          <div className="dr-home-vehicle-card">
            <div className="dr-home-vehicle-info">
              <strong>{vehicle.vehicle_class}</strong>
              <span>{vehicle.plate} . {vehicle.fuel} . {vehicle.transmission}</span>
            </div>
            <button className="dr-home-vehicle-change" onClick={() => setShowForm(true)}>
              {t("dr.change")}
            </button>
          </div>
        ) : (
          <div className="dr-home-no-vehicle">
            <p>{t("dr.noVehicle")}</p>
            <button className="dr-cta--secondary" onClick={() => setShowForm(true)}>
              {t("dr.addVehicle")}
            </button>
          </div>
        )}

        {showForm && (
          <div className="dr-home-vehicle-form">
            <input value={plate} onChange={(e) => setPlate(e.target.value)} placeholder="Patente" />
            <select value={vClass} onChange={(e) => setVClass(e.target.value)}>
              <option value="car">Auto</option>
              <option value="motorcycle">Moto</option>
              <option value="suv">SUV</option>
              <option value="truck">Camioneta</option>
            </select>
            <select value={fuel} onChange={(e) => setFuel(e.target.value)}>
              <option value="nafta">Nafta</option>
              <option value="diesel">Diesel</option>
              <option value="electric">Electrico</option>
            </select>
            <select value={trans} onChange={(e) => setTrans(e.target.value)}>
              <option value="manual">Manual</option>
              <option value="automatic">Automatico</option>
            </select>
            <button className="dr-cta" onClick={handleAddVehicle} disabled={saving || !plate}>
              {t("dr.addVehicle")}
            </button>
          </div>
        )}

        <div className="dr-home-actions">
          <button className="dr-cta dr-home-cta-main" onClick={() => nav("/request/chat")}>
            {t("dr.requestNow")}
          </button>
          <button className="dr-cta--secondary" onClick={() => nav("/request/chat?mode=free")}>
            {t("dr.talkToRemo")}
          </button>
        </div>

        {history.length > 0 && (
          <section className="dr-home-history">
            <h2>{t("dr.previousServices")}</h2>
            {history.map((h) => (
              <div key={h.id} className="dr-home-history-item">
                <span className="dr-home-history-location">
                  {h.incident_lat?.toFixed(2)}, {h.incident_lon?.toFixed(2)}
                </span>
                <span className="dr-home-history-date">
                  {new Date(h.dttm_created).toLocaleDateString("es-AR", { day: "2-digit", month: "short", year: "numeric" })}
                </span>
              </div>
            ))}
          </section>
        )}
      </main>
    </div>
  );
}
```

- [ ] **Step 3: Import driver.css**

Add to `web/src/index.css` or import directly in App.tsx:

```css
@import "./styles/driver.css";
```

- [ ] **Step 4: Verify compilation**

Run: `cd web && npx tsc --noEmit`

- [ ] **Step 5: Commit**

```bash
git add web/src/pages/DriverHome.tsx web/src/styles/driver.css web/src/index.css
git commit -m "feat: add DriverHome page with vehicle card + history"
```

---

### Task 7: DriverChat

**Files:**
- Create: `web/src/pages/DriverChat.tsx`

**Interfaces:**
- Consumes: `useDriver()`, `intakeRequest()`, `createDispatch()`, `useLang()`, GPS geolocation
- Produces: `/request/chat` page — creates dispatch and navigates to `/request/search`

- [ ] **Step 1: Create DriverChat component**

Create `web/src/pages/DriverChat.tsx`. Structure:

- State: `messages[]` (array of `{ role: "user" | "assistant", text: string }`), `conversationId`, `serviceRequest`, `streaming`, `locationConfirmed`, `gpsCoords`
- On mount: request GPS, build initial assistant greeting from context (vehicle + location)
- Quick reply buttons rendered below initial message
- Input bar at bottom: text + camera + send
- On send: call `intakeRequest()` streaming, append assistant messages
- On complete: show "Pedir la grua" button
- On confirm: call `createDispatch(serviceRequest)`, `setDispatch(result)`, navigate to `/request/search`
- Photo handling: reuse `compressImage` from existing RequestTow.tsx

Key logic extracted from `RequestTow.tsx` lines 280-340 (intake handling) and 310-340 (confirm/dispatch), adapted to use `useDriver()` context instead of local state.

~200 lines.

- [ ] **Step 2: Verify and commit**

Run: `cd web && npx tsc --noEmit`

```bash
git add web/src/pages/DriverChat.tsx
git commit -m "feat: add DriverChat page with conversational AI intake"
```

---

### Task 8: DriverSearch

**Files:**
- Create: `web/src/pages/DriverSearch.tsx`

**Interfaces:**
- Consumes: `useDriver()`, `fetchOffersStatus()`, `fetchDispatch()`, `transitionDispatch()`, `useLang()`
- Produces: `/request/search` page — polls offers, navigates to `/tracking/:id` on accept

- [ ] **Step 1: Create DriverSearch component**

Create `web/src/pages/DriverSearch.tsx`. Structure:

- Gets `dispatch` from `useDriver()`
- Polls `fetchOffersStatus(dispatch.id)` every 5s to get operator list with statuses
- Polls `fetchDispatch(dispatch.id)` every 5s to detect status change to `assigned`
- Renders: status dot, title with count, operator list, meanwhile tip, cancel button
- On `assigned`: update context dispatch, navigate to `/tracking/:id`
- Cancel: call `transitionDispatch(id, "cancelled")`, navigate to `/home`

~180 lines.

- [ ] **Step 2: Verify and commit**

Run: `cd web && npx tsc --noEmit`

```bash
git add web/src/pages/DriverSearch.tsx
git commit -m "feat: add DriverSearch page with offer status polling"
```

---

### Task 9: DriverTracking

**Files:**
- Create: `web/src/pages/DriverTracking.tsx`

**Interfaces:**
- Consumes: `useDriver()`, `fetchDispatch()`, `fleetPositionsUrl()`, Leaflet/LiveMap, `useLang()`
- Produces: `/tracking/:id` page — live map + ETA + progress bar

- [ ] **Step 1: Create DriverTracking component**

Create `web/src/pages/DriverTracking.tsx`. Structure:

- Uses `useParams()` to get dispatch ID
- Polls `fetchDispatch(id)` every 5s for status updates
- LiveMap component filtered to show only `assigned_unit_id`
- 3-step progress bar: ASIGNADA / EN CAMINO / EN SITIO — active step based on `dispatch.status`
- Operator card: `dispatch.assigned_operator_name`, `dispatch.assigned_unit_tow_type`, `dispatch.assigned_unit_plate`
- Call button: `tel:` link (use `assigned_operator_email` as phone placeholder for now)
- When status changes to `on_site` or `delivered`: navigate to `/delivery/:id`

~200 lines.

- [ ] **Step 2: Verify and commit**

Run: `cd web && npx tsc --noEmit`

```bash
git add web/src/pages/DriverTracking.tsx
git commit -m "feat: add DriverTracking page with live map + progress bar"
```

---

### Task 10: DriverDelivery

**Files:**
- Create: `web/src/pages/DriverDelivery.tsx`

**Interfaces:**
- Consumes: `useDriver()`, `fetchDispatch()`, `useLang()`
- Produces: `/delivery/:id` page — delivery code + transit view

- [ ] **Step 1: Create DriverDelivery component**

Create `web/src/pages/DriverDelivery.tsx`. Structure:

- Uses `useParams()` to get dispatch ID
- Polls `fetchDispatch(id)` every 5s
- Two views based on `dispatch.status`:
  - `on_site` / `delivered`: "LA GRUA LLEGO" — delivery code display (4 digits from `dispatch.delivery_code`), photos grid (from `dispatch.photos`), call button
  - `towing`: "EN TRASLADO" — km to destination, timeline (origin with timestamp, destination with estimate), shop card
- When status → `entered_shop` / `exited_shop`: navigate to `/review/:id`

~220 lines.

- [ ] **Step 2: Verify and commit**

Run: `cd web && npx tsc --noEmit`

```bash
git add web/src/pages/DriverDelivery.tsx
git commit -m "feat: add DriverDelivery page with delivery code + transit timeline"
```

---

### Task 11: DriverReview

**Files:**
- Create: `web/src/pages/DriverReview.tsx`

**Interfaces:**
- Consumes: `useDriver()`, `fetchDispatch()`, `createReview()`, `useLang()`
- Produces: `/review/:id` page — star rating + tags + cost summary

- [ ] **Step 1: Create DriverReview component**

Create `web/src/pages/DriverReview.tsx`. Structure:

- Uses `useParams()` to get dispatch ID
- State: `score` (1-5), `tags` (string[]), `sending`
- Status dot green + "SERVICIO TERMINADO"
- Title: "Tu auto esta en el taller"
- Star rating: 5 clickable stars
- Tag pills: "Llego rapido", "Cuido el auto", "Muy amable" (toggleable)
- Cost summary section: distance, insurance coverage, total (V1: placeholder from dispatch data)
- Submit: `createReview({ dispatch_id, score, tags })`, navigate to `/home`
- "Descargar comprobante" link (placeholder for V2)

~150 lines.

- [ ] **Step 2: Verify and commit**

Run: `cd web && npx tsc --noEmit`

```bash
git add web/src/pages/DriverReview.tsx
git commit -m "feat: add DriverReview page with star rating + tags"
```

- [ ] **Step 3: Final full test**

Run: `cargo test && cd web && npx tsc --noEmit`

All backend tests pass, frontend compiles clean.

```bash
git add -A
git commit -m "chore: driver app redesign complete — 6 pages + context + backend"
```
