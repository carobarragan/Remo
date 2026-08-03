//! src/core/require_role.rs
//! Generic extractor that enforces role-based access with DB verification.

use std::marker::PhantomData;

use async_trait::async_trait;
use axum::Extension;
use axum::extract::FromRequestParts;
use axum::http::request::Parts;
use uuid::Uuid;

use crate::core::access_scope::AccessScope;
use crate::core::auth_user::AuthUser;
use crate::core::errors::AppError;
use crate::enums::role_enum::Role;
use crate::repositories::user_repository::DynUserRepository;

/// Compile-time policy: which roles may access an endpoint.
pub trait RolePolicy: Send + Sync + 'static {
    /// The roles allowed by this policy.
    const ALLOWED_ROLES: &'static [Role];
}

/// Axum extractor that validates the caller's JWT roles against a [`RolePolicy`],
/// then confirms the roles still exist in the database.
pub struct RequireRole<P: RolePolicy> {
    /// The authenticated user's id.
    pub user_id: Uuid,
    /// Roles verified against the database (intersection of JWT roles, policy, and DB).
    pub roles: Vec<Role>,
    _policy: PhantomData<P>,
}

impl<P: RolePolicy> RequireRole<P> {
    /// Creates a `RequireRole` directly for unit testing (no JWT/DB).
    #[cfg(test)]
    #[must_use]
    pub fn stub(user_id: Uuid, roles: Vec<Role>) -> Self {
        Self {
            user_id,
            roles,
            _policy: PhantomData,
        }
    }

    /// Derives the caller's data-access scope from DB-verified roles.
    #[must_use]
    pub fn access_scope(&self) -> AccessScope {
        let operational = self
            .roles
            .iter()
            .any(|role| matches!(role, Role::Dispatcher | Role::TowOperator | Role::ShopStaff));
        match operational {
            true => AccessScope::Unrestricted,
            false => AccessScope::Driver {
                user_id: self.user_id,
            },
        }
    }

    /// Returns an [`AuthUser`] for backward compatibility with services that accept `&AuthUser`.
    #[must_use]
    pub fn as_auth_user(&self) -> AuthUser {
        AuthUser {
            user_id: self.user_id,
            roles: self.roles.clone(),
        }
    }
}

#[async_trait]
impl<S, P> FromRequestParts<S> for RequireRole<P>
where
    S: Send + Sync,
    P: RolePolicy,
{
    type Rejection = AppError;

    async fn from_request_parts(parts: &mut Parts, state: &S) -> Result<Self, Self::Rejection> {
        // Step 1: extract the authenticated user from the JWT (reuses existing AuthUser extractor)
        let auth = AuthUser::from_request_parts(parts, state).await?;

        // Step 2: check that at least one JWT role is in the policy's allowed list
        let jwt_allowed: Vec<Role> = auth
            .roles
            .iter()
            .filter(|r| P::ALLOWED_ROLES.contains(r))
            .copied()
            .collect();
        if jwt_allowed.is_empty() {
            return Err(AppError::Forbidden("insufficient role".to_string()));
        }

        // Step 3: verify roles against the database
        let repo = match Extension::<DynUserRepository>::from_request_parts(parts, state).await {
            Ok(Extension(repo)) => repo,
            Err(_) => {
                return Err(AppError::Internal(
                    "user repository not configured".to_string(),
                ));
            }
        };
        let db_grants = match repo.find_roles(auth.user_id).await {
            Ok(grants) => grants,
            Err(e) => return Err(e),
        };
        let db_roles: Vec<Role> = db_grants.iter().map(|g| g.role).collect();

        // Step 4: intersect JWT-allowed roles with DB roles
        let verified: Vec<Role> = jwt_allowed
            .into_iter()
            .filter(|r| db_roles.contains(r))
            .collect();
        if verified.is_empty() {
            return Err(AppError::Forbidden("role revoked".to_string()));
        }

        Ok(RequireRole {
            user_id: auth.user_id,
            roles: verified,
            _policy: PhantomData,
        })
    }
}

