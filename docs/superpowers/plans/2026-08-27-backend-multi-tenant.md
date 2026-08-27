# Backend Multi-Tenant Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Add Organization + Membership tables, enums, repository, service, and console controller to support the multi-tenant console shell frontend.

**Architecture:** Gradual addition alongside existing `user_role` system. New `organization` and `membership` tables with a seed migration. OrgRepository + OrgService + ConsoleController following the d2c pattern (trait + automock + DynAlias + struct with DI). AccessScope gains an `Organization` variant but existing repos alias it to `Unrestricted`.

**Tech Stack:** Rust, Axum, SQLx (PostgreSQL), async-trait, mockall, rstest, uuid, serde, tracing

**Spec:** `docs/superpowers/specs/2026-08-27-backend-multi-tenant-design.md`

## Global Constraints

- Follow the d2c pattern: `trait` + `#[cfg_attr(test, mockall::automock)]` + `DynAlias = Arc<dyn Trait>` + struct with DI + tests with mocks
- No `if` statements in services/controllers — use `match` always
- Test naming: `when_{condition}_should_{expectation}`, doc comments with Scenario/Expectation
- Functions with a single purpose — divide into privates, the public one orchestrates
- Tracing logs in all services
- `user_role` table stays untouched — this is additive only
- Existing endpoints (dispatch, offers, tow_units, etc.) are not modified beyond adding the `Organization` arm to `match scope` blocks

---

### Task 1: Migration + Enums (OrgType, OrgRole)

**Files:**
- Create: `migrations/0015_organization_membership.sql`
- Create: `src/enums/org_type_enum.rs`
- Create: `src/enums/org_role_enum.rs`
- Modify: `src/enums/mod.rs`

**Interfaces:**
- Consumes: nothing
- Produces: `OrgType` enum (`Operator`, `Insurer`, `TowCompany`), `OrgRole` enum (`Admin`, `Dispatch`, `ReadOnly`, `Billing`), both with `as_str()`, `parse()`, `Display`, `TryFrom<String>`

- [ ] **Step 1: Create the migration file**

Create `migrations/0015_organization_membership.sql`:

```sql
-- Organization: a tenant (insurer, tow company, or Remo operator)
CREATE TABLE organization (
    id          UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    name        TEXT NOT NULL,
    slug        TEXT NOT NULL UNIQUE,
    org_type    TEXT NOT NULL,
    dttm_created TIMESTAMPTZ NOT NULL DEFAULT now()
);

-- Membership: which users belong to which orgs, with what role
CREATE TABLE membership (
    id          UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    user_id     UUID NOT NULL REFERENCES app_user(id),
    org_id      UUID NOT NULL REFERENCES organization(id),
    org_role    TEXT NOT NULL,
    dttm_created TIMESTAMPTZ NOT NULL DEFAULT now(),
    UNIQUE(user_id, org_id)
);

-- Seed: default operator org
INSERT INTO organization (name, slug, org_type)
VALUES ('Remo Operaciones', 'remo', 'operator');

-- Seed: all existing dispatchers become admin members
INSERT INTO membership (user_id, org_id, org_role)
SELECT ur.user_id, (SELECT id FROM organization WHERE slug = 'remo'), 'admin'
FROM user_role ur WHERE ur.role = 'dispatcher'
ON CONFLICT DO NOTHING;
```

- [ ] **Step 2: Create OrgType enum**

Create `src/enums/org_type_enum.rs`:

