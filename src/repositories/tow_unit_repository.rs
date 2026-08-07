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

    /// Returns all tow units owned by the given operator.
    /// # Errors
    /// [`AppError::Database`] on query failure.
    async fn find_by_operator(&self, user_id: Uuid) -> Result<Vec<TowUnit>, AppError>;

    /// Updates the position of a tow unit owned by the given operator.
    /// Returns [`AppError::NotFound`] if no matching unit exists (wrong owner or id).
    /// # Errors
    /// [`AppError::Database`] on query failure; [`AppError::NotFound`] if no row matched.
    async fn update_position(&self, id: Uuid, operator_id: Uuid, lat: f64, lon: f64) -> Result<(), AppError>;

    /// Sets the `available` flag on a tow unit.
    /// # Errors
    /// [`AppError::Database`] on query failure.
    async fn set_available(&self, id: Uuid, available: bool) -> Result<(), AppError>;
}

/// `tow_unit` columns, listed once.
const SELECT_FIELDS: &str =
    "id, plate, tow_type, capabilities, lat, lon, status, operator_user_id, available, dttm_created, dttm_updated";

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
            "INSERT INTO tow_unit (id, plate, tow_type, capabilities, lat, lon, operator_user_id) \
             VALUES ($1, $2, $3, $4, $5, $6, $7) RETURNING {SELECT_FIELDS}"
        );
        let args = match Args::new()
            .push(Uuid::new_v4())
            .push(unit.plate.clone())
            .push(unit.tow_type.as_str().to_string())
            .push(unit.capabilities.clone())
            .push(unit.lat)
            .push(unit.lon)
            .push(unit.operator_user_id)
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
        let sql = format!("SELECT {SELECT_FIELDS} FROM tow_unit WHERE status = 'available' AND available = true");
        let args = match Args::new().build() {
            Ok(args) => args,
            Err(e) => return Err(e),
        };
        self.executor.fetch_all(&sql, args).await
    }

    /// Returns all tow units owned by the given operator.
    /// # Errors
    /// [`AppError::Database`] on query failure.
    #[instrument(skip(self))]
    async fn find_by_operator(&self, user_id: Uuid) -> Result<Vec<TowUnit>, AppError> {
        let sql = format!("SELECT {SELECT_FIELDS} FROM tow_unit WHERE operator_user_id = $1");
        let args = match Args::new().push(user_id).build() {
            Ok(args) => args,
            Err(e) => return Err(e),
        };
        self.executor.fetch_all(&sql, args).await
    }

    /// Updates the position of a tow unit owned by the given operator.
    /// Returns [`AppError::NotFound`] if no matching unit exists (wrong owner or id).
    /// # Errors
    /// [`AppError::Database`] on query failure; [`AppError::NotFound`] if no row matched.
    #[instrument(skip(self))]
    async fn update_position(&self, id: Uuid, operator_id: Uuid, lat: f64, lon: f64) -> Result<(), AppError> {
        let sql = "UPDATE tow_unit SET lat = $1, lon = $2, dttm_updated = now() WHERE id = $3 AND operator_user_id = $4";
        let args = match Args::new()
            .push(lat)
            .push(lon)
            .push(id)
            .push(operator_id)
            .build()
        {
            Ok(args) => args,
            Err(e) => return Err(e),
        };
        match self.executor.execute(sql, args).await {
            Ok(0) => Err(AppError::NotFound(format!("tow unit `{id}` not found or not owned by caller"))),
            Ok(_) => Ok(()),
            Err(e) => Err(e),
        }
    }

    /// Sets the `available` flag on a tow unit.
    /// # Errors
    /// [`AppError::Database`] on query failure.
    #[instrument(skip(self))]
    async fn set_available(&self, id: Uuid, available: bool) -> Result<(), AppError> {
        let sql = "UPDATE tow_unit SET available = $1, dttm_updated = now() WHERE id = $2";
        let args = match Args::new().push(available).push(id).build() {
            Ok(args) => args,
            Err(e) => return Err(e),
        };
        self.executor.execute(sql, args).await.map(|_| ())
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
            operator_user_id: None,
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
            operator_user_id: None,
            available: true,
            dttm_created: stub_dt,
            dttm_updated: stub_dt,
        }
    }

    /// Scenario:
    /// The mocked repository is asked for units belonging to an operator
    /// Expectation:
    /// It returns the stubbed list
    #[tokio::test]
    async fn when_find_by_operator_should_return_units() {
        let user_id = Uuid::new_v4();
        let mut mock = MockTowUnitRepository::new();
        mock.expect_find_by_operator()
            .return_once(|_| Ok(vec![make_unit("TOW001")]));

        let units = mock.find_by_operator(user_id).await.unwrap();
        assert_eq!(1, units.len());
    }

    /// Scenario:
    /// The mocked repository is asked to update a unit's position
    /// Expectation:
    /// It returns Ok(())
    #[tokio::test]
    async fn when_update_position_should_return_ok() {
        let mut mock = MockTowUnitRepository::new();
        mock.expect_update_position()
            .return_once(|_, _, _, _| Ok(()));

        let result = mock.update_position(Uuid::new_v4(), Uuid::new_v4(), -34.6, -58.4).await;
        assert!(result.is_ok());
    }

    /// Scenario:
    /// The mocked repository is asked to set a unit's availability flag
    /// Expectation:
    /// It returns Ok(())
    #[tokio::test]
    async fn when_set_available_should_return_ok() {
        let mut mock = MockTowUnitRepository::new();
        mock.expect_set_available()
            .return_once(|_, _| Ok(()));

        let result = mock.set_available(Uuid::new_v4(), false).await;
        assert!(result.is_ok());
    }
}

// End of File