// ─── Policies ─────────────────────────────────────────────────────────────────

/// Any authenticated user with a valid role. Used for endpoints like `GET /auth/me`.
pub struct AnyAuthenticated;
impl RolePolicy for AnyAuthenticated {
    const ALLOWED_ROLES: &'static [Role] = &[
        Role::Driver,
        Role::TowOperator,
        Role::ShopStaff,
        Role::Dispatcher,
    ];
}

/// Only dispatchers. Used for `GET /dispatches/:id/candidates`.
pub struct OnlyDispatcher;
impl RolePolicy for OnlyDispatcher {
    const ALLOWED_ROLES: &'static [Role] = &[Role::Dispatcher];
}

/// Drivers or dispatchers. Used for dispatch CRUD, transitions, events.
pub struct DriverOrDispatcher;
impl RolePolicy for DriverOrDispatcher {
    const ALLOWED_ROLES: &'static [Role] = &[Role::Driver, Role::Dispatcher];
}

/// Only tow operators. Used for future `/my-services` endpoints.
pub struct OnlyTowOperator;
impl RolePolicy for OnlyTowOperator {
    const ALLOWED_ROLES: &'static [Role] = &[Role::TowOperator];
}

/// Dispatchers, tow operators, and shop staff. Used for `GET /tow-units`.
pub struct OperationalStaff;
impl RolePolicy for OperationalStaff {
    const ALLOWED_ROLES: &'static [Role] = &[Role::Dispatcher, Role::TowOperator, Role::ShopStaff];
}

/// Tow operators or dispatchers. Used for `POST /tow-units`.
pub struct TowOperatorOrDispatcher;
impl RolePolicy for TowOperatorOrDispatcher {
    const ALLOWED_ROLES: &'static [Role] = &[Role::TowOperator, Role::Dispatcher];
}

/// Drivers, dispatchers, or tow operators. Used for dispatch transitions (all three may act).
pub struct DriverDispatcherOrTowOperator;
impl RolePolicy for DriverDispatcherOrTowOperator {
    const ALLOWED_ROLES: &'static [Role] = &[Role::Driver, Role::Dispatcher, Role::TowOperator];
}

// ─── Tests ────────────────────────────────────────────────────────────────────

