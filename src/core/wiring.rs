//! src/core/wiring.rs
//! Composition root helpers: build the concrete dependency graph so `main` stays thin.

use std::sync::Arc;

use sqlx::{PgPool, postgres::PgPoolOptions};
use tracing_subscriber::{EnvFilter, fmt, prelude::*};

use crate::{
    constant::constants::DB_MAX_CONNECTIONS,
    core::errors::AppError,
    repositories::{
        org_repository::PgOrgRepository,
        dispatch_repository::PgDispatchRepository,
        message_repository::PgDispatchMessageRepository,
        offer_repository::PgOfferRepository,
        review_repository::PgReviewRepository,
        tow_unit_repository::PgTowUnitRepository,
        user_repository::PgUserRepository,
        vehicle_owner_repository::PgVehicleOwnerRepository,
        vehicle_repository::PgVehicleRepository,
    },
    services::{
        auth_service::{AuthService, DynAuthService},
        dispatch_service::{DispatchService, DynDispatchService},
        gemini_client::{DynGeminiClient, GeminiClient},
        intake_service::{DynIntakeService, IntakeService},
        matching_service::{DynMatchingService, MatchingService},
        message_service::{DispatchMessageService, DynDispatchMessageService},
        offer_service::{DynOfferService, OfferService},
        otp_service::{DynOtpService, OtpService},
        review_service::{DynReviewService, ReviewService},
        route_engine::{DynRouteEngine, HaversineRouteEngine, OsrmRouteEngine},
        tow_unit_service::{DynTowUnitService, TowUnitService},
        vehicle_owner_service::{DynVehicleOwnerService, VehicleOwnerService},
        org_service::{DynOrgService, OrgService},
    },
};

/// Initialises structured logging. Level comes from `RUST_LOG` (defaults to `info`).
pub fn init_tracing() {
    tracing_subscriber::registry()
        .with(fmt::layer())
        .with(EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info")))
        .init();
}

/// Opens the PostgreSQL connection pool.
/// # Errors
/// [`AppError::Internal`] if the pool cannot connect.
pub async fn build_pool(database_url: &str) -> Result<PgPool, AppError> {
    // Readable (ASCII) error messages come from `lc_messages = 'C'`, set once at the database
    // level (`ALTER DATABASE remo SET lc_messages TO 'C'`); a non-superuser role cannot set it
    // per-connection, so it must be a database default.
    match PgPoolOptions::new()
        .max_connections(DB_MAX_CONNECTIONS)
        .connect(database_url)
        .await
    {
        Ok(pool) => Ok(pool),
        Err(e) => Err(AppError::Internal(format!(
            "failed to connect to database: {e}"
        ))),
    }
}

/// Builds the dispatch graph (repositories → dispatch service) from the pool.
/// Injects the offer service so that `create_dispatch` auto-starts the offer cycle.
#[must_use]
pub fn build_dispatch_service(pool: PgPool) -> DynDispatchService {
    let dispatch_repo = Arc::new(PgDispatchRepository::new(pool.clone()));
    let vehicle_repo = Arc::new(PgVehicleRepository::new(pool.clone()));
    let offer_service = build_offer_service(pool);
    Arc::new(
        DispatchService::new(dispatch_repo, vehicle_repo).with_offer_service(offer_service),
    )
}

/// Builds the auth service from the pool.
#[must_use]
pub fn build_auth_service(pool: PgPool) -> DynAuthService {
    Arc::new(AuthService::new(Arc::new(PgUserRepository::new(pool))))
}

/// Builds the OTP service from the pool, JWT settings, and optional Resend API key.
#[must_use]
pub fn build_otp_service(
    pool: PgPool,
    jwt_secret: String,
    jwt_ttl_secs: i64,
    resend_api_key: Option<String>,
) -> DynOtpService {
    Arc::new(OtpService::new(
        Arc::new(PgUserRepository::new(pool)),
        jwt_secret,
        jwt_ttl_secs,
        resend_api_key,
    ))
}

/// Builds the tow-unit service from the pool.
#[must_use]
pub fn build_tow_unit_service(pool: PgPool) -> DynTowUnitService {
    Arc::new(TowUnitService::new(Arc::new(PgTowUnitRepository::new(
        pool,
    ))))
}

/// Builds the offer service from the pool (depends on matching + offer repo + dispatch repo).
#[must_use]
pub fn build_offer_service(pool: PgPool) -> DynOfferService {
    build_offer_service_with_osrm(pool, None)
}

/// Builds the offer service with an optional OSRM URL for road routing.
#[must_use]
pub fn build_offer_service_with_osrm(pool: PgPool, osrm_url: Option<String>) -> DynOfferService {
    let offer_repo = Arc::new(PgOfferRepository::new(pool.clone()));
    let dispatch_repo = Arc::new(PgDispatchRepository::new(pool.clone()));
    let vehicle_repo = Arc::new(PgVehicleRepository::new(pool.clone()));
    let matching = build_matching_service_with_osrm(pool, osrm_url);
    Arc::new(OfferService::new(offer_repo, dispatch_repo, vehicle_repo, matching))
}

/// Builds the matching graph (repositories + route engine → matching service) from the pool.
#[must_use]
pub fn build_matching_service(pool: PgPool) -> DynMatchingService {
    build_matching_service_with_osrm(pool, None)
}

/// Builds the matching graph with an optional OSRM URL. When `osrm_url` is `Some`, uses real
/// road routing via OSRM; otherwise falls back to the haversine placeholder.
#[must_use]
pub fn build_matching_service_with_osrm(pool: PgPool, osrm_url: Option<String>) -> DynMatchingService {
    let dispatch_repo = Arc::new(PgDispatchRepository::new(pool.clone()));
    let vehicle_repo = Arc::new(PgVehicleRepository::new(pool.clone()));
    let tow_unit_repo = Arc::new(PgTowUnitRepository::new(pool));
    let route_engine: DynRouteEngine = match osrm_url {
        Some(url) => Arc::new(OsrmRouteEngine::new(url)),
        None => Arc::new(HaversineRouteEngine::default()),
    };
    Arc::new(MatchingService::new(
        dispatch_repo,
        vehicle_repo,
        tow_unit_repo,
        route_engine,
    ))
}

/// Builds the review service from the pool.
#[must_use]
pub fn build_review_service(pool: PgPool) -> DynReviewService {
    Arc::new(ReviewService::new(Arc::new(PgReviewRepository::new(pool))))
}

/// Builds the vehicle owner service from the pool.
#[must_use]
pub fn build_vehicle_owner_service(pool: PgPool) -> DynVehicleOwnerService {
    let repo = Arc::new(PgVehicleOwnerRepository::new(pool));
    Arc::new(VehicleOwnerService::new(repo))
}

/// Builds the dispatch message service from the pool.
#[must_use]
pub fn build_message_service(pool: PgPool) -> DynDispatchMessageService {
    Arc::new(DispatchMessageService::new(Arc::new(
        PgDispatchMessageRepository::new(pool),
    )))
}

/// Builds the org service for console operations.
#[must_use]
pub fn build_org_service(pool: &PgPool) -> DynOrgService {
    let repo = Arc::new(PgOrgRepository::new(pool.clone()));
    Arc::new(OrgService::new(repo))
}

/// Builds the intake service if a Gemini API key is configured.
#[must_use]
pub fn build_intake_service(api_key: Option<String>) -> Option<DynIntakeService> {
    api_key.map(|key| {
        let gemini: DynGeminiClient = Arc::new(GeminiClient::new(key));
        Arc::new(IntakeService::new(gemini)) as DynIntakeService
    })
}

// End of File
