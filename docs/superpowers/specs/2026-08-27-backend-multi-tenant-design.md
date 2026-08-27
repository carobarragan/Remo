# Backend Multi-Tenant — Design Spec

**Date**: 2026-08-27
**Sub-project**: 4 of 4 (Backend multi-tenant support for Console Shell)
**Branch**: main
**Depends on**: Console Shell spec (`docs/superpowers/specs/2026-08-26-console-shell-design.md`)

---

## 1. Overview

Add Organization and Membership tables to the Rust/Axum backend, enabling the multi-tenant console shell built in sub-project 3. This is a **gradual addition** — the existing `user_role` system stays untouched, the new org model lives alongside it, and existing endpoints (dispatch, offers, tow_units, etc.) are not modified.

**Current state**: Flat `user_role` table with 4 roles (Driver, TowOperator, ShopStaff, Dispatcher). `AccessScope` has two variants: `Unrestricted` and `Driver { user_id }`. No concept of organizations.

**Target state**: New `organization` and `membership` tables. Two new enums (`OrgType`, `OrgRole`). `AccessScope` gains an `Organization { org_id }` variant (not yet consumed by existing repos). New `GET /api/v1/console/memberships` endpoint replaces the frontend's mock fallback. Existing endpoints remain unchanged.

## 2. Data Model

### 2.1 organization table

```sql
CREATE TABLE organization (
    id          UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    name        TEXT NOT NULL,
    slug        TEXT NOT NULL UNIQUE,
    org_type    TEXT NOT NULL,
    dttm_created TIMESTAMPTZ NOT NULL DEFAULT now()
);
```

- `slug` is unique, used for subdomain routing (e.g., `lacaja.remo.app`)
- `org_type` is one of: `operator`, `insurer`, `tow_company`

### 2.2 membership table

```sql
CREATE TABLE membership (
    id          UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    user_id     UUID NOT NULL REFERENCES app_user(id),
    org_id      UUID NOT NULL REFERENCES organization(id),
    org_role    TEXT NOT NULL,
    dttm_created TIMESTAMPTZ NOT NULL DEFAULT now(),
    UNIQUE(user_id, org_id)
);
```

- `org_role` is one of: `admin`, `dispatch`, `read_only`, `billing`
- One membership per user per org (UNIQUE constraint)
- A user can belong to multiple orgs (e.g., a dispatcher at Remo who also has read_only at La Caja)

### 2.3 Seed migration

Migration `0015_organization_membership.sql`:
1. CREATE TABLE organization
2. CREATE TABLE membership
3. INSERT a default org: `('Remo Operaciones', 'remo', 'operator')`
4. INSERT memberships for all existing dispatchers: every user with `role = 'dispatcher'` in `user_role` gets an `admin` membership in the default org

```sql
INSERT INTO membership (user_id, org_id, org_role)
SELECT ur.user_id, (SELECT id FROM organization WHERE slug = 'remo'), 'admin'
FROM user_role ur WHERE ur.role = 'dispatcher'
ON CONFLICT DO NOTHING;
```

## 3. Enums

### 3.1 OrgType (`src/enums/org_type_enum.rs`)

```rust
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum OrgType {
    Operator,
    Insurer,
    TowCompany,
}
```

Canonical text: `"operator"`, `"insurer"`, `"tow_company"`.
Methods: `as_str()`, `parse()`, `Display`, `TryFrom<String>`.
Same pattern as `Role` in `src/enums/role_enum.rs`.

### 3.2 OrgRole (`src/enums/org_role_enum.rs`)

```rust
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum OrgRole {
    Admin,
    Dispatch,
    ReadOnly,
    Billing,
}
```

Canonical text: `"admin"`, `"dispatch"`, `"read_only"`, `"billing"`.
Same methods as OrgType.

### 3.3 Enum registration

Both enums added to `src/enums/mod.rs`.

## 4. AccessScope

`src/core/access_scope.rs` gains a third variant:

```rust
pub enum AccessScope {
    Unrestricted,
    Driver { user_id: Uuid },
    Organization { org_id: Uuid },  // new
}
```

**No existing code changes**: `Organization` is not consumed by any existing repository's `match` arms. All existing `match scope` blocks only match `Unrestricted` and `Driver`, so the compiler will require adding `Organization` to those matches — use `Organization { .. } => { /* same as Unrestricted for now */ }` or merge it with `Unrestricted` via `Unrestricted | Organization { .. } =>`.

The `access_scope()` derivation in `auth_user.rs` is **not changed** — it still returns `Unrestricted` or `Driver`. The `Organization` variant is only created explicitly by the console controller when it reads `X-Org-Id` from the header (future use).

## 5. Repository Layer

### 5.1 OrgRepository (`src/repositories/org_repository.rs`)

```rust
#[cfg_attr(test, mockall::automock)]
#[async_trait]
pub trait OrgRepository: Send + Sync {
    async fn find_memberships_by_user(&self, user_id: Uuid) -> Result<Vec<MembershipRow>, AppError>;
    async fn find_membership(&self, user_id: Uuid, org_id: Uuid) -> Result<Option<MembershipRow>, AppError>;
}

pub type DynOrgRepository = Arc<dyn OrgRepository + Send + Sync>;
```

### 5.2 MembershipRow

```rust
pub struct MembershipRow {
    pub id: Uuid,
    pub user_id: Uuid,
    pub org_id: Uuid,
    pub org_name: String,
    pub org_slug: String,
    pub org_type: String,
    pub org_role: String,
}
```

The `find_memberships_by_user` query JOINs membership with organization:

```sql
SELECT m.id, m.user_id, m.org_id, o.name AS org_name, o.slug AS org_slug,
       o.org_type, m.org_role
FROM membership m
JOIN organization o ON o.id = m.org_id
WHERE m.user_id = $1
ORDER BY o.name
```

### 5.3 PgOrgRepository

Standard `PgOrgRepository` struct wrapping `QueryExecutor`, implementing `OrgRepository`. Same pattern as `PgDispatchRepository`.

Register in `src/repositories/mod.rs`.

## 6. Service Layer

### 6.1 OrgService (`src/services/org_service.rs`)

```rust
#[cfg_attr(test, mockall::automock)]
#[async_trait]
pub trait OrgServiceTrait: Send + Sync {
    async fn get_memberships(&self, user_id: Uuid) -> Result<Vec<MembershipResponse>, AppError>;
    async fn validate_org_access(&self, user_id: Uuid, org_id: Uuid) -> Result<MembershipRow, AppError>;
}

pub type DynOrgService = Arc<dyn OrgServiceTrait + Send + Sync>;
```

### 6.2 MembershipResponse (DTO)

In `src/dtos/org_dto.rs`:

```rust
#[derive(Serialize)]
pub struct MembershipResponse {
    pub id: String,
    pub org: OrgResponse,
    pub role: String,
}

#[derive(Serialize)]
pub struct OrgResponse {
    pub id: String,
    pub name: String,
    pub slug: String,
    #[serde(rename = "type")]
    pub r#type: String,
}
```

This matches the frontend's `OrgMembership` interface in `console.api.ts`.

### 6.3 Implementation

`OrgService` struct holds `DynOrgRepository`.

- `get_memberships`: calls `repo.find_memberships_by_user`, maps `MembershipRow` → `MembershipResponse`
- `validate_org_access`: calls `repo.find_membership`, returns `AppError::Forbidden` if None

Register in `src/services/mod.rs`.

## 7. Controller Layer

### 7.1 ConsoleController (`src/controllers/console_controller.rs`)

```rust
pub fn router() -> Router<DynOrgService> {
    Router::new()
        .route(PATH_CONSOLE_MEMBERSHIPS, get(list_memberships))
}

async fn list_memberships(
    State(org_service): State<DynOrgService>,
    guard: RequireRole<AnyAuthenticated>,
) -> Result<Json<Vec<MembershipResponse>>, AppError> {
    let user_id = guard.user_id();
    let memberships = org_service.get_memberships(user_id).await?;
    Ok(Json(memberships))
}
```