/// Unit test cases
#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::auth_user::AuthState;
    use crate::core::jwt::issue_token;
    use crate::enums::role_enum::Role;
    use crate::models::user_models::UserRole;
    use crate::repositories::user_repository::MockUserRepository;
    use axum::http::Request;
    use axum::http::header::AUTHORIZATION;
    use axum::extract::FromRequestParts;
    use chrono::Utc;
    use std::sync::Arc;
    use uuid::Uuid;

    const STUB_SECRET: &str = "test-secret-value";

    fn make_role(user_id: Uuid, role: Role) -> UserRole {
        UserRole {
            id: Uuid::new_v4(),
            user_id,
            role,
            scope_id: None,
            valid_from: Utc::now(),
            valid_to: None,
        }
    }

    fn parts_with(token: Option<String>, repo: Arc<dyn crate::repositories::user_repository::UserRepository>) -> axum::http::request::Parts {
        let mut builder = Request::builder().uri("/");
        if let Some(t) = token {
            builder = builder.header(AUTHORIZATION, format!("Bearer {t}"));
        }
        let mut request = builder.body(()).unwrap();
        request.extensions_mut().insert(Arc::new(AuthState {
            jwt_secret: STUB_SECRET.to_string(),
        }));
        request.extensions_mut().insert(repo as DynUserRepository);
        request.into_parts().0
    }

    /// Scenario:
    /// A dispatcher token hits a DriverOrDispatcher-guarded endpoint, and the DB confirms the role
    /// Expectation:
    /// The extractor succeeds and exposes the user_id and verified roles
    #[tokio::test]
    async fn when_jwt_role_matches_policy_and_db_confirms_should_succeed() {
        let user_id = Uuid::new_v4();
        let token = issue_token(STUB_SECRET, 3600, user_id, &[Role::Dispatcher]).unwrap();

        let mut repo = MockUserRepository::new();
        let uid = user_id;
        repo.expect_find_roles()
            .withf(move |id| *id == uid)
            .return_once(move |uid| Ok(vec![make_role(uid, Role::Dispatcher)]));

        let mut parts = parts_with(Some(token), Arc::new(repo));
        let result = RequireRole::<DriverOrDispatcher>::from_request_parts(&mut parts, &()).await;

        assert!(result.is_ok());
        let guard = result.unwrap();
        assert_eq!(user_id, guard.user_id);
        assert!(guard.roles.contains(&Role::Dispatcher));
    }

    /// Scenario:
    /// A driver token hits an OnlyDispatcher-guarded endpoint
    /// Expectation:
    /// The extractor rejects with Forbidden
    #[tokio::test]
    async fn when_jwt_role_not_in_policy_should_return_forbidden() {
        let user_id = Uuid::new_v4();
        let token = issue_token(STUB_SECRET, 3600, user_id, &[Role::Driver]).unwrap();

        let repo = MockUserRepository::new(); // find_roles never called
        let mut parts = parts_with(Some(token), Arc::new(repo));
        let result = RequireRole::<OnlyDispatcher>::from_request_parts(&mut parts, &()).await;

        assert!(matches!(result, Err(AppError::Forbidden(_))));
    }

    /// Scenario:
    /// A dispatcher token hits a DriverOrDispatcher endpoint, but DB has no roles for the user
    /// Expectation:
    /// The extractor rejects with Forbidden (role revoked)
    #[tokio::test]
    async fn when_role_revoked_in_db_should_return_forbidden() {
        let user_id = Uuid::new_v4();
        let token = issue_token(STUB_SECRET, 3600, user_id, &[Role::Dispatcher]).unwrap();

        let mut repo = MockUserRepository::new();
        repo.expect_find_roles()
            .return_once(|_| Ok(vec![])); // no roles in DB

        let mut parts = parts_with(Some(token), Arc::new(repo));
        let result = RequireRole::<DriverOrDispatcher>::from_request_parts(&mut parts, &()).await;

        assert!(matches!(result, Err(AppError::Forbidden(_))));
    }

    /// Scenario:
    /// A dispatcher and a driver pass through RequireRole
    /// Expectation:
    /// Dispatcher maps to Unrestricted, driver maps to Driver scope
    #[tokio::test]
    async fn when_deriving_access_scope_should_match_role() {
        let user_id = Uuid::new_v4();

        // dispatcher → Unrestricted
        let token = issue_token(STUB_SECRET, 3600, user_id, &[Role::Dispatcher]).unwrap();
        let mut repo = MockUserRepository::new();
        repo.expect_find_roles()
            .return_once(move |uid| Ok(vec![make_role(uid, Role::Dispatcher)]));
        let mut parts = parts_with(Some(token), Arc::new(repo));
        let guard = RequireRole::<AnyAuthenticated>::from_request_parts(&mut parts, &()).await.unwrap();
        assert_eq!(AccessScope::Unrestricted, guard.access_scope());

        // driver → Driver { user_id }
        let token = issue_token(STUB_SECRET, 3600, user_id, &[Role::Driver]).unwrap();
        let mut repo = MockUserRepository::new();
        repo.expect_find_roles()
            .return_once(move |uid| Ok(vec![make_role(uid, Role::Driver)]));
        let mut parts = parts_with(Some(token), Arc::new(repo));
        let guard = RequireRole::<AnyAuthenticated>::from_request_parts(&mut parts, &()).await.unwrap();
        assert_eq!(AccessScope::Driver { user_id }, guard.access_scope());
    }
}

// End of File
