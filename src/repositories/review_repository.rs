//! src/repositories/review_repository.rs
//! Data access for the `review`, `suggestion`, and `suggestion_vote` tables.

use std::sync::Arc;

use async_trait::async_trait;
use sqlx::{FromRow, PgPool};
use tracing::instrument;
use uuid::Uuid;

use crate::{
    core::errors::AppError,
    dtos::review_dto::{CreateReviewBody, CreateSuggestionBody, ReviewStats, TagCount},
    models::review_models::{Review, Suggestion},
    utils::db_query::{Args, QueryExecutor},
};

/// Data-access contract for reviews and suggestions.
#[cfg_attr(test, mockall::automock)]
#[async_trait]
pub trait ReviewRepository: Send + Sync {
    /// Inserts a new review and returns the stored row.
    /// # Errors
    /// [`AppError::Database`] on insert failure.
    async fn create_review(&self, user_id: Uuid, body: &CreateReviewBody) -> Result<Review, AppError>;

    /// Lists reviews, optionally filtered to the last `days` days.
    /// # Errors
    /// [`AppError::Database`] on query failure.
    async fn list_reviews(&self, days: Option<i32>) -> Result<Vec<Review>, AppError>;

    /// Returns aggregate statistics for reviews in the last `days` days.
    /// # Errors
    /// [`AppError::Database`] on query failure.
    async fn review_stats(&self, days: i32) -> Result<ReviewStats, AppError>;

    /// Inserts a new suggestion and returns the stored row.
    /// # Errors
    /// [`AppError::Database`] on insert failure.
    async fn create_suggestion(&self, user_id: Uuid, body: &CreateSuggestionBody) -> Result<Suggestion, AppError>;

    /// Lists suggestions ordered by `votes DESC` or `created_at DESC`.
    /// # Errors
    /// [`AppError::Database`] on query failure.
    async fn list_suggestions(&self, sort: &str, limit: i64) -> Result<Vec<Suggestion>, AppError>;

    /// Records a vote for a suggestion (idempotent). Updates the denormalised `votes` column.
    /// # Errors
    /// [`AppError::Database`] on query failure.
    async fn vote_suggestion(&self, suggestion_id: Uuid, user_id: Uuid) -> Result<(), AppError>;

    /// Returns the set of suggestion ids the user has already voted for.
    /// # Errors
    /// [`AppError::Database`] on query failure.
    async fn user_voted_suggestions(&self, user_id: Uuid) -> Result<Vec<Uuid>, AppError>;
}

// ── Intermediate row types used only by the Pg implementation ─────────────────

/// Intermediate aggregate row returned by the stats query.
#[derive(Debug, FromRow)]
struct StatsRow {
    avg_score: f64,
    total: i64,
    positive: i64,
    neutral: i64,
    negative: i64,
}

/// Intermediate row for the top-tags query.
#[derive(Debug, FromRow)]
struct TagRow {
    tag: String,
    count: i64,
}

/// Intermediate row for `user_voted_suggestions`.
#[derive(Debug, FromRow)]
struct VoteRow {
    suggestion_id: Uuid,
}

/// [`ReviewRepository`] backed by PostgreSQL.
pub struct PgReviewRepository {
    executor: QueryExecutor,
    pool: PgPool,
}

impl PgReviewRepository {
    /// Creates a new repository from a connection pool.
    #[must_use]
    pub fn new(pool: PgPool) -> Self {
        Self {
            executor: QueryExecutor::new(pool.clone()),
            pool,
        }
    }
}

#[async_trait]
impl ReviewRepository for PgReviewRepository {
    /// Inserts a new review and returns the stored row.
    /// # Errors
    /// [`AppError::Database`] on insert failure.
    #[instrument(skip(self, body))]
    async fn create_review(&self, user_id: Uuid, body: &CreateReviewBody) -> Result<Review, AppError> {
        let sql = "INSERT INTO review \
                   (id, dispatch_id, user_id, unit_id, sentiment, score, tags, summary, conversation) \
                   VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9) \
                   RETURNING id, dispatch_id, user_id, unit_id, sentiment, score, tags, summary, conversation, created_at";
        let args = match Args::new()
            .push(Uuid::new_v4())
            .push(body.dispatch_id)
            .push(user_id)
            .push(body.unit_id)
            .push(body.sentiment.clone())
            .push(body.score)
            .push(body.tags.clone())
            .push(body.summary.clone())
            .push(body.conversation.clone())
            .build()
        {
            Ok(a) => a,
            Err(e) => return Err(e),
        };
        self.executor.fetch_one(sql, args).await
    }

