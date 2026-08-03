# Role-Based Authorization Middleware — Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Protect every API endpoint with compile-time role checks and real-time DB verification, so revoked roles are rejected immediately.

**Architecture:** A generic Axum extractor `RequireRole<P>` wraps the existing `AuthUser` extractor and adds two checks: (1) JWT roles match the policy's allowed list, (2) roles are confirmed against the `user_role` DB table. Each controller handler switches from `AuthUser` to `RequireRole<Policy>` in its signature — if the extractor is missing, the code won't compile.

**Tech Stack:** Rust, Axum (extractors + Extension), async-trait, SQLx (Postgres), mockall (testing)

## Global Constraints

- Rust edition 2021, same dependencies already in Cargo.toml — no new crates
- Follow existing file conventions: module doc comment, `// End of File` marker, `#[cfg(test)] mod tests` block
- All new code must have unit tests following the existing `Scenario / Expectation` doc-comment pattern
- `AppError::Forbidden` for role failures (403), `AppError::Unauthorized` for auth failures (401)

---

### Task 1: Create `RequireRole<P>` extractor with `RolePolicy` trait and policy structs

**Files:**
- Create: `src/core/require_role.rs`
- Modify: `src/core/mod.rs:1-9` (add module declaration)

**Interfaces:**
- Consumes: `AuthUser` extractor from `src/core/auth_user.rs`, `DynUserRepository` from `src/repositories/user_repository.rs` (via `Extension`), `Role` enum, `AccessScope`, `AppError`
- Produces:
  - `pub trait RolePolicy: Send + Sync + 'static { const ALLOWED_ROLES: &'static [Role]; }`
  - `pub struct RequireRole<P: RolePolicy> { pub user_id: Uuid, pub roles: Vec<Role>, _policy: PhantomData<P> }`
  - `impl<P: RolePolicy> RequireRole<P> { pub fn access_scope(&self) -> AccessScope }`
  - `impl<P: RolePolicy> RequireRole<P> { pub fn as_auth_user(&self) -> AuthUser }` — for backward compat with `dispatch_service::transition`
  - Policy structs: `AnyAuthenticated`, `OnlyDispatcher`, `DriverOrDispatcher`, `OnlyTowOperator`, `OperationalStaff`, `TowOperatorOrDispatcher`

- [ ] **Step 1: Write the failing test — correct role + DB match succeeds**

In `src/core/require_role.rs`, add the test module:

```rust
#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::auth_user::AuthState;
    use crate::core::jwt::issue_token;
    use crate::enums::role_enum::Role;
    use crate::models::user_models::UserRole;
    use crate::repositories::user_repository::MockUserRepository;
    use axum::http::Request;
    use axum::http::header::AUTHORIZATION;
    use axum::Extension;
    use axum::extract::FromRequestParts;
    use chrono::Utc;
    use std::sync::Arc;
    use uuid::Uuid;

    const STUB_SECRET: &str = "test-secret-value";

    fn make_role(user_id: Uuid, role: Role) -> UserRole {
        UserRole {
            id: Uuid::new_v4(),
            user_id,
            role,
            scope_id: None,
            valid_from: Utc::now(),
            valid_to: None,
        }
    }

    fn parts_with(token: Option<String>, repo: Arc<dyn crate::repositories::user_repository::UserRepository>) -> axum::http::request::Parts {
        let mut builder = Request::builder().uri("/");
        if let Some(t) = token {
            builder = builder.header(AUTHORIZATION, format!("Bearer {t}"));
        }
        let mut request = builder.body(()).unwrap();
        request.extensions_mut().insert(Arc::new(AuthState {
            jwt_secret: STUB_SECRET.to_string(),
        }));
        request.extensions_mut().insert(repo as DynUserRepository);
        request.into_parts().0
    }

    /// Scenario:
    /// A dispatcher token hits a DriverOrDispatcher-guarded endpoint, and the DB confirms the role
    /// Expectation:
    /// The extractor succeeds and exposes the user_id and verified roles
    #[tokio::test]
    async fn when_jwt_role_matches_policy_and_db_confirms_should_succeed() {
        let user_id = Uuid::new_v4();
        let token = issue_token(STUB_SECRET, 3600, user_id, &[Role::Dispatcher]).unwrap();

        let mut repo = MockUserRepository::new();
        let uid = user_id;
        repo.expect_find_roles()
            .withf(move |id| *id == uid)
            .return_once(move |uid| Ok(vec![make_role(uid, Role::Dispatcher)]));

        let mut parts = parts_with(Some(token), Arc::new(repo));
        let result = RequireRole::<DriverOrDispatcher>::from_request_parts(&mut parts, &()).await;

        assert!(result.is_ok());
        let guard = result.unwrap();
        assert_eq!(user_id, guard.user_id);
        assert!(guard.roles.contains(&Role::Dispatcher));
    }
}
```

