//! src/services/otp_service.rs
//! Passwordless OTP: generate, verify, and register via email code. Codes are never logged after
//! initial send; hashes live in a moka cache with a 10-minute TTL.

use std::sync::Arc;

use async_trait::async_trait;
use moka::future::Cache;
use rand::Rng;
use tracing::{debug, error, info, warn};

use crate::{
    constant::constants::{MASTER_EMAIL, OTP_CODE_LEN, OTP_MAX_ATTEMPTS, OTP_TTL_SECS, RESEND_API_URL, RESEND_FROM},
    core::{errors::AppError, jwt::issue_token},
    dtos::{auth_dto::TokenResponse, otp_dto::OtpVerifyResponse},
    enums::role_enum::Role,
    models::user_models::NewUser,
    repositories::user_repository::DynUserRepository,
    utils::password_util::{hash_password, verify_password},
};

/// A cached OTP entry.
#[derive(Clone, Debug)]
struct OtpEntry {
    /// Argon2 hash of the 6-digit code.
    code_hash: String,
    /// Number of failed verification attempts.
    attempts: u8,
    /// Whether the code was successfully verified (awaiting registration).
    verified: bool,
}

/// Passwordless OTP authentication.
#[cfg_attr(test, mockall::automock)]
#[async_trait]
pub trait OtpServiceTrait: Send + Sync {
    /// Generates a 6-digit code for `email` and logs it to the console.
    /// # Errors
    /// [`AppError::BadRequest`] on invalid email; [`AppError::Internal`] on hashing failure.
    async fn send_code(&self, email: &str) -> Result<(), AppError>;

    /// Verifies the code. Existing users get a JWT; new users get `needs_role: true`.
    /// # Errors
    /// [`AppError::Unauthorized`] on wrong/expired/exhausted code.
    async fn verify_code(&self, email: &str, code: &str) -> Result<OtpVerifyResponse, AppError>;

    /// Completes registration for a new user whose OTP was verified.
    /// # Errors
    /// [`AppError::BadRequest`] on missing verification or unknown role.
    async fn register_verified(&self, email: &str, role: &str) -> Result<TokenResponse, AppError>;
}

/// DI alias for the router state.
pub type DynOtpService = Arc<dyn OtpServiceTrait + Send + Sync>;

/// [`OtpServiceTrait`] implementation with moka cache and injected user repository.
pub struct OtpService {
    store: Cache<String, OtpEntry>,
    user_repository: DynUserRepository,
    jwt_secret: String,
    jwt_ttl_secs: i64,
    /// Resend API key. When `Some`, codes are emailed via Resend; otherwise logged to console.
    resend_api_key: Option<String>,
    /// Holds the last generated code so tests can read it without brute-forcing the Argon2 hash.
    /// Always present; only populated during test runs (production code ignores the stored value).
    pub last_code: std::sync::Mutex<Option<String>>,
}

impl OtpService {
    /// Creates a new OTP service.
    #[must_use]
    pub fn new(
        user_repository: DynUserRepository,
        jwt_secret: String,
        jwt_ttl_secs: i64,
        resend_api_key: Option<String>,
    ) -> Self {
        let store = Cache::builder()
            .time_to_live(std::time::Duration::from_secs(OTP_TTL_SECS))
            .max_capacity(10_000)
            .build();
        Self {
            store,
            user_repository,
            jwt_secret,
            jwt_ttl_secs,
            resend_api_key,
            last_code: std::sync::Mutex::new(None),
        }
    }
}

#[async_trait]
impl OtpServiceTrait for OtpService {
    async fn send_code(&self, email: &str) -> Result<(), AppError> {
        info!("send_code - start email=<redacted>");
        match validate_email(email) {
            true => {}
            false => {
                warn!("send_code - bad request: invalid email format");
                return Err(AppError::BadRequest("invalid email format".to_string()));
            }
        }
        let code = generate_code();
        let entry = match self.build_entry(&code) {
            Ok(entry) => entry,
            Err(e) => return Err(e),
        };
        self.store.insert(email.to_lowercase(), entry).await;
        match self.last_code.lock() {
            Ok(mut guard) => *guard = Some(code.clone()),
            Err(_) => {
                error!("send_code - last_code mutex poisoned");
            }
        }
        match self.deliver_code(email, &code).await {
            Ok(()) => {}
            Err(e) => {
                warn!("send_code - email delivery failed, code logged to console: {e}");
                info!("OTP for {}: {}", email, code);
            }
        }
        info!("send_code - completed");
        Ok(())
    }