```rust
//! src/enums/org_type_enum.rs
//! Organization types for multi-tenant workspaces.

use std::fmt;

use serde::{Deserialize, Serialize};
use thiserror::Error;

/// The kind of organization a tenant represents.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum OrgType {
    /// Remo itself (dispatching operations).
    Operator,
    /// Insurance company (La Caja, Sancor).
    Insurer,
    /// Tow truck company (Grúas Chascomús).
    TowCompany,
}

impl OrgType {
    /// Canonical snake_case form, stable across persistence and serialization.
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            OrgType::Operator => "operator",
            OrgType::Insurer => "insurer",
            OrgType::TowCompany => "tow_company",
        }
    }

    /// Parses the canonical text form (inverse of [`as_str`](Self::as_str)).
    /// # Errors
    /// [`UnknownOrgType`] if the text matches no variant.
    pub fn parse(text: &str) -> Result<Self, UnknownOrgType> {
        match text {
            "operator" => Ok(OrgType::Operator),
            "insurer" => Ok(OrgType::Insurer),
            "tow_company" => Ok(OrgType::TowCompany),
            other => Err(UnknownOrgType(other.to_string())),
        }
    }
}

impl fmt::Display for OrgType {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.as_str())
    }
}

/// Lets SQLx decode the text column straight into an [`OrgType`].
impl TryFrom<String> for OrgType {
    type Error = UnknownOrgType;
    fn try_from(text: String) -> Result<Self, Self::Error> {
        OrgType::parse(&text)
    }
}

/// A stored/received org-type string matched no known variant.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
#[error("`{0}` is not a known org type")]
pub struct UnknownOrgType(pub String);

// ─── Tests ───────────────────────────────────────────────────────────────────

#[cfg(test)]
mod tests {
    use super::*;
    use rstest::rstest;

    /// Scenario:
    /// Each org type rendered to canonical text and parsed back
    /// Expectation:
    /// as_str matches the vocabulary and parse round-trips
    #[rstest]
    #[case(OrgType::Operator, "operator")]
    #[case(OrgType::Insurer, "insurer")]
    #[case(OrgType::TowCompany, "tow_company")]
    fn when_round_tripping_org_type_should_preserve_variant(
        #[case] org_type: OrgType,
        #[case] text: &str,
    ) {
        assert_eq!(text, org_type.as_str());
        assert_eq!(text, org_type.to_string());
        assert_eq!(Ok(org_type), OrgType::parse(text));
    }

    /// Scenario:
    /// Unknown text is parsed
    /// Expectation:
    /// Rejected with UnknownOrgType
    #[test]
    fn when_parsing_unknown_org_type_should_fail() {
        assert!(OrgType::parse("conglomerate").is_err());
    }

    #[rstest]
    #[case("operator", OrgType::Operator)]
    #[case("insurer", OrgType::Insurer)]
    #[case("tow_company", OrgType::TowCompany)]
    fn when_try_from_string_should_convert(#[case] text: &str, #[case] expected: OrgType) {
        assert_eq!(Ok(expected), OrgType::try_from(text.to_string()));
    }

    #[test]
    fn when_try_from_unknown_string_should_fail() {
        assert!(OrgType::try_from("conglomerate".to_string()).is_err());
    }
}

// End of File
```

- [ ] **Step 3: Create OrgRole enum**

Create `src/enums/org_role_enum.rs`:

