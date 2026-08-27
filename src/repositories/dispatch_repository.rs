//! src/repositories/dispatch_repository.rs
//! Data access for the `dispatch` entity. Services depend on the trait, never the impl.

use std::sync::Arc;

use async_trait::async_trait;
use sqlx::PgPool;
use tracing::instrument;
use uuid::Uuid;

use crate::{
    core::{access_scope::AccessScope, errors::AppError},
    enums::{dispatch_status_enum::DispatchStatus, role_enum::Role},
    models::dispatch_models::{Dispatch, DispatchEvent},
    utils::db_query::{Args, QueryExecutor},
};

/// Data-access contract for the `dispatch` entity.
#[cfg_attr(test, mockall::automock)]
#[async_trait]
pub trait DispatchRepository: Send + Sync {
    /// Inserts a new dispatch (in `requested`) for the vehicle at the incident location.
    /// # Errors
    /// [`AppError::Database`] if the insert fails.
    async fn create(
        &self,
        vehicle_id: Uuid,
        incident_lat: f64,
        incident_lon: f64,
        photos: Option<serde_json::Value>,
    ) -> Result<Dispatch, AppError>;

    /// Finds a dispatch by id within the caller's scope.
    /// # Errors
    /// [`AppError::NotFound`] if none is visible; [`AppError::Database`] on query failure.
    async fn find_by_id(&self, scope: &AccessScope, id: Uuid) -> Result<Dispatch, AppError>;

    /// Sets a dispatch's status and returns the updated row.
    /// # Errors
    /// [`AppError::Database`] if the update fails.
    async fn set_status(&self, id: Uuid, to: DispatchStatus) -> Result<Dispatch, AppError>;

    /// Appends a transition event to the log.
    /// # Errors
    /// [`AppError::Database`] if the insert fails.
    async fn append_event(
        &self,
        dispatch_id: Uuid,
        from: DispatchStatus,
        to: DispatchStatus,
        actor_id: Uuid,
        actor_role: Role,
    ) -> Result<(), AppError>;

    /// Sets the assigned tow unit on a dispatch.
    /// # Errors
    /// [`AppError::Database`] if the update fails.
    async fn set_assigned_unit(&self, dispatch_id: Uuid, unit_id: Uuid) -> Result<(), AppError>;

    /// Returns all dispatches, newest first.
    /// # Errors
    /// [`AppError::Database`] on query failure.
    async fn find_all(&self) -> Result<Vec<Dispatch>, AppError>;

    /// Returns a dispatch's transition events, oldest first.
    /// # Errors
    /// [`AppError::Database`] on query failure.
    async fn find_events(&self, dispatch_id: Uuid) -> Result<Vec<DispatchEvent>, AppError>;

    /// Returns completed dispatches for a tow operator, newest first.
    /// # Errors
    /// [`AppError::Database`] on query failure.
    async fn find_by_operator(&self, operator_user_id: Uuid) -> Result<Vec<Dispatch>, AppError>;

    /// Returns the most recent active dispatch for a driver (via vehicle_owner link).
    /// # Errors
    /// [`AppError::Database`] on query failure.
    async fn find_active_for_driver(&self, user_id: Uuid) -> Result<Option<Dispatch>, AppError>;

    /// Returns dispatches requested by a driver (via vehicle_owner link), newest first.
    /// # Errors
    /// [`AppError::Database`] on query failure.
    async fn find_by_requester(&self, user_id: Uuid) -> Result<Vec<Dispatch>, AppError>;
}

/// `dispatch` columns for RETURNING and unqualified SELECTs.
const SELECT_FIELDS: &str =
    "id, vehicle_id, status, incident_lat, incident_lon, assigned_unit_id, photos, delivery_code, dttm_created, dttm_updated";
/// Enriched columns including tow-unit plate/type and operator email/name (LEFT JOIN tow_unit + app_user).
const SELECT_FIELDS_ENRICHED: &str =
    "d.id, d.vehicle_id, d.status, d.incident_lat, d.incident_lon, d.assigned_unit_id, d.photos, d.delivery_code, d.dttm_created, d.dttm_updated, \
     tu.plate AS assigned_unit_plate, tu.tow_type AS assigned_unit_tow_type, \
     au.email AS assigned_operator_email, au.email AS assigned_operator_name";
