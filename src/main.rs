//! src/main.rs
//! Server entry point. A thin orchestrator: load config, wire the graph, serve the router.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::clone_on_ref_ptr)]

use std::net::SocketAddr;
use std::sync::Arc;

use axum::http::HeaderValue;
use axum::{Extension, Router, routing::get};
use tokio::net::TcpListener;
use tower_governor::{GovernorLayer, governor::GovernorConfigBuilder, key_extractor::SmartIpKeyExtractor};
use tower_http::cors::{AllowHeaders, AllowMethods, CorsLayer};
use tracing::{debug, error, info};
use utoipa::OpenApi;
use utoipa_swagger_ui::SwaggerUi;

use tokio::sync::broadcast;

use metrics_exporter_prometheus::PrometheusBuilder;
use remo::core::metrics_layer::MetricsLayer;
use remo::core::openapi::ApiDoc;
use remo::{
    constant::constants::{
        DEFAULT_SIM_UNIT_COUNT, ENV_SIM_ENABLED, ENV_SIM_UNIT_COUNT, PATH_API_V1,
        PATH_API_V1_AUTH, PATH_API_V1_CONSOLE, RATE_AUTH_BURST, RATE_AUTH_PER_SECOND,
        RATE_MATCHING_BURST, RATE_MATCHING_PER_SECOND,
    },
    controllers::{
        auth_controller,
        auth_controller::AuthRouterState,
        console_controller,
        dispatch_controller, intake_controller,
        intake_controller::IntakeState, matching_controller,
        message_controller,
        message_controller::MessageState,
        offer_controller,
        review_controller,
        review_controller::ReviewState,
        tow_unit_controller,
        tow_unit_controller::TowUnitState,
        tracking_controller,
        tracking_controller::TrackingState,
        vehicle_owner_controller,
    },
    core::{
        auth_user::AuthState,
        config::Config,
        wiring::{
            build_auth_service, build_dispatch_service, build_intake_service,
            build_matching_service_with_osrm, build_message_service,
            build_offer_service_with_osrm, build_org_service, build_otp_service,
            build_pool, build_review_service, build_tow_unit_service,
            build_vehicle_owner_service, init_tracing,
        },
    },
    models::position_models::PositionUpdate,
    repositories::user_repository::{DynUserRepository, PgUserRepository},
};

/// Liveness probe: returns `200 OK` without touching the database.
async fn health() -> &'static str {
    "ok"
}

/// Prometheus metrics endpoint: renders all collected metrics in text format.
async fn metrics_handler(
    axum::Extension(handle): axum::Extension<metrics_exporter_prometheus::PrometheusHandle>,
) -> String {
    handle.render()
}

