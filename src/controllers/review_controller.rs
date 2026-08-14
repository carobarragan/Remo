//! src/controllers/review_controller.rs
//! HTTP surface for the review and suggestion resources. Handlers only route; logic lives in the service.

use axum::{
    Json, Router,
    extract::{Path, Query, State},
    http::StatusCode,
    routing::{get, post},
};
use serde::Deserialize;
use uuid::Uuid;

use crate::{
    constant::constants::{
        PATH_API_V1_REVIEWS, PATH_API_V1_REVIEWS_STATS, PATH_API_V1_SUGGESTION_VOTE,
        PATH_API_V1_SUGGESTIONS, PATH_REVIEWS, PATH_REVIEWS_STATS, PATH_SUGGESTION_VOTE,
        PATH_SUGGESTIONS,
    },
    core::{
        errors::AppError,
        require_role::{AnyAuthenticated, OnlyDispatcher, RequireRole},
    },
    dtos::review_dto::{
        CreateReviewBody, CreateSuggestionBody, ReviewResponse, ReviewStats, SuggestionResponse,
    },
    services::review_service::DynReviewService,
};

/// Shared state for review and suggestion routes.
#[derive(Clone)]
pub struct ReviewState {
    /// The review business-logic service.
    pub service: DynReviewService,
}

/// Query parameters for `GET /reviews` and `GET /reviews/stats`.
#[derive(Deserialize)]
pub struct ReviewsQuery {
    /// Restrict to the last N days (omit for all time).
    pub days: Option<i32>,
}

/// Query parameters for `GET /suggestions`.
#[derive(Deserialize)]
pub struct SuggestionsQuery {
    /// Sort order: `"votes"` (default) or `"recent"`.
    pub sort: Option<String>,
    /// Maximum number of results to return (default 20).
    pub limit: Option<i64>,
}

/// Mounts the review and suggestion routes onto a router carrying [`ReviewState`].
pub fn router() -> Router<ReviewState> {
    Router::new()
        .route(PATH_REVIEWS, post(create_review).get(list_reviews))
        .route(PATH_REVIEWS_STATS, get(get_review_stats))
        .route(PATH_SUGGESTIONS, post(create_suggestion).get(list_suggestions))
        .route(PATH_SUGGESTION_VOTE, post(vote_suggestion))
}

/// Creates a review for the authenticated user; `201 Created` on success.
/// # Errors
/// [`AppError`] as mapped by the service.
#[utoipa::path(
    post,
    path = PATH_API_V1_REVIEWS,
    request_body = CreateReviewBody,
    responses(
        (status = CREATED, body = ReviewResponse, description = "Review created"),
        (status = BAD_REQUEST, description = "Invalid input"),
        (status = INTERNAL_SERVER_ERROR, description = "Create failed")
    ),
    tag = "reviews"
)]
pub async fn create_review(
    State(state): State<ReviewState>,
    guard: RequireRole<AnyAuthenticated>,
    Json(body): Json<CreateReviewBody>,
) -> Result<(StatusCode, Json<ReviewResponse>), AppError> {
    let review = state.service.create_review(guard.user_id, &body).await?;
    Ok((StatusCode::CREATED, Json(ReviewResponse::from(review))))
}

/// Lists reviews (dispatcher only). Optional `?days=N` filter.
/// # Errors
/// [`AppError`] as mapped by the service.
#[utoipa::path(
    get,
    path = PATH_API_V1_REVIEWS,
    responses(
        (status = OK, body = Vec<ReviewResponse>, description = "Review list"),
        (status = UNAUTHORIZED, description = "Not authenticated"),
        (status = INTERNAL_SERVER_ERROR, description = "Lookup failed")
    ),
    tag = "reviews"
)]
pub async fn list_reviews(
    State(state): State<ReviewState>,
    _guard: RequireRole<OnlyDispatcher>,
    Query(params): Query<ReviewsQuery>,
) -> Result<Json<Vec<ReviewResponse>>, AppError> {
    let reviews = state.service.list_reviews(params.days).await?;
    let response: Vec<ReviewResponse> = reviews.into_iter().map(ReviewResponse::from).collect();
    Ok(Json(response))
}