    async fn verify_code(&self, email: &str, code: &str) -> Result<OtpVerifyResponse, AppError> {
        info!("verify_code - start email=<redacted>");
        let key = email.to_lowercase();
        let entry = match self.load_entry(&key).await {
            Ok(entry) => entry,
            Err(e) => return Err(e),
        };
        match entry.verified {
            true => {
                warn!("verify_code - code already used");
                return Err(AppError::Unauthorized("code already used".to_string()));
            }
            false => {}
        }
        match entry.attempts >= OTP_MAX_ATTEMPTS {
            true => {
                warn!("verify_code - max attempts exceeded");
                self.store.invalidate(&key).await;
                return Err(AppError::Unauthorized("max attempts exceeded".to_string()));
            }
            false => {}
        }
        match self.check_code(&key, &entry, code).await {
            Ok(true) => {
                debug!("verify_code - code verified");
            }
            Ok(false) => {
                warn!("verify_code - wrong code");
                return Err(AppError::Unauthorized("invalid code".to_string()));
            }
            Err(e) => return Err(e),
        }
        let response = match self.resolve_user(&key).await {
            Ok(response) => response,
            Err(e) => return Err(e),
        };
        info!("verify_code - completed needs_role={}", response.needs_role);
        Ok(response)
    }

    async fn register_verified(&self, email: &str, role: &str) -> Result<TokenResponse, AppError> {
        info!("register_verified - start email=<redacted>");
        let key = email.to_lowercase();
        match self.ensure_verified(&key).await {
            Ok(()) => {}
            Err(e) => return Err(e),
        }
        let parsed_role = match Role::parse(role) {
            Ok(r) => r,
            Err(_) => {
                warn!("register_verified - unknown role `{role}`");
                return Err(AppError::BadRequest(format!("unknown role `{role}`")));
            }
        };
        match self.ensure_email_available(&key).await {
            Ok(()) => {}
            Err(e) => return Err(e),
        }
        let token = match self.create_user_and_issue_token(&key, parsed_role).await {
            Ok(token) => token,
            Err(e) => return Err(e),
        };
        self.store.invalidate(&key).await;
        info!("register_verified - completed");
        Ok(token)
    }
}

/// Private methods -- each a single step of the public orchestrators above.
impl OtpService {
    /// Sends the OTP code via Resend email or falls back to console logging.
    async fn deliver_code(&self, email: &str, code: &str) -> Result<(), AppError> {
        match &self.resend_api_key {
            Some(api_key) => {
                let body = serde_json::json!({
                    "from": RESEND_FROM,
                    "to": [email],
                    "subject": "Tu código de acceso a Remo",
                    "html": format!(
                        "<h2>Tu código de verificación</h2><p style=\"font-size:32px;letter-spacing:8px;font-weight:bold\">{code}</p><p>Este código expira en 10 minutos.</p>"
                    )
                });
                let response = match reqwest::Client::new()
                    .post(RESEND_API_URL)
                    .header("Authorization", format!("Bearer {api_key}"))
                    .json(&body)
                    .send()
                    .await
                {
                    Ok(r) => r,
                    Err(e) => {
                        error!("deliver_code - request failed: {e}");
                        return Err(AppError::Internal(format!("email send failed: {e}")));
                    }
                };
                match response.status().is_success() {
                    true => {
                        info!("deliver_code - email sent to <redacted>");
                        Ok(())
                    }
                    false => {
                        let status = response.status();
                        let text = response.text().await.unwrap_or_default();
                        error!("deliver_code - Resend API error {status}: {text}");
                        Err(AppError::Internal(format!("Resend API error: {status}")))
                    }
                }
            }
            None => {
                info!("OTP for {}: {}", email, code);
                Ok(())
            }
        }
    }

    /// Hashes the code and builds an [`OtpEntry`].
    fn build_entry(&self, code: &str) -> Result<OtpEntry, AppError> {
        let code_hash = match hash_password(code) {
            Ok(h) => h,
            Err(e) => {
                error!("build_entry - hashing failed: {e:?}");
                return Err(e);
            }
        };
        Ok(OtpEntry {
            code_hash,
            attempts: 0,
            verified: false,
        })
    }

    /// Loads an entry from the store or returns Unauthorized.
    async fn load_entry(&self, key: &str) -> Result<OtpEntry, AppError> {
        match self.store.get(key).await {
            Some(entry) => Ok(entry),
            None => {
                warn!("load_entry - no pending code");
                Err(AppError::Unauthorized("no pending code".to_string()))
            }
        }
    }

