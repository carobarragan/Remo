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
