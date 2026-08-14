//! src/utils/db_query.rs
//! Single point where SQLx is used. Repositories go through [`QueryExecutor`] + [`Args`]
//! instead of importing SQLx directly, so swapping the driver only touches this file.

use sqlx::{
    Encode, FromRow, PgPool, Type,
    postgres::{PgArguments, PgRow},
};

use crate::core::errors::AppError;

/// Runs SQL against a PostgreSQL pool and maps every failure to [`AppError`].
pub struct QueryExecutor {
    pool: PgPool,
}

impl QueryExecutor {
    /// Creates a new executor from a connection pool.
    #[must_use]
    pub fn new(pool: PgPool) -> Self {
        Self { pool }
    }

    /// Runs a query and returns all matching rows.
    /// # Errors
    /// [`AppError::Database`] if the query fails.
    pub async fn fetch_all<T>(&self, sql: &str, args: PgArguments) -> Result<Vec<T>, AppError>
    where
        T: for<'r> FromRow<'r, PgRow> + Send + Unpin,
    {
        match sqlx::query_as_with(sql, args).fetch_all(&self.pool).await {
            Ok(rows) => Ok(rows),
            Err(e) => Err(AppError::from(e)),
        }
    }

    /// Runs a query and returns exactly one row.
    /// # Errors
    /// [`AppError::Database`] if no row exists or the query fails.
    pub async fn fetch_one<T>(&self, sql: &str, args: PgArguments) -> Result<T, AppError>
    where
        T: for<'r> FromRow<'r, PgRow> + Send + Unpin,
    {
        match sqlx::query_as_with(sql, args).fetch_one(&self.pool).await {
            Ok(row) => Ok(row),
            Err(e) => Err(AppError::from(e)),
        }
    }

    /// Runs a query and returns `Some(row)` if present, `None` otherwise.
    /// # Errors
    /// [`AppError::Database`] if the query fails.
    pub async fn fetch_optional<T>(
        &self,
        sql: &str,
        args: PgArguments,
    ) -> Result<Option<T>, AppError>
    where
        T: for<'r> FromRow<'r, PgRow> + Send + Unpin,
    {
        match sqlx::query_as_with(sql, args)
            .fetch_optional(&self.pool)
            .await
        {
            Ok(row) => Ok(row),
            Err(e) => Err(AppError::from(e)),
        }
    }

    /// Runs a write statement and returns the number of rows affected.
    /// # Errors
    /// [`AppError::Database`] if the statement fails.
    pub async fn execute(&self, sql: &str, args: PgArguments) -> Result<u64, AppError> {
        match sqlx::query_with(sql, args).execute(&self.pool).await {
            Ok(result) => Ok(result.rows_affected()),
            Err(e) => Err(AppError::from(e)),
        }
    }
}

/// Fluent builder for positional query parameters: `Args::new().push(a).push(b).build()?`.
pub struct Args {
    args: PgArguments,
    error: Option<String>,
}

impl Args {
    /// Creates an empty parameter list.
    #[must_use]
    pub fn new() -> Self {
        Self {
            args: PgArguments::default(),
            error: None,
        }
    }

    /// Appends a positional parameter; a binding failure is stored for [`build`](Self::build).
    #[must_use]
    pub fn push<T>(mut self, value: T) -> Self
    where
        T: Send + for<'q> Encode<'q, sqlx::Postgres> + Type<sqlx::Postgres>,
    {
        match self.error {
            Some(_) => {}
            None => {
                use sqlx::Arguments;
                match self.args.add(value) {
                    Ok(()) => {}
                    Err(e) => self.error = Some(e.to_string()),
                }
            }
        }
        self
    }

    /// Finalises the parameter list.
    /// # Errors
    /// [`AppError::Internal`] if any [`push`](Self::push) failed to bind.
    pub fn build(self) -> Result<PgArguments, AppError> {
        match self.error {
            Some(msg) => Err(AppError::Internal(format!(
                "Failed to bind query argument: {msg}"
            ))),
            None => Ok(self.args),
        }
    }
}

impl Default for Args {
    fn default() -> Self {
        Self::new()
    }
}

// ─── Tests ───────────────────────────────────────────────────────────────────

/// Unit test cases
#[cfg(test)]
mod tests {
    use super::*;

    /// Scenario:
    /// An empty argument list is built
    /// Expectation:
    /// The build succeeds
    #[test]
    fn when_building_args_with_no_fields_should_succeed() -> Result<(), AppError> {
        let _args = Args::new().build()?;
        Ok(())
    }

    /// Scenario:
    /// Several parameters of different types are chained
    /// Expectation:
    /// The build succeeds
    #[test]
    fn when_chaining_args_should_succeed() -> Result<(), AppError> {
        let _args = Args::new()
            .push(1i32)
            .push("hello".to_string())
            .push(None::<String>)
            .build()?;
        Ok(())
    }

    /// Scenario:
    /// Args::default() is used
    /// Expectation:
    /// The build succeeds (same as new)
    #[test]
    fn when_using_default_should_succeed() -> Result<(), AppError> {
        let _args = Args::default().build()?;
        Ok(())
    }

    /// Scenario:
    /// Various types are pushed (uuid, bool, f64, i64)
    /// Expectation:
    /// The build succeeds
    #[test]
    fn when_pushing_various_types_should_succeed() -> Result<(), AppError> {
        let _args = Args::new()
            .push(uuid::Uuid::new_v4())
            .push(true)
            .push(3.14f64)
            .push(42i64)
            .push(None::<uuid::Uuid>)
            .build()?;
        Ok(())
    }

    /// Scenario:
    /// A Vec of UUIDs is pushed
    /// Expectation:
    /// The build succeeds
    #[test]
    fn when_pushing_vec_of_uuids_should_succeed() -> Result<(), AppError> {
        let ids = vec![uuid::Uuid::new_v4(), uuid::Uuid::new_v4()];
        let _args = Args::new().push(&ids[..]).build()?;
        Ok(())
    }

    /// Scenario:
    /// chrono DateTime is pushed
    /// Expectation:
    /// The build succeeds
    #[test]
    fn when_pushing_datetime_should_succeed() -> Result<(), AppError> {
        let now = chrono::Utc::now();
        let _args = Args::new().push(now).build()?;
        Ok(())
    }
}

// End of File
