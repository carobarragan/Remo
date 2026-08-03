//! src/services/auth_service.rs
//! Authentication business logic: register, login, me. Passwords/hashes/tokens are never logged.

use std::sync::Arc;

use async_trait::async_trait;
use tracing::{debug, error, info, warn};
use uuid::Uuid;

use crate::{
    core::{errors::AppError, jwt::issue_token},
    dtos::auth_dto::{LoginRequest, RegisterRequest, TokenResponse, UserResponse},
    enums::role_enum::Role,
    models::user_models::{NewUser, User},
    repositories::user_repository::DynUserRepository,
    utils::password_util::{hash_password, verify_password},
};

/// Authentication business logic.
#[cfg_attr(test, mockall::automock)]
#[async_trait]
pub trait AuthServiceTrait: Send + Sync {
    /// Validates the payload and registers a new user with its role.
    /// # Errors
    /// [`AppError::BadRequest`] on invalid input; [`AppError::Conflict`] on duplicate email.
    async fn register(&self, request: &RegisterRequest) -> Result<UserResponse, AppError>;

    /// Authenticates the credentials and returns a bearer token.
    /// # Errors
    /// [`AppError::Unauthorized`] on bad credentials.
    async fn login(&self, request: &LoginRequest) -> Result<TokenResponse, AppError>;

    /// Returns the authenticated user by id.
    /// # Errors
    /// [`AppError::NotFound`] if the user no longer exists.
    async fn me(&self, user_id: Uuid) -> Result<UserResponse, AppError>;
}

/// [`AuthServiceTrait`] implementation over an injected user repository.
pub struct AuthService {
    user_repository: DynUserRepository,
    jwt_secret: String,
    jwt_ttl_secs: i64,
}

impl AuthService {
    /// Creates a new auth service by injecting the repository and JWT settings.
    #[must_use]
    pub fn new(user_repository: DynUserRepository, jwt_secret: String, jwt_ttl_secs: i64) -> Self {
        Self {
            user_repository,
            jwt_secret,
            jwt_ttl_secs,
        }
    }
}

/// DI alias for the router state.
pub type DynAuthService = Arc<dyn AuthServiceTrait + Send + Sync>;

#[async_trait]
impl AuthServiceTrait for AuthService {
    /// Validates the payload and registers a new user with its role.
    /// # Errors
    /// [`AppError::BadRequest`] on invalid input; [`AppError::Conflict`] on duplicate email.
    async fn register(&self, request: &RegisterRequest) -> Result<UserResponse, AppError> {
        info!("register - start email=<redacted>");
        // validate the payload
        match validate_registration(request) {
            Ok(()) => {
                debug!("register - payload valid, proceeding");
            }
            Err(e) => {
                warn!("register - bad request while validating payload: {e:?}");
                return Err(e);
            }
        }
        // parse the requested role from canonical text
        let role = match Role::parse(&request.role) {
            Ok(role) => role,
            Err(_) => {
                warn!("register - bad request: unknown role `{}`", request.role);
                return Err(AppError::BadRequest(format!(
                    "unknown role `{}`",
                    request.role
                )));
            }
        };
        // reject a duplicate email, then persist the user with its role
        match self.ensure_email_available(&request.email).await {
            Ok(()) => {}
            Err(e) => return Err(e),
        }
        let user = match self
            .persist_user(&request.email, &request.password, role)
            .await
        {
            Ok(user) => user,
            Err(e) => return Err(e),
        };
        info!("register - completed id={}", user.id);
        Ok(UserResponse {
            id: user.id,
            email: user.email,
            roles: vec![role.as_str().to_string()],
        })
    }