- [ ] **Step 2: Write the failing test — wrong role for policy returns 403**

```rust
    /// Scenario:
    /// A driver token hits an OnlyDispatcher-guarded endpoint
    /// Expectation:
    /// The extractor rejects with Forbidden
    #[tokio::test]
    async fn when_jwt_role_not_in_policy_should_return_forbidden() {
        let user_id = Uuid::new_v4();
        let token = issue_token(STUB_SECRET, 3600, user_id, &[Role::Driver]).unwrap();

        let repo = MockUserRepository::new(); // find_roles never called
        let mut parts = parts_with(Some(token), Arc::new(repo));
        let result = RequireRole::<OnlyDispatcher>::from_request_parts(&mut parts, &()).await;

        assert!(matches!(result, Err(AppError::Forbidden(_))));
    }
```

- [ ] **Step 3: Write the failing test — role revoked in DB returns 403**

```rust
    /// Scenario:
    /// A dispatcher token hits a DriverOrDispatcher endpoint, but DB has no roles for the user
    /// Expectation:
    /// The extractor rejects with Forbidden (role revoked)
    #[tokio::test]
    async fn when_role_revoked_in_db_should_return_forbidden() {
        let user_id = Uuid::new_v4();
        let token = issue_token(STUB_SECRET, 3600, user_id, &[Role::Dispatcher]).unwrap();

        let mut repo = MockUserRepository::new();
        repo.expect_find_roles()
            .return_once(|_| Ok(vec![])); // no roles in DB

        let mut parts = parts_with(Some(token), Arc::new(repo));
        let result = RequireRole::<DriverOrDispatcher>::from_request_parts(&mut parts, &()).await;

        assert!(matches!(result, Err(AppError::Forbidden(_))));
    }
```

- [ ] **Step 4: Write the failing test — access_scope derivation**

```rust
    /// Scenario:
    /// A dispatcher and a driver pass through RequireRole
    /// Expectation:
    /// Dispatcher maps to Unrestricted, driver maps to Driver scope
    #[tokio::test]
    async fn when_deriving_access_scope_should_match_role() {
        let user_id = Uuid::new_v4();

        // dispatcher → Unrestricted
        let token = issue_token(STUB_SECRET, 3600, user_id, &[Role::Dispatcher]).unwrap();
        let mut repo = MockUserRepository::new();
        repo.expect_find_roles()
            .return_once(move |uid| Ok(vec![make_role(uid, Role::Dispatcher)]));
        let mut parts = parts_with(Some(token), Arc::new(repo));
        let guard = RequireRole::<AnyAuthenticated>::from_request_parts(&mut parts, &()).await.unwrap();
        assert_eq!(AccessScope::Unrestricted, guard.access_scope());

        // driver → Driver { user_id }
        let token = issue_token(STUB_SECRET, 3600, user_id, &[Role::Driver]).unwrap();
        let mut repo = MockUserRepository::new();
        repo.expect_find_roles()
            .return_once(move |uid| Ok(vec![make_role(uid, Role::Driver)]));
        let mut parts = parts_with(Some(token), Arc::new(repo));
        let guard = RequireRole::<AnyAuthenticated>::from_request_parts(&mut parts, &()).await.unwrap();
        assert_eq!(AccessScope::Driver { user_id }, guard.access_scope());
    }
```

