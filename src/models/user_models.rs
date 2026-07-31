//! src/models/user_models.rs
//! Rows of `app_user` and `user_role`. See docs/ANALISIS.md §7.1.

use chrono::{DateTime, Utc};
use sqlx::FromRow;
use uuid::Uuid;

use crate::enums::role_enum::Role;

/// A user as stored in the `app_user` table.
#[derive(Debug, Clone, FromRow)]
pub struct User {
    /// Primary key.
    pub id: Uuid,
    /// Login email (unique).
    pub email: String,
    /// Argon2 PHC hash of the password. Never logged.
    pub password_hash: String,
    /// Creation timestamp.
    pub dttm_created: DateTime<Utc>,
    /// Last update timestamp.
    pub dttm_updated: DateTime<Utc>,
}

/// A role grant as stored in the `user_role` table.
#[derive(Debug, Clone, FromRow)]
pub struct UserRole {
    /// Primary key.
    pub id: Uuid,
    /// The user this grant belongs to.
    pub user_id: Uuid,
    /// The granted role.
    #[sqlx(try_from = "String")]
    pub role: Role,
    /// Scope of the grant (nullable until 2b defines the predicate).
    pub scope_id: Option<Uuid>,
    /// When the grant became valid.
    pub valid_from: DateTime<Utc>,
    /// When the grant expires, if ever.
    pub valid_to: Option<DateTime<Utc>>,
}

/// Raw attributes to insert a user (no id/timestamps).
#[derive(Debug, Clone)]
pub struct NewUser {
    /// Login email.
    pub email: String,
    /// Argon2 PHC hash of the password.
    pub password_hash: String,
}

// ─── Tests ───────────────────────────────────────────────────────────────────

/// Unit test cases
#[cfg(test)]
mod tests {
    use super::*;
    use chrono::TimeZone;

    const STUB_DTTM_MS: i64 = 1705315800000;
    const STUB_EMAIL: &str = "a@b.com";

    /// Scenario:
    /// A user and a role grant are built and cloned
    /// Expectation:
    /// Their fields are preserved
    #[test]
    fn when_cloning_user_and_role_should_preserve_fields() {
        let user = make_user();
        assert_eq!(STUB_EMAIL, user.clone().email);

        let role = make_role(user.id);
        assert_eq!(user.id, role.clone().user_id);
        assert_eq!(Role::Dispatcher, role.role);
    }

    // ── Helpers ──────────────────────────────────────────────────────────────────

    /// Builds a [`User`] stub for use in test fixtures.
    fn make_user() -> User {
        let stub_dt = Utc.timestamp_millis_opt(STUB_DTTM_MS).unwrap();
        User {
            id: Uuid::new_v4(),
            email: STUB_EMAIL.to_string(),
            password_hash: "argon2-hash".to_string(),
            dttm_created: stub_dt,
            dttm_updated: stub_dt,
        }
    }

    /// Builds a [`UserRole`] stub granting `Dispatcher` to the given user.
    fn make_role(user_id: Uuid) -> UserRole {
        let stub_dt = Utc.timestamp_millis_opt(STUB_DTTM_MS).unwrap();
        UserRole {
            id: Uuid::new_v4(),
            user_id,
            role: Role::Dispatcher,
            scope_id: None,
            valid_from: stub_dt,
            valid_to: None,
        }
    }
}

// End of File
