//! src/stub/mod.rs
//! Reusable test fixtures. Available only in `#[cfg(test)]` builds.
//! Centralises test data factories so controller, service, and integration tests share the same
//! stubs instead of duplicating helpers.

pub mod dispatch_stub;
pub mod offer_stub;
pub mod review_stub;
pub mod tow_unit_stub;
pub mod auth_stub;
pub mod vehicle_owner_stub;

// End of File
