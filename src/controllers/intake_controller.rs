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
    services::intake_service::DynIntakeService,
};

/// Shared state for the intake route.
#[derive(Clone)]
pub struct IntakeState {
    /// The intake service. `None` if no API key is configured.
    pub service: Option<DynIntakeService>,
}

/// Mounts the intake route.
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
        Some(s) => Arc::clone(s),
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
        Some(s) => Arc::clone(s),
        None => return Err(AppError::Internal("LLM feedback not configured".to_string())),
    };

    let events = service.process_feedback(request).await?;

    let stream = tokio_stream::iter(events.into_iter().map(|event: FeedbackEvent| {
        let data = serde_json::to_string(&event).unwrap_or_default();
        Ok(Event::default().data(data))
    }));

    Ok(Sse::new(stream).keep_alive(KeepAlive::new().interval(Duration::from_secs(15))))
}

// ─── Tests ───────────────────────────────────────────────────────────────────

/// Unit test cases
#[cfg(test)]
mod tests {
    use super::*;
    use crate::dtos::intake_dto::{IntakeEvent, FeedbackEvent};
    use crate::services::intake_service::MockIntakeServiceTrait;
    use axum::extract::State;
    use std::sync::Arc;

    fn stub_state(mock: MockIntakeServiceTrait) -> IntakeState {
        IntakeState {
            service: Some(Arc::new(mock)),
        }
    }

    fn stub_state_none() -> IntakeState {
        IntakeState { service: None }
    }

    fn stub_request() -> IntakeRequest {
        IntakeRequest {
            message: "Necesito una grúa".to_string(),
            conversation_id: Some("conv-1".to_string()),
            location: None,
            image: None,
        }
    }

    /// Scenario:
    /// The intake service is not configured (no API key)
    /// Expectation:
    /// The handler returns an internal error
    #[tokio::test]
    async fn when_service_not_configured_should_return_error() {
        let result = intake(State(stub_state_none()), Json(stub_request())).await;
        assert!(result.is_err());
    }

    /// Scenario:
    /// The intake service processes a message successfully
    /// Expectation:
    /// The handler returns an SSE stream (Ok)
    #[tokio::test]
    async fn when_intake_succeeds_should_return_ok() {
        let mut mock = MockIntakeServiceTrait::new();
        mock.expect_process()
            .return_once(|_| Ok(vec![IntakeEvent::Thinking { text: "ok".to_string() }]));

        let result = intake(State(stub_state(mock)), Json(stub_request())).await;
        assert!(result.is_ok());
    }

    /// Scenario:
    /// The feedback service is not configured
    /// Expectation:
    /// The handler returns an internal error
    #[tokio::test]
    async fn when_feedback_not_configured_should_return_error() {
        let result = feedback_chat(State(stub_state_none()), Json(stub_request())).await;
        assert!(result.is_err());
    }

    /// Scenario:
    /// The feedback service processes a message successfully
    /// Expectation:
    /// The handler returns an SSE stream (Ok)
    #[tokio::test]
    async fn when_feedback_succeeds_should_return_ok() {
        let mut mock = MockIntakeServiceTrait::new();
        mock.expect_process_feedback()
            .return_once(|_| Ok(vec![FeedbackEvent::Question {
                text: "Como te fue?".to_string(),
                conversation_id: "conv-1".to_string(),
            }]));

        let result = feedback_chat(State(stub_state(mock)), Json(stub_request())).await;
        assert!(result.is_ok());
    }
}

// End of File