const ENRICHED_JOINS: &str =
    " LEFT JOIN tow_unit tu ON tu.id = d.assigned_unit_id \
     LEFT JOIN app_user au ON au.id = tu.operator_user_id";
/// `dispatch_event` columns, listed once.
const EVENT_FIELDS: &str =
    "id, dispatch_id, from_status, to_status, actor_id, actor_role, dttm_created";

/// [`DispatchRepository`] over a PostgreSQL pool.
pub struct PgDispatchRepository {
    executor: QueryExecutor,
}

impl PgDispatchRepository {
    /// Creates a new repository from a connection pool.
    #[must_use]
    pub fn new(pool: PgPool) -> Self {
        Self {
            executor: QueryExecutor::new(pool),
        }
    }
}

#[async_trait]
impl DispatchRepository for PgDispatchRepository {
    /// Inserts a new dispatch (in `requested`) for the given vehicle and returns the stored row.
    /// # Errors
    /// [`AppError::Database`] if the insert fails.
    #[instrument(skip(self))]
    async fn create(
        &self,
        vehicle_id: Uuid,
        incident_lat: f64,
        incident_lon: f64,
        photos: Option<serde_json::Value>,
    ) -> Result<Dispatch, AppError> {
        use rand::Rng;
        let photos_val = photos.unwrap_or_else(|| serde_json::json!([]));
        let delivery_code = format!("{:04}", rand::thread_rng().gen_range(0..10000));
        let sql = format!(
            "INSERT INTO dispatch (id, vehicle_id, status, incident_lat, incident_lon, photos, delivery_code) \
             VALUES ($1, $2, $3, $4, $5, $6, $7) RETURNING {SELECT_FIELDS}"
        );
        let args = match Args::new()
            .push(Uuid::new_v4())
            .push(vehicle_id)
            .push(DispatchStatus::Requested.as_str().to_string())
            .push(incident_lat)
            .push(incident_lon)
            .push(photos_val)
            .push(delivery_code)
            .build()
        {
            Ok(args) => args,
            Err(e) => return Err(e),
        };
        self.executor.fetch_one(&sql, args).await
    }

    /// Finds a dispatch by id within the caller's scope.
    /// # Errors
    /// [`AppError::NotFound`] if none is visible; [`AppError::Database`] on query failure.
    #[instrument(skip(self))]
    async fn find_by_id(&self, scope: &AccessScope, id: Uuid) -> Result<Dispatch, AppError> {
        // Each scope is a WHERE: a driver only sees dispatches for vehicles they own (7.1).
        let (sql, args) = match scope {
            AccessScope::Unrestricted | AccessScope::Organization { .. } => {
                let sql = format!(
                    "SELECT {SELECT_FIELDS_ENRICHED} FROM dispatch d{ENRICHED_JOINS} WHERE d.id = $1"
                );
                let args = match Args::new().push(id).build() {
                    Ok(args) => args,
                    Err(e) => return Err(e),
                };
                (sql, args)
            }
            AccessScope::Driver { user_id } => {
                let sql = format!(
                    "SELECT {SELECT_FIELDS_ENRICHED} FROM dispatch d \
                     JOIN vehicle_owner vo ON vo.vehicle_id = d.vehicle_id \
                     {ENRICHED_JOINS} \
                     WHERE d.id = $1 AND vo.user_id = $2"
                );
                let args = match Args::new().push(id).push(*user_id).build() {
                    Ok(args) => args,
                    Err(e) => return Err(e),
                };
                (sql, args)
            }
        };
        match self.executor.fetch_optional::<Dispatch>(&sql, args).await {
            Ok(Some(dispatch)) => Ok(dispatch),
            Ok(None) => Err(AppError::NotFound(format!("dispatch `{id}` not found"))),
            Err(e) => Err(e),
        }
    }