#[tokio::main]
async fn main() {
    // Load `.env` before tracing so a `RUST_LOG` defined there takes effect.
    let dotenv_result = dotenvy::dotenv();
    init_tracing();
    match dotenv_result {
        Ok(_) => {}
        // `.env` is optional — a missing file is expected; note only unexpected load failures.
        Err(e) => debug!("dotenv not loaded (using process environment): {e}"),
    }

    let config = match Config::from_env() {
        Ok(config) => config,
        Err(e) => {
            error!("config error: {e}");
            std::process::exit(1);
        }
    };

    let pool = match build_pool(&config.database_url).await {
        Ok(pool) => pool,
        Err(e) => {
            error!("{e}");
            std::process::exit(1);
        }
    };
    info!("connected to database");

    // ── CORS ─────────────────────────────────────────────────────────────────
    let allowed_origin: HeaderValue = match config.allowed_origin.parse() {
        Ok(origin) => origin,
        Err(e) => {
            error!("invalid ALLOWED_ORIGIN: {e}");
            std::process::exit(1);
        }
    };
    let cors = CorsLayer::new()
        .allow_origin(allowed_origin)
        .allow_methods(AllowMethods::any())
        .allow_headers(AllowHeaders::any());

    // ── Rate limiting on auth endpoints ──────────────────────────────────────
    let governor_config = Arc::new(
        match GovernorConfigBuilder::default()
            .per_second(RATE_AUTH_PER_SECOND)
            .burst_size(RATE_AUTH_BURST)
            .key_extractor(SmartIpKeyExtractor)
            .finish()
        {
            Some(config) => config,
            None => panic!("failed to build governor config with valid settings"),
        },
    );

    // ── Rate limiting on matching endpoint ───────────────────────────────────
    let matching_governor = Arc::new(
        match GovernorConfigBuilder::default()
            .per_second(RATE_MATCHING_PER_SECOND)
            .burst_size(RATE_MATCHING_BURST)
            .key_extractor(SmartIpKeyExtractor)
            .finish()
        {
            Some(config) => config,
            None => panic!("failed to build matching governor config with valid settings"),
        },
    );

    // ── Prometheus metrics ──────────────────────────────────────────────────
    let metrics_handle = PrometheusBuilder::new()
        .install_recorder()
        .expect("failed to install Prometheus recorder");

    let user_repo: DynUserRepository = Arc::new(PgUserRepository::new(pool.clone()));
    let dispatch = build_dispatch_service(pool.clone());
    let tow_unit = build_tow_unit_service(pool.clone());
    let matching = build_matching_service_with_osrm(pool.clone(), config.osrm_url.clone());
    let offer = build_offer_service_with_osrm(pool.clone(), config.osrm_url.clone());
    let review = build_review_service(pool.clone());
    let review_state = ReviewState { service: review };
    let auth = build_auth_service(pool.clone());
    let vehicle_owner = build_vehicle_owner_service(pool.clone());
    let message_service = build_message_service(pool.clone());
    let org_service = build_org_service(pool.clone());
    let otp = build_otp_service(pool, config.jwt_secret.clone(), config.jwt_ttl_secs, config.resend_api_key.clone());
    let auth_state = AuthRouterState { auth, otp };
    let intake = build_intake_service(config.gemini_api_key.clone());
    let intake_state = IntakeState { service: intake };
    let message_state = MessageState {
        message_service,
        dispatch_service: dispatch.clone(),
    };

    let (position_tx, _position_rx) = broadcast::channel::<PositionUpdate>(256);
    let tow_unit_state = TowUnitState {
        service: tow_unit,
        position_tx: position_tx.clone(),
    };
    let tracking_state = TrackingState {
        position_tx: position_tx.clone(),
        dispatch_service: dispatch.clone(),
    };

    // spawn the periodic offer expiration task (every 5 seconds)
    let expiry_service = offer.clone();
    tokio::spawn(async move {
        let mut interval = tokio::time::interval(std::time::Duration::from_secs(5));
        loop {
            interval.tick().await;
            if let Err(e) = expiry_service.expire_stale().await {
                tracing::error!("offer expiration error: {e:?}");
            }
        }
    });

    // dispatch, tow-unit, matching, offer, and tracking share the `/api/v1` prefix
    let api = dispatch_controller::router()
        .with_state(dispatch)
        .merge(tow_unit_controller::router().with_state(tow_unit_state))
        .merge(
            matching_controller::router()
                .with_state(matching)
                .layer(GovernorLayer {
                    config: matching_governor,
                }),
        )
        .merge(offer_controller::router().with_state(offer))
        .merge(tracking_controller::router().with_state(tracking_state))
        .merge(intake_controller::router().with_state(intake_state))
        .merge(review_controller::router().with_state(review_state))
        .merge(vehicle_owner_controller::router().with_state(vehicle_owner))
        .merge(message_controller::router().with_state(message_state));
    let app = Router::new()
        .route("/health", get(health))
        .route("/metrics", get(metrics_handler))
        .merge(SwaggerUi::new("/swagger-ui").url("/api-docs/openapi.json", ApiDoc::openapi()))
        .nest(PATH_API_V1, api)
        .nest(
            PATH_API_V1_AUTH,
            auth_controller::router()
                .with_state(auth_state)
                .layer(GovernorLayer {
                    config: governor_config,
                }),
        )
        .nest(
            PATH_API_V1_CONSOLE,
            console_controller::router().with_state(org_service),
        )
        .layer(Extension(Arc::new(AuthState {
            jwt_secret: config.jwt_secret.clone(),
        })))
        .layer(Extension(user_repo))
        .layer(Extension(metrics_handle))
        .layer(MetricsLayer)
        .layer(cors);

    let listener = match TcpListener::bind(&config.bind_addr).await {
        Ok(listener) => listener,
        Err(e) => {
            error!("failed to bind {}: {e}", config.bind_addr);
            std::process::exit(1);
        }
    };
    info!("listening on http://{}", config.bind_addr);
    info!("swagger UI available at http://{}/swagger-ui/", config.bind_addr);

    // Auto-launch the fleet simulator if SIM_ENABLED=true
    if std::env::var(ENV_SIM_ENABLED).unwrap_or_default() == "true" {
        let sim_count =
            std::env::var(ENV_SIM_UNIT_COUNT).unwrap_or_else(|_| DEFAULT_SIM_UNIT_COUNT.to_string());
        info!("launching simulator with {sim_count} units...");
        let exe = std::env::current_exe().unwrap_or_default();
        let sim_path = exe.with_file_name(if cfg!(windows) { "simulator.exe" } else { "simulator" });
        match std::process::Command::new(&sim_path)
            .env(ENV_SIM_UNIT_COUNT, &sim_count)
            .env("REMO_API_URL", format!("http://{}", config.bind_addr))
            .stdout(std::process::Stdio::inherit())
            .stderr(std::process::Stdio::inherit())
            .spawn()
        {
            Ok(_) => info!("simulator started"),
            Err(e) => error!("failed to start simulator: {e}"),
        }
    }

    // ── Graceful shutdown ────────────────────────────────────────────────────
    let server = axum::serve(
        listener,
        app.into_make_service_with_connect_info::<SocketAddr>(),
    )
    .with_graceful_shutdown(shutdown_signal());

    match server.await {
        Ok(()) => info!("server shut down gracefully"),
        Err(e) => {
            error!("server error: {e}");
            std::process::exit(1);
        }
    }
}

/// Listens for termination signals (Ctrl+C / SIGTERM) and returns when one arrives.
async fn shutdown_signal() {
    let ctrl_c = async {
        match tokio::signal::ctrl_c().await {
            Ok(()) => {}
            Err(e) => error!("failed to install Ctrl+C handler: {e}"),
        }
    };

    #[cfg(unix)]
    let terminate = async {
        match tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate()) {
            Ok(mut signal) => {
                signal.recv().await;
            }
            Err(e) => error!("failed to install SIGTERM handler: {e}"),
        }
    };

    #[cfg(not(unix))]
    let terminate = std::future::pending::<()>();

    tokio::select! {
        () = ctrl_c => info!("received Ctrl+C, initiating shutdown…"),
        () = terminate => info!("received SIGTERM, initiating shutdown…"),
    }
}

// End of File