- [ ] **Step 5: Run tests to verify they fail**

Run: `cargo test --lib core::require_role -- --nocapture`
Expected: compilation error — `RequireRole`, `RolePolicy`, policy structs do not exist yet.

- [ ] **Step 6: Implement `RolePolicy` trait, policy structs, and `RequireRole<P>` extractor**

Create `src/core/require_role.rs`:

```rust
//! src/core/require_role.rs
//! Generic extractor that enforces role-based access with DB verification.

use std::marker::PhantomData;
use std::sync::Arc;

use async_trait::async_trait;
use axum::Extension;
use axum::extract::FromRequestParts;
use axum::http::request::Parts;
use uuid::Uuid;

use crate::core::access_scope::AccessScope;
use crate::core::auth_user::AuthUser;
use crate::core::errors::AppError;
use crate::enums::role_enum::Role;
use crate::repositories::user_repository::DynUserRepository;

/// Compile-time policy: which roles may access an endpoint.
pub trait RolePolicy: Send + Sync + 'static {
    /// The roles allowed by this policy.
    const ALLOWED_ROLES: &'static [Role];
}

/// Axum extractor that validates the caller's JWT roles against a [`RolePolicy`],
/// then confirms the roles still exist in the database.
pub struct RequireRole<P: RolePolicy> {
    /// The authenticated user's id.
    pub user_id: Uuid,
    /// Roles verified against the database (intersection of JWT roles, policy, and DB).
    pub roles: Vec<Role>,
    _policy: PhantomData<P>,
}

impl<P: RolePolicy> RequireRole<P> {
    /// Derives the caller's data-access scope from DB-verified roles.
    #[must_use]
    pub fn access_scope(&self) -> AccessScope {
        let operational = self
            .roles
            .iter()
            .any(|role| matches!(role, Role::Dispatcher | Role::TowOperator | Role::ShopStaff));
        match operational {
            true => AccessScope::Unrestricted,
            false => AccessScope::Driver {
                user_id: self.user_id,
            },
        }
    }

    /// Returns an [`AuthUser`] for backward compatibility with services that accept `&AuthUser`.
    #[must_use]
    pub fn as_auth_user(&self) -> AuthUser {
        AuthUser {
            user_id: self.user_id,
            roles: self.roles.clone(),
        }
    }
}

#[async_trait]
impl<S, P> FromRequestParts<S> for RequireRole<P>
where
    S: Send + Sync,
    P: RolePolicy,
{
    type Rejection = AppError;

    async fn from_request_parts(parts: &mut Parts, state: &S) -> Result<Self, Self::Rejection> {
        // Step 1: extract the authenticated user from the JWT (reuses existing AuthUser extractor)
        let auth = AuthUser::from_request_parts(parts, state).await?;

        // Step 2: check that at least one JWT role is in the policy's allowed list
        let jwt_allowed: Vec<Role> = auth
            .roles
            .iter()
            .filter(|r| P::ALLOWED_ROLES.contains(r))
            .copied()
            .collect();
        if jwt_allowed.is_empty() {
            return Err(AppError::Forbidden("insufficient role".to_string()));
        }

        // Step 3: verify roles against the database
        let repo = match Extension::<DynUserRepository>::from_request_parts(parts, state).await {
            Ok(Extension(repo)) => repo,
            Err(_) => {
                return Err(AppError::Internal(
                    "user repository not configured".to_string(),
                ));
            }
        };
        let db_grants = match repo.find_roles(auth.user_id).await {
            Ok(grants) => grants,
            Err(e) => return Err(e),
        };
        let db_roles: Vec<Role> = db_grants.iter().map(|g| g.role).collect();

        // Step 4: intersect JWT-allowed roles with DB roles
        let verified: Vec<Role> = jwt_allowed
            .into_iter()
            .filter(|r| db_roles.contains(r))
            .collect();
        if verified.is_empty() {
            return Err(AppError::Forbidden("role revoked".to_string()));
        }

        Ok(RequireRole {
            user_id: auth.user_id,
            roles: verified,
            _policy: PhantomData,
        })
    }
}

// ─── Policies ─────────────────────────────────────────────────────────────────

/// Any authenticated user with a valid role. Used for endpoints like `GET /auth/me`.
pub struct AnyAuthenticated;
impl RolePolicy for AnyAuthenticated {
    const ALLOWED_ROLES: &'static [Role] = &[
        Role::Driver,
        Role::TowOperator,
        Role::ShopStaff,
        Role::Dispatcher,
    ];
}

/// Only dispatchers. Used for `GET /dispatches/:id/candidates`.
pub struct OnlyDispatcher;
impl RolePolicy for OnlyDispatcher {
    const ALLOWED_ROLES: &'static [Role] = &[Role::Dispatcher];
}

/// Drivers or dispatchers. Used for dispatch CRUD, transitions, events.
pub struct DriverOrDispatcher;
impl RolePolicy for DriverOrDispatcher {
    const ALLOWED_ROLES: &'static [Role] = &[Role::Driver, Role::Dispatcher];
}

/// Only tow operators. Used for future `/my-services` endpoints.
pub struct OnlyTowOperator;
impl RolePolicy for OnlyTowOperator {
    const ALLOWED_ROLES: &'static [Role] = &[Role::TowOperator];
}

/// Dispatchers, tow operators, and shop staff. Used for `GET /tow-units`.
pub struct OperationalStaff;
impl RolePolicy for OperationalStaff {
    const ALLOWED_ROLES: &'static [Role] = &[Role::Dispatcher, Role::TowOperator, Role::ShopStaff];
}

/// Tow operators or dispatchers. Used for `POST /tow-units`.
pub struct TowOperatorOrDispatcher;
impl RolePolicy for TowOperatorOrDispatcher {
    const ALLOWED_ROLES: &'static [Role] = &[Role::TowOperator, Role::Dispatcher];
}

// End of File
```

