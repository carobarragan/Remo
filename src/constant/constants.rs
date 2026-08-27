//! src/constant/constants.rs
//! Application-wide constants: route paths, environment variable names, and default values.
//! Defined once, shared by the router, OpenAPI docs, and configuration layer.

// ─── Environment variable names ──────────────────────────────────────────────

/// Environment variable for the PostgreSQL connection string.
pub const ENV_DATABASE_URL: &str = "DATABASE_URL";

/// Environment variable for the HTTP bind address override.
pub const ENV_BIND_ADDR: &str = "BIND_ADDR";

/// Environment variable for the HS256 JWT secret.
pub const ENV_JWT_SECRET: &str = "JWT_SECRET";

/// Environment variable for JWT lifetime in seconds.
pub const ENV_JWT_TTL_SECONDS: &str = "JWT_TTL_SECONDS";

/// Environment variable for the allowed CORS origin.
pub const ENV_ALLOWED_ORIGIN: &str = "ALLOWED_ORIGIN";

/// Environment variable for the OSRM routing base URL.
pub const ENV_OSRM_URL: &str = "OSRM_URL";

/// Environment variable for the Gemini API key (LLM intake).
pub const ENV_GEMINI_API_KEY: &str = "GEMINI_API_KEY";

/// Environment variable for the Resend API key (OTP email delivery).
pub const ENV_RESEND_API_KEY: &str = "RESEND_API_KEY";

/// Resend API endpoint for sending emails.
pub const RESEND_API_URL: &str = "https://api.resend.com/emails";

/// Default sender address (Resend free-tier shared domain).
pub const RESEND_FROM: &str = "Remo <onboarding@resend.dev>";

/// Environment variable for the PORT (injected by Render in production).
pub const ENV_PORT: &str = "PORT";

/// Environment variable to enable the fleet simulator.
pub const ENV_SIM_ENABLED: &str = "SIM_ENABLED";

/// Environment variable for the number of simulated tow units.
pub const ENV_SIM_UNIT_COUNT: &str = "SIM_UNIT_COUNT";

// ─── Default values ──────────────────────────────────────────────────────────

/// Default HTTP bind address (localhost, dev mode).
pub const DEFAULT_BIND_ADDR: &str = "127.0.0.1:8080";

/// Default production bind host (used when `PORT` is set but `BIND_ADDR` is not).
pub const DEFAULT_BIND_HOST: &str = "0.0.0.0";

/// Default JWT lifetime in seconds (24 hours).
pub const DEFAULT_JWT_TTL_SECS: i64 = 86_400;

/// Default allowed CORS origin (Vite dev server).
pub const DEFAULT_ALLOWED_ORIGIN: &str = "http://localhost:5173";

/// Default simulated unit count.
pub const DEFAULT_SIM_UNIT_COUNT: &str = "3";

/// Master email: gets all roles automatically.
pub const MASTER_EMAIL: &str = "caro_barragan@live.com.ar";

/// OTP code lifetime in seconds (10 minutes).
pub const OTP_TTL_SECS: u64 = 600;

/// Maximum verification attempts per OTP code.
pub const OTP_MAX_ATTEMPTS: u8 = 3;

/// Number of digits in the OTP code.
pub const OTP_CODE_LEN: u32 = 6;

/// Maximum database connections in the pool.
pub const DB_MAX_CONNECTIONS: u32 = 5;

// ─── Offer cycle ─────────────────────────────────────────────────────────────

/// Time-to-live for an individual offer, in seconds.
pub const OFFER_TTL_SECS: i64 = 45;

/// Maximum number of matching attempts before a dispatch becomes unserviceable.
pub const OFFER_MAX_ATTEMPTS: i32 = 3;

// ─── Rate limiting ───────────────────────────────────────────────────────────

/// Auth rate limit: requests per second.
pub const RATE_AUTH_PER_SECOND: u64 = 6;

/// Auth rate limit: burst size.
pub const RATE_AUTH_BURST: u32 = 10;

/// Matching rate limit: requests per second.
pub const RATE_MATCHING_PER_SECOND: u64 = 2;

/// Matching rate limit: burst size.
pub const RATE_MATCHING_BURST: u32 = 30;

// ─── Route paths (Axum) ─────────────────────────────────────────────────────

/// API version prefix under which the router is mounted.
pub const PATH_API_V1: &str = "/api/v1";

/// Collection route for services (create, list). Relative to [`PATH_API_V1`].
pub const PATH_DISPATCHES: &str = "/dispatches";

/// Single-dispatch route by id. Axum 0.7 capture syntax (`:id`).
pub const PATH_DISPATCH_BY_ID: &str = "/dispatches/:id";

/// Transitions route for a dispatch (axum capture syntax).
pub const PATH_DISPATCH_TRANSITIONS: &str = "/dispatches/:id/transitions";

