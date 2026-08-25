//! src/models/message_models.rs
//! Row of the `dispatch_message` table: a chat message between driver and tow operator.

use chrono::{DateTime, Utc};
use sqlx::FromRow;
use uuid::Uuid;

/// A message in the dispatch chat, as stored in the `dispatch_message` table.
#[derive(Debug, Clone, FromRow)]
pub struct DispatchMessage {
    /// Primary key.
    pub id: Uuid,
    /// The dispatch this message belongs to.
    pub dispatch_id: Uuid,
    /// The user who sent the message.
    pub sender_id: Uuid,
    /// Role of the sender (`driver` or `tow_operator`).
    pub sender_role: String,
    /// Text body (null if photo-only).
    pub body: Option<String>,
    /// Photo attachment as JSONB `{mime_type, data}` (null if text-only).
    pub photo_data: Option<serde_json::Value>,
    /// Creation timestamp.
    pub dttm_created: DateTime<Utc>,
}

// End of File