- [ ] **Step 7: Register the module in `src/core/mod.rs`**

Add `pub mod require_role;` after the `pub mod auth_user;` line:

```rust
pub mod require_role;
```

- [ ] **Step 8: Run tests to verify they pass**

Run: `cargo test --lib core::require_role -- --nocapture`
Expected: all 4 tests PASS.

- [ ] **Step 9: Commit**

```bash
git add src/core/require_role.rs src/core/mod.rs
git commit -m "feat(auth): add RequireRole<P> extractor with DB verification"
```

---

### Task 2: Inject `DynUserRepository` into the router and switch controllers to `RequireRole`

**Files:**
- Modify: `src/main.rs:1-130` (add Extension for DynUserRepository)
- Modify: `src/controllers/auth_controller.rs:91-99` (switch `me` handler from `AuthUser` to `RequireRole<AnyAuthenticated>`)
- Modify: `src/controllers/dispatch_controller.rs:48-136` (switch all handlers from `AuthUser` to `RequireRole<DriverOrDispatcher>`)
- Modify: `src/controllers/matching_controller.rs:36-46` (switch from `AuthUser` to `RequireRole<OnlyDispatcher>`)
- Modify: `src/controllers/tow_unit_controller.rs:34-55` (switch from `AuthUser` + manual check to `RequireRole<TowOperatorOrDispatcher>`)

**Interfaces:**
- Consumes: `RequireRole<P>`, all policy structs from Task 1, `DynUserRepository`, `PgUserRepository`
- Produces: Updated handler signatures — the extractor now enforces roles at the framework level

- [ ] **Step 1: Add `DynUserRepository` Extension to `main.rs`**

In `src/main.rs`, add the import and inject the repo:

Add to imports:
```rust
use remo::repositories::user_repository::{DynUserRepository, PgUserRepository};
```

After `let pool = ...` and before building services, add:
```rust
let user_repo: DynUserRepository = Arc::new(PgUserRepository::new(pool.clone()));
```

After the `.layer(Extension(Arc::new(AuthState { ... })))` line, add:
```rust
.layer(Extension(user_repo))
```

- [ ] **Step 2: Switch `auth_controller::me` to `RequireRole<AnyAuthenticated>`**

