//! src/lib.rs
//! Remo — dispatch system for tow trucks and roadside assistance. Layered: controllers → services → repositories.

// Project convention: explicit `match` over `?`; these lints conflict with it and are suppressed.
#![allow(clippy::question_mark, clippy::single_match)]
// `.unwrap()`/`.expect()` are intentional in test code (a panic is the desired failure); the
// restriction lints stay active for the non-test build.
#![cfg_attr(
    test,
    allow(
        clippy::unwrap_used,
        clippy::expect_used,
        clippy::must_use_candidate,
        clippy::missing_panics_doc,
        clippy::needless_pass_by_value
    )
)]

pub mod constant;
pub mod controllers;
pub mod core;
pub mod dtos;
pub mod enums;
pub mod models;
pub mod repositories;
pub mod services;
#[cfg(test)]
pub mod stub;
pub mod utils;

// End of File