    /// Authenticates the credentials and returns a bearer token.
    /// # Errors
    /// [`AppError::Unauthorized`] on bad credentials.
    async fn login(&self, request: &LoginRequest) -> Result<TokenResponse, AppError> {
        info!("login - start email=<redacted>");
        // authenticate, then issue a token for the user
        let user = match self.authenticate(&request.email, &request.password).await {
            Ok(user) => user,
            Err(e) => return Err(e),
        };
        let token = match self.issue_for(&user).await {
            Ok(token) => token,
            Err(e) => return Err(e),
        };
        info!("login - completed id={}", user.id);
        Ok(token)
    }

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
    /// Rejects a registration whose email is already taken.
    /// # Errors
    /// [`AppError::Conflict`] if the email exists; [`AppError::Database`] on query failure.
    async fn ensure_email_available(&self, email: &str) -> Result<(), AppError> {
        match self.user_repository.find_by_email(email).await {
            Ok(Some(_)) => {
                warn!("ensure_email_available - conflict: email already registered");
                Err(AppError::Conflict("email already registered".to_string()))
            }
            Ok(None) => {
                debug!("ensure_email_available - email available");
                Ok(())
            }
            Err(e) => {
                error!("ensure_email_available - database error while checking email: {e:?}");
                Err(e)
            }
        }
    }

    /// Hashes the password, creates the user, and grants its role.
    /// # Errors
    /// [`AppError::Internal`] on hashing failure; [`AppError::Database`] on insert failure.
    async fn persist_user(
        &self,
        email: &str,
        password: &str,
        role: Role,
    ) -> Result<User, AppError> {
        let password_hash = match hash_password(password) {
            Ok(password_hash) => password_hash,
            Err(e) => {
                error!("persist_user - hashing failed: {e:?}");
                return Err(e);
            }
        };
        let user = match self
            .user_repository
            .create_user(&NewUser {
                email: email.to_string(),
                password_hash,
            })
            .await
        {
            Ok(user) => user,
            Err(e) => {
                error!("persist_user - database error while creating user: {e:?}");
                return Err(e);
            }
        };
        match self.user_repository.add_role(user.id, role, None).await {
            Ok(_) => Ok(user),
            Err(e) => {
                error!("persist_user - database error while granting role: {e:?}");
                Err(e)
            }
        }
    }

    /// Finds the user and verifies the password. Unknown email and wrong password fail alike.
    /// # Errors
    /// [`AppError::Unauthorized`] on bad credentials; [`AppError::Database`] on query failure.
    async fn authenticate(&self, email: &str, password: &str) -> Result<User, AppError> {
        let user = match self.user_repository.find_by_email(email).await {
            Ok(Some(user)) => user,
            Ok(None) => {
                warn!("authenticate - unauthorized: unknown email");
                return Err(AppError::Unauthorized("invalid credentials".to_string()));
            }
            Err(e) => {
                error!("authenticate - database error while finding user: {e:?}");
                return Err(e);
            }
        };
        match verify_password(&user.password_hash, password) {
            Ok(true) => {
                debug!("authenticate - password verified");
                Ok(user)
            }
            Ok(false) => {
                warn!("authenticate - unauthorized: bad password");
                Err(AppError::Unauthorized("invalid credentials".to_string()))
            }
            Err(e) => {
                error!("authenticate - error while verifying password: {e:?}");
                Err(e)
            }
        }
    }