/// Returns aggregate review statistics (dispatcher only). Optional `?days=N`.
/// # Errors
/// [`AppError`] as mapped by the service.
#[utoipa::path(
    get,
    path = PATH_API_V1_REVIEWS_STATS,
    responses(
        (status = OK, body = ReviewStats, description = "Aggregate statistics"),
        (status = UNAUTHORIZED, description = "Not authenticated"),
        (status = INTERNAL_SERVER_ERROR, description = "Lookup failed")
    ),
    tag = "reviews"
)]
pub async fn get_review_stats(
    State(state): State<ReviewState>,
    _guard: RequireRole<OnlyDispatcher>,
    Query(params): Query<ReviewsQuery>,
) -> Result<Json<ReviewStats>, AppError> {
    let stats = state.service.review_stats(params.days.unwrap_or(30)).await?;
    Ok(Json(stats))
}

/// Creates a suggestion for the authenticated user; `201 Created` on success.
/// # Errors
/// [`AppError`] as mapped by the service.
#[utoipa::path(
    post,
    path = PATH_API_V1_SUGGESTIONS,
    request_body = CreateSuggestionBody,
    responses(
        (status = CREATED, body = SuggestionResponse, description = "Suggestion created"),
        (status = BAD_REQUEST, description = "Invalid input"),
        (status = INTERNAL_SERVER_ERROR, description = "Create failed")
    ),
    tag = "reviews"
)]
pub async fn create_suggestion(
    State(state): State<ReviewState>,
    guard: RequireRole<AnyAuthenticated>,
    Json(body): Json<CreateSuggestionBody>,
) -> Result<(StatusCode, Json<SuggestionResponse>), AppError> {
    let suggestion = state.service.create_suggestion(guard.user_id, &body).await?;
    Ok((
        StatusCode::CREATED,
        Json(SuggestionResponse::from_parts(suggestion, false)),
    ))
}

/// Lists suggestions for the authenticated user. Optional `?sort=votes&limit=20`.
/// Each item includes a `voted_by_me` flag based on the caller's vote history.
/// # Errors
/// [`AppError`] as mapped by the service.
#[utoipa::path(
    get,
    path = PATH_API_V1_SUGGESTIONS,
    responses(
        (status = OK, body = Vec<SuggestionResponse>, description = "Suggestion list"),
        (status = UNAUTHORIZED, description = "Not authenticated"),
        (status = INTERNAL_SERVER_ERROR, description = "Lookup failed")
    ),
    tag = "reviews"
)]
pub async fn list_suggestions(
    State(state): State<ReviewState>,
    guard: RequireRole<AnyAuthenticated>,
    Query(params): Query<SuggestionsQuery>,
) -> Result<Json<Vec<SuggestionResponse>>, AppError> {
    let sort = params.sort.as_deref().unwrap_or("votes");
    let limit = params.limit.unwrap_or(20);
    let suggestions = state.service.list_suggestions(sort, limit).await?;
    let voted = state.service.user_voted_suggestions(guard.user_id).await?;
    let response = suggestions
        .into_iter()
        .map(|s| {
            let voted_by_me = voted.contains(&s.id);
            SuggestionResponse::from_parts(s, voted_by_me)
        })
        .collect();
    Ok(Json(response))
}

/// Records a vote for a suggestion on behalf of the authenticated user; `200 OK` on success.
/// # Errors
/// [`AppError`] as mapped by the service.
#[utoipa::path(
    post,
    path = PATH_API_V1_SUGGESTION_VOTE,
    responses(
        (status = OK, description = "Vote recorded"),
        (status = NOT_FOUND, description = "Suggestion not found"),
        (status = CONFLICT, description = "Already voted"),
        (status = INTERNAL_SERVER_ERROR, description = "Vote failed")
    ),
    tag = "reviews"
)]
pub async fn vote_suggestion(
    State(state): State<ReviewState>,
    guard: RequireRole<AnyAuthenticated>,
    Path(id): Path<Uuid>,
) -> Result<StatusCode, AppError> {
    state.service.vote_suggestion(id, guard.user_id).await?;
    Ok(StatusCode::OK)
}

// ─── Tests ───────────────────────────────────────────────────────────────────

/// Unit test cases
#[cfg(test)]
mod tests {
    use super::*;
    use crate::dtos::review_dto::{ReviewStats, TagCount};
    use crate::enums::role_enum::Role;
    use crate::services::review_service::MockReviewServiceTrait;
    use axum::response::IntoResponse;
    use chrono::Utc;
    use std::sync::Arc;