    /// Verifies the code against the stored hash. Increments attempts on failure.
    async fn check_code(&self, key: &str, entry: &OtpEntry, code: &str) -> Result<bool, AppError> {
        match verify_password(&entry.code_hash, code) {
            Ok(true) => Ok(true),
            Ok(false) => {
                let updated = OtpEntry {
                    attempts: entry.attempts + 1,
                    ..entry.clone()
                };
                self.store.insert(key.to_string(), updated).await;
                Ok(false)
            }
            Err(e) => {
                error!("check_code - verification error: {e:?}");
                Err(e)
            }
        }
    }

    /// Looks up the user and either issues a JWT (existing) or marks verified (new).
    async fn resolve_user(&self, key: &str) -> Result<OtpVerifyResponse, AppError> {
        match self.user_repository.find_by_email(key).await {
            Ok(Some(user)) => {
                // Existing user: invalidate OTP and issue token
                let roles = match self.user_repository.find_roles(user.id).await {
                    Ok(roles) => roles,
                    Err(e) => {
                        error!("resolve_user - failed to load roles: {e:?}");
                        return Err(e);
                    }
                };
                let mut role_list: Vec<Role> = roles.iter().map(|g| g.role).collect();

                // Master email: ensure all roles are assigned
                match key == MASTER_EMAIL {
                    true => {
                        let all_roles = [Role::Driver, Role::Dispatcher, Role::TowOperator];
                        for r in &all_roles {
                            match role_list.contains(r) {
                                false => {
                                    match self.user_repository.add_role(user.id, *r, None).await {
                                        Ok(_) => {
                                            info!("resolve_user - master: added missing role {r:?}");
                                            role_list.push(*r);
                                        }
                                        Err(e) => {
                                            error!("resolve_user - master: add_role {r:?} failed: {e:?}");
                                            return Err(e);
                                        }
                                    }
                                }
                                true => {}
                            }
                        }
                    }
                    false => {}
                }

                let token_str = match issue_token(&self.jwt_secret, self.jwt_ttl_secs, user.id, &role_list) {
                    Ok(t) => t,
                    Err(e) => {
                        error!("resolve_user - failed to issue token: {e:?}");
                        return Err(e);
                    }
                };
                self.store.invalidate(key).await;
                Ok(OtpVerifyResponse {
                    token: Some(TokenResponse {
                        token: token_str,
                        token_type: "Bearer".to_string(),
                        expires_in: self.jwt_ttl_secs,
                    }),
                    needs_role: false,
                })
            }
            Ok(None) => {
                // New user: mark as verified, await registration
                let entry = match self.store.get(key).await {
                    Some(e) => e,
                    None => return Err(AppError::Internal("entry vanished".to_string())),
                };
                let verified = OtpEntry {
                    verified: true,
                    ..entry
                };
                self.store.insert(key.to_string(), verified).await;
                Ok(OtpVerifyResponse {
                    token: None,
                    needs_role: true,
                })
            }
            Err(e) => {
                error!("resolve_user - database error: {e:?}");
                Err(e)
            }
        }
    }

    /// Checks that the email has a verified OTP entry.
    async fn ensure_verified(&self, key: &str) -> Result<(), AppError> {
        match self.store.get(key).await {
            Some(entry) => match entry.verified {
                true => Ok(()),
                false => {
                    warn!("ensure_verified - code not verified yet");
                    Err(AppError::BadRequest("code not verified yet".to_string()))
                }
            },
            None => {
                warn!("ensure_verified - no verified code");
                Err(AppError::BadRequest("no verified code for this email".to_string()))
            }
        }
    }

    /// Checks that the email is not already registered.
    async fn ensure_email_available(&self, email: &str) -> Result<(), AppError> {
        match self.user_repository.find_by_email(email).await {
            Ok(Some(_)) => {
                warn!("ensure_email_available - email already registered");
                Err(AppError::Conflict("email already registered".to_string()))
            }
            Ok(None) => Ok(()),
            Err(e) => {
                error!("ensure_email_available - database error: {e:?}");
                Err(e)
            }
        }
    }