    /// Loads the user's roles and issues a bearer token.
    /// # Errors
    /// [`AppError::Database`] on query failure; [`AppError::Internal`] on token failure.
    async fn issue_for(&self, user: &User) -> Result<TokenResponse, AppError> {
        let roles = match self.user_repository.find_roles(user.id).await {
            Ok(roles) => roles,
            Err(e) => {
                error!("issue_for - database error while loading roles: {e:?}");
                return Err(e);
            }
        };
        let role_list: Vec<Role> = roles.iter().map(|grant| grant.role).collect();
        match issue_token(&self.jwt_secret, self.jwt_ttl_secs, user.id, &role_list) {
            Ok(token) => Ok(TokenResponse {
                token,
                token_type: "Bearer".to_string(),
                expires_in: self.jwt_ttl_secs,
            }),
            Err(e) => {
                error!("issue_for - failed to issue token: {e:?}");
                Err(e)
            }
        }
    }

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

/// Maximum password length to prevent Argon2 DoS via enormous payloads.
const MAX_PASSWORD_LEN: usize = 128;

/// Validates the registration payload (email format, password length).
/// # Errors
/// [`AppError::BadRequest`] if the email is invalid, password too short, or password too long.
fn validate_registration(request: &RegisterRequest) -> Result<(), AppError> {
    match validate_email(&request.email) {
        true => {}
        false => {
            return Err(AppError::BadRequest("invalid email format".to_string()));
        }
    }
    match request.password.len() >= 8 {
        true => {}
        false => {
            return Err(AppError::BadRequest(
                "password must be at least 8 characters".to_string(),
            ));
        }
    }
    match request.password.len() <= MAX_PASSWORD_LEN {
        true => {}
        false => {
            return Err(AppError::BadRequest(format!(
                "password must be at most {MAX_PASSWORD_LEN} characters"
            )));
        }
    }
    Ok(())
}

/// Basic email format validation: must have exactly one `@` with non-empty local and domain parts,
/// and the domain must contain at least one `.`.
fn validate_email(email: &str) -> bool {
    let Some((local, domain)) = email.split_once('@') else {
        return false;
    };
    !local.is_empty() && !domain.is_empty() && domain.contains('.')
}

// ─── Tests ───────────────────────────────────────────────────────────────────

/// Unit test cases
#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::user_models::UserRole;
    use crate::repositories::user_repository::MockUserRepository;
    use chrono::{TimeZone, Utc};

    const STUB_SECRET: &str = "test-secret-value";
    const STUB_EMAIL: &str = "a@b.com";
    const STUB_PASSWORD: &str = "secret12";
    const STUB_SHORT_PASSWORD: &str = "short";
    // ── register ────────────────────────────────────────────────────────────────

    /// Scenario:
    /// A valid registration for a free email
    /// Expectation:
    /// The user is created with a hashed password and always assigned the driver role
    #[tokio::test]
    async fn when_register_with_valid_payload_should_create_hashed_user_as_driver() {
        let mut repo = MockUserRepository::new();
        repo.expect_find_by_email().return_once(|_| Ok(None));
        repo.expect_create_user()
            .withf(|user| user.password_hash != STUB_PASSWORD)
            .return_once(|user| Ok(make_user(&user.email)));
        repo.expect_add_role()
            .withf(|_, role, _| *role == Role::Driver)
            .return_once(|user_id, role, _| Ok(make_role(user_id, role)));
        let service = AuthService::new(Arc::new(repo), STUB_SECRET.to_string(), 3600);

        let response = service
            .register(&make_register(STUB_PASSWORD))
            .await
            .unwrap();

        assert_eq!(STUB_EMAIL, response.email);
        assert_eq!(vec!["driver".to_string()], response.roles);
    }

    /// Scenario:
    /// Registration with an already-registered email
    /// Expectation:
    /// Conflict, and no user is created
    #[tokio::test]
    async fn when_register_with_existing_email_should_conflict() {
        let mut repo = MockUserRepository::new();
        repo.expect_find_by_email()
            .return_once(|email| Ok(Some(make_user(email))));
        repo.expect_create_user().never();
        let service = AuthService::new(Arc::new(repo), STUB_SECRET.to_string(), 3600);

        let result = service.register(&make_register(STUB_PASSWORD)).await;

        assert!(matches!(result, Err(AppError::Conflict(_))));
    }

    /// Scenario:
    /// Registration with a too-short password, a too-long password, or an invalid email
    /// Expectation:
    /// BadRequest, and the repository is never touched
    #[tokio::test]
    async fn when_register_with_invalid_input_should_bad_request() {
        let mut repo = MockUserRepository::new();
        repo.expect_find_by_email().never();
        let service = AuthService::new(Arc::new(repo), STUB_SECRET.to_string(), 3600);

        let short = service.register(&make_register(STUB_SHORT_PASSWORD)).await;
        assert!(matches!(short, Err(AppError::BadRequest(_))));

        let too_long = service.register(&make_register(&"a".repeat(129))).await;
        assert!(matches!(too_long, Err(AppError::BadRequest(_))));

        let bad_email = service
            .register(&RegisterRequest {
                email: "not-an-email".to_string(),
                password: STUB_PASSWORD.to_string(),
                role: "driver".to_string(),
            })
            .await;
        assert!(matches!(bad_email, Err(AppError::BadRequest(_))));
    }