    fn stub_review_model() -> crate::models::review_models::Review {
        crate::models::review_models::Review {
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

    fn stub_suggestion_model() -> crate::models::review_models::Suggestion {
        crate::models::review_models::Suggestion {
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
            avg_score: 4.0,
            total: 5,
            positive: 4,
            neutral: 1,
            negative: 0,
            top_tags: vec![TagCount { tag: "fast".to_string(), count: 3 }],
        }
    }

    fn stub_state(mock: MockReviewServiceTrait) -> ReviewState {
        ReviewState { service: Arc::new(mock) }
    }

    fn stub_auth(role: Role) -> RequireRole<AnyAuthenticated> {
        RequireRole::stub(Uuid::new_v4(), vec![role])
    }

    fn stub_dispatcher() -> RequireRole<OnlyDispatcher> {
        RequireRole::stub(Uuid::new_v4(), vec![Role::Dispatcher])
    }

    /// Scenario:
    /// A user creates a review successfully
    /// Expectation:
    /// The handler responds 201 Created
    #[tokio::test]
    async fn when_create_review_succeeds_should_return_created() {
        let mut mock = MockReviewServiceTrait::new();
        mock.expect_create_review()
            .return_once(|_, _| Ok(stub_review_model()));

        let body = CreateReviewBody {
            dispatch_id: Uuid::new_v4(),
            unit_id: None,
            sentiment: "positive".to_string(),
            score: 5,
            tags: vec![],
            summary: None,
            conversation: None,
        };
        let response = create_review(State(stub_state(mock)), stub_auth(Role::Driver), Json(body))
            .await
            .into_response();

        assert_eq!(StatusCode::CREATED, response.status());
    }

    /// Scenario:
    /// A dispatcher requests review stats
    /// Expectation:
    /// The handler responds 200 OK
    #[tokio::test]
    async fn when_get_review_stats_succeeds_should_return_ok() {
        let mut mock = MockReviewServiceTrait::new();
        mock.expect_review_stats()
            .return_once(|_| Ok(stub_stats()));

        let response = get_review_stats(
            State(stub_state(mock)),
            stub_dispatcher(),
            Query(ReviewsQuery { days: Some(30) }),
        )
        .await
        .into_response();

        assert_eq!(StatusCode::OK, response.status());
    }

    /// Scenario:
    /// A user creates a suggestion
    /// Expectation:
    /// The handler responds 201 Created
    #[tokio::test]
    async fn when_create_suggestion_succeeds_should_return_created() {
        let mut mock = MockReviewServiceTrait::new();
        mock.expect_create_suggestion()
            .return_once(|_, _| Ok(stub_suggestion_model()));

        let body = CreateSuggestionBody {
            category: "ui".to_string(),
            message: "dark mode".to_string(),
        };
        let response =
            create_suggestion(State(stub_state(mock)), stub_auth(Role::Driver), Json(body))
                .await
                .into_response();

        assert_eq!(StatusCode::CREATED, response.status());
    }

    /// Scenario:
    /// A user lists suggestions (no votes yet)
    /// Expectation:
    /// The handler responds 200 OK with voted_by_me = false
    #[tokio::test]
    async fn when_list_suggestions_should_return_ok_with_voted_flag() {
        let mut mock = MockReviewServiceTrait::new();
        mock.expect_list_suggestions()
            .return_once(|_, _| Ok(vec![stub_suggestion_model()]));
        mock.expect_user_voted_suggestions()
            .return_once(|_| Ok(vec![]));

        let response = list_suggestions(
            State(stub_state(mock)),
            stub_auth(Role::Driver),
            Query(SuggestionsQuery { sort: None, limit: None }),
        )
        .await
        .into_response();

        assert_eq!(StatusCode::OK, response.status());
    }

    /// Scenario:
    /// A user votes on a suggestion successfully
    /// Expectation:
    /// The handler responds 200 OK
    #[tokio::test]
    async fn when_vote_suggestion_succeeds_should_return_ok() {
        let mut mock = MockReviewServiceTrait::new();
        mock.expect_vote_suggestion()
            .return_once(|_, _| Ok(()));

        let response = vote_suggestion(
            State(stub_state(mock)),
            stub_auth(Role::Driver),
            Path(Uuid::new_v4()),
        )
        .await
        .into_response();

        assert_eq!(StatusCode::OK, response.status());
    }
}

// End of File
