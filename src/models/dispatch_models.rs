//! src/models/dispatch_models.rs
//! Row of the `dispatch` table: one dispatch job (tow/assistance). See docs/DOMINIO.md 5.

use chrono::{DateTime, Utc};
use sqlx::FromRow;
use uuid::Uuid;

use crate::enums::{dispatch_status_enum::DispatchStatus, role_enum::Role};

/// A dispatch as stored in the `dispatch` table.
#[derive(Debug, Clone, FromRow)]
pub struct Dispatch {
    /// Primary key.
    pub id: Uuid,
    /// Foreign key to the vehicle this dispatch is for.
    pub vehicle_id: Uuid,
    /// Lifecycle state, decoded from its canonical text column.
    #[sqlx(try_from = "String")]
    pub status: DispatchStatus,
    /// Latitude where the vehicle is stranded (captured at creation).
    pub incident_lat: Option<f64>,
    /// Longitude where the vehicle is stranded.
    pub incident_lon: Option<f64>,
    /// The tow unit assigned after an offer is accepted.
    pub assigned_unit_id: Option<Uuid>,
    /// Photos taken during intake (JSONB array of {mime_type, data, description}).
    pub photos: Option<serde_json::Value>,
    /// Creation timestamp.
    pub dttm_created: DateTime<Utc>,
    /// Last update timestamp.
    pub dttm_updated: DateTime<Utc>,
    /// 4-digit delivery verification code.
    #[sqlx(default)]
    pub delivery_code: Option<String>,
    /// Plate of the assigned tow unit (populated via LEFT JOIN, absent in INSERT/UPDATE).
    #[sqlx(default)]
    pub assigned_unit_plate: Option<String>,
    /// Tow type of the assigned unit (populated via LEFT JOIN).
    #[sqlx(default)]
    pub assigned_unit_tow_type: Option<String>,
    /// Email of the operator driving the assigned unit (populated via LEFT JOIN).
    #[sqlx(default)]
    pub assigned_operator_email: Option<String>,
    /// Name of the operator driving the assigned unit (populated via LEFT JOIN).
    #[sqlx(default)]
    pub assigned_operator_name: Option<String>,
}

/// A recorded state transition — the dispatch event log (outbox record half). See 5-6.
#[derive(Debug, Clone, FromRow)]
pub struct DispatchEvent {
    /// Primary key.
    pub id: Uuid,
    /// The dispatch this event belongs to.
    pub dispatch_id: Uuid,
    /// State before the transition.
    #[sqlx(try_from = "String")]
    pub from_status: DispatchStatus,
    /// State after the transition.
    #[sqlx(try_from = "String")]
    pub to_status: DispatchStatus,
    /// The user who performed the transition.
    pub actor_id: Uuid,
    /// The role they acted as.
    #[sqlx(try_from = "String")]
    pub actor_role: Role,
    /// When it happened.
    pub dttm_created: DateTime<Utc>,
}

// ─── Tests ───────────────────────────────────────────────────────────────────

/// Unit test cases
#[cfg(test)]
mod tests {
    use super::*;
    use chrono::TimeZone;

    const STUB_DTTM_MS: i64 = 1705315800000;

    /// Scenario:
    /// A freshly built dispatch row is cloned
    /// Expectation:
    /// The clone preserves id, vehicle_id and status
    #[test]
    fn when_cloning_service_should_preserve_fields() {
        let dispatch = make_service();
        let cloned = dispatch.clone();
        assert_eq!(cloned.id, dispatch.id);
        assert_eq!(cloned.vehicle_id, dispatch.vehicle_id);
        assert_eq!(cloned.status, DispatchStatus::Requested);
    }

    // ── Helpers ──────────────────────────────────────────────────────────────────

    /// Builds a [`Dispatch`] stub for use in test fixtures.
    fn make_service() -> Dispatch {
        let stub_dt = Utc.timestamp_millis_opt(STUB_DTTM_MS).unwrap();
        Dispatch {
            id: Uuid::new_v4(),
            vehicle_id: Uuid::new_v4(),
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
