//! src/services/org_service.rs
//! Business logic for organization membership queries.

use std::sync::Arc;

use async_trait::async_trait;
use tracing::{info, warn};
use uuid::Uuid;

use crate::{
    core::errors::AppError,
    dtos::org_dto::{MembershipResponse, OrgResponse},
    repositories::org_repository::{DynOrgRepository, MembershipRow},
};

/// Business contract for organization operations.
#[cfg_attr(test, mockall::automock)]
#[async_trait]
pub trait OrgServiceTrait: Send + Sync {
    /// Returns all memberships for a user, mapped to response DTOs.
    /// # Errors
    /// [`AppError::Database`] on query failure.
    async fn get_memberships(&self, user_id: Uuid) -> Result<Vec<MembershipResponse>, AppError>;

    /// Validates that a user belongs to a specific org.
    /// # Errors
    /// [`AppError::Forbidden`] if the user is not a member.
    /// [`AppError::Database`] on query failure.
    async fn validate_org_access(&self, user_id: Uuid, org_id: Uuid) -> Result<MembershipRow, AppError>;
}

/// DI alias for the org service trait object.
pub type DynOrgService = Arc<dyn OrgServiceTrait + Send + Sync>;

/// Concrete implementation backed by an org repository.
pub struct OrgService {
    org_repository: DynOrgRepository,
}

impl OrgService {
    /// Creates a new service with the given repository.
    pub fn new(org_repository: DynOrgRepository) -> Self {
        Self { org_repository }
    }

    /// Maps a database row to a response DTO.
    fn to_response(row: &MembershipRow) -> MembershipResponse {
        MembershipResponse {
            id: row.id.to_string(),
            org: OrgResponse {
                id: row.org_id.to_string(),
                name: row.org_name.clone(),
                slug: row.org_slug.clone(),
                r#type: row.org_type.clone(),
            },
            role: row.org_role.clone(),
        }
    }
}

#[async_trait]
impl OrgServiceTrait for OrgService {
    async fn get_memberships(&self, user_id: Uuid) -> Result<Vec<MembershipResponse>, AppError> {
        let rows = self.org_repository.find_memberships_by_user(user_id).await?;
        info!(user_id = %user_id, count = rows.len(), "fetched memberships");
        Ok(rows.iter().map(Self::to_response).collect())
    }

    async fn validate_org_access(&self, user_id: Uuid, org_id: Uuid) -> Result<MembershipRow, AppError> {
        match self.org_repository.find_membership(user_id, org_id).await? {
            Some(row) => {
                info!(user_id = %user_id, org_id = %org_id, role = %row.org_role, "org access validated");
                Ok(row)
            }
            None => {
                warn!(user_id = %user_id, org_id = %org_id, "org access denied — not a member");
                Err(AppError::Forbidden(format!(
                    "user {user_id} is not a member of org {org_id}"
                )))
            }
        }
    }
}

// ─── Tests ───────────────────────────────────────────────────────────────────

#[cfg(test)]
mod tests {
    use super::*;
    use crate::repositories::org_repository::MockOrgRepository;

    fn make_row(id: &str, org_name: &str, org_slug: &str, org_type: &str, org_role: &str) -> MembershipRow {
        MembershipRow {
            id: Uuid::new_v4(),
            user_id: Uuid::parse_str("00000000-0000-0000-0000-000000000001").unwrap(),
            org_id: Uuid::parse_str(id).unwrap(),
            org_name: org_name.to_string(),
            org_slug: org_slug.to_string(),
            org_type: org_type.to_string(),
            org_role: org_role.to_string(),
        }
    }

    /// Scenario:
    /// User belongs to two organizations
    /// Expectation:
    /// get_memberships returns both, correctly mapped to DTOs
    #[tokio::test]
    async fn when_user_has_memberships_should_return_all() {
        let user_id = Uuid::parse_str("00000000-0000-0000-0000-000000000001").unwrap();
        let rows = vec![
            make_row("00000000-0000-0000-0000-000000000010", "La Caja", "lacaja", "insurer", "read_only"),
            make_row("00000000-0000-0000-0000-000000000020", "Remo Operaciones", "remo", "operator", "admin"),
        ];

        let mut mock_repo = MockOrgRepository::new();
        let rows_clone = rows.clone();
        mock_repo
            .expect_find_memberships_by_user()
            .withf(move |uid| *uid == user_id)
            .returning(move |_| Ok(rows_clone.clone()));

        let service = OrgService::new(Arc::new(mock_repo));
        let result = service.get_memberships(user_id).await.unwrap();

        assert_eq!(2, result.len());
        assert_eq!("La Caja", result[0].org.name);
        assert_eq!("lacaja", result[0].org.slug);
        assert_eq!("insurer", result[0].org.r#type);
        assert_eq!("read_only", result[0].role);
        assert_eq!("Remo Operaciones", result[1].org.name);
        assert_eq!("admin", result[1].role);
    }

    /// Scenario:
    /// User has no memberships
    /// Expectation:
    /// get_memberships returns empty vec
    #[tokio::test]
    async fn when_user_has_no_memberships_should_return_empty() {
        let user_id = Uuid::new_v4();
        let mut mock_repo = MockOrgRepository::new();
        mock_repo
            .expect_find_memberships_by_user()
            .returning(|_| Ok(vec![]));

        let service = OrgService::new(Arc::new(mock_repo));
        let result = service.get_memberships(user_id).await.unwrap();

        assert!(result.is_empty());
    }

    /// Scenario:
    /// User is a member of the requested org
    /// Expectation:
    /// validate_org_access returns the membership row
    #[tokio::test]
    async fn when_validating_access_for_member_should_return_row() {
        let user_id = Uuid::parse_str("00000000-0000-0000-0000-000000000001").unwrap();
        let org_id = Uuid::parse_str("00000000-0000-0000-0000-000000000010").unwrap();
        let row = make_row("00000000-0000-0000-0000-000000000010", "La Caja", "lacaja", "insurer", "billing");

        let mut mock_repo = MockOrgRepository::new();
        let row_clone = row.clone();
        mock_repo
            .expect_find_membership()
            .withf(move |uid, oid| *uid == user_id && *oid == org_id)
            .returning(move |_, _| Ok(Some(row_clone.clone())));

        let service = OrgService::new(Arc::new(mock_repo));
        let result = service.validate_org_access(user_id, org_id).await.unwrap();

        assert_eq!(org_id, result.org_id);
        assert_eq!("billing", result.org_role);
    }

    /// Scenario:
    /// User is NOT a member of the requested org
    /// Expectation:
    /// validate_org_access returns Forbidden
    #[tokio::test]
    async fn when_validating_access_for_non_member_should_return_forbidden() {
        let user_id = Uuid::new_v4();
        let org_id = Uuid::new_v4();

        let mut mock_repo = MockOrgRepository::new();
        mock_repo
            .expect_find_membership()
            .returning(|_, _| Ok(None));

        let service = OrgService::new(Arc::new(mock_repo));
        let result = service.validate_org_access(user_id, org_id).await;

        assert!(result.is_err());
        match result.unwrap_err() {
            AppError::Forbidden(msg) => assert!(msg.contains("not a member")),
            other => panic!("expected Forbidden, got {other:?}"),
        }
    }
}

// End of File
