//! src/stub/review_stub.rs
//! Test fixtures for reviews and suggestions.

use chrono::Utc;
use uuid::Uuid;

use crate::{
    dtos::review_dto::{ReviewStats, TagCount},
    models::review_models::{Review, Suggestion},
};

/// Builds a [`Review`] with sensible defaults (positive, score 5).
#[must_use]
pub fn make_review() -> Review {
    Review {
        id: Uuid::new_v4(),
        dispatch_id: Uuid::new_v4(),
        user_id: Uuid::new_v4(),
        unit_id: None,
        sentiment: "positive".to_string(),
        score: 5,
        tags: vec![],
        summary: None,
        conversation: None,
        created_at: Utc::now(),
    }
}

/// Builds a [`Suggestion`] with sensible defaults.
#[must_use]
pub fn make_suggestion() -> Suggestion {
    Suggestion {
        id: Uuid::new_v4(),
        user_id: Uuid::new_v4(),
        category: "ui".to_string(),
        message: "dark mode".to_string(),
        votes: 3,
        created_at: Utc::now(),
    }
}

/// Builds a [`ReviewStats`] with sensible defaults.
#[must_use]
pub fn make_review_stats() -> ReviewStats {
    ReviewStats {
        avg_score: 4.2,
        total: 10,
        positive: 7,
        neutral: 2,
        negative: 1,
        top_tags: vec![TagCount { tag: "fast".to_string(), count: 5 }],
    }
}

// End of File
