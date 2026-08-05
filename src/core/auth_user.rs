//! src/core/auth_user.rs
//! Extractor that authenticates a request from its `Authorization: Bearer` JWT. See 7.1.

use std::sync::Arc;

use async_trait::async_trait;
use axum::Extension;
use axum::extract::FromRequestParts;
use axum::http::header::AUTHORIZATION;
use axum::http::request::Parts;
use uuid::Uuid;

use crate::core::{access_scope::AccessScope, errors::AppError, jwt::verify_token};
use crate::enums::role_enum::Role;

/// Shared authentication state: the JWT secret, injected as an axum extension.
pub struct AuthState {
    /// HS256 signing/verification secret.
    pub jwt_secret: String,
}

/// The authenticated caller, produced from a valid bearer token.
pub struct AuthUser {
    /// The user id (token subject).
    pub user_id: Uuid,
    /// Roles carried by the token.
    pub roles: Vec<Role>,
}

impl AuthUser {
    /// Derives the caller's data-access scope: a dispatcher sees everything, anyone else is
    /// scoped to the vehicles they own (7.1). Real operator/shop/org scopes land in 2b+.
    #[must_use]
    pub fn access_scope(&self) -> AccessScope {
        // Operational roles (dispatcher/operator/shop) see dispatches broadly for now; their
        // finer scoping (assignment, shop) lands with 7.1 2b+. A pure driver is row-scoped.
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
}

#[async_trait]
impl<S> FromRequestParts<S> for AuthUser
where
    S: Send + Sync,
{
    type Rejection = AppError;

    async fn from_request_parts(parts: &mut Parts, state: &S) -> Result<Self, Self::Rejection> {
        // pull the shared auth state (jwt secret) from request extensions
        let auth_state = match Extension::<Arc<AuthState>>::from_request_parts(parts, state).await {
            Ok(Extension(auth_state)) => auth_state,
            Err(_) => return Err(AppError::Internal("auth state not configured".to_string())),
        };
        // read the bearer token from header, falling back to ?token= query param
        // (EventSource cannot set custom headers, so SSE endpoints pass the JWT as a query param)
        let header_token = parts
            .headers
            .get(AUTHORIZATION)
            .and_then(|value| value.to_str().ok())
            .and_then(|value| value.strip_prefix("Bearer "))
            .map(|t| t.to_string());

        let token = match header_token {
            Some(t) => t,
            None => {
                let query = parts.uri.query().unwrap_or("");
                let token_param = query.split('&').find_map(|pair| {
                    let mut kv = pair.splitn(2, '=');
                    match (kv.next(), kv.next()) {
                        (Some("token"), Some(v)) => Some(v.to_string()),
                        _ => None,
                    }
                });
                match token_param {
                    Some(t) => t,
                    None => {
                        return Err(AppError::Unauthorized(
                            "missing or malformed bearer token".to_string(),
                        ));
                    }
                }
            }
        };
        // verify and build the identity
        match verify_token(&auth_state.jwt_secret, &token) {
            Ok(claims) => Ok(AuthUser {
                user_id: claims.sub,
                roles: claims.roles,
            }),
            Err(e) => Err(e),
        }
    }
}

// ─── Tests ───────────────────────────────────────────────────────────────────

/// Unit test cases
#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::jwt::issue_token;
    use axum::http::Request;

    const STUB_SECRET: &str = "test-secret-value";

    /// Builds request parts carrying the optional bearer header plus the auth-state extension.
    fn parts_with(auth_header: Option<String>) -> Parts {
        let mut builder = Request::builder().uri("/");
        if let Some(header) = auth_header {
            builder = builder.header(AUTHORIZATION, header);
        }
        let mut request = builder.body(()).unwrap();
        request.extensions_mut().insert(Arc::new(AuthState {
            jwt_secret: STUB_SECRET.to_string(),
        }));
        request.into_parts().0
    }

    /// Scenario:
    /// A request with a valid bearer token
    /// Expectation:
    /// The extractor yields the token's user id
    #[tokio::test]
    async fn when_bearer_token_is_valid_should_yield_auth_user() {
        let user_id = Uuid::new_v4();
        let token = issue_token(STUB_SECRET, 3600, user_id, &[Role::Dispatcher]).unwrap();
        let mut parts = parts_with(Some(format!("Bearer {token}")));

        let auth = AuthUser::from_request_parts(&mut parts, &()).await.unwrap();

        assert_eq!(user_id, auth.user_id);
    }

    /// Scenario:
    /// Requests with no header and with an invalid token
    /// Expectation:
    /// Both are rejected as Unauthorized
    #[tokio::test]
    async fn when_bearer_token_is_missing_or_invalid_should_reject() {
        let mut none = parts_with(None);
        assert!(matches!(
            AuthUser::from_request_parts(&mut none, &()).await,
            Err(AppError::Unauthorized(_))
        ));

        let mut bad = parts_with(Some("Bearer not-a-token".to_string()));
        assert!(matches!(
            AuthUser::from_request_parts(&mut bad, &()).await,
            Err(AppError::Unauthorized(_))
        ));
    }

    /// Scenario:
    /// A request with no header but a valid `?token=` query param
    /// Expectation:
    /// The extractor yields the token's user id (SSE/EventSource fallback)
    #[tokio::test]
    async fn when_token_is_in_query_param_should_yield_auth_user() {
        let user_id = Uuid::new_v4();
        let token = issue_token(STUB_SECRET, 3600, user_id, &[Role::Driver]).unwrap();
        let uri = format!("/sse/track?token={token}");
        let mut request = Request::builder()
            .uri(&uri)
            .body(())
            .unwrap();
        request.extensions_mut().insert(Arc::new(AuthState {
            jwt_secret: STUB_SECRET.to_string(),
        }));
        let mut parts = request.into_parts().0;

        let auth = AuthUser::from_request_parts(&mut parts, &()).await.unwrap();
        assert_eq!(user_id, auth.user_id);
    }

    /// Scenario:
    /// Deriving the access scope from a dispatcher and from a driver
    /// Expectation:
    /// A dispatcher maps to Unrestricted; anyone else maps to a Driver scope on their id
    #[test]
    fn when_deriving_access_scope_should_match_role() {
        let user_id = Uuid::new_v4();
        let dispatcher = AuthUser {
            user_id,
            roles: vec![Role::Dispatcher],
        };
        assert_eq!(AccessScope::Unrestricted, dispatcher.access_scope());

        let driver = AuthUser {
            user_id,
            roles: vec![Role::Driver],
        };
        assert_eq!(AccessScope::Driver { user_id }, driver.access_scope());

        let operator = AuthUser {
            user_id,
            roles: vec![Role::TowOperator],
        };
        assert_eq!(AccessScope::Unrestricted, operator.access_scope());
    }
}

// End of File