In `src/controllers/auth_controller.rs`, update the `me` handler:

Replace:
```rust
use crate::core::{auth_user::AuthUser, errors::AppError},
```
With:
```rust
use crate::core::{errors::AppError, require_role::{AnyAuthenticated, RequireRole}},
```

Replace the `me` function signature:
```rust
pub async fn me(
    State(auth): State<DynAuthService>,
    user: AuthUser,
) -> Result<Json<UserResponse>, AppError> {
    match auth.me(user.user_id).await {
```
With:
```rust
pub async fn me(
    State(auth): State<DynAuthService>,
    guard: RequireRole<AnyAuthenticated>,
) -> Result<Json<UserResponse>, AppError> {
    match auth.me(guard.user_id).await {
```

- [ ] **Step 3: Switch `dispatch_controller` handlers to `RequireRole<DriverOrDispatcher>`**

In `src/controllers/dispatch_controller.rs`, update imports:

Replace:
```rust
use crate::core::{auth_user::AuthUser, errors::AppError},
```
With:
```rust
use crate::core::{errors::AppError, require_role::{DriverOrDispatcher, RequireRole}},
```

Update `create_dispatch`:
```rust
pub async fn create_dispatch(
    State(dispatch): State<DynDispatchService>,
    guard: RequireRole<DriverOrDispatcher>,
    Json(request): Json<CreateDispatchRequest>,
) -> Result<(StatusCode, Json<DispatchResponse>), AppError> {
    let scope = guard.access_scope();
    match dispatch.create_dispatch(&request, &scope).await {
```

Update `get_dispatch`:
```rust
pub async fn get_dispatch(
    State(dispatch): State<DynDispatchService>,
    guard: RequireRole<DriverOrDispatcher>,
    Path(id): Path<Uuid>,
) -> Result<Json<DispatchResponse>, AppError> {
    let scope = guard.access_scope();
    match dispatch.get_dispatch(&scope, id).await {
```

Update `transition_dispatch`:
```rust
pub async fn transition_dispatch(
    State(dispatch): State<DynDispatchService>,
    guard: RequireRole<DriverOrDispatcher>,
    Path(id): Path<Uuid>,
    Json(request): Json<TransitionRequest>,
) -> Result<Json<DispatchResponse>, AppError> {
    let auth = guard.as_auth_user();
    match dispatch.transition(&auth, id, &request).await {
```

Update `list_dispatch_events`:
```rust
pub async fn list_dispatch_events(
    State(dispatch): State<DynDispatchService>,
    guard: RequireRole<DriverOrDispatcher>,
    Path(id): Path<Uuid>,
) -> Result<Json<Vec<DispatchEventResponse>>, AppError> {
    let scope = guard.access_scope();
    match dispatch.list_events(&scope, id).await {
```

- [ ] **Step 4: Switch `matching_controller` to `RequireRole<OnlyDispatcher>`**

In `src/controllers/matching_controller.rs`, update imports:

Replace:
```rust
use crate::core::{auth_user::AuthUser, errors::AppError},
```
With:
```rust
use crate::core::{errors::AppError, require_role::{OnlyDispatcher, RequireRole}},
```

Update `list_candidates`:
```rust
pub async fn list_candidates(
    State(matching): State<DynMatchingService>,
    guard: RequireRole<OnlyDispatcher>,
    Path(id): Path<Uuid>,
) -> Result<Json<Vec<CandidateResponse>>, AppError> {
    let scope = guard.access_scope();
    match matching.candidates(&scope, id).await {
```

- [ ] **Step 5: Switch `tow_unit_controller` to `RequireRole<TowOperatorOrDispatcher>`**

In `src/controllers/tow_unit_controller.rs`, update imports:

Replace:
```rust
use crate::core::{auth_user::AuthUser, errors::AppError},
```
With:
```rust
use crate::core::{errors::AppError, require_role::{RequireRole, TowOperatorOrDispatcher}},
```

Remove the `use crate::enums::role_enum::Role;` import (no longer needed).