```rust
//! src/enums/org_role_enum.rs
//! Roles within an organization for RBAC.

use std::fmt;

use serde::{Deserialize, Serialize};
use thiserror::Error;

/// What a user can do within a specific organization.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum OrgRole {
    /// Full access: manage members, approve payments, dispatch.
    Admin,
    /// Can dispatch tow services.
    Dispatch,
    /// View-only access.
    ReadOnly,
    /// Can approve/review payments and conciliation.
    Billing,
}

impl OrgRole {
    /// Canonical snake_case form, stable across persistence and serialization.
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            OrgRole::Admin => "admin",
            OrgRole::Dispatch => "dispatch",
            OrgRole::ReadOnly => "read_only",
            OrgRole::Billing => "billing",
        }
    }

    /// Parses the canonical text form (inverse of [`as_str`](Self::as_str)).
    /// # Errors
    /// [`UnknownOrgRole`] if the text matches no variant.
    pub fn parse(text: &str) -> Result<Self, UnknownOrgRole> {
        match text {
            "admin" => Ok(OrgRole::Admin),
            "dispatch" => Ok(OrgRole::Dispatch),
            "read_only" => Ok(OrgRole::ReadOnly),
            "billing" => Ok(OrgRole::Billing),
            other => Err(UnknownOrgRole(other.to_string())),
        }
    }
}

impl fmt::Display for OrgRole {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.as_str())
    }
}

/// Lets SQLx decode the text column straight into an [`OrgRole`].
impl TryFrom<String> for OrgRole {
    type Error = UnknownOrgRole;
    fn try_from(text: String) -> Result<Self, Self::Error> {
        OrgRole::parse(&text)
    }
}

/// A stored/received org-role string matched no known variant.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
#[error("`{0}` is not a known org role")]
pub struct UnknownOrgRole(pub String);

// ─── Tests ───────────────────────────────────────────────────────────────────

#[cfg(test)]
mod tests {
    use super::*;
    use rstest::rstest;

    /// Scenario:
    /// Each org role rendered to canonical text and parsed back
    /// Expectation:
    /// as_str matches the vocabulary and parse round-trips
    #[rstest]
    #[case(OrgRole::Admin, "admin")]
    #[case(OrgRole::Dispatch, "dispatch")]
    #[case(OrgRole::ReadOnly, "read_only")]
    #[case(OrgRole::Billing, "billing")]
    fn when_round_tripping_org_role_should_preserve_variant(
        #[case] org_role: OrgRole,
        #[case] text: &str,
    ) {
        assert_eq!(text, org_role.as_str());
        assert_eq!(text, org_role.to_string());
        assert_eq!(Ok(org_role), OrgRole::parse(text));
    }

    /// Scenario:
    /// Unknown text is parsed
    /// Expectation:
    /// Rejected with UnknownOrgRole
    #[test]
    fn when_parsing_unknown_org_role_should_fail() {
        assert!(OrgRole::parse("superadmin").is_err());
    }

    #[rstest]
    #[case("admin", OrgRole::Admin)]
    #[case("dispatch", OrgRole::Dispatch)]
    #[case("read_only", OrgRole::ReadOnly)]
    #[case("billing", OrgRole::Billing)]
    fn when_try_from_string_should_convert(#[case] text: &str, #[case] expected: OrgRole) {
        assert_eq!(Ok(expected), OrgRole::try_from(text.to_string()));
    }

    #[test]
    fn when_try_from_unknown_string_should_fail() {
        assert!(OrgRole::try_from("superadmin".to_string()).is_err());
    }
}

// End of File
```

- [ ] **Step 4: Register enums in mod.rs**

Add to `src/enums/mod.rs` before `// End of File`:

```rust
pub mod org_type_enum;
pub mod org_role_enum;
```

- [ ] **Step 5: Run tests**

Run: `cargo test --lib enums::org_type_enum --lib enums::org_role_enum`
Expected: All 14 tests pass (7 per enum)

- [ ] **Step 6: Commit**

```bash
git add migrations/0015_organization_membership.sql src/enums/org_type_enum.rs src/enums/org_role_enum.rs src/enums/mod.rs
git commit -m "feat: add organization/membership migration and OrgType/OrgRole enums"
```

---

### Task 2: AccessScope::Organization + fix existing match arms

**Files:**
- Modify: `src/core/access_scope.rs`
- Modify: `src/repositories/dispatch_repository.rs` (match arms)
- Modify: `src/services/dispatch_service.rs` (match arm in `link_if_driver`)

**Interfaces:**
- Consumes: nothing new
- Produces: `AccessScope::Organization { org_id: Uuid }` variant

- [ ] **Step 1: Add Organization variant**

In `src/core/access_scope.rs`, add the new variant to the enum:

```rust
pub enum AccessScope {
    /// Dispatcher/admin: unrestricted visibility across all dispatches.
    Unrestricted,
    /// Driver: only dispatches for vehicles they own (via `vehicle_owner`).
    Driver {
        /// The driver's user id.
        user_id: Uuid,
    },
    /// Organization-scoped: sees data belonging to this org. For now aliases to Unrestricted
    /// in existing repos; will gain its own WHERE clauses when repos are org-aware.
    Organization {
        /// The organization id.
        org_id: Uuid,
    },
}
```

- [ ] **Step 2: Fix dispatch_repository.rs match arm**