/// Events route for a dispatch (axum capture syntax).
pub const PATH_DISPATCH_EVENTS: &str = "/dispatches/:id/events";

/// Collection route for tow units, relative to [`PATH_API_V1`].
pub const PATH_TOW_UNITS: &str = "/tow-units";

/// Position update route for a tow unit (axum capture syntax).
pub const PATH_TOW_UNIT_POSITION: &str = "/tow-units/:id/position";

/// Availability toggle route for a tow unit (axum capture syntax).
pub const PATH_TOW_UNIT_AVAILABILITY: &str = "/tow-units/:id/availability";

/// Route to fetch tow units owned by the authenticated operator.
pub const PATH_TOW_UNITS_MINE: &str = "/tow-units/mine";

/// Auth router mount prefix (relative routes live below it).
pub const PATH_API_V1_AUTH: &str = "/api/v1/auth";

/// Current-user route, relative to the auth router.
pub const PATH_ME: &str = "/me";

/// OTP send route, relative to the auth router.
pub const PATH_OTP_SEND: &str = "/otp/send";

/// OTP verify route, relative to the auth router.
pub const PATH_OTP_VERIFY: &str = "/otp/verify";

/// OTP register route, relative to the auth router.
pub const PATH_OTP_REGISTER: &str = "/otp/register";

/// Candidates route for a dispatch (axum capture syntax).
pub const PATH_DISPATCH_CANDIDATES: &str = "/dispatches/:id/candidates";

/// Respond to an offer (axum capture syntax).
pub const PATH_OFFER_RESPOND: &str = "/offers/:id/respond";

/// Pending offers for the current operator.
pub const PATH_OFFERS_PENDING: &str = "/offers/pending";

/// Offer history for a dispatch (axum capture syntax).
pub const PATH_DISPATCH_OFFERS: &str = "/dispatches/:id/offers";

/// Offer statuses for a dispatch (driver view, axum capture syntax).
pub const PATH_DISPATCH_OFFERS_STATUS: &str = "/dispatches/:id/offers/status";

/// SSE tracking route for a dispatch (axum capture syntax).
pub const PATH_DISPATCH_TRACK: &str = "/dispatches/:id/track";

/// Operator dispatch history route (must be registered before `:id` routes).
pub const PATH_DISPATCHES_MY_HISTORY: &str = "/dispatches/my-history";

/// Driver's active dispatch route (must be registered before `:id` routes).
pub const PATH_DISPATCHES_MY_ACTIVE: &str = "/dispatches/my-active";

/// SSE fleet positions route.
pub const PATH_FLEET_POSITIONS: &str = "/fleet/positions";

/// Intake endpoint for LLM conversational intake.
pub const PATH_INTAKE: &str = "/intake";

/// Feedback chat endpoint for post-service conversational review.
pub const PATH_FEEDBACK_CHAT: &str = "/feedback-chat";

/// Collection route for reviews (create + list). Relative to [`PATH_API_V1`].
pub const PATH_REVIEWS: &str = "/reviews";

/// Aggregate stats route for reviews. Relative to [`PATH_API_V1`].
pub const PATH_REVIEWS_STATS: &str = "/reviews/stats";

/// Collection route for suggestions (create + list). Relative to [`PATH_API_V1`].
pub const PATH_SUGGESTIONS: &str = "/suggestions";

/// Vote route for a suggestion (axum capture syntax).
pub const PATH_SUGGESTION_VOTE: &str = "/suggestions/:id/vote";

/// Collection route for user vehicles, relative to [`PATH_API_V1`].
pub const PATH_VEHICLES: &str = "/vehicles";

/// Route to fetch vehicles owned by the authenticated user.
pub const PATH_VEHICLES_MINE: &str = "/vehicles/mine";

/// Messages route for a dispatch chat (axum capture syntax).
pub const PATH_DISPATCH_MESSAGES: &str = "/dispatches/:id/messages";

/// Operator profile route for a dispatch (axum capture syntax).
pub const PATH_DISPATCH_OPERATOR_PROFILE: &str = "/dispatches/:id/operator-profile";

// ─── Route paths (OpenAPI — uses `{id}` capture syntax) ──────────────────────

/// Full collection path for the OpenAPI docs (mount prefix included).
pub const PATH_API_V1_DISPATCHES: &str = "/api/v1/dispatches";

/// Full single-dispatch path for the OpenAPI docs.
pub const PATH_API_V1_DISPATCH_BY_ID: &str = "/api/v1/dispatches/{id}";

/// Full transitions path for the OpenAPI docs.
pub const PATH_API_V1_DISPATCH_TRANSITIONS: &str = "/api/v1/dispatches/{id}/transitions";

/// Full events path for the OpenAPI docs.
pub const PATH_API_V1_DISPATCH_EVENTS: &str = "/api/v1/dispatches/{id}/events";

