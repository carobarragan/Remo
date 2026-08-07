//! src/services/review_service.rs
//! Business logic for the review and suggestion resource.

use std::sync::Arc;

use async_trait::async_trait;
use uuid::Uuid;

use crate::{
    core::errors::AppError,
    dtos::review_dto::{CreateReviewBody, CreateSuggestionBody, ReviewStats},
    models::review_models::{Review, Suggestion},
    repositories::review_repository::DynReviewRepository,
};

/// Business logic for reviews and suggestions.
#[cfg_attr(test, mockall::automock)]
#[async_trait]
pub trait ReviewServiceTrait: Send + Sync {
    /// Creates a review on behalf of `user_id`.
    /// # Errors
    /// [`AppError::Database`] on persistence failure.
    async fn create_review(&self, user_id: Uuid, body: &CreateReviewBody) -> Result<Review, AppError>;

    /// Lists reviews, optionally filtered to the last `days` days.
    /// # Errors
    /// [`AppError::Database`] on query failure.
    async fn list_reviews(&self, days: Option<i32>) -> Result<Vec<Review>, AppError>;

    /// Returns aggregate stats for the last `days` days.
    /// # Errors
    /// [`AppError::Database`] on query failure.
    async fn review_stats(&self, days: i32) -> Result<ReviewStats, AppError>;

    /// Creates a suggestion on behalf of `user_id`.
    /// # Errors
    /// [`AppError::Database`] on persistence failure.
    async fn create_suggestion(&self, user_id: Uuid, body: &CreateSuggestionBody) -> Result<Suggestion, AppError>;

    /// Lists suggestions with the given sort order and limit.
    /// # Errors
    /// [`AppError::Database`] on query failure.
    async fn list_suggestions(&self, sort: &str, limit: i64) -> Result<Vec<Suggestion>, AppError>;

    /// Casts a vote for the given suggestion on behalf of `user_id`.
    /// # Errors
    /// [`AppError::Database`] on failure.
    async fn vote_suggestion(&self, suggestion_id: Uuid, user_id: Uuid) -> Result<(), AppError>;

    /// Returns the suggestion ids already voted by `user_id`.
    /// # Errors
    /// [`AppError::Database`] on query failure.
    async fn user_voted_suggestions(&self, user_id: Uuid) -> Result<Vec<Uuid>, AppError>;
}

/// [`ReviewServiceTrait`] implementation over an injected repository.
pub struct ReviewService {
    review_repository: DynReviewRepository,
}

impl ReviewService {
    /// Creates a new service by injecting the repository.
    #[must_use]
    pub fn new(review_repository: DynReviewRepository) -> Self {
        Self { review_repository }
    }
}

/// DI alias for the router state.
pub type DynReviewService = Arc<dyn ReviewServiceTrait + Send + Sync>;

#[async_trait]
impl ReviewServiceTrait for ReviewService {
    async fn create_review(&self, user_id: Uuid, body: &CreateReviewBody) -> Result<Review, AppError> {
        self.review_repository.create_review(user_id, body).await
    }

    async fn list_reviews(&self, days: Option<i32>) -> Result<Vec<Review>, AppError> {
        self.review_repository.list_reviews(days).await
    }

    async fn review_stats(&self, days: i32) -> Result<ReviewStats, AppError> {
        self.review_repository.review_stats(days).await
    }

    async fn create_suggestion(&self, user_id: Uuid, body: &CreateSuggestionBody) -> Result<Suggestion, AppError> {
        self.review_repository.create_suggestion(user_id, body).await
    }

    async fn list_suggestions(&self, sort: &str, limit: i64) -> Result<Vec<Suggestion>, AppError> {
        self.review_repository.list_suggestions(sort, limit).await
    }

    async fn vote_suggestion(&self, suggestion_id: Uuid, user_id: Uuid) -> Result<(), AppError> {
        self.review_repository.vote_suggestion(suggestion_id, user_id).await
    }

    async fn user_voted_suggestions(&self, user_id: Uuid) -> Result<Vec<Uuid>, AppError> {
        self.review_repository.user_voted_suggestions(user_id).await
    }
}

// ─── Tests ───────────────────────────────────────────────────────────────────

/// Unit test cases
#[cfg(test)]
mod tests {
    use super::*;
    use crate::dtos::review_dto::{CreateReviewBody, ReviewStats, TagCount};
    use crate::repositories::review_repository::MockReviewRepository;
    use chrono::Utc;

    fn stub_review() -> Review {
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

    fn stub_suggestion() -> Suggestion {
        Suggestion {
            id: Uuid::new_v4(),
            user_id: Uuid::new_v4(),
            category: "ui".to_string(),
            message: "dark mode".to_string(),
            votes: 3,
            created_at: Utc::now(),
        }
    }

    fn stub_stats() -> ReviewStats {
        ReviewStats {
            avg_score: 4.2,
            total: 10,
            positive: 7,
            neutral: 2,
            negative: 1,
            top_tags: vec![TagCount { tag: "fast".to_string(), count: 5 }],
        }
    }

    /// Scenario:
    /// The service is asked to create a review
    /// Expectation:
    /// It delegates to the repository and returns the review
    #[tokio::test]
    async fn when_create_review_should_delegate_to_repo() {
        let mut mock = MockReviewRepository::new();
        mock.expect_create_review()
            .return_once(|_, _| Ok(stub_review()));
        let svc = ReviewService::new(Arc::new(mock));

        let body = CreateReviewBody {
            dispatch_id: Uuid::new_v4(),
            unit_id: None,
            sentiment: "positive".to_string(),
            score: 5,
            tags: vec![],
            summary: None,
            conversation: None,
        };
        let result = svc.create_review(Uuid::new_v4(), &body).await;
        assert!(result.is_ok());
    }

    /// Scenario:
    /// The service is asked for review stats
    /// Expectation:
    /// It delegates and returns the stats
    #[tokio::test]
    async fn when_review_stats_should_delegate_to_repo() {
        let mut mock = MockReviewRepository::new();
        mock.expect_review_stats()
            .return_once(|_| Ok(stub_stats()));
        let svc = ReviewService::new(Arc::new(mock));

        let result = svc.review_stats(30).await.unwrap();
        assert_eq!(10, result.total);
    }

    /// Scenario:
    /// The service is asked to list suggestions
    /// Expectation:
    /// It delegates and returns the list
    #[tokio::test]
    async fn when_list_suggestions_should_delegate_to_repo() {
        let mut mock = MockReviewRepository::new();
        mock.expect_list_suggestions()
            .return_once(|_, _| Ok(vec![stub_suggestion()]));
        let svc = ReviewService::new(Arc::new(mock));

        let result = svc.list_suggestions("votes", 20).await.unwrap();
        assert_eq!(1, result.len());
    }

    /// Scenario:
    /// The service is asked to vote on a suggestion
    /// Expectation:
    /// It delegates and returns Ok(())
    #[tokio::test]
    async fn when_vote_suggestion_should_delegate_to_repo() {
        let mut mock = MockReviewRepository::new();
        mock.expect_vote_suggestion()
            .return_once(|_, _| Ok(()));
        let svc = ReviewService::new(Arc::new(mock));

        let result = svc.vote_suggestion(Uuid::new_v4(), Uuid::new_v4()).await;
        assert!(result.is_ok());
    }
}

// End of File