In `src/repositories/dispatch_repository.rs`, find the `match scope` block in `find_by_id` (around line 158). The current match has `Unrestricted` and `Driver`. Add the `Organization` arm aliased to `Unrestricted`:

Change:
```rust
AccessScope::Unrestricted => {
```
To:
```rust
AccessScope::Unrestricted | AccessScope::Organization { .. } => {
```

Do the same for any other `match scope` blocks in the same file (check `find_all`, `find_by_vehicle_id`, etc. — every match on `AccessScope` in this file needs the `| AccessScope::Organization { .. }` arm on the `Unrestricted` branch).

- [ ] **Step 3: Fix dispatch_service.rs match arm**

In `src/services/dispatch_service.rs`, find the `match scope` in `link_if_driver` (around line 365). Change:

```rust
AccessScope::Unrestricted => Ok(()),
```
To:
```rust
AccessScope::Unrestricted | AccessScope::Organization { .. } => Ok(()),
```

- [ ] **Step 4: Compile check**

Run: `cargo check`
Expected: Zero errors. If the compiler reports other files with non-exhaustive match on `AccessScope`, fix those the same way (add `| AccessScope::Organization { .. }` to the `Unrestricted` arm).

- [ ] **Step 5: Run existing tests**

Run: `cargo test`
Expected: All existing tests still pass (no behavioral change).

- [ ] **Step 6: Commit**

```bash
git add src/core/access_scope.rs src/repositories/dispatch_repository.rs src/services/dispatch_service.rs
git commit -m "feat: add AccessScope::Organization variant, alias to Unrestricted in existing repos"
```

Note: if Step 4 revealed other files needing the same fix, include them in the commit.

---

### Task 3: OrgRepository + DTO

**Files:**
- Create: `src/repositories/org_repository.rs`
- Create: `src/dtos/org_dto.rs`
- Modify: `src/repositories/mod.rs`
- Modify: `src/dtos/mod.rs`

**Interfaces:**
- Consumes: `QueryExecutor`, `Args` from `src/utils/db_query`, `AppError` from `src/core/errors`
- Produces: `OrgRepository` trait (`find_memberships_by_user`, `find_membership`), `DynOrgRepository`, `MembershipRow`, `PgOrgRepository`, `MembershipResponse`, `OrgResponse`

- [ ] **Step 1: Create the DTO**

Create `src/dtos/org_dto.rs`:

```rust
//! src/dtos/org_dto.rs
//! Request/response shapes for the organization/membership API.

use serde::Serialize;

/// A single organization in the membership response.
#[derive(Debug, Serialize)]
pub struct OrgResponse {
    pub id: String,
    pub name: String,
    pub slug: String,
    #[serde(rename = "type")]
    pub r#type: String,
}

/// A user's membership in an organization.
#[derive(Debug, Serialize)]
pub struct MembershipResponse {
    pub id: String,
    pub org: OrgResponse,
    pub role: String,
}

// End of File
```

- [ ] **Step 2: Register DTO module**

Add to `src/dtos/mod.rs` before `// End of File`:

```rust
pub mod org_dto;
```

- [ ] **Step 3: Create OrgRepository**

Create `src/repositories/org_repository.rs`:

```rust
//! src/repositories/org_repository.rs
//! Data access for organizations and memberships.

use std::sync::Arc;

use async_trait::async_trait;
use sqlx::{FromRow, PgPool};
use tracing::instrument;
use uuid::Uuid;

use crate::{
    core::errors::AppError,
    utils::db_query::{Args, QueryExecutor},
};

/// A joined row from membership + organization.
#[derive(Debug, Clone, FromRow)]
pub struct MembershipRow {
    pub id: Uuid,
    pub user_id: Uuid,
    pub org_id: Uuid,
    pub org_name: String,
    pub org_slug: String,
    pub org_type: String,
    pub org_role: String,
}

/// Data-access contract for organizations and memberships.
#[cfg_attr(test, mockall::automock)]
#[async_trait]
pub trait OrgRepository: Send + Sync {
    /// Returns all memberships for a user, joined with org info, ordered by org name.
    /// # Errors
    /// [`AppError::Database`] on query failure.
    async fn find_memberships_by_user(&self, user_id: Uuid) -> Result<Vec<MembershipRow>, AppError>;

    /// Returns a single membership for a user in a specific org, or None.
    /// # Errors
    /// [`AppError::Database`] on query failure.
    async fn find_membership(&self, user_id: Uuid, org_id: Uuid) -> Result<Option<MembershipRow>, AppError>;
}

/// DI alias for the org repository trait object.
pub type DynOrgRepository = Arc<dyn OrgRepository + Send + Sync>;

/// PostgreSQL implementation of [`OrgRepository`].
pub struct PgOrgRepository {
    executor: QueryExecutor,
}

impl PgOrgRepository {
    /// Creates a new repository backed by the given connection pool.
    pub fn new(pool: PgPool) -> Self {
        Self {
            executor: QueryExecutor::new(pool),
        }
    }
}

#[async_trait]
impl OrgRepository for PgOrgRepository {
    #[instrument(skip(self))]
    async fn find_memberships_by_user(&self, user_id: Uuid) -> Result<Vec<MembershipRow>, AppError> {
        let sql = "SELECT m.id, m.user_id, m.org_id, o.name AS org_name, o.slug AS org_slug, \
                   o.org_type, m.org_role \
                   FROM membership m \
                   JOIN organization o ON o.id = m.org_id \
                   WHERE m.user_id = $1 \
                   ORDER BY o.name";
        let args = Args::new().push(user_id).build()?;
        self.executor.fetch_all::<MembershipRow>(sql, args).await
    }

    #[instrument(skip(self))]
    async fn find_membership(&self, user_id: Uuid, org_id: Uuid) -> Result<Option<MembershipRow>, AppError> {
        let sql = "SELECT m.id, m.user_id, m.org_id, o.name AS org_name, o.slug AS org_slug, \
                   o.org_type, m.org_role \
                   FROM membership m \
                   JOIN organization o ON o.id = m.org_id \
                   WHERE m.user_id = $1 AND m.org_id = $2";
        let args = Args::new().push(user_id).push(org_id).build()?;
        self.executor.fetch_optional::<MembershipRow>(sql, args).await
    }
}

// End of File
```

- [ ] **Step 4: Register repository module**

Add to `src/repositories/mod.rs` before `// End of File`:

```rust
pub mod org_repository;
```

- [ ] **Step 5: Compile check**

Run: `cargo check`
Expected: Zero errors. The `FromRow` derive on `MembershipRow` requires column names to match struct fields.

- [ ] **Step 6: Commit**

```bash
git add src/repositories/org_repository.rs src/dtos/org_dto.rs src/repositories/mod.rs src/dtos/mod.rs
git commit -m "feat: add OrgRepository trait, PgOrgRepository, MembershipRow, and org DTOs"
```

---

### Task 4: OrgService with unit tests

**Files:**
- Create: `src/services/org_service.rs`
- Modify: `src/services/mod.rs`

**Interfaces:**
- Consumes: `DynOrgRepository`, `MembershipRow` from Task 3; `AppError` from `src/core/errors`
- Produces: `OrgServiceTrait` (`get_memberships`, `validate_org_access`), `DynOrgService`, `OrgService`

- [ ] **Step 1: Create OrgService with tests**

Create `src/services/org_service.rs`:

