//! src/core/mod.rs
//! Core infrastructure: config, authorization scope, error handling and composition wiring.

pub mod access_scope;
pub mod auth_user;
pub mod config;
pub mod require_role;
pub mod errors;
pub mod jwt;
pub mod metrics_layer;
pub mod openapi;
pub mod wiring;

// End of File
