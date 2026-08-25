//! src/repositories/message_repository.rs
//! Data access for the `dispatch_message` entity (driver ↔ operator chat).

use std::sync::Arc;

use async_trait::async_trait;
use sqlx::PgPool;
use tracing::instrument;
use uuid::Uuid;

use crate::{
    core::errors::AppError,
    models::message_models::DispatchMessage,
    utils::db_query::{Args, QueryExecutor},
};

/// Data-access contract for dispatch chat messages.
#[cfg_attr(test, mockall::automock)]
#[async_trait]
pub trait DispatchMessageRepository: Send + Sync {
    /// Inserts a new message and returns the persisted row.
    /// # Errors
    /// [`AppError::Database`] if the insert fails.
    async fn create(
        &self,
        dispatch_id: Uuid,
        sender_id: Uuid,
        sender_role: String,
        body: Option<String>,
        photo_data: Option<serde_json::Value>,
    ) -> Result<DispatchMessage, AppError>;

    /// Returns all messages for a dispatch, oldest first.
    /// # Errors
    /// [`AppError::Database`] on query failure.
    async fn find_by_dispatch(&self, dispatch_id: Uuid) -> Result<Vec<DispatchMessage>, AppError>;
}

/// Type alias for dependency injection.
pub type DynDispatchMessageRepository = Arc<dyn DispatchMessageRepository>;

/// `dispatch_message` columns for SELECT / RETURNING.
const SELECT_FIELDS: &str =
    "id, dispatch_id, sender_id, sender_role, body, photo_data, dttm_created";

/// PostgreSQL implementation.
pub struct PgDispatchMessageRepository {
    executor: QueryExecutor,
}

impl PgDispatchMessageRepository {
    /// Creates a new repository backed by the given pool.
    #[must_use]
    pub fn new(pool: PgPool) -> Self {
        Self {
            executor: QueryExecutor::new(pool),
        }
    }
}

#[async_trait]
impl DispatchMessageRepository for PgDispatchMessageRepository {
    #[instrument(skip(self))]
    async fn create(
        &self,
        dispatch_id: Uuid,
        sender_id: Uuid,
        sender_role: String,
        body: Option<String>,
        photo_data: Option<serde_json::Value>,
    ) -> Result<DispatchMessage, AppError> {
        let sql = format!(
            "INSERT INTO dispatch_message (dispatch_id, sender_id, sender_role, body, photo_data) \
             VALUES ($1, $2, $3, $4, $5) RETURNING {SELECT_FIELDS}"
        );
        let args = Args::new()
            .push(dispatch_id)
            .push(sender_id)
            .push(sender_role)
            .push(body)
            .push(photo_data)
            .build()?;
        self.executor.fetch_one(&sql, args).await
    }

    #[instrument(skip(self))]
    async fn find_by_dispatch(&self, dispatch_id: Uuid) -> Result<Vec<DispatchMessage>, AppError> {
        let sql = format!(
            "SELECT {SELECT_FIELDS} FROM dispatch_message WHERE dispatch_id = $1 ORDER BY dttm_created ASC"
        );
        let args = Args::new().push(dispatch_id).build()?;
        self.executor.fetch_all(&sql, args).await
    }
}

// ─── Tests ───────────────────────────────────────────────────────────────────

/// Unit test cases
#[cfg(test)]
mod tests {
    use super::*;

    /// Scenario:
    /// A mock repository is created
    /// Expectation:
    /// The mock compiles and is usable (validates the trait is mockall-compatible)
    #[test]
    fn when_creating_mock_should_compile() {
        let _mock = MockDispatchMessageRepository::new();
    }
}

// End of File
