//! src/dtos/org_dto.rs
//! Request/response shapes for the organization/membership API.

use serde::Serialize;

/// A single organization in the membership response.
#[derive(Debug, Serialize)]
pub struct OrgResponse {
    pub id: String,
    pub name: String,
    pub slug: String,
    #[serde(rename = "type")]
    pub r#type: String,
}

/// A user's membership in an organization.
#[derive(Debug, Serialize)]
pub struct MembershipResponse {
    pub id: String,
    pub org: OrgResponse,
    pub role: String,
}

// End of File