    /// Lists reviews, optionally filtered to the last `days` days.
    /// # Errors
    /// [`AppError::Database`] on query failure.
    #[instrument(skip(self))]
    async fn list_reviews(&self, days: Option<i32>) -> Result<Vec<Review>, AppError> {
        let sql = "SELECT id, dispatch_id, user_id, unit_id, sentiment, score, tags, summary, conversation, created_at \
                   FROM review \
                   WHERE ($1::int IS NULL OR created_at > now() - ($1::text || ' days')::interval) \
                   ORDER BY created_at DESC";
        let args = match Args::new().push(days).build() {
            Ok(a) => a,
            Err(e) => return Err(e),
        };
        self.executor.fetch_all(sql, args).await
    }

    /// Returns aggregate statistics for reviews in the last `days` days.
    /// # Errors
    /// [`AppError::Database`] on query failure.
    #[instrument(skip(self))]
    async fn review_stats(&self, days: i32) -> Result<ReviewStats, AppError> {
        let stats_sql = "SELECT COALESCE(AVG(score)::float, 0) as avg_score, \
                                COUNT(*) as total, \
                                COUNT(*) FILTER (WHERE sentiment = 'positive') as positive, \
                                COUNT(*) FILTER (WHERE sentiment = 'neutral') as neutral, \
                                COUNT(*) FILTER (WHERE sentiment = 'negative') as negative \
                         FROM review WHERE created_at > now() - ($1::text || ' days')::interval";
        let stats_args = match Args::new().push(days).build() {
            Ok(a) => a,
            Err(e) => return Err(e),
        };
        let row: StatsRow = self.executor.fetch_one(stats_sql, stats_args).await?;

        let tags_sql = "SELECT t as tag, COUNT(*) as count \
                        FROM review, unnest(tags) t \
                        WHERE created_at > now() - ($1::text || ' days')::interval \
                        GROUP BY t ORDER BY count DESC LIMIT 10";
        let tags_args = match Args::new().push(days).build() {
            Ok(a) => a,
            Err(e) => return Err(e),
        };
        let tag_rows: Vec<TagRow> = self.executor.fetch_all(tags_sql, tags_args).await?;

        Ok(ReviewStats {
            avg_score: row.avg_score,
            total: row.total,
            positive: row.positive,
            neutral: row.neutral,
            negative: row.negative,
            top_tags: tag_rows
                .into_iter()
                .map(|t| TagCount { tag: t.tag, count: t.count })
                .collect(),
        })
    }

    /// Inserts a new suggestion and returns the stored row.
    /// # Errors
    /// [`AppError::Database`] on insert failure.
    #[instrument(skip(self, body))]
    async fn create_suggestion(&self, user_id: Uuid, body: &CreateSuggestionBody) -> Result<Suggestion, AppError> {
        let sql = "INSERT INTO suggestion (id, user_id, category, message) \
                   VALUES ($1, $2, $3, $4) \
                   RETURNING id, user_id, category, message, votes, created_at";
        let args = match Args::new()
            .push(Uuid::new_v4())
            .push(user_id)
            .push(body.category.clone())
            .push(body.message.clone())
            .build()
        {
            Ok(a) => a,
            Err(e) => return Err(e),
        };
        self.executor.fetch_one(sql, args).await
    }

    /// Lists suggestions ordered by `votes DESC` or `created_at DESC`.
    /// # Errors
    /// [`AppError::Database`] on query failure.
    #[instrument(skip(self))]
    async fn list_suggestions(&self, sort: &str, limit: i64) -> Result<Vec<Suggestion>, AppError> {
        let sql = if sort == "votes" {
            "SELECT id, user_id, category, message, votes, created_at \
             FROM suggestion ORDER BY votes DESC LIMIT $1"
        } else {
            "SELECT id, user_id, category, message, votes, created_at \
             FROM suggestion ORDER BY created_at DESC LIMIT $1"
        };
        let args = match Args::new().push(limit).build() {
            Ok(a) => a,
            Err(e) => return Err(e),
        };
        self.executor.fetch_all(sql, args).await
    }

    /// Records a vote for a suggestion (idempotent). Updates the denormalised `votes` column.
    /// # Errors
    /// [`AppError::Database`] on query failure.
    #[instrument(skip(self))]
    async fn vote_suggestion(&self, suggestion_id: Uuid, user_id: Uuid) -> Result<(), AppError> {
        // Insert the vote (ignore conflict so the call is idempotent)
        let insert_sql = "INSERT INTO suggestion_vote (suggestion_id, user_id) VALUES ($1, $2) ON CONFLICT DO NOTHING";
        let insert_args = match Args::new().push(suggestion_id).push(user_id).build() {
            Ok(a) => a,
            Err(e) => return Err(e),
        };
        // Use the raw pool here since execute() returns u64 but we need two statements
        match sqlx::query_with(insert_sql, insert_args)
            .execute(&self.pool)
            .await
        {
            Ok(_) => {}
            Err(e) => return Err(AppError::from(e)),
        }

        // Recount and update the denormalised votes column
        let update_sql = "UPDATE suggestion SET votes = (SELECT COUNT(*) FROM suggestion_vote WHERE suggestion_id = $1) WHERE id = $1";
        let update_args = match Args::new().push(suggestion_id).build() {
            Ok(a) => a,
            Err(e) => return Err(e),
        };
        self.executor.execute(update_sql, update_args).await.map(|_| ())
    }