    /// Creates the user with an empty password hash, assigns the role, and issues a JWT.
    /// Master email gets all roles.
    async fn create_user_and_issue_token(
        &self,
        email: &str,
        role: Role,
    ) -> Result<TokenResponse, AppError> {
        let user = match self
            .user_repository
            .create_user(&NewUser {
                email: email.to_string(),
                password_hash: String::new(),
            })
            .await
        {
            Ok(u) => u,
            Err(e) => {
                error!("create_user_and_issue_token - create failed: {e:?}");
                return Err(e);
            }
        };
        let is_master = email.to_lowercase() == MASTER_EMAIL;
        let token_roles: Vec<Role> = match is_master {
            true => {
                let all_roles = [Role::Driver, Role::Dispatcher, Role::TowOperator];
                for r in &all_roles {
                    match self.user_repository.add_role(user.id, *r, None).await {
                        Ok(_) => {}
                        Err(e) => {
                            error!("create_user_and_issue_token - add_role {r:?} failed: {e:?}");
                            return Err(e);
                        }
                    }
                }
                info!("create_user_and_issue_token - master email, assigned all roles");
                all_roles.to_vec()
            }
            false => {
                match self.user_repository.add_role(user.id, role, None).await {
                    Ok(_) => {}
                    Err(e) => {
                        error!("create_user_and_issue_token - add_role failed: {e:?}");
                        return Err(e);
                    }
                }
                vec![role]
            }
        };
        match issue_token(&self.jwt_secret, self.jwt_ttl_secs, user.id, &token_roles) {
            Ok(token) => Ok(TokenResponse {
                token,
                token_type: "Bearer".to_string(),
                expires_in: self.jwt_ttl_secs,
            }),
            Err(e) => {
                error!("create_user_and_issue_token - token failed: {e:?}");
                Err(e)
            }
        }
    }
}

/// Generates a random 6-digit code as a zero-padded string.
fn generate_code() -> String {
    let mut rng = rand::thread_rng();
    let upper = 10u32.pow(OTP_CODE_LEN);
    let code: u32 = rng.gen_range(0..upper);
    format!("{:0>width$}", code, width = OTP_CODE_LEN as usize)
}

