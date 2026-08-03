# Role-Based Authorization Middleware — Design Spec

**Date:** 2026-08-03
**Branch:** `feat/role-based-views`
**Status:** Approved

## Problem

All authenticated endpoints accept any valid JWT regardless of the user's role. A driver can call dispatcher-only endpoints, and a revoked role in the DB is ignored until the JWT expires. The frontend `RoleGuard` is UX only — not security.

## Solution

A generic Axum extractor `RequireRole<P>` that:

1. Extracts `AuthUser` from the JWT (existing logic).
2. Checks the JWT roles against a compile-time policy `P` (allowed roles list).
3. Verifies the roles against the `user_role` table in the database (DB check).
4. Returns 403 Forbidden if either check fails.

## Architecture

```
Request
  → AuthUser extractor (JWT signature + expiry)
  → RequireRole<P> extractor
       ├─ JWT role ∈ P::ALLOWED_ROLES?  → No → 403
       ├─ DB: find_roles(user_id)
       │    └─ JWT role still in DB?     → No → 403
       └─ Yes → handler receives RequireRole<P>
```

### Policy traits

Each policy is a zero-sized struct that implements `RolePolicy`:

```rust
pub trait RolePolicy: Send + Sync + 'static {
    const ALLOWED_ROLES: &'static [Role];
}
```

| Policy              | Roles                                  | Used by                              |
|---------------------|----------------------------------------|--------------------------------------|
| AnyAuthenticated    | all 4 roles                            | `GET /auth/me`                       |
| OnlyDispatcher      | dispatcher                             | `GET /dispatches/:id/candidates`     |
| DriverOrDispatcher  | driver, dispatcher                     | dispatches CRUD, transitions, events |
| OnlyTowOperator     | tow_operator                           | future `/my-services` endpoints      |
| OperationalStaff    | dispatcher, tow_operator, shop_staff   | `GET /tow-units`                     |

### RequireRole<P> exposes

- `user_id: Uuid` — authenticated user's ID
- `roles: Vec<Role>` — DB-verified roles
- `access_scope() -> AccessScope` — same logic as current AuthUser

### File: `src/core/require_role.rs`

New file. Contains:
- `RolePolicy` trait
- `RequireRole<P>` struct + `FromRequestParts` impl
- All policy structs (AnyAuthenticated, OnlyDispatcher, etc.)

## Endpoint mapping

| Endpoint                            | Current     | New extractor                       |
|-------------------------------------|-------------|-------------------------------------|
| `POST /auth/register`               | no auth     | no auth (public)                    |
| `POST /auth/login`                  | no auth     | no auth (public)                    |
| `GET /auth/me`                      | AuthUser    | RequireRole\<AnyAuthenticated\>     |
| `POST /dispatches`                  | AuthUser    | RequireRole\<DriverOrDispatcher\>   |
| `GET /dispatches/:id`               | AuthUser    | RequireRole\<DriverOrDispatcher\>   |
| `POST /dispatches/:id/transitions`  | AuthUser    | RequireRole\<DriverOrDispatcher\>   |
| `GET /dispatches/:id/events`        | AuthUser    | RequireRole\<DriverOrDispatcher\>   |
| `GET /dispatches/:id/candidates`    | AuthUser    | RequireRole\<OnlyDispatcher\>       |
| `GET /tow-units`                    | AuthUser    | RequireRole\<OperationalStaff\>     |

## Resource ownership

The existing `AccessScope` mechanism (Unrestricted vs Driver { user_id }) already handles row-level filtering. `RequireRole` generates `AccessScope` from DB-verified roles instead of JWT-only roles. No changes to repository queries needed.

## DB check details

- Query: `find_roles(user_id)` — `SELECT ... FROM user_role WHERE user_id = $1`
- Indexed by user_id (PK), expected <1ms latency
- The `UserRepository` is injected into the router as `Extension<DynUserRepository>`
- If a role is revoked in DB, the next request with that JWT is immediately rejected (no wait for expiry)

## Injection in main.rs

```rust
let user_repo: DynUserRepository = Arc::new(PgUserRepository::new(pool.clone()));

let app = Router::new()
    // ... routes ...
    .layer(Extension(user_repo))
    .layer(Extension(Arc::new(AuthState { jwt_secret })))
    .layer(cors);
```

## Error responses

| Condition                    | Status | Body                          |
|------------------------------|--------|-------------------------------|
| No/invalid/expired token     | 401    | `{ "error": "unauthorized" }` |
| Role not in policy           | 403    | `{ "error": "forbidden" }`    |
| Role revoked in DB           | 403    | `{ "error": "forbidden" }`    |

## Testing

### Unit tests (require_role.rs)

- Valid token + correct role + role in DB → extractor succeeds
- Valid token + wrong role → 403
- Valid token + correct role + role revoked in DB → 403
- Valid token + user deleted from DB → 403

### Integration tests (auth_it.rs)

- Existing tests adapted to use correct roles
- New cases:
  - Request to dispatcher endpoint with driver token → 403
  - Request after revoking role in DB → 403
  - Request with correct role → 200

## Non-goals

- Permission strings (dispatch:create, etc.) — not needed at this scale
- Role caching/memoization — premature optimization for <1ms query
- Rate limiting per role — out of scope