    /// Returns the set of suggestion ids the user has already voted for.
    /// # Errors
    /// [`AppError::Database`] on query failure.
    #[instrument(skip(self))]
    async fn user_voted_suggestions(&self, user_id: Uuid) -> Result<Vec<Uuid>, AppError> {
        let sql = "SELECT suggestion_id FROM suggestion_vote WHERE user_id = $1";
        let args = match Args::new().push(user_id).build() {
            Ok(a) => a,
            Err(e) => return Err(e),
        };
        let rows: Vec<VoteRow> = self.executor.fetch_all(sql, args).await?;
        Ok(rows.into_iter().map(|r| r.suggestion_id).collect())
    }
}

/// DI alias for the service layer.
pub type DynReviewRepository = Arc<dyn ReviewRepository + Send + Sync>;

// ─── Tests ───────────────────────────────────────────────────────────────────

/// Unit test cases
#[cfg(test)]
mod tests {
    use super::*;
    use crate::dtos::review_dto::{CreateReviewBody, CreateSuggestionBody};
    use chrono::Utc;

    fn stub_review() -> Review {
        Review {
            id: Uuid::new_v4(),
            dispatch_id: Uuid::new_v4(),
            user_id: Uuid::new_v4(),
            unit_id: None,
            sentiment: "positive".to_string(),
            score: 5,
            tags: vec!["fast".to_string()],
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
            message: "Add dark mode".to_string(),
            votes: 0,
            created_at: Utc::now(),
        }
    }

    /// Scenario:
    /// The mock is asked to create a review
    /// Expectation:
    /// It returns the stubbed review
    #[tokio::test]
    async fn when_create_review_should_return_review() {
        let mut mock = MockReviewRepository::new();
        let expected = stub_review();
        let disp_id = expected.dispatch_id;
        mock.expect_create_review()
            .return_once(move |_, _| Ok(expected));

        let body = CreateReviewBody {
            dispatch_id: disp_id,
            unit_id: None,
            sentiment: "positive".to_string(),
            score: 5,
            tags: vec![],
            summary: None,
            conversation: None,
        };
        let result = mock.create_review(Uuid::new_v4(), &body).await.unwrap();
        assert_eq!("positive", result.sentiment);
    }

    /// Scenario:
    /// The mock is asked to list suggestions
    /// Expectation:
    /// It returns one stubbed suggestion
    #[tokio::test]
    async fn when_list_suggestions_should_return_list() {
        let mut mock = MockReviewRepository::new();
        mock.expect_list_suggestions()
            .return_once(|_, _| Ok(vec![stub_suggestion()]));

        let result = mock.list_suggestions("votes", 10).await.unwrap();
        assert_eq!(1, result.len());
    }

    /// Scenario:
    /// The mock is asked to vote on a suggestion
    /// Expectation:
    /// It returns Ok(())
    #[tokio::test]
    async fn when_vote_suggestion_should_return_ok() {
        let mut mock = MockReviewRepository::new();
        mock.expect_vote_suggestion()
            .return_once(|_, _| Ok(()));

        let result = mock.vote_suggestion(Uuid::new_v4(), Uuid::new_v4()).await;
        assert!(result.is_ok());
    }

    /// Scenario:
    /// The mock is asked for a user's voted suggestions
    /// Expectation:
    /// It returns an empty list
    #[tokio::test]
    async fn when_user_voted_suggestions_should_return_ids() {
        let mut mock = MockReviewRepository::new();
        mock.expect_user_voted_suggestions()
            .return_once(|_| Ok(vec![]));

        let result = mock.user_voted_suggestions(Uuid::new_v4()).await.unwrap();
        assert!(result.is_empty());
    }

    /// Scenario:
    /// The mock is asked to create a suggestion
    /// Expectation:
    /// It returns the stubbed suggestion
    #[tokio::test]
    async fn when_create_suggestion_should_return_suggestion() {
        let mut mock = MockReviewRepository::new();
        mock.expect_create_suggestion()
            .return_once(|_, _| Ok(stub_suggestion()));

        let body = CreateSuggestionBody {
            category: "ui".to_string(),
            message: "Add dark mode".to_string(),
        };
        let result = mock.create_suggestion(Uuid::new_v4(), &body).await.unwrap();
        assert_eq!("ui", result.category);
    }
}

// End of File
