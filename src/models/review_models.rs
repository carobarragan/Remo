//! src/models/review_models.rs
//! Domain entities for driver reviews and product suggestions.

use chrono::{DateTime, Utc};
use sqlx::FromRow;
use uuid::Uuid;

/// A post-dispatch rating left by a driver.
#[derive(Debug, Clone, FromRow)]
pub struct Review {
    /// Primary key.
    pub id: Uuid,
    /// The dispatch this review belongs to.
    pub dispatch_id: Uuid,
    /// The user who submitted the review.
    pub user_id: Uuid,
    /// The tow unit that serviced the dispatch (if known).
    pub unit_id: Option<Uuid>,
    /// Sentiment bucket: `"positive"`, `"neutral"`, or `"negative"`.
    pub sentiment: String,
    /// Numeric score (e.g. 1–5).
    pub score: i32,
    /// Free-form tags chosen by the driver.
    pub tags: Vec<String>,
    /// Short AI-generated or manual summary.
    pub summary: Option<String>,
    /// Full conversation transcript stored as JSON.
    pub conversation: Option<serde_json::Value>,
    /// When the review was submitted.
    pub created_at: DateTime<Utc>,
}

/// A user-submitted product suggestion.
#[derive(Debug, Clone, FromRow)]
pub struct Suggestion {
    /// Primary key.
    pub id: Uuid,
    /// The user who submitted the suggestion.
    pub user_id: Uuid,
    /// Category label (e.g. `"ui"`, `"dispatch"`, `"pricing"`).
    pub category: String,
    /// The suggestion text.
    pub message: String,
    /// Running vote count maintained by the DB trigger / update.
    pub votes: i32,
    /// When the suggestion was created.
    pub created_at: DateTime<Utc>,
}

// End of File
