//! src/models/tow_unit_models.rs
//! Row of the `tow_unit` table: one fleet unit available for matching. See docs/ANALISIS.md 5.1.

use chrono::{DateTime, Utc};
use sqlx::FromRow;
use uuid::Uuid;

use crate::enums::{tow_type_enum::TowType, unit_status_enum::UnitStatus};

/// A tow unit as stored in the `tow_unit` table.
#[derive(Debug, Clone, FromRow)]
pub struct TowUnit {
    /// Primary key.
    pub id: Uuid,
    /// Unit plate.
    pub plate: String,
    /// Equipment type it carries.
    #[sqlx(try_from = "String")]
    pub tow_type: TowType,
    /// Capabilities it offers, as canonical text (see [`crate::enums::capability_enum`]).
    pub capabilities: Vec<String>,
    /// Latitude of its current position.
    pub lat: f64,
    /// Longitude of its current position.
    pub lon: f64,
    /// Availability status.
    #[sqlx(try_from = "String")]
    pub status: UnitStatus,
    /// The operator who registered this unit (nullable; set on creation).
    pub operator_user_id: Option<Uuid>,
    /// Whether the operator has marked themselves as available for new jobs.
    pub available: bool,
    /// Creation timestamp.
    pub dttm_created: DateTime<Utc>,
    /// Last update timestamp.
    pub dttm_updated: DateTime<Utc>,
}

/// Raw attributes to register a tow unit (no id/status/timestamps).
#[derive(Debug, Clone)]
pub struct NewTowUnit {
    /// Unit plate.
    pub plate: String,
    /// Equipment type.
    pub tow_type: TowType,
    /// Capabilities in canonical text.
    pub capabilities: Vec<String>,
    /// Latitude.
    pub lat: f64,
    /// Longitude.
    pub lon: f64,
    /// The operator who is registering this unit (from auth token).
    pub operator_user_id: Option<Uuid>,
}

// ─── Tests ───────────────────────────────────────────────────────────────────

/// Unit test cases
#[cfg(test)]
mod tests {
    use super::*;
    use chrono::TimeZone;

    const STUB_PLATE: &str = "TOW001";

    /// Scenario:
    /// A tow unit row is cloned
    /// Expectation:
    /// The clone preserves plate, tow type and status
    #[test]
    fn when_cloning_unit_should_preserve_fields() {
        let stub_dt = Utc.timestamp_millis_opt(1705315800000).unwrap();
        let unit = TowUnit {
            id: Uuid::new_v4(),
            plate: STUB_PLATE.to_string(),
            tow_type: TowType::Flatbed,
            capabilities: vec!["ev_certified".to_string()],
            lat: -34.6,
            lon: -58.4,
            status: UnitStatus::Available,
            operator_user_id: None,
            available: true,
            dttm_created: stub_dt,
            dttm_updated: stub_dt,
        };
        let cloned = unit.clone();
        assert_eq!(STUB_PLATE, cloned.plate);
        assert_eq!(TowType::Flatbed, cloned.tow_type);
        assert_eq!(UnitStatus::Available, cloned.status);
    }
}

// End of File
