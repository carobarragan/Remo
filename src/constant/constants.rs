//! src/constant/constants.rs
//! Route paths, defined once and shared by the router and the OpenAPI docs.

/// API version prefix under which the router is mounted.
pub const PATH_API_V1: &str = "/api/v1";

/// Collection route for services (create, list). Relative to [`PATH_API_V1`].
pub const PATH_DISPATCHES: &str = "/dispatches";

/// Single-dispatch route by id. Axum 0.7 capture syntax (`:id`).
pub const PATH_DISPATCH_BY_ID: &str = "/dispatches/:id";

/// Full collection path for the OpenAPI docs (mount prefix included).
pub const PATH_API_V1_DISPATCHES: &str = "/api/v1/dispatches";

/// Full single-dispatch path for the OpenAPI docs (OpenAPI capture syntax `{id}`).
pub const PATH_API_V1_DISPATCH_BY_ID: &str = "/api/v1/dispatches/{id}";

/// Transitions route for a dispatch (axum capture syntax).
pub const PATH_DISPATCH_TRANSITIONS: &str = "/dispatches/:id/transitions";

/// Events route for a dispatch (axum capture syntax).
pub const PATH_DISPATCH_EVENTS: &str = "/dispatches/:id/events";

/// Full transitions path for the OpenAPI docs.
pub const PATH_API_V1_DISPATCH_TRANSITIONS: &str = "/api/v1/dispatches/{id}/transitions";

/// Full events path for the OpenAPI docs.
pub const PATH_API_V1_DISPATCH_EVENTS: &str = "/api/v1/dispatches/{id}/events";

/// Collection route for tow units, relative to [`PATH_API_V1`].
pub const PATH_TOW_UNITS: &str = "/tow-units";

/// Full tow-units path for the OpenAPI docs.
pub const PATH_API_V1_TOW_UNITS: &str = "/api/v1/tow-units";

/// Position update route for a tow unit (axum capture syntax).
pub const PATH_TOW_UNIT_POSITION: &str = "/tow-units/:id/position";

/// Availability toggle route for a tow unit (axum capture syntax).
pub const PATH_TOW_UNIT_AVAILABILITY: &str = "/tow-units/:id/availability";

/// Auth router mount prefix (relative routes live below it).
pub const PATH_API_V1_AUTH: &str = "/api/v1/auth";

/// Register route, relative to the auth router.
pub const PATH_REGISTER: &str = "/register";

/// Login route, relative to the auth router.
pub const PATH_LOGIN: &str = "/login";

/// Current-user route, relative to the auth router.
pub const PATH_ME: &str = "/me";

/// Full register path for the OpenAPI docs.
pub const PATH_API_V1_AUTH_REGISTER: &str = "/api/v1/auth/register";

/// Full login path for the OpenAPI docs.
pub const PATH_API_V1_AUTH_LOGIN: &str = "/api/v1/auth/login";

/// Full current-user path for the OpenAPI docs.
pub const PATH_API_V1_AUTH_ME: &str = "/api/v1/auth/me";

/// Candidates route for a dispatch (axum capture syntax).
pub const PATH_DISPATCH_CANDIDATES: &str = "/dispatches/:id/candidates";

/// Full candidates path for the OpenAPI docs.
pub const PATH_API_V1_DISPATCH_CANDIDATES: &str = "/api/v1/dispatches/{id}/candidates";

/// Respond to an offer (axum capture syntax).
pub const PATH_OFFER_RESPOND: &str = "/offers/:id/respond";

/// Pending offers for the current operator.
pub const PATH_OFFERS_PENDING: &str = "/offers/pending";

/// Offer history for a dispatch (axum capture syntax).
pub const PATH_DISPATCH_OFFERS: &str = "/dispatches/:id/offers";

/// SSE tracking route for a dispatch (axum capture syntax).
pub const PATH_DISPATCH_TRACK: &str = "/dispatches/:id/track";

/// Operator dispatch history route (must be registered before `:id` routes).
pub const PATH_DISPATCHES_MY_HISTORY: &str = "/dispatches/my-history";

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

// End of File
