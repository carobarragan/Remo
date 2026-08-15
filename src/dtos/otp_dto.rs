//! src/dtos/otp_dto.rs
//! Request/response DTOs for passwordless OTP authentication.

use serde::{Deserialize, Serialize};
use utoipa::ToSchema;

use crate::dtos::auth_dto::TokenResponse;

/// Payload to request an OTP code via email.
#[derive(Debug, Deserialize, ToSchema)]
pub struct OtpSendRequest {
    /// Email to send the code to.
    pub email: String,
}

/// Payload to verify an OTP code.
#[derive(Debug, Deserialize, ToSchema)]
pub struct OtpVerifyRequest {
    /// Email the code was sent to.
    pub email: String,
    /// The 6-digit code.
    pub code: String,
}

/// Payload to complete registration after OTP verification.
#[derive(Debug, Deserialize, ToSchema)]
pub struct OtpRegisterRequest {
    /// Email with a verified OTP.
    pub email: String,
    /// Role to assign (canonical text: `driver`, `tow_operator`, `dispatcher`, `shop_staff`).
    pub role: String,
}

/// Response from OTP verification.
#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct OtpVerifyResponse {
    /// Bearer token (present only for existing users).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub token: Option<TokenResponse>,
    /// Whether the user needs to choose a role (new user).
    pub needs_role: bool,
}

// End of File
