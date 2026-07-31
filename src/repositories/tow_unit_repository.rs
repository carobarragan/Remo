//! src/repositories/tow_unit_repository.rs
//! Data access for the `tow_unit` entity: registration and available-unit lookup.

use std::sync::Arc;

use async_trait::async_trait;
use sqlx::PgPool;
use tracing::instrument;
use uuid::Uuid;

use crate::{
    core::errors::AppError,
    models::tow_unit_models::{NewTowUnit, TowUnit},
    utils::db_query::{Args, QueryExecutor},
};

/// Data-access contract for the `tow_unit` entity.
#[cfg_attr(test, mockall::automock)]
#[async_trait]
pub trait TowUnitRepository: Send + Sync {
    /// Registers a new (available) tow unit and returns the stored row.
    /// # Errors
    /// [`AppError::Database`] if the insert fails.
    async fn create(&self, unit: &NewTowUnit) -> Result<TowUnit, AppError>;

    /// Returns every unit currently available for matching.
    /// # Errors
    /// [`AppError::Database`] on query failure.
    async fn find_available(&self) -> Result<Vec<TowUnit>, AppError>;
}

/// `tow_unit` columns, listed once.
const SELECT_FIELDS: &str =
    "id, plate, tow_type, capabilities, lat, lon, status, dttm_created, dttm_updated";

/// [`TowUnitRepository`] over a PostgreSQL pool.
pub struct PgTowUnitRepository {
    executor: QueryExecutor,
}

impl PgTowUnitRepository {
    /// Creates a new repository from a connection pool.
    #[must_use]
    pub fn new(pool: PgPool) -> Self {
        Self {
            executor: QueryExecutor::new(pool),
        }
    }
}

#[async_trait]
impl TowUnitRepository for PgTowUnitRepository {
    /// Registers a new (available) tow unit and returns the stored row.
    /// # Errors
    /// [`AppError::Database`] if the insert fails.
    #[instrument(skip(self))]
    async fn create(&self, unit: &NewTowUnit) -> Result<TowUnit, AppError> {
        let sql = format!(
            "INSERT INTO tow_unit (id, plate, tow_type, capabilities, lat, lon) \
             VALUES ($1, $2, $3, $4, $5, $6) RETURNING {SELECT_FIELDS}"
        );
        let args = match Args::new()
            .push(Uuid::new_v4())
            .push(unit.plate.clone())
            .push(unit.tow_type.as_str().to_string())
            .push(unit.capabilities.clone())
            .push(unit.lat)
            .push(unit.lon)
            .build()
        {
            Ok(args) => args,
            Err(e) => return Err(e),
        };
        self.executor.fetch_one(&sql, args).await
    }

    /// Returns every unit currently available for matching.
    /// # Errors
    /// [`AppError::Database`] on query failure.
    #[instrument(skip(self))]
    async fn find_available(&self) -> Result<Vec<TowUnit>, AppError> {
        let sql = format!("SELECT {SELECT_FIELDS} FROM tow_unit WHERE status = 'available'");
        let args = match Args::new().build() {
            Ok(args) => args,
            Err(e) => return Err(e),
        };
        self.executor.fetch_all(&sql, args).await
    }
}

/// DI alias for the service layer.
pub type DynTowUnitRepository = Arc<dyn TowUnitRepository>;

// ─── Tests ───────────────────────────────────────────────────────────────────

/// Unit test cases
#[cfg(test)]
mod tests {
    use super::*;
    use crate::enums::{tow_type_enum::TowType, unit_status_enum::UnitStatus};
    use chrono::{TimeZone, Utc};

    const STUB_PLATE: &str = "TOW001";

    /// Scenario:
    /// The mocked repository registers a unit
    /// Expectation:
    /// It returns the stored row with the same plate, available
    #[tokio::test]
    async fn when_create_is_called_should_return_available_unit() {
        let mut mock = MockTowUnitRepository::new();
        mock.expect_create()
            .return_once(|unit| Ok(make_unit(&unit.plate)));

        let unit = mock.create(&make_new_unit()).await.unwrap();

        assert_eq!(STUB_PLATE, unit.plate);
        assert_eq!(UnitStatus::Available, unit.status);
    }

    // ── Helpers ──────────────────────────────────────────────────────────────────

    /// Builds a [`NewTowUnit`] stub for the repository test fixtures.
    fn make_new_unit() -> NewTowUnit {
        NewTowUnit {
            plate: STUB_PLATE.to_string(),
            tow_type: TowType::Flatbed,
            capabilities: vec![],
            lat: -34.6,
            lon: -58.4,
        }
    }

    /// Builds a stored [`TowUnit`] stub for the given plate.
    fn make_unit(plate: &str) -> TowUnit {
        let stub_dt = Utc.timestamp_millis_opt(1705315800000).unwrap();
        TowUnit {
            id: Uuid::new_v4(),
            plate: plate.to_string(),
            tow_type: TowType::Flatbed,
            capabilities: vec![],
            lat: -34.6,
            lon: -58.4,
            status: UnitStatus::Available,
            dttm_created: stub_dt,
            dttm_updated: stub_dt,
        }
    }
}

// End of File