    /// Scenario:
    /// Registration with an unknown role
    /// Expectation:
    /// BadRequest is returned
    #[tokio::test]
    async fn when_register_with_unknown_role_should_bad_request() {
        let repo = MockUserRepository::new();
        let service = AuthService::new(Arc::new(repo), STUB_SECRET.to_string(), 3600);
        let mut req = make_register(STUB_PASSWORD);
        req.role = "boss".to_string();

        let result = service.register(&req).await;

        assert!(matches!(result, Err(AppError::BadRequest(_))));
    }

    // ── login ───────────────────────────────────────────────────────────────────

    /// Scenario:
    /// Login with the correct password
    /// Expectation:
    /// A non-empty bearer token is returned
    #[tokio::test]
    async fn when_login_with_correct_password_should_return_token() {
        let mut repo = MockUserRepository::new();
        repo.expect_find_by_email()
            .return_once(|email| Ok(Some(make_user_with_password(email, STUB_PASSWORD))));
        repo.expect_find_roles()
            .return_once(|user_id| Ok(vec![make_role(user_id, Role::Dispatcher)]));
        let service = AuthService::new(Arc::new(repo), STUB_SECRET.to_string(), 3600);

        let token = service.login(&make_login(STUB_PASSWORD)).await.unwrap();

        assert!(!token.token.is_empty());
        assert_eq!("Bearer", token.token_type);
    }

    /// Scenario:
    /// Login with an unknown email or a wrong password
    /// Expectation:
    /// Unauthorized in both cases
    #[tokio::test]
    async fn when_login_with_bad_credentials_should_be_unauthorized() {
        let mut unknown = MockUserRepository::new();
        unknown.expect_find_by_email().return_once(|_| Ok(None));
        let service = AuthService::new(Arc::new(unknown), STUB_SECRET.to_string(), 3600);
        assert!(matches!(
            service.login(&make_login(STUB_PASSWORD)).await,
            Err(AppError::Unauthorized(_))
        ));

        let mut wrong = MockUserRepository::new();
        wrong
            .expect_find_by_email()
            .return_once(|email| Ok(Some(make_user_with_password(email, STUB_PASSWORD))));
        let service = AuthService::new(Arc::new(wrong), STUB_SECRET.to_string(), 3600);
        assert!(matches!(
            service.login(&make_login("wrong-password")).await,
            Err(AppError::Unauthorized(_))
        ));
    }

    // ── Helpers ──────────────────────────────────────────────────────────────────

    /// Builds a [`RegisterRequest`] with the given password and the `driver` role.
    fn make_register(password: &str) -> RegisterRequest {
        RegisterRequest {
            email: STUB_EMAIL.to_string(),
            password: password.to_string(),
            role: "driver".to_string(),
        }
    }

    /// Builds a [`LoginRequest`] with the given password.
    fn make_login(password: &str) -> LoginRequest {
        LoginRequest {
            email: STUB_EMAIL.to_string(),
            password: password.to_string(),
        }
    }

    /// Builds a [`User`] stub for the given email (placeholder hash).
    fn make_user(email: &str) -> User {
        make_user_with_password(email, STUB_PASSWORD)
    }

    /// Builds a [`User`] stub whose stored hash matches `password`.
    fn make_user_with_password(email: &str, password: &str) -> User {
        let stub_dt = Utc.timestamp_millis_opt(1705315800000).unwrap();
        User {
            id: Uuid::new_v4(),
            email: email.to_string(),
            password_hash: hash_password(password).unwrap(),
            dttm_created: stub_dt,
            dttm_updated: stub_dt,
        }
    }

    /// Builds a [`UserRole`] grant of the given role to the given user.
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