/// Full tow-units path for the OpenAPI docs.
pub const PATH_API_V1_TOW_UNITS: &str = "/api/v1/tow-units";

/// Full tow-unit position path for the OpenAPI docs.
pub const PATH_API_V1_TOW_UNIT_POSITION: &str = "/api/v1/tow-units/{id}/position";

/// Full tow-unit availability path for the OpenAPI docs.
pub const PATH_API_V1_TOW_UNIT_AVAILABILITY: &str = "/api/v1/tow-units/{id}/availability";

/// Full tow-units/mine path for the OpenAPI docs.
pub const PATH_API_V1_TOW_UNITS_MINE: &str = "/api/v1/tow-units/mine";

/// Full current-user path for the OpenAPI docs.
pub const PATH_API_V1_AUTH_ME: &str = "/api/v1/auth/me";

/// Full OTP send path for the OpenAPI docs.
pub const PATH_API_V1_AUTH_OTP_SEND: &str = "/api/v1/auth/otp/send";

/// Full OTP verify path for the OpenAPI docs.
pub const PATH_API_V1_AUTH_OTP_VERIFY: &str = "/api/v1/auth/otp/verify";

/// Full OTP register path for the OpenAPI docs.
pub const PATH_API_V1_AUTH_OTP_REGISTER: &str = "/api/v1/auth/otp/register";

/// Full candidates path for the OpenAPI docs.
pub const PATH_API_V1_DISPATCH_CANDIDATES: &str = "/api/v1/dispatches/{id}/candidates";

/// Full offer respond path for the OpenAPI docs.
pub const PATH_API_V1_OFFER_RESPOND: &str = "/api/v1/offers/{id}/respond";

/// Full pending offers path for the OpenAPI docs.
pub const PATH_API_V1_OFFERS_PENDING: &str = "/api/v1/offers/pending";

/// Full dispatch offers history path for the OpenAPI docs.
pub const PATH_API_V1_DISPATCH_OFFERS: &str = "/api/v1/dispatches/{id}/offers";

/// Full dispatch offer statuses path for the OpenAPI docs.
pub const PATH_API_V1_DISPATCH_OFFERS_STATUS: &str = "/api/v1/dispatches/{id}/offers/status";

/// Full dispatch tracking path for the OpenAPI docs.
pub const PATH_API_V1_DISPATCH_TRACK: &str = "/api/v1/dispatches/{id}/track";

/// Full operator history path for the OpenAPI docs.
pub const PATH_API_V1_DISPATCHES_MY_HISTORY: &str = "/api/v1/dispatches/my-history";

/// Full driver active dispatch path for the OpenAPI docs.
pub const PATH_API_V1_DISPATCHES_MY_ACTIVE: &str = "/api/v1/dispatches/my-active";

/// Full fleet positions path for the OpenAPI docs.
pub const PATH_API_V1_FLEET_POSITIONS: &str = "/api/v1/fleet/positions";

/// Full intake path for the OpenAPI docs.
pub const PATH_API_V1_INTAKE: &str = "/api/v1/intake";

/// Full feedback chat path for the OpenAPI docs.
pub const PATH_API_V1_FEEDBACK_CHAT: &str = "/api/v1/feedback-chat";

/// Full reviews path for the OpenAPI docs.
pub const PATH_API_V1_REVIEWS: &str = "/api/v1/reviews";

/// Full review stats path for the OpenAPI docs.
pub const PATH_API_V1_REVIEWS_STATS: &str = "/api/v1/reviews/stats";

/// Full suggestions path for the OpenAPI docs.
pub const PATH_API_V1_SUGGESTIONS: &str = "/api/v1/suggestions";

/// Full suggestion vote path for the OpenAPI docs.
pub const PATH_API_V1_SUGGESTION_VOTE: &str = "/api/v1/suggestions/{id}/vote";

/// Full vehicles/mine path for the OpenAPI docs.
pub const PATH_API_V1_VEHICLES_MINE: &str = "/api/v1/vehicles/mine";

/// Full dispatch messages path for the OpenAPI docs.
pub const PATH_API_V1_DISPATCH_MESSAGES: &str = "/api/v1/dispatches/{id}/messages";

/// Full dispatch operator profile path for the OpenAPI docs.
pub const PATH_API_V1_DISPATCH_OPERATOR_PROFILE: &str = "/api/v1/dispatches/{id}/operator-profile";

/// Console routes prefix. Relative to nothing — used directly in main.rs nest.
pub const PATH_API_V1_CONSOLE: &str = "/api/v1/console";

/// Memberships list for the authenticated user. Relative to [`PATH_API_V1_CONSOLE`].
pub const PATH_CONSOLE_MEMBERSHIPS: &str = "/memberships";

// End of File