### 7.2 Path constants

In `src/constant/constants.rs`:

```rust
pub const PATH_CONSOLE_MEMBERSHIPS: &str = "/console/memberships";
pub const PATH_API_V1_CONSOLE: &str = "/api/v1/console";
```

### 7.3 Main.rs wiring

In `main.rs`, add the console router:

```rust
.nest(
    PATH_API_V1_CONSOLE,
    console_controller::router().with_state(org_service),
)
```

Register in `src/controllers/mod.rs`.

## 8. Wiring

In `src/core/wiring.rs`:

```rust
pub fn build_org_service(pool: &PgPool) -> DynOrgService {
    let repo = Arc::new(PgOrgRepository::new(pool.clone()));
    Arc::new(OrgService::new(repo))
}
```

## 9. Tests

### 9.1 Unit tests

**Enum tests** (in each enum file, `#[cfg(test)] mod tests`):
- `when_round_tripping_org_type_should_preserve_variant` — rstest parametric for all 3 variants
- `when_parsing_unknown_org_type_should_fail`
- Same pattern for OrgRole (4 variants)

**OrgService tests** (in `org_service.rs`, `#[cfg(test)] mod tests`):
- `when_user_has_memberships_should_return_all` — mock repo returns 2 rows, assert 2 responses with correct field mapping
- `when_user_has_no_memberships_should_return_empty` — mock repo returns empty vec
- `when_validating_access_for_member_should_return_row` — mock repo returns Some(row)
- `when_validating_access_for_non_member_should_return_forbidden` — mock repo returns None, assert Forbidden error

### 9.2 Integration tests

- `GET /api/v1/console/memberships` with valid token → 200 + JSON array matching `MembershipResponse` shape
- `GET /api/v1/console/memberships` without token → 401

### 9.3 What is NOT tested

- Existing endpoints (dispatch, offers, etc.) — not touched
- X-Org-Id middleware — does not exist yet
- AccessScope::Organization in repositories — no repo uses it yet

## 10. Files Summary

| Action | Path | Purpose |
|--------|------|---------|
| Create | `migrations/0015_organization_membership.sql` | Tables + seed |
| Create | `src/enums/org_type_enum.rs` | OrgType enum |
| Create | `src/enums/org_role_enum.rs` | OrgRole enum |
| Create | `src/repositories/org_repository.rs` | OrgRepository trait + PgImpl |
| Create | `src/services/org_service.rs` | OrgService trait + impl |
| Create | `src/dtos/org_dto.rs` | MembershipResponse, OrgResponse |
| Create | `src/controllers/console_controller.rs` | GET /console/memberships |
| Modify | `src/core/access_scope.rs` | Add Organization variant |
| Modify | `src/enums/mod.rs` | Register new enum modules |
| Modify | `src/repositories/mod.rs` | Register org_repository |
| Modify | `src/services/mod.rs` | Register org_service |
| Modify | `src/dtos/mod.rs` | Register org_dto |
| Modify | `src/controllers/mod.rs` | Register console_controller |
| Modify | `src/constant/constants.rs` | Add PATH_CONSOLE_MEMBERSHIPS |
| Modify | `src/core/wiring.rs` | build_org_service() |
| Modify | `src/main.rs` | Mount console router |
| Modify | Existing repos that match on AccessScope | Add `Organization` arm (alias to Unrestricted) |

## 11. What This Does NOT Do

- Does not remove or modify `user_role` table
- Does not change JWT claims or token structure
- Does not change `auth_user.rs` access_scope() derivation
- Does not add global X-Org-Id middleware
- Does not scope existing endpoints by org_id
- Does not add CRUD for organizations or memberships (admin UI for creating orgs is future work)
