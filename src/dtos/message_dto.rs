//! src/dtos/message_dto.rs
//! Request/response DTOs for dispatch chat messages.

use chrono::serde::ts_milliseconds::serialize as ts_to_ms;
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;
use uuid::Uuid;

use crate::models::message_models::DispatchMessage;

/// Payload to send a new message in the dispatch chat.
#[derive(Debug, Deserialize, ToSchema)]
pub struct SendMessageRequest {
    /// Text body (optional if photo_data is present).
    pub body: Option<String>,
    /// Photo attachment as `{mime_type, data}` (optional if body is present).
    pub photo_data: Option<serde_json::Value>,
}

/// A dispatch chat message as returned by the API.
#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct MessageResponse {
    /// Unique message id.
    pub id: Uuid,
    /// The dispatch this message belongs to.
    pub dispatch_id: Uuid,
    /// The user who sent it.
    pub sender_id: Uuid,
    /// Role of the sender.
    pub sender_role: String,
    /// Text body.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub body: Option<String>,
    /// Photo attachment.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub photo_data: Option<serde_json::Value>,
    /// When it was sent, as Unix ms.
    #[serde(serialize_with = "ts_to_ms")]
    #[schema(value_type = i64)]
    pub dttm_created: DateTime<Utc>,
}

impl From<DispatchMessage> for MessageResponse {
    fn from(m: DispatchMessage) -> Self {
        Self {
            id: m.id,
            dispatch_id: m.dispatch_id,
            sender_id: m.sender_id,
            sender_role: m.sender_role,
            body: m.body,
            photo_data: m.photo_data,
            dttm_created: m.dttm_created,
        }
    }
}

/// Operator profile as returned by the API.
#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct OperatorProfileResponse {
    /// Operator name.
    pub name: String,
    /// Operator email.
    pub email: String,
    /// Assigned tow unit plate.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub unit_plate: Option<String>,
    /// Assigned tow unit type.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub unit_tow_type: Option<String>,
}

// End of File