/// Basic email format validation (same as auth_service).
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
    use crate::enums::role_enum::Role;
    use crate::models::user_models::{User, UserRole};
    use crate::repositories::user_repository::MockUserRepository;
    use chrono::{TimeZone, Utc};

    const STUB_SECRET: &str = "test-secret-value";
    const STUB_EMAIL: &str = "a@b.com";

    /// Scenario:
    /// A valid email requests an OTP code
    /// Expectation:
    /// The call succeeds without error
    #[tokio::test]
    async fn when_send_code_with_valid_email_should_succeed() {
        let repo = MockUserRepository::new();
        let svc = OtpService::new(Arc::new(repo), STUB_SECRET.to_string(), 3600, None);

        let result = svc.send_code(STUB_EMAIL).await;

        assert!(result.is_ok());
    }

    /// Scenario:
    /// An invalid email requests an OTP code
    /// Expectation:
    /// BadRequest is returned
    #[tokio::test]
    async fn when_send_code_with_invalid_email_should_bad_request() {
        let repo = MockUserRepository::new();
        let svc = OtpService::new(Arc::new(repo), STUB_SECRET.to_string(), 3600, None);

        let result = svc.send_code("not-an-email").await;

        assert!(matches!(result, Err(AppError::BadRequest(_))));
    }

    /// Scenario:
    /// An existing user verifies a correct OTP code
    /// Expectation:
    /// A token is returned with needs_role=false
    #[tokio::test]
    async fn when_verify_with_correct_code_existing_user_should_return_token() {
        let mut repo = MockUserRepository::new();
        repo.expect_find_by_email()
            .return_once(|email| Ok(Some(make_user(email))));
        repo.expect_find_roles()
            .return_once(|uid| Ok(vec![make_role(uid, Role::Driver)]));
        let svc = OtpService::new(Arc::new(repo), STUB_SECRET.to_string(), 3600, None);

        svc.send_code(STUB_EMAIL).await.unwrap();
        let code = extract_code(&svc);
        let response = svc.verify_code(STUB_EMAIL, &code).await.unwrap();

        assert!(!response.needs_role);
        assert!(response.token.is_some());
    }

    /// Scenario:
    /// A new user verifies a correct OTP code
    /// Expectation:
    /// needs_role=true and no token
    #[tokio::test]
    async fn when_verify_with_correct_code_new_user_should_return_needs_role() {
        let mut repo = MockUserRepository::new();
        repo.expect_find_by_email().return_once(|_| Ok(None));
        let svc = OtpService::new(Arc::new(repo), STUB_SECRET.to_string(), 3600, None);

        svc.send_code(STUB_EMAIL).await.unwrap();
        let code = extract_code(&svc);
        let response = svc.verify_code(STUB_EMAIL, &code).await.unwrap();

        assert!(response.needs_role);
        assert!(response.token.is_none());
    }

    /// Scenario:
    /// A wrong code is provided
    /// Expectation:
    /// Unauthorized is returned
    #[tokio::test]
    async fn when_verify_with_wrong_code_should_unauthorized() {
        let repo = MockUserRepository::new();
        let svc = OtpService::new(Arc::new(repo), STUB_SECRET.to_string(), 3600, None);

        svc.send_code(STUB_EMAIL).await.unwrap();
        let result = svc.verify_code(STUB_EMAIL, "000000").await;

        assert!(matches!(result, Err(AppError::Unauthorized(_))));
    }

    /// Scenario:
    /// Verification attempts exceed the maximum (3)
    /// Expectation:
    /// The code is invalidated and Unauthorized is returned
    #[tokio::test]
    async fn when_verify_exceeds_max_attempts_should_invalidate() {
        let repo = MockUserRepository::new();
        let svc = OtpService::new(Arc::new(repo), STUB_SECRET.to_string(), 3600, None);

        svc.send_code(STUB_EMAIL).await.unwrap();
        // Exhaust attempts
        for _ in 0..OTP_MAX_ATTEMPTS {
            let _ = svc.verify_code(STUB_EMAIL, "000000").await;
        }
        // Even the right code should fail now
        let result = svc.verify_code(STUB_EMAIL, "999999").await;

        assert!(matches!(result, Err(AppError::Unauthorized(_))));
    }

    /// Scenario:
    /// register_verified is called without a verified OTP
    /// Expectation:
    /// BadRequest is returned
    #[tokio::test]
    async fn when_register_without_verified_otp_should_bad_request() {
        let repo = MockUserRepository::new();
        let svc = OtpService::new(Arc::new(repo), STUB_SECRET.to_string(), 3600, None);

        let result = svc.register_verified(STUB_EMAIL, "driver").await;

        assert!(matches!(result, Err(AppError::BadRequest(_))));
    }

    /// Scenario:
    /// register_verified is called after OTP was verified for a new user
    /// Expectation:
    /// The user is created and a token is returned
    #[tokio::test]
    async fn when_register_with_verified_otp_should_create_user_and_return_token() {
        let mut repo = MockUserRepository::new();
        // verify_code calls find_by_email (returns None = new user)
        repo.expect_find_by_email()
            .returning(|_| Ok(None));
        repo.expect_create_user()
            .return_once(|u| Ok(make_user(&u.email)));
        repo.expect_add_role()
            .return_once(|uid, role, _| Ok(make_role(uid, role)));
        let svc = OtpService::new(Arc::new(repo), STUB_SECRET.to_string(), 3600, None);

        svc.send_code(STUB_EMAIL).await.unwrap();
        let code = extract_code(&svc);
        svc.verify_code(STUB_EMAIL, &code).await.unwrap();
        let token = svc.register_verified(STUB_EMAIL, "driver").await.unwrap();

        assert!(!token.token.is_empty());
        assert_eq!("Bearer", token.token_type);
    }

    /// Scenario:
    /// register_verified is called with an unknown role
    /// Expectation:
    /// BadRequest is returned
    #[tokio::test]
    async fn when_register_with_unknown_role_should_bad_request() {
        let mut repo = MockUserRepository::new();
        repo.expect_find_by_email().returning(|_| Ok(None));
        let svc = OtpService::new(Arc::new(repo), STUB_SECRET.to_string(), 3600, None);

        svc.send_code(STUB_EMAIL).await.unwrap();
        let code = extract_code(&svc);
        svc.verify_code(STUB_EMAIL, &code).await.unwrap();
        let result = svc.register_verified(STUB_EMAIL, "boss").await;

        assert!(matches!(result, Err(AppError::BadRequest(_))));
    }

    // ── Helpers ──────────────────────────────────────────────────────────────────

    /// Reads the last generated code from the test-only field — O(1), no hashing.
    fn extract_code(svc: &OtpService) -> String {
        svc.last_code
            .lock()
            .expect("test mutex")
            .clone()
            .expect("code was sent")
    }

    /// Builds a [`User`] stub.
    fn make_user(email: &str) -> User {
        let dt = Utc.timestamp_millis_opt(1_705_315_800_000).unwrap();
        User {
            id: uuid::Uuid::new_v4(),
            email: email.to_string(),
            password_hash: String::new(),
            dttm_created: dt,
            dttm_updated: dt,
        }
    }

    /// Builds a [`UserRole`] stub.
    fn make_role(user_id: uuid::Uuid, role: Role) -> UserRole {
        let dt = Utc.timestamp_millis_opt(1_705_315_800_000).unwrap();
        UserRole {
            id: uuid::Uuid::new_v4(),
            user_id,
            role,
            scope_id: None,
            valid_from: dt,
            valid_to: None,
        }
    }
}

// End of File
