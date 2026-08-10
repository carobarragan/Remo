//! Request/response DTOs for the LLM intake endpoint.

use serde::{Deserialize, Serialize};

/// Base64-encoded image with MIME type for Gemini inline_data.
#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct ImageInput {
    /// MIME type of the image (e.g. "image/jpeg").
    pub mime_type: String,
    /// Base64-encoded image data.
    pub data: String,
}

/// Incoming request from the frontend chat/voice input.
#[derive(Debug, Deserialize)]
pub struct IntakeRequest {
    /// User's natural-language message (voice transcription or typed text).
    pub message: String,
    /// GPS coordinates from the browser, if available.
    pub location: Option<LocationInput>,
    /// Conversation ID for follow-up messages. `None` on first message.
    pub conversation_id: Option<String>,
    /// Optional photo of the vehicle or incident scene.
    pub image: Option<ImageInput>,
}

/// GPS coordinates from the browser.
#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct LocationInput {
    /// Latitude.
    pub lat: f64,
    /// Longitude.
    pub lon: f64,
}

/// A fully extracted service request, ready for dispatch confirmation.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ServiceRequest {
    /// Vehicle plate.
    pub plate: String,
    /// Vehicle class (car, motorcycle, heavy_vehicle).
    pub class: String,
    /// Fuel type.
    pub fuel: String,
    /// Drivetrain type.
    pub drivetrain: String,
    /// Transmission type.
    pub transmission: String,
    /// Low/sport clearance flag.
    pub low_clearance: bool,
    /// Incident latitude.
    pub incident_lat: f64,
    /// Incident longitude.
    pub incident_lon: f64,
    /// Brief summary for the dispatcher.
    pub summary: Option<String>,
    /// Urgency level: "normal" or "urgent".
    pub priority: String,
    /// Photos collected during intake.
    #[serde(default)]
    pub photos: Option<serde_json::Value>,
}

/// SSE events emitted by the intake endpoint.
#[derive(Debug, Clone, Serialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum IntakeEvent {
    /// Processing has started.
    Thinking {
        /// Status text.
        text: String,
    },
    /// A single field was extracted.
    Field {
        /// Field name.
        key: String,
        /// Field value.
        value: String,
    },
    /// The LLM needs more information from the user.
    Question {
        /// Question text.
        text: String,
        /// Conversation ID for follow-up.
        conversation_id: String,
    },
    /// All fields extracted — ready for user confirmation.
    Complete {
        /// The complete service request.
        request: ServiceRequest,
    },
    /// Something went wrong — frontend should fall back to manual form.
    Error {
        /// Whether to fall back to the form.
        fallback: bool,
        /// Partially extracted fields.
        partial: Option<serde_json::Value>,
    },
}

/// SSE events emitted by the feedback chat endpoint.
#[derive(Debug, Clone, Serialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum FeedbackEvent {
    /// The LLM asks a follow-up question about the service experience.
    Question {
        /// Question text.
        text: String,
        /// Conversation ID for follow-up.
        conversation_id: String,
    },
    /// Review data extracted — conversation complete.
    ReviewComplete {
        /// Sentiment: positive, neutral, negative.
        sentiment: String,
        /// Score 1-10 derived from conversation tone.
        score: i32,
        /// Tags like puntual, amable, tardo, caro, profesional.
        tags: Vec<String>,
        /// One-line summary of the feedback.
        summary: String,
    },
    /// Something went wrong.
    Error {
        /// Error message.
        message: String,
    },
}

// End of File
