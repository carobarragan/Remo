//! src/repositories/user_repository.rs
//! Data access for `app_user` and `user_role`: lookups, user creation, and role grants.

use std::sync::Arc;

use async_trait::async_trait;
use sqlx::PgPool;
use tracing::instrument;
use uuid::Uuid;

use crate::{
    core::errors::AppError,
    enums::role_enum::Role,
    models::user_models::{NewUser, User, UserRole},
    utils::db_query::{Args, QueryExecutor},
};

/// Data-access contract for users and their role grants.
#[cfg_attr(test, mockall::automock)]
#[async_trait]
pub trait UserRepository: Send + Sync {
    /// Finds a user by email.
    /// # Errors
    /// [`AppError::Database`] on query failure.
    async fn find_by_email(&self, email: &str) -> Result<Option<User>, AppError>;

    /// Finds a user by id.
    /// # Errors
    /// [`AppError::Database`] on query failure.
    async fn find_by_id(&self, id: Uuid) -> Result<Option<User>, AppError>;

    /// Inserts a new user and returns the stored row.
    /// # Errors
    /// [`AppError::Database`] if the insert fails.
    async fn create_user(&self, user: &NewUser) -> Result<User, AppError>;

    /// Grants a role to a user and returns the stored grant.
    /// # Errors
    /// [`AppError::Database`] if the insert fails.
    async fn add_role(
        &self,
        user_id: Uuid,
        role: Role,
        scope_id: Option<Uuid>,
    ) -> Result<UserRole, AppError>;

    /// Returns every role grant of a user.
    /// # Errors
    /// [`AppError::Database`] on query failure.
    async fn find_roles(&self, user_id: Uuid) -> Result<Vec<UserRole>, AppError>;
}

/// `app_user` columns, listed once.
const USER_FIELDS: &str = "id, email, password_hash, dttm_created, dttm_updated";
/// `user_role` columns, listed once.
const ROLE_FIELDS: &str = "id, user_id, role, scope_id, valid_from, valid_to";

/// [`UserRepository`] over a PostgreSQL pool.
pub struct PgUserRepository {
    executor: QueryExecutor,
}

impl PgUserRepository {
    /// Creates a new repository from a connection pool.
    #[must_use]
    pub fn new(pool: PgPool) -> Self {
        Self {
            executor: QueryExecutor::new(pool),
        }
    }
}

#[async_trait]
impl UserRepository for PgUserRepository {
    /// Finds a user by email.
    /// # Errors
    /// [`AppError::Database`] on query failure.
    #[instrument(skip(self))]
    async fn find_by_email(&self, email: &str) -> Result<Option<User>, AppError> {
        let sql = format!("SELECT {USER_FIELDS} FROM app_user WHERE email = $1");
        let args = match Args::new().push(email.to_string()).build() {
            Ok(args) => args,
            Err(e) => return Err(e),
        };
        self.executor.fetch_optional(&sql, args).await
    }

    /// Finds a user by id.
    /// # Errors
    /// [`AppError::Database`] on query failure.
    #[instrument(skip(self))]
    async fn find_by_id(&self, id: Uuid) -> Result<Option<User>, AppError> {
        let sql = format!("SELECT {USER_FIELDS} FROM app_user WHERE id = $1");
        let args = match Args::new().push(id).build() {
            Ok(args) => args,
            Err(e) => return Err(e),
        };
        self.executor.fetch_optional(&sql, args).await
    }

    /// Inserts a new user and returns the stored row.
    /// # Errors
    /// [`AppError::Database`] if the insert fails.
    #[instrument(skip(self, user))]
    async fn create_user(&self, user: &NewUser) -> Result<User, AppError> {
        let sql = format!(
            "INSERT INTO app_user (id, email, password_hash) VALUES ($1, $2, $3) RETURNING {USER_FIELDS}"
        );
        let args = match Args::new()
            .push(Uuid::new_v4())
            .push(user.email.clone())
            .push(user.password_hash.clone())
            .build()
        {
            Ok(args) => args,
            Err(e) => return Err(e),
        };
        self.executor.fetch_one(&sql, args).await
    }

    /// Grants a role to a user and returns the stored grant.
    /// # Errors
    /// [`AppError::Database`] if the insert fails.
    #[instrument(skip(self))]
    async fn add_role(
        &self,
        user_id: Uuid,
        role: Role,
        scope_id: Option<Uuid>,
    ) -> Result<UserRole, AppError> {
        let sql = format!(
            "INSERT INTO user_role (id, user_id, role, scope_id) VALUES ($1, $2, $3, $4) RETURNING {ROLE_FIELDS}"
        );
        let args = match Args::new()
            .push(Uuid::new_v4())
            .push(user_id)
            .push(role.as_str().to_string())
            .push(scope_id)
            .build()
        {
            Ok(args) => args,
            Err(e) => return Err(e),
        };
        self.executor.fetch_one(&sql, args).await
    }

    /// Returns every role grant of a user.
    /// # Errors
    /// [`AppError::Database`] on query failure.
    #[instrument(skip(self))]
    async fn find_roles(&self, user_id: Uuid) -> Result<Vec<UserRole>, AppError> {
        let sql = format!("SELECT {ROLE_FIELDS} FROM user_role WHERE user_id = $1");
        let args = match Args::new().push(user_id).build() {
            Ok(args) => args,
            Err(e) => return Err(e),
        };
        self.executor.fetch_all(&sql, args).await
    }
}

/// DI alias for the service layer.
pub type DynUserRepository = Arc<dyn UserRepository>;

// ─── Tests ───────────────────────────────────────────────────────────────────

/// Unit test cases
#[cfg(test)]
mod tests {
    use super::*;
    use chrono::{TimeZone, Utc};

    const STUB_EMAIL: &str = "a@b.com";

    /// Scenario:
    /// The mocked repository finds a user by email
    /// Expectation:
    /// It returns the stored user with that email
    #[tokio::test]
    async fn when_find_by_email_should_return_user() {
        let mut mock = MockUserRepository::new();
        mock.expect_find_by_email()
            .return_once(|email| Ok(Some(make_user(email))));

        let user = mock.find_by_email(STUB_EMAIL).await.unwrap();

        assert_eq!(STUB_EMAIL, user.unwrap().email);
    }

    // ── Helpers ──────────────────────────────────────────────────────────────────

    /// Builds a [`User`] stub for the given email.
    fn make_user(email: &str) -> User {
        let stub_dt = Utc.timestamp_millis_opt(1705315800000).unwrap();
        User {
            id: Uuid::new_v4(),
            email: email.to_string(),
            password_hash: "argon2-hash".to_string(),
            dttm_created: stub_dt,
            dttm_updated: stub_dt,
        }
    }
}

// End of File