Replace the entire `register_tow_unit` function:
```rust
pub async fn register_tow_unit(
    State(service): State<DynTowUnitService>,
    _guard: RequireRole<TowOperatorOrDispatcher>,
    Json(request): Json<CreateTowUnitRequest>,
) -> Result<(StatusCode, Json<TowUnitResponse>), AppError> {
    match service.register(&request).await {
        Ok(response) => Ok((StatusCode::CREATED, Json(response))),
        Err(e) => Err(e),
    }
}
```

The manual role check (`auth.roles.iter().any(...)`) is removed — the extractor handles it.

- [ ] **Step 6: Verify compilation**

Run: `cargo check`
Expected: compiles with no errors.

- [ ] **Step 7: Commit**

```bash
git add src/main.rs src/controllers/auth_controller.rs src/controllers/dispatch_controller.rs src/controllers/matching_controller.rs src/controllers/tow_unit_controller.rs
git commit -m "feat(auth): switch all controllers to RequireRole<P> extractors"
```

---

### Task 3: Update controller unit tests and integration tests

**Files:**
- Modify: `src/controllers/dispatch_controller.rs` (tests section ~142-330)
- Modify: `src/controllers/matching_controller.rs` (tests section ~52-101)
- Modify: `src/controllers/tow_unit_controller.rs` (tests section ~60-166)
- Modify: `tests/auth_it.rs:1-290` (add role-based rejection tests, inject FakeUserRepository as Extension)

**Interfaces:**
- Consumes: `RequireRole<P>`, policy structs, `DynUserRepository`, `FakeUserRepository`
- Produces: passing test suite with new role-rejection coverage

- [ ] **Step 1: Update dispatch_controller tests**

The controller unit tests construct `AuthUser` directly and pass it to handlers. Since handlers now take `RequireRole<P>` (which is an extractor, not directly constructable), these tests need to keep using `AuthUser` by calling the handler functions with the old approach — but the handlers no longer accept `AuthUser`.

The cleanest approach: controller unit tests that call handlers directly can't easily construct `RequireRole` (it requires `FromRequestParts`). Instead, keep these tests testing the handler logic by making `RequireRole` constructable in test cfg:

Add to `src/core/require_role.rs`, inside the `impl<P: RolePolicy> RequireRole<P>` block:

```rust
    /// Creates a `RequireRole` directly for unit testing (no JWT/DB).
    #[cfg(test)]
    #[must_use]
    pub fn stub(user_id: Uuid, roles: Vec<Role>) -> Self {
        Self {
            user_id,
            roles,
            _policy: PhantomData,
        }
    }
```

Then update `src/controllers/dispatch_controller.rs` tests — replace `stub_auth()`:

```rust
    use crate::core::require_role::{DriverOrDispatcher, RequireRole};

    fn stub_auth() -> RequireRole<DriverOrDispatcher> {
        RequireRole::stub(Uuid::new_v4(), vec![Role::Dispatcher])
    }
```

And add `use crate::enums::role_enum::Role;` to the test imports.

- [ ] **Step 2: Update matching_controller tests**

In `src/controllers/matching_controller.rs` tests:

```rust
    use crate::core::require_role::{OnlyDispatcher, RequireRole};
    use crate::enums::role_enum::Role;

    fn stub_auth() -> RequireRole<OnlyDispatcher> {
        RequireRole::stub(Uuid::new_v4(), vec![Role::Dispatcher])
    }
```

- [ ] **Step 3: Update tow_unit_controller tests**

In `src/controllers/tow_unit_controller.rs` tests, update the `stub_auth` helper:

```rust
    use crate::core::require_role::{RequireRole, TowOperatorOrDispatcher};

    fn stub_auth(role: Role) -> RequireRole<TowOperatorOrDispatcher> {
        RequireRole::stub(Uuid::new_v4(), vec![role])
    }
```