    /// Sets a dispatch's status and returns the updated row.
    /// # Errors
    /// [`AppError::Database`] if the update fails.
    #[instrument(skip(self))]
    async fn set_status(&self, id: Uuid, to: DispatchStatus) -> Result<Dispatch, AppError> {
        let sql = format!(
            "UPDATE dispatch SET status = $2, dttm_updated = now() WHERE id = $1 RETURNING {SELECT_FIELDS}"
        );
        let args = match Args::new().push(id).push(to.as_str().to_string()).build() {
            Ok(args) => args,
            Err(e) => return Err(e),
        };
        self.executor.fetch_one(&sql, args).await
    }

    /// Appends a transition event to the log.
    /// # Errors
    /// [`AppError::Database`] if the insert fails.
    #[instrument(skip(self))]
    async fn append_event(
        &self,
        dispatch_id: Uuid,
        from: DispatchStatus,
        to: DispatchStatus,
        actor_id: Uuid,
        actor_role: Role,
    ) -> Result<(), AppError> {
        let sql = "INSERT INTO dispatch_event \
                   (id, dispatch_id, from_status, to_status, actor_id, actor_role) \
                   VALUES ($1, $2, $3, $4, $5, $6)";
        let args = match Args::new()
            .push(Uuid::new_v4())
            .push(dispatch_id)
            .push(from.as_str().to_string())
            .push(to.as_str().to_string())
            .push(actor_id)
            .push(actor_role.as_str().to_string())
            .build()
        {
            Ok(args) => args,
            Err(e) => return Err(e),
        };
        match self.executor.execute(sql, args).await {
            Ok(_) => Ok(()),
            Err(e) => Err(e),
        }
    }

    #[instrument(skip(self))]
    async fn find_all(&self) -> Result<Vec<Dispatch>, AppError> {
        let sql = format!(
            "SELECT {SELECT_FIELDS_ENRICHED} FROM dispatch d{ENRICHED_JOINS} ORDER BY d.dttm_created DESC"
        );
        let args = match Args::new().build() {
            Ok(args) => args,
            Err(e) => return Err(e),
        };
        self.executor.fetch_all(&sql, args).await
    }

    /// Sets the assigned tow unit on a dispatch.
    #[instrument(skip(self))]
    async fn set_assigned_unit(&self, dispatch_id: Uuid, unit_id: Uuid) -> Result<(), AppError> {
        let sql = "UPDATE dispatch SET assigned_unit_id = $2, dttm_updated = now() WHERE id = $1";
        let args = match Args::new().push(dispatch_id).push(unit_id).build() {
            Ok(args) => args,
            Err(e) => return Err(e),
        };
        match self.executor.execute(sql, args).await {
            Ok(_) => Ok(()),
            Err(e) => Err(e),
        }
    }

    /// Returns a dispatch's transition events, oldest first.
    /// # Errors
    /// [`AppError::Database`] on query failure.
    #[instrument(skip(self))]
    async fn find_events(&self, dispatch_id: Uuid) -> Result<Vec<DispatchEvent>, AppError> {
        let sql = format!(
            "SELECT {EVENT_FIELDS} FROM dispatch_event WHERE dispatch_id = $1 ORDER BY dttm_created"
        );
        let args = match Args::new().push(dispatch_id).build() {
            Ok(args) => args,
            Err(e) => return Err(e),
        };
        self.executor.fetch_all(&sql, args).await
    }

    /// Returns completed dispatches for a tow operator, newest first.
    /// # Errors
    /// [`AppError::Database`] on query failure.
    #[instrument(skip(self))]
    async fn find_by_operator(&self, operator_user_id: Uuid) -> Result<Vec<Dispatch>, AppError> {
        // Returns all dispatches assigned to this operator's tow units:
        // active ones (assigned, on_route, on_site, towing, delivered, entered_shop)
        // and completed ones (exited_shop), ordered newest first.
        let sql = format!(
            "SELECT {SELECT_FIELDS_ENRICHED} FROM dispatch d \
             JOIN tow_unit tu ON tu.id = d.assigned_unit_id \
             LEFT JOIN app_user au ON au.id = tu.operator_user_id \
             WHERE tu.operator_user_id = $1 \
               AND d.status NOT IN ('requested', 'offered', 'cancelled', 'unserviceable') \
             ORDER BY d.dttm_updated DESC \
             LIMIT 100"
        );
        let args = match Args::new().push(operator_user_id).build() {
            Ok(args) => args,
            Err(e) => return Err(e),
        };
        self.executor.fetch_all(&sql, args).await
    }

