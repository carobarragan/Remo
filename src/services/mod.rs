//! src/services/mod.rs
//! Business logic. Each service is a trait plus an implementation; this is where logging lives.

pub mod auth_service;
pub mod conversation_store;
pub mod dispatch_service;
pub mod gemini_client;
pub mod geocoder;
pub mod intake_service;
pub mod matching_service;
pub mod message_service;
pub mod offer_service;
pub mod org_service;
pub mod otp_service;
pub mod review_service;
pub mod route_engine;
pub mod tow_unit_service;
pub mod vehicle_owner_service;

// End of File
