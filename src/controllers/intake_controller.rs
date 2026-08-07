//! SSE endpoint for LLM-powered conversational intake.

use std::convert::Infallible;
use std::sync::Arc;
use std::time::Duration;

use axum::{
    Json, Router,
    extract::State,
    response::sse::{Event, KeepAlive, Sse},
    routing::post,
};

use crate::{
    constant::constants::{PATH_FEEDBACK_CHAT, PATH_INTAKE},
    core::errors::AppError,
    dtos::intake_dto::{FeedbackEvent, IntakeRequest},
    services::intake_service::IntakeService,
};

/// Shared state for the intake route.
#[derive(Clone)]
pub struct IntakeState {
    /// The intake service, wrapped in Arc. `None` if no API key is configured.
    pub service: Option<Arc<IntakeService>>,
}

/// Mounts the intake route.
#[must_use]
pub fn router() -> Router<IntakeState> {
    Router::new()
        .route(PATH_INTAKE, post(intake))
        .route(PATH_FEEDBACK_CHAT, post(feedback_chat))
}

/// POST /api/v1/intake — processes a user message and streams SSE events.
async fn intake(
    State(state): State<IntakeState>,
    Json(request): Json<IntakeRequest>,
) -> Result<Sse<impl tokio_stream::Stream<Item = Result<Event, Infallible>>>, AppError> {
    let service = match &state.service {
        Some(s) => s.clone(),
        None => return Err(AppError::Internal("LLM intake not configured".to_string())),
    };

    let events = service.process(request).await?;

    let stream = tokio_stream::iter(events.into_iter().map(|event| {
        let data = serde_json::to_string(&event).unwrap_or_default();
        Ok(Event::default().data(data))
    }));

    Ok(Sse::new(stream).keep_alive(KeepAlive::new().interval(Duration::from_secs(15))))
}

/// POST /api/v1/feedback-chat — conducts a feedback conversation via SSE.
async fn feedback_chat(
    State(state): State<IntakeState>,
    Json(request): Json<IntakeRequest>,
) -> Result<Sse<impl tokio_stream::Stream<Item = Result<Event, Infallible>>>, AppError> {
    let service = match &state.service {
        Some(s) => s.clone(),
        None => return Err(AppError::Internal("LLM feedback not configured".to_string())),
    };

    let events = service.process_feedback(request).await?;

    let stream = tokio_stream::iter(events.into_iter().map(|event: FeedbackEvent| {
        let data = serde_json::to_string(&event).unwrap_or_default();
        Ok(Event::default().data(data))
    }));

    Ok(Sse::new(stream).keep_alive(KeepAlive::new().interval(Duration::from_secs(15))))
}

// End of File
