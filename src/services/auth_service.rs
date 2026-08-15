//! src/services/auth_service.rs
//! Authentication business logic: me. Passwords/hashes/tokens are never logged.

use std::sync::Arc;

use async_trait::async_trait;
use tracing::{error, info, warn};
use uuid::Uuid;

use crate::{
    core::errors::AppError,
    dtos::auth_dto::UserResponse,
    repositories::user_repository::DynUserRepository,
};

/// Authentication business logic.
#[cfg_attr(test, mockall::automock)]
#[async_trait]
pub trait AuthServiceTrait: Send + Sync {
    /// Returns the authenticated user by id.
    /// # Errors
    /// [`AppError::NotFound`] if the user no longer exists.
    async fn me(&self, user_id: Uuid) -> Result<UserResponse, AppError>;
}

/// [`AuthServiceTrait`] implementation over an injected user repository.
pub struct AuthService {
    user_repository: DynUserRepository,
}

impl AuthService {
    /// Creates a new auth service by injecting the user repository.
    #[must_use]
    pub fn new(user_repository: DynUserRepository) -> Self {
        Self { user_repository }
    }
}

/// DI alias for the router state.
pub type DynAuthService = Arc<dyn AuthServiceTrait + Send + Sync>;

#[async_trait]
impl AuthServiceTrait for AuthService {
    /// Returns the authenticated user by id.
    /// # Errors
    /// [`AppError::NotFound`] if the user no longer exists.
    async fn me(&self, user_id: Uuid) -> Result<UserResponse, AppError> {
        info!("me - start id={user_id}");
        let response = match self.load_user_response(user_id).await {
            Ok(response) => response,
            Err(e) => return Err(e),
        };
        info!("me - completed id={user_id}");
        Ok(response)
    }
}

/// Private methods — each a single step of the public orchestrators above.
impl AuthService {
    /// Loads a user and its roles into a response DTO.
    /// # Errors
    /// [`AppError::NotFound`] if absent; [`AppError::Database`] on query failure.
    async fn load_user_response(&self, user_id: Uuid) -> Result<UserResponse, AppError> {
        let user = match self.user_repository.find_by_id(user_id).await {
            Ok(Some(user)) => user,
            Ok(None) => {
                warn!("load_user_response - not found id={user_id}");
                return Err(AppError::NotFound(format!("user `{user_id}` not found")));
            }
            Err(e) => {
                error!("load_user_response - database error while finding user: {e:?}");
                return Err(e);
            }
        };
        match self.user_repository.find_roles(user_id).await {
            Ok(roles) => Ok(UserResponse {
                id: user.id,
                email: user.email,
                roles: roles
                    .iter()
                    .map(|grant| grant.role.as_str().to_string())
                    .collect(),
            }),
            Err(e) => {
                error!("load_user_response - database error while loading roles: {e:?}");
                Err(e)
            }
        }
    }
}

// ─── Tests ───────────────────────────────────────────────────────────────────

/// Unit test cases
#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::user_models::{User, UserRole};
    use crate::repositories::user_repository::MockUserRepository;
    use crate::enums::role_enum::Role;
    use chrono::{TimeZone, Utc};

    const STUB_EMAIL: &str = "a@b.com";

    /// Scenario:
    /// `me` is called for a user that exists in the repository
    /// Expectation:
    /// The user response is returned with correct email and roles
    #[tokio::test]
    async fn when_me_called_for_existing_user_should_return_user_response() {
        let user_id = Uuid::new_v4();
        let mut repo = MockUserRepository::new();
        repo.expect_find_by_id()
            .return_once(move |_| Ok(Some(make_user(user_id, STUB_EMAIL))));
        repo.expect_find_roles()
            .return_once(move |id| Ok(vec![make_role(id, Role::Driver)]));
        let service = AuthService::new(Arc::new(repo));

        let response = service.me(user_id).await.unwrap();

        assert_eq!(STUB_EMAIL, response.email);
        assert_eq!(vec!["driver".to_string()], response.roles);
    }

    /// Scenario:
    /// `me` is called for a user that no longer exists
    /// Expectation:
    /// NotFound is returned
    #[tokio::test]
    async fn when_me_called_for_missing_user_should_return_not_found() {
        let mut repo = MockUserRepository::new();
        repo.expect_find_by_id().return_once(|_| Ok(None));
        let service = AuthService::new(Arc::new(repo));

        let result = service.me(Uuid::new_v4()).await;

        assert!(matches!(result, Err(AppError::NotFound(_))));
    }

    // ── Helpers ──────────────────────────────────────────────────────────────────

    fn make_user(id: Uuid, email: &str) -> User {
        let stub_dt = Utc.timestamp_millis_opt(1705315800000).unwrap();
        User {
            id,
            email: email.to_string(),
            password_hash: String::new(),
            dttm_created: stub_dt,
            dttm_updated: stub_dt,
        }
    }

    fn make_role(user_id: Uuid, role: Role) -> UserRole {
        let stub_dt = Utc.timestamp_millis_opt(1705315800000).unwrap();
        UserRole {
            id: Uuid::new_v4(),
            user_id,
            role,
            scope_id: None,
            valid_from: stub_dt,
            valid_to: None,
        }
    }
}

// End of File
