//! src/services/review_service.rs
//! Business logic for the review and suggestion resource.

use std::sync::Arc;
use std::time::Duration;

use async_trait::async_trait;
use moka::future::Cache;
use tracing::{debug, info};
use uuid::Uuid;

use crate::{
    core::errors::AppError,
    dtos::review_dto::{CreateReviewBody, CreateSuggestionBody, ReviewStats},
    models::review_models::{Review, Suggestion},
    repositories::review_repository::DynReviewRepository,
};

/// TTL for cached review stats (seconds).
const STATS_CACHE_TTL_SECS: u64 = 60;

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
    stats_cache: Cache<i32, ReviewStats>,
}

impl ReviewService {
    /// Creates a new service by injecting the repository.
    #[must_use]
    pub fn new(review_repository: DynReviewRepository) -> Self {
        let stats_cache = Cache::builder()
            .max_capacity(16)
            .time_to_live(Duration::from_secs(STATS_CACHE_TTL_SECS))
            .build();
        Self {
            review_repository,
            stats_cache,
        }
    }
}

/// DI alias for the router state.
pub type DynReviewService = Arc<dyn ReviewServiceTrait + Send + Sync>;

#[async_trait]
impl ReviewServiceTrait for ReviewService {
    async fn create_review(&self, user_id: Uuid, body: &CreateReviewBody) -> Result<Review, AppError> {
        info!("create_review - start user_id={user_id}");
        let review = self.review_repository.create_review(user_id, body).await?;
        self.stats_cache.invalidate_all();
        info!("create_review - completed id={}", review.id);
        Ok(review)
    }

    async fn list_reviews(&self, days: Option<i32>) -> Result<Vec<Review>, AppError> {
        info!("list_reviews - start days={days:?}");
        let reviews = self.review_repository.list_reviews(days).await?;
        info!("list_reviews - completed count={}", reviews.len());
        Ok(reviews)
    }

    async fn review_stats(&self, days: i32) -> Result<ReviewStats, AppError> {
        info!("review_stats - start days={days}");
        match self.stats_cache.get(&days).await {
            Some(cached) => {
                debug!("review_stats - cache hit days={days}");
                Ok(cached)
            }
            None => {
                debug!("review_stats - cache miss days={days}, querying");
                let stats = self.review_repository.review_stats(days).await?;
                self.stats_cache.insert(days, stats.clone()).await;
                info!("review_stats - completed days={days}");
                Ok(stats)
            }
        }
    }

    async fn create_suggestion(&self, user_id: Uuid, body: &CreateSuggestionBody) -> Result<Suggestion, AppError> {
        info!("create_suggestion - start user_id={user_id}");
        let suggestion = self.review_repository.create_suggestion(user_id, body).await?;
        info!("create_suggestion - completed id={}", suggestion.id);
        Ok(suggestion)
    }

    async fn list_suggestions(&self, sort: &str, limit: i64) -> Result<Vec<Suggestion>, AppError> {
        info!("list_suggestions - start sort={sort} limit={limit}");
        let suggestions = self.review_repository.list_suggestions(sort, limit).await?;
        info!("list_suggestions - completed count={}", suggestions.len());
        Ok(suggestions)
    }

    async fn vote_suggestion(&self, suggestion_id: Uuid, user_id: Uuid) -> Result<(), AppError> {
        info!("vote_suggestion - start suggestion_id={suggestion_id} user_id={user_id}");
        self.review_repository.vote_suggestion(suggestion_id, user_id).await?;
        info!("vote_suggestion - completed");
        Ok(())
    }

    async fn user_voted_suggestions(&self, user_id: Uuid) -> Result<Vec<Uuid>, AppError> {
        info!("user_voted_suggestions - start user_id={user_id}");
        let voted = self.review_repository.user_voted_suggestions(user_id).await?;
        info!("user_voted_suggestions - completed count={}", voted.len());
        Ok(voted)
    }
}

// ─── Tests ───────────────────────────────────────────────────────────────────

/// Unit test cases
#[cfg(test)]
mod tests {
    use super::*;
    use crate::dtos::review_dto::CreateReviewBody;
    use crate::repositories::review_repository::MockReviewRepository;
    use crate::stub::review_stub::{make_review as stub_review, make_suggestion as stub_suggestion, make_review_stats as stub_stats};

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
    /// The service is asked to list reviews
    /// Expectation:
    /// It delegates and returns the list
    #[tokio::test]
    async fn when_list_reviews_should_delegate_to_repo() {
        let mut mock = MockReviewRepository::new();
        mock.expect_list_reviews()
            .return_once(|_| Ok(vec![stub_review()]));
        let svc = ReviewService::new(Arc::new(mock));

        let result = svc.list_reviews(Some(7)).await.unwrap();
        assert_eq!(1, result.len());
    }

    /// Scenario:
    /// The service is asked for voted suggestions by a user
    /// Expectation:
    /// It delegates and returns the list of ids
    #[tokio::test]
    async fn when_user_voted_suggestions_should_delegate_to_repo() {
        let id = Uuid::new_v4();
        let mut mock = MockReviewRepository::new();
        mock.expect_user_voted_suggestions()
            .return_once(move |_| Ok(vec![id]));
        let svc = ReviewService::new(Arc::new(mock));

        let result = svc.user_voted_suggestions(Uuid::new_v4()).await.unwrap();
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