Update the test for driver forbidden — since the extractor now blocks this before the handler, the driver-forbidden test should be removed from the controller unit tests (it's now tested at the extractor level in Task 1). Remove `when_driver_registers_unit_should_return_forbidden`.

- [ ] **Step 4: Update integration tests — inject `DynUserRepository` as Extension**

In `tests/auth_it.rs`, the `app()` function needs to inject the `FakeUserRepository` as a `DynUserRepository` Extension so `RequireRole` can access it:

Update imports to add:
```rust
use remo::repositories::user_repository::DynUserRepository;
```

Update the `app()` function — share the `FakeUserRepository` as both the auth service's repo and the Extension:

```rust
fn app() -> Router {
    let user_repo: DynUserRepository = Arc::new(FakeUserRepository::default());
    let auth: DynAuthService = Arc::new(AuthService::new(
        user_repo.clone(),
        STUB_SECRET.to_string(),
        3600,
    ));
    let dispatch: DynDispatchService = Arc::new(DispatchService::new(
        Arc::new(UnusedDispatchRepository),
        Arc::new(UnusedVehicleRepository),
    ));
    Router::new()
        .nest(
            PATH_API_V1,
            dispatch_controller::router().with_state(dispatch),
        )
        .nest(PATH_API_V1_AUTH, auth_controller::router().with_state(auth))
        .layer(Extension(user_repo))
        .layer(Extension(Arc::new(AuthState {
            jwt_secret: STUB_SECRET.to_string(),
        })))
}
```

- [ ] **Step 5: Add integration test — driver calling dispatcher-only endpoint returns 403**

Add to `tests/auth_it.rs`:

```rust
/// Scenario:
/// A driver token hits the candidates endpoint (dispatcher-only)
/// Expectation:
/// The response is 403 Forbidden
#[tokio::test]
async fn when_driver_calls_dispatcher_endpoint_should_return_forbidden() {
    let app = app();
    post_json(&app, PATH_API_V1_AUTH_REGISTER, STUB_REGISTER_JSON).await;
    let logged_in = post_json(&app, PATH_API_V1_AUTH_LOGIN, STUB_LOGIN_JSON).await;
    let token = json_body(logged_in).await["token"]
        .as_str()
        .unwrap()
        .to_string();

    let response = app
        .oneshot(
            Request::builder()
                .method("GET")
                .uri(format!("{}/dispatches/{}/candidates", PATH_API_V1, Uuid::new_v4()))
                .header(STUB_AUTHORIZATION, format!("Bearer {token}"))
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();

    assert_eq!(StatusCode::FORBIDDEN, response.status());
}
```

- [ ] **Step 6: Add integration test — driver calling dispatch endpoint succeeds (correct role)**

Add to `tests/auth_it.rs`:

```rust
/// Scenario:
/// A driver token hits a dispatch endpoint (driver is allowed)
/// Expectation:
/// The response is NOT 401 or 403 (the role check passes; a 404 from the stub repo is expected)
#[tokio::test]
async fn when_driver_calls_dispatch_endpoint_should_pass_role_check() {
    let app = app();
    post_json(&app, PATH_API_V1_AUTH_REGISTER, STUB_REGISTER_JSON).await;
    let logged_in = post_json(&app, PATH_API_V1_AUTH_LOGIN, STUB_LOGIN_JSON).await;
    let token = json_body(logged_in).await["token"]
        .as_str()
        .unwrap()
        .to_string();

    let response = app
        .oneshot(
            Request::builder()
                .method("GET")
                .uri(format!("{}/dispatches/{}", PATH_API_V1, Uuid::new_v4()))
                .header(STUB_AUTHORIZATION, format!("Bearer {token}"))
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();

    // Should NOT be 401 or 403 — the role check passed.
    // The stub dispatch repo returns 500, which is fine — we're testing auth, not dispatch.
    assert_ne!(StatusCode::UNAUTHORIZED, response.status());
    assert_ne!(StatusCode::FORBIDDEN, response.status());
}
```

- [ ] **Step 7: Run all tests**

Run: `cargo test -- --nocapture`
Expected: all tests PASS (unit + integration).

- [ ] **Step 8: Commit**

```bash
git add src/core/require_role.rs src/controllers/ tests/auth_it.rs
git commit -m "test(auth): update controller and integration tests for RequireRole"
```