    #[instrument(skip(self))]
    async fn find_active_for_driver(&self, user_id: Uuid) -> Result<Option<Dispatch>, AppError> {
        let sql = format!(
            "SELECT {SELECT_FIELDS_ENRICHED} FROM dispatch d \
             JOIN vehicle_owner vo ON vo.vehicle_id = d.vehicle_id \
             {ENRICHED_JOINS} \
             WHERE vo.user_id = $1 \
               AND d.status NOT IN ('cancelled', 'unserviceable', 'exited_shop') \
             ORDER BY d.dttm_updated DESC \
             LIMIT 1"
        );
        let args = match Args::new().push(user_id).build() {
            Ok(args) => args,
            Err(e) => return Err(e),
        };
        self.executor.fetch_optional(&sql, args).await
    }

    #[instrument(skip(self))]
    async fn find_by_requester(&self, user_id: Uuid) -> Result<Vec<Dispatch>, AppError> {
        let sql = format!(
            "SELECT {SELECT_FIELDS_ENRICHED} FROM dispatch d \
             JOIN vehicle_owner vo ON vo.vehicle_id = d.vehicle_id \
             {ENRICHED_JOINS} \
             WHERE vo.user_id = $1 \
             ORDER BY d.dttm_updated DESC \
             LIMIT 100"
        );
        let args = match Args::new().push(user_id).build() {
            Ok(args) => args,
            Err(e) => return Err(e),
        };
        self.executor.fetch_all(&sql, args).await
    }
}

/// DI alias for the dispatch layer.
pub type DynDispatchRepository = Arc<dyn DispatchRepository>;

// ─── Tests ───────────────────────────────────────────────────────────────────

/// Unit test cases
#[cfg(test)]
mod tests {
    use super::*;
    use chrono::{TimeZone, Utc};

    const STUB_DTTM_MS: i64 = 1705315800000;

    /// Scenario:
    /// The mocked repository is asked to create a dispatch for a vehicle
    /// Expectation:
    /// It returns the stubbed row pointing at that vehicle, in the requested state
    #[tokio::test]
    async fn when_create_is_called_should_return_requested_dispatch() {
        let vehicle_id = Uuid::new_v4();
        let mut mock = MockDispatchRepository::new();
        mock.expect_create()
            .return_once(move |vid, _lat, _lon, _photos| Ok(make_dispatch(vid)));

        let dispatch = mock.create(vehicle_id, -34.6, -58.4, None).await.unwrap();

        assert_eq!(vehicle_id, dispatch.vehicle_id);
        assert_eq!(DispatchStatus::Requested, dispatch.status);
    }

    // ── Helpers ──────────────────────────────────────────────────────────────────

    /// Builds a [`Dispatch`] stub in the requested state for the given vehicle.
    fn make_dispatch(vehicle_id: Uuid) -> Dispatch {
        let stub_dt = Utc.timestamp_millis_opt(STUB_DTTM_MS).unwrap();
        Dispatch {
            id: Uuid::new_v4(),
            vehicle_id,
            status: DispatchStatus::Requested,
            incident_lat: Some(-34.6),
            incident_lon: Some(-58.4),
            assigned_unit_id: None,
            photos: None,
            delivery_code: None,
            assigned_unit_plate: None,
            assigned_unit_tow_type: None,
            assigned_operator_email: None,
            assigned_operator_name: None,
            dttm_created: stub_dt,
            dttm_updated: stub_dt,
        }
    }
}

// End of File
