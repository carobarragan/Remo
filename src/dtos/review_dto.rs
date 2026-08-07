//! src/dtos/review_dto.rs
//! Request/response shapes for the review and suggestion endpoints.

use serde::{Deserialize, Serialize};
use uuid::Uuid;

/// Request body for `POST /reviews`.
#[derive(Debug, Deserialize)]
pub struct CreateReviewBody {
    /// The dispatch being reviewed.
    pub dispatch_id: Uuid,
    /// The tow unit that serviced the dispatch (optional).
    pub unit_id: Option<Uuid>,
    /// Sentiment: `"positive"`, `"neutral"`, or `"negative"`.
    pub sentiment: String,
    /// Numeric score (e.g. 1–5).
    pub score: i32,
    /// Free-form tags.
    pub tags: Vec<String>,
    /// Short summary text.
    pub summary: Option<String>,
    /// Full conversation JSON.
    pub conversation: Option<serde_json::Value>,
}

/// API response for a single review.
#[derive(Debug, Serialize)]
pub struct ReviewResponse {
    /// Review id.
    pub id: Uuid,
    /// The reviewed dispatch.
    pub dispatch_id: Uuid,
    /// Sentiment bucket.
    pub sentiment: String,
    /// Numeric score.
    pub score: i32,
    /// Tags applied to this review.
    pub tags: Vec<String>,
    /// Optional summary.
    pub summary: Option<String>,
    /// ISO-8601 creation timestamp.
    pub created_at: String,
}

/// Aggregate statistics for a set of reviews.
#[derive(Debug, Serialize)]
pub struct ReviewStats {
    /// Mean score across the window.
    pub avg_score: f64,
    /// Total number of reviews in the window.
    pub total: i64,
    /// Reviews with `sentiment = 'positive'`.
    pub positive: i64,
    /// Reviews with `sentiment = 'neutral'`.
    pub neutral: i64,
    /// Reviews with `sentiment = 'negative'`.
    pub negative: i64,
    /// Top tags by frequency.
    pub top_tags: Vec<TagCount>,
}

/// A tag together with how many times it appeared.
#[derive(Debug, Serialize)]
pub struct TagCount {
    /// The tag string.
    pub tag: String,
    /// Number of reviews that contain this tag.
    pub count: i64,
}

/// Request body for `POST /suggestions`.
#[derive(Debug, Deserialize)]
pub struct CreateSuggestionBody {
    /// Category label.
    pub category: String,
    /// The suggestion text.
    pub message: String,
}

/// API response for a single suggestion.
#[derive(Debug, Serialize)]
pub struct SuggestionResponse {
    /// Suggestion id.
    pub id: Uuid,
    /// Category label.
    pub category: String,
    /// Suggestion text.
    pub message: String,
    /// Current vote count.
    pub votes: i32,
    /// ISO-8601 creation timestamp.
    pub created_at: String,
    /// Whether the requesting user has already voted.
    pub voted_by_me: bool,
}

// End of File
