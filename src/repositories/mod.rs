//! src/repositories/mod.rs
//! Data access. Each repository is a trait (for mocking) plus a PostgreSQL implementation.

pub mod dispatch_repository;
pub mod offer_repository;
pub mod review_repository;
pub mod tow_unit_repository;
pub mod user_repository;
pub mod vehicle_repository;
pub mod vehicle_owner_repository;
pub mod message_repository;
pub mod org_repository;

// End of File