```rust
//! src/services/org_service.rs
//! Business logic for organization membership queries.

use std::sync::Arc;

use async_trait::async_trait;
use tracing::{info, warn};
use uuid::Uuid;

use crate::{
    core::errors::AppError,
    dtos::org_dto::{MembershipResponse, OrgResponse},
    repositories::org_repository::{DynOrgRepository, MembershipRow},
};

/// Business contract for organization operations.
#[cfg_attr(test, mockall::automock)]
#[async_trait]
pub trait OrgServiceTrait: Send + Sync {
    /// Returns all memberships for a user, mapped to response DTOs.
    /// # Errors
    /// [`AppError::Database`] on query failure.
    async fn get_memberships(&self, user_id: Uuid) -> Result<Vec<MembershipResponse>, AppError>;

    /// Validates that a user belongs to a specific org.
    /// # Errors
    /// [`AppError::Forbidden`] if the user is not a member.
    /// [`AppError::Database`] on query failure.
    async fn validate_org_access(&self, user_id: Uuid, org_id: Uuid) -> Result<MembershipRow, AppError>;
}

/// DI alias for the org service trait object.
pub type DynOrgService = Arc<dyn OrgServiceTrait + Send + Sync>;

/// Concrete implementation backed by an org repository.
pub struct OrgService {
    org_repository: DynOrgRepository,
}

impl OrgService {
    /// Creates a new service with the given repository.
    pub fn new(org_repository: DynOrgRepository) -> Self {
        Self { org_repository }
    }

    /// Maps a database row to a response DTO.
    fn to_response(row: &MembershipRow) -> MembershipResponse {
        MembershipResponse {
            id: row.id.to_string(),
            org: OrgResponse {
                id: row.org_id.to_string(),
                name: row.org_name.clone(),
                slug: row.org_slug.clone(),
                r#type: row.org_type.clone(),
            },
            role: row.org_role.clone(),
        }
    }
}

#[async_trait]
impl OrgServiceTrait for OrgService {
    async fn get_memberships(&self, user_id: Uuid) -> Result<Vec<MembershipResponse>, AppError> {
        let rows = self.org_repository.find_memberships_by_user(user_id).await?;
        info!(user_id = %user_id, count = rows.len(), "fetched memberships");
        Ok(rows.iter().map(Self::to_response).collect())
    }

    async fn validate_org_access(&self, user_id: Uuid, org_id: Uuid) -> Result<MembershipRow, AppError> {
        match self.org_repository.find_membership(user_id, org_id).await? {
            Some(row) => {
                info!(user_id = %user_id, org_id = %org_id, role = %row.org_role, "org access validated");
                Ok(row)
            }
            None => {
                warn!(user_id = %user_id, org_id = %org_id, "org access denied — not a member");
                Err(AppError::Forbidden(format!(
                    "user {user_id} is not a member of org {org_id}"
                )))
            }
        }
    }
}

// ─── Tests ───────────────────────────────────────────────────────────────────

#[cfg(test)]
mod tests {
    use super::*;
    use crate::repositories::org_repository::MockOrgRepository;

    fn make_row(id: &str, org_name: &str, org_slug: &str, org_type: &str, org_role: &str) -> MembershipRow {
        MembershipRow {
            id: Uuid::new_v4(),
            user_id: Uuid::parse_str("00000000-0000-0000-0000-000000000001").unwrap(),
            org_id: Uuid::parse_str(id).unwrap(),
            org_name: org_name.to_string(),
            org_slug: org_slug.to_string(),
            org_type: org_type.to_string(),
            org_role: org_role.to_string(),
        }
    }

    /// Scenario:
    /// User belongs to two organizations
    /// Expectation:
    /// get_memberships returns both, correctly mapped to DTOs
    #[tokio::test]
    async fn when_user_has_memberships_should_return_all() {
        let user_id = Uuid::parse_str("00000000-0000-0000-0000-000000000001").unwrap();
        let rows = vec![
            make_row("00000000-0000-0000-0000-000000000010", "La Caja", "lacaja", "insurer", "read_only"),
            make_row("00000000-0000-0000-0000-000000000020", "Remo Operaciones", "remo", "operator", "admin"),
        ];

        let mut mock_repo = MockOrgRepository::new();
        let rows_clone = rows.clone();
        mock_repo
            .expect_find_memberships_by_user()
            .withf(move |uid| *uid == user_id)
            .returning(move |_| Ok(rows_clone.clone()));

        let service = OrgService::new(Arc::new(mock_repo));
        let result = service.get_memberships(user_id).await.unwrap();

        assert_eq!(2, result.len());
        assert_eq!("La Caja", result[0].org.name);
        assert_eq!("lacaja", result[0].org.slug);
        assert_eq!("insurer", result[0].org.r#type);
        assert_eq!("read_only", result[0].role);
        assert_eq!("Remo Operaciones", result[1].org.name);
        assert_eq!("admin", result[1].role);
    }

    /// Scenario:
    /// User has no memberships
    /// Expectation:
    /// get_memberships returns empty vec
    #[tokio::test]
    async fn when_user_has_no_memberships_should_return_empty() {
        let user_id = Uuid::new_v4();
        let mut mock_repo = MockOrgRepository::new();
        mock_repo
            .expect_find_memberships_by_user()
            .returning(|_| Ok(vec![]));

        let service = OrgService::new(Arc::new(mock_repo));
        let result = service.get_memberships(user_id).await.unwrap();

        assert!(result.is_empty());
    }

    /// Scenario:
    /// User is a member of the requested org
    /// Expectation:
    /// validate_org_access returns the membership row
    #[tokio::test]
    async fn when_validating_access_for_member_should_return_row() {
        let user_id = Uuid::parse_str("00000000-0000-0000-0000-000000000001").unwrap();
        let org_id = Uuid::parse_str("00000000-0000-0000-0000-000000000010").unwrap();
        let row = make_row("00000000-0000-0000-0000-000000000010", "La Caja", "lacaja", "insurer", "billing");

        let mut mock_repo = MockOrgRepository::new();
        let row_clone = row.clone();
        mock_repo
            .expect_find_membership()
            .withf(move |uid, oid| *uid == user_id && *oid == org_id)
            .returning(move |_, _| Ok(Some(row_clone.clone())));

        let service = OrgService::new(Arc::new(mock_repo));
        let result = service.validate_org_access(user_id, org_id).await.unwrap();

        assert_eq!(org_id, result.org_id);
        assert_eq!("billing", result.org_role);
    }

    /// Scenario:
    /// User is NOT a member of the requested org
    /// Expectation:
    /// validate_org_access returns Forbidden
    #[tokio::test]
    async fn when_validating_access_for_non_member_should_return_forbidden() {
        let user_id = Uuid::new_v4();
        let org_id = Uuid::new_v4();

        let mut mock_repo = MockOrgRepository::new();
        mock_repo
            .expect_find_membership()
            .returning(|_, _| Ok(None));

        let service = OrgService::new(Arc::new(mock_repo));
        let result = service.validate_org_access(user_id, org_id).await;

        assert!(result.is_err());
        match result.unwrap_err() {
            AppError::Forbidden(msg) => assert!(msg.contains("not a member")),
            other => panic!("expected Forbidden, got {other:?}"),
        }
    }
}

// End of File
```

