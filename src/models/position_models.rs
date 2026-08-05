//! src/models/position_models.rs
//! Position update broadcast model for live tracking.

use serde::Serialize;
use uuid::Uuid;

/// A position update published to the broadcast channel for SSE consumers.
#[derive(Debug, Clone, Serialize)]
pub struct PositionUpdate {
    /// The tow unit that moved.
    pub unit_id: Uuid,
    /// New latitude.
    pub lat: f64,
    /// New longitude.
    pub lon: f64,
    /// ISO-8601 timestamp of the update.
    pub timestamp: String,
}

// End of File
