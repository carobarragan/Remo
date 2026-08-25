//! src/services/message_service.rs
//! Business logic for dispatch chat messages (driver ↔ tow operator).

use std::sync::Arc;

use async_trait::async_trait;
use tracing::{info, instrument};
use uuid::Uuid;

use crate::{
    core::errors::AppError,
    enums::role_enum::Role,
    models::message_models::DispatchMessage,
    repositories::message_repository::DynDispatchMessageRepository,
};

/// Business logic for the dispatch chat.
#[cfg_attr(test, mockall::automock)]
#[async_trait]
pub trait DispatchMessageServiceTrait: Send + Sync {
    /// Sends a new message in the dispatch chat.
    /// # Errors
    /// [`AppError::BadRequest`] if both body and photo_data are empty.
    /// [`AppError::Database`] on persistence failure.
    async fn send_message(
        &self,
        dispatch_id: Uuid,
        sender_id: Uuid,
        sender_role: String,
        body: Option<String>,
        photo_data: Option<serde_json::Value>,
    ) -> Result<DispatchMessage, AppError>;

    /// Lists all messages for a dispatch, oldest first.
    /// # Errors
    /// [`AppError::Database`] on query failure.
    async fn list_messages(&self, dispatch_id: Uuid) -> Result<Vec<DispatchMessage>, AppError>;
}

/// Type alias for dependency injection.
pub type DynDispatchMessageService = Arc<dyn DispatchMessageServiceTrait>;

/// Concrete implementation with injected repository.
pub struct DispatchMessageService {
    repo: DynDispatchMessageRepository,
}

impl DispatchMessageService {
    /// Creates a new service with the given repository.
    #[must_use]
    pub fn new(repo: DynDispatchMessageRepository) -> Self {
        Self { repo }
    }
}

#[async_trait]
impl DispatchMessageServiceTrait for DispatchMessageService {
    #[instrument(skip(self, photo_data))]
    async fn send_message(
        &self,
        dispatch_id: Uuid,
        sender_id: Uuid,
        sender_role: String,
        body: Option<String>,
        photo_data: Option<serde_json::Value>,
    ) -> Result<DispatchMessage, AppError> {
        // Validate: at least body or photo must be present.
        match (&body, &photo_data) {
            (None, None) => {
                return Err(AppError::BadRequest(
                    "message must have body or photo_data".to_string(),
                ));
            }
            _ => {}
        }

        // Validate: only driver or tow_operator may send.
        match sender_role.as_str() {
            r if r == Role::Driver.as_str() || r == Role::TowOperator.as_str() => {}
            _ => {
                return Err(AppError::Forbidden(
                    "only driver or tow_operator may send messages".to_string(),
                ));
            }
        }

        let message = self
            .repo
            .create(dispatch_id, sender_id, sender_role.clone(), body, photo_data)
            .await?;
        info!(
            dispatch_id = %dispatch_id,
            sender_role = %sender_role,
            message_id = %message.id,
            "message sent"
        );
        Ok(message)
    }

    #[instrument(skip(self))]
    async fn list_messages(&self, dispatch_id: Uuid) -> Result<Vec<DispatchMessage>, AppError> {
        self.repo.find_by_dispatch(dispatch_id).await
    }
}

// ─── Tests ───────────────────────────────────────────────────────────────────

/// Unit test cases
#[cfg(test)]
mod tests {
    use super::*;
    use crate::repositories::message_repository::MockDispatchMessageRepository;
    use chrono::Utc;
    use uuid::Uuid;

    fn stub_message(dispatch_id: Uuid, sender_id: Uuid) -> DispatchMessage {
        DispatchMessage {
            id: Uuid::new_v4(),
            dispatch_id,
            sender_id,
            sender_role: "driver".to_string(),
            body: Some("Hola".to_string()),
            photo_data: None,
            dttm_created: Utc::now(),
        }
    }

    /// Scenario:
    /// send_message is called with a text body by a driver
    /// Expectation:
    /// The message is persisted and returned
    #[tokio::test]
    async fn when_sending_text_message_should_persist() {
        let dispatch_id = Uuid::new_v4();
        let sender_id = Uuid::new_v4();
        let mut repo = MockDispatchMessageRepository::new();
        let did = dispatch_id;
        let sid = sender_id;
        repo.expect_create()
            .return_once(move |_, _, _, _, _| Ok(stub_message(did, sid)));

        let service = DispatchMessageService::new(Arc::new(repo));
        let result = service
            .send_message(dispatch_id, sender_id, "driver".to_string(), Some("Hola".to_string()), None)
            .await;
        assert!(result.is_ok());
        assert_eq!("Hola", result.unwrap().body.unwrap());
    }

    /// Scenario:
    /// send_message is called with photo_data only
    /// Expectation:
    /// The message is persisted
    #[tokio::test]
    async fn when_sending_photo_message_should_persist() {
        let dispatch_id = Uuid::new_v4();
        let sender_id = Uuid::new_v4();
        let mut repo = MockDispatchMessageRepository::new();
        let did = dispatch_id;
        let sid = sender_id;
        repo.expect_create()
            .return_once(move |_, _, _, _, _| {
                let mut msg = stub_message(did, sid);
                msg.body = None;
                msg.photo_data = Some(serde_json::json!({"mime_type": "image/jpeg", "data": "base64..."}));
                Ok(msg)
            });

        let service = DispatchMessageService::new(Arc::new(repo));
        let result = service
            .send_message(
                dispatch_id,
                sender_id,
                "tow_operator".to_string(),
                None,
                Some(serde_json::json!({"mime_type": "image/jpeg", "data": "base64..."})),
            )
            .await;
        assert!(result.is_ok());
        assert!(result.unwrap().photo_data.is_some());
    }

    /// Scenario:
    /// send_message is called with neither body nor photo_data
    /// Expectation:
    /// Returns BadRequest
    #[tokio::test]
    async fn when_sending_empty_message_should_return_bad_request() {
        let repo = MockDispatchMessageRepository::new();
        let service = DispatchMessageService::new(Arc::new(repo));
        let result = service
            .send_message(Uuid::new_v4(), Uuid::new_v4(), "driver".to_string(), None, None)
            .await;
        assert!(matches!(result, Err(AppError::BadRequest(_))));
    }

    /// Scenario:
    /// send_message is called with sender_role "dispatcher"
    /// Expectation:
    /// Returns Forbidden
    #[tokio::test]
    async fn when_dispatcher_sends_message_should_return_forbidden() {
        let repo = MockDispatchMessageRepository::new();
        let service = DispatchMessageService::new(Arc::new(repo));
        let result = service
            .send_message(
                Uuid::new_v4(),
                Uuid::new_v4(),
                "dispatcher".to_string(),
                Some("test".to_string()),
                None,
            )
            .await;
        assert!(matches!(result, Err(AppError::Forbidden(_))));
    }

    /// Scenario:
    /// list_messages is called for a dispatch
    /// Expectation:
    /// Returns the messages from the repository
    #[tokio::test]
    async fn when_listing_messages_should_return_from_repo() {
        let dispatch_id = Uuid::new_v4();
        let mut repo = MockDispatchMessageRepository::new();
        let did = dispatch_id;
        repo.expect_find_by_dispatch()
            .return_once(move |_| Ok(vec![stub_message(did, Uuid::new_v4())]));

        let service = DispatchMessageService::new(Arc::new(repo));
        let result = service.list_messages(dispatch_id).await;
        assert!(result.is_ok());
        assert_eq!(1, result.unwrap().len());
    }
}

// End of File