- [ ] **Step 2: Register service module**

Add to `src/services/mod.rs` before `// End of File`:

```rust
pub mod org_service;
```

- [ ] **Step 3: Run tests**

Run: `cargo test --lib services::org_service`
Expected: All 4 tests pass.

- [ ] **Step 4: Commit**

```bash
git add src/services/org_service.rs src/services/mod.rs
git commit -m "feat: add OrgService with membership queries and unit tests"
```

---

### Task 5: ConsoleController + wiring + main.rs

**Files:**
- Create: `src/controllers/console_controller.rs`
- Modify: `src/controllers/mod.rs`
- Modify: `src/constant/constants.rs`
- Modify: `src/core/wiring.rs`
- Modify: `src/main.rs`

**Interfaces:**
- Consumes: `DynOrgService` from Task 4, `RequireRole<AnyAuthenticated>` from `src/core/require_role`, `MembershipResponse` from Task 3
- Produces: `GET /api/v1/console/memberships` endpoint

- [ ] **Step 1: Add path constants**

In `src/constant/constants.rs`, add near the other path constants:

```rust
/// Console routes prefix. Relative to nothing — used directly in main.rs nest.
pub const PATH_API_V1_CONSOLE: &str = "/api/v1/console";

/// Memberships list for the authenticated user. Relative to [`PATH_API_V1_CONSOLE`].
pub const PATH_CONSOLE_MEMBERSHIPS: &str = "/memberships";
```

- [ ] **Step 2: Create ConsoleController**

Create `src/controllers/console_controller.rs`:

```rust
//! src/controllers/console_controller.rs
//! HTTP surface for console operations. Handlers only route; logic lives in the org service.

use axum::{Json, Router, extract::State, routing::get};

use crate::{
    constant::constants::PATH_CONSOLE_MEMBERSHIPS,
    core::{errors::AppError, require_role::{AnyAuthenticated, RequireRole}},
    dtos::org_dto::MembershipResponse,
    services::org_service::DynOrgService,
};

/// Mounts the console routes onto a router carrying [`DynOrgService`] state.
pub fn router() -> Router<DynOrgService> {
    Router::new().route(PATH_CONSOLE_MEMBERSHIPS, get(list_memberships))
}

/// `GET /api/v1/console/memberships`
///
/// Returns all organization memberships for the authenticated user.
async fn list_memberships(
    State(org_service): State<DynOrgService>,
    guard: RequireRole<AnyAuthenticated>,
) -> Result<Json<Vec<MembershipResponse>>, AppError> {
    let memberships = org_service.get_memberships(guard.user_id).await?;
    Ok(Json(memberships))
}

// End of File
```

- [ ] **Step 3: Register controller module**

Add to `src/controllers/mod.rs` before `// End of File`:

```rust
pub mod console_controller;
```

- [ ] **Step 4: Add wiring function**

In `src/core/wiring.rs`, add the import at the top with the other repository/service imports:

```rust
use crate::repositories::org_repository::PgOrgRepository;
use crate::services::org_service::{DynOrgService, OrgService};
```

Add the builder function:

```rust
/// Builds the org service for console operations.
pub fn build_org_service(pool: &PgPool) -> DynOrgService {
    let repo = Arc::new(PgOrgRepository::new(pool.clone()));
    Arc::new(OrgService::new(repo))
}
```

- [ ] **Step 5: Mount in main.rs**

In `src/main.rs`, add the import:

```rust
use crate::constant::constants::PATH_API_V1_CONSOLE;
```

After the existing `build_*` calls, add:

```rust
let org_service = wiring::build_org_service(&pool);
```

In the app router chain (where the other `.nest()` calls are), add:

```rust
.nest(
    PATH_API_V1_CONSOLE,
    console_controller::router().with_state(org_service),
)
```

- [ ] **Step 6: Compile check**

Run: `cargo check`
Expected: Zero errors.

- [ ] **Step 7: Run all tests**

Run: `cargo test`
Expected: All tests pass (existing + new enum + org_service tests).

- [ ] **Step 8: Commit**

```bash
git add src/controllers/console_controller.rs src/controllers/mod.rs \
  src/constant/constants.rs src/core/wiring.rs src/main.rs
git commit -m "feat: add ConsoleController with GET /console/memberships endpoint"
```

---

Self-review against spec:

| Spec section | Task |
|---|---|
| §2 Data model (organization + membership tables) | Task 1 |
| §2.3 Seed migration | Task 1 |
| §3.1 OrgType enum | Task 1 |
| §3.2 OrgRole enum | Task 1 |
| §3.3 Enum registration | Task 1 |
| §4 AccessScope::Organization | Task 2 |
| §4 Fix existing match arms | Task 2 |
| §5 OrgRepository trait + PgImpl | Task 3 |
| §5.2 MembershipRow | Task 3 |
| §6.1 OrgServiceTrait | Task 4 |
| §6.2 MembershipResponse DTO | Task 3 |
| §6.3 OrgService impl | Task 4 |
| §7.1 ConsoleController | Task 5 |
| §7.2 Path constants | Task 5 |
| §7.3 Main.rs wiring | Task 5 |
| §8 Wiring build_org_service | Task 5 |
| §9.1 Enum unit tests | Task 1 |
| §9.1 OrgService unit tests | Task 4 |
| §9.2 Integration tests | Not included (requires running DB — tracked as known limitation) |

Type consistency check: `MembershipRow` fields match in Task 3 (create) and Task 4 (consume). `DynOrgService` type matches in Task 4 (create) and Task 5 (consume). `MembershipResponse` matches in Task 3 (DTO) and Task 5 (controller return). `guard.user_id` field access matches `require_role.rs` pattern. All clean.
