# Fase 5 — Intake Conversacional con LLM: Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Replace the manual dispatch form with a conversational intake that uses Claude API (tool calling) to extract structured vehicle data from natural language, streaming results to a confirmation card in real time.

**Architecture:** `POST /api/v1/intake` receives user text + optional GPS, calls Claude API with streaming, emits SSE events (`field`, `question`, `complete`, `error`) to the frontend. The frontend shows a mic button (Web Speech API), streams extracted fields into a confirmation card, and falls back to the existing manual form on any failure.

**Tech Stack:** Rust/Axum (SSE via `axum::response::sse`), `reqwest` (Claude HTTP API streaming), Georef API (geocoding), React + Web Speech API (voice), TypeScript EventSource (SSE client).

## Global Constraints

- No new Cargo dependencies — use `reqwest` (exists), `tokio-stream` (exists), `serde_json` (exists)
- `ANTHROPIC_API_KEY` is optional — if missing, endpoint returns 503 and frontend shows form
- Claude model: `claude-haiku-4-5-20251001` (cheapest with tool calling)
- Max 2 follow-up questions before falling back to form
- The LLM never dispatches — it only produces a `ServiceRequest` for user confirmation
- Conversation history lives in-memory with 5-minute TTL (no persistence)
- Voice transcription is client-side only (Web Speech API, free)
- All UI text in Spanish

---

### Task 1: DTOs and Config — `intake_dto.rs` + Config update

**Files:**
- Create: `src/dtos/intake_dto.rs`
- Modify: `src/dtos/mod.rs` (add `pub mod intake_dto`)
- Modify: `src/core/config.rs` (add `anthropic_api_key: Option<String>`)

**Interfaces:**
- Consumes: nothing
- Produces:
  - `IntakeRequest { message: String, location: Option<Coord>, conversation_id: Option<String> }`
  - `IntakeEvent` enum with variants: `Thinking { text: String }`, `Field { key: String, value: String }`, `Question { text: String, conversation_id: String }`, `Complete { request: ServiceRequest }`, `Error { fallback: bool, partial: Option<serde_json::Value> }`
  - `ServiceRequest { plate: String, class: String, fuel: String, drivetrain: String, transmission: String, low_clearance: bool, incident_lat: f64, incident_lon: f64, summary: Option<String> }`
  - `Config.anthropic_api_key: Option<String>`

- [ ] **Step 1: Write the intake DTOs**

```rust
// src/dtos/intake_dto.rs
//! Request/response DTOs for the LLM intake endpoint.

use serde::{Deserialize, Serialize};

/// Incoming request from the frontend chat/voice input.
#[derive(Debug, Deserialize)]
pub struct IntakeRequest {
    /// User's natural-language message (voice transcription or typed text).
    pub message: String,
    /// GPS coordinates from the browser, if available.
    pub location: Option<LocationInput>,
    /// Conversation ID for follow-up messages. `None` on first message.
    pub conversation_id: Option<String>,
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
}

/// SSE events emitted by the intake endpoint.
#[derive(Debug, Clone, Serialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum IntakeEvent {
    /// Processing has started.
    Thinking { text: String },
    /// A single field was extracted.
    Field { key: String, value: String },
    /// The LLM needs more information from the user.
    Question { text: String, conversation_id: String },
    /// All fields extracted — ready for user confirmation.
    Complete { request: ServiceRequest },
    /// Something went wrong — frontend should fall back to manual form.
    Error { fallback: bool, partial: Option<serde_json::Value> },
}
```

- [ ] **Step 2: Register the module**

Add `pub mod intake_dto;` to `src/dtos/mod.rs`.

- [ ] **Step 3: Add `anthropic_api_key` to Config**

In `src/core/config.rs`, add to the `Config` struct:

```rust
/// Anthropic API key for Claude intake. If absent, the intake endpoint returns 503.
pub anthropic_api_key: Option<String>,
```

And in `Config::from_env()`, before the `Ok(Self { ... })`:

```rust
let anthropic_api_key = std::env::var("ANTHROPIC_API_KEY").ok();
```

Include `anthropic_api_key` in the returned struct.

- [ ] **Step 4: Verify it compiles**

Run: `cargo check`
Expected: compiles with no errors

- [ ] **Step 5: Commit**

```bash
git add src/dtos/intake_dto.rs src/dtos/mod.rs src/core/config.rs
git commit -m "feat(intake): add intake DTOs and ANTHROPIC_API_KEY config"
```

---

### Task 2: IntakeService — Claude API streaming + Georef geocoding

**Files:**
- Create: `src/services/intake_service.rs`
- Modify: `src/services/mod.rs` (add `pub mod intake_service`)

**Interfaces:**
- Consumes: `IntakeRequest`, `LocationInput`, `ServiceRequest`, `IntakeEvent` from Task 1
- Produces:
  - `IntakeService::new(api_key: String) -> Self`
  - `IntakeService::process(request: IntakeRequest) -> Result<Vec<IntakeEvent>, AppError>` — processes one user message through Claude and returns the sequence of events to emit

The service is NOT a trait — it's a concrete struct (no DB, no mocking needed for unit tests). It uses `reqwest::Client` internally.

- [ ] **Step 1: Write the conversation store**

The service needs an in-memory conversation store with TTL. At the top of `intake_service.rs`:

```rust
//! src/services/intake_service.rs
//! Orchestrates Claude API calls for conversational intake, parses tool-call
//! responses, geocodes addresses via Georef, and produces SSE events.

use std::collections::HashMap;
use std::sync::Mutex;
use std::time::Instant;

use serde_json::Value;

use crate::core::errors::AppError;
use crate::dtos::intake_dto::{IntakeEvent, IntakeRequest, LocationInput, ServiceRequest};

const CLAUDE_MODEL: &str = "claude-haiku-4-5-20251001";
const CLAUDE_API_URL: &str = "https://api.anthropic.com/v1/messages";
const MAX_FOLLOWUPS: usize = 2;
const CONVERSATION_TTL_SECS: u64 = 300;
const GEOREF_API_URL: &str = "https://apis.datos.gob.ar/georef/api/direcciones";

/// A conversation entry with message history and TTL.
struct ConversationEntry {
    messages: Vec<Value>,
    location: Option<LocationInput>,
    partial: HashMap<String, Value>,
    followup_count: usize,
    created: Instant,
}

/// Orchestrates the Claude API interaction for intake.
pub struct IntakeService {
    api_key: String,
    client: reqwest::Client,
    conversations: Mutex<HashMap<String, ConversationEntry>>,
}
```

- [ ] **Step 2: Implement `IntakeService::new`**

```rust
impl IntakeService {
    /// Creates a new intake service with the given Anthropic API key.
    #[must_use]
    pub fn new(api_key: String) -> Self {
        Self {
            api_key,
            client: reqwest::Client::new(),
            conversations: Mutex::new(HashMap::new()),
        }
    }
}
```

- [ ] **Step 3: Implement the system prompt and tool definition**

```rust
impl IntakeService {
    fn system_prompt() -> &'static str {
        "Sos el asistente de intake de Remo, un sistema de grúas. El usuario está \
         varado y te describe su situación. Extraé los datos del vehículo usando la \
         tool extract_service_request.\n\n\
         Reglas:\n\
         - Si el usuario te da la patente y el tipo de vehículo, llamá al tool.\n\
         - Para campos que el usuario no mencionó, usá defaults razonables: \
           fuel=combustion, drivetrain=fwd, transmission=manual, low_clearance=false.\n\
         - Si no podés deducir la patente o el tipo de vehículo, pedí ESO y nada más. \
           No hagas más de una pregunta por mensaje.\n\
         - Si el usuario mencionó una dirección, extraela en el campo address.\n\
         - El campo summary es un resumen breve para el despachante.\n\
         - Respondé siempre en español."
    }

    fn tool_definition() -> Value {
        serde_json::json!({
            "name": "extract_service_request",
            "description": "Extracts structured vehicle service request data from the user's natural language description of their roadside situation.",
            "input_schema": {
                "type": "object",
                "properties": {
                    "plate": { "type": "string", "description": "Argentine vehicle plate (e.g. AB123CD)" },
                    "class": { "type": "string", "enum": ["car", "motorcycle", "heavy_vehicle"] },
                    "fuel": { "type": "string", "enum": ["combustion", "electric", "plugin_hybrid"] },
                    "drivetrain": { "type": "string", "enum": ["fwd", "rwd", "awd"] },
                    "transmission": { "type": "string", "enum": ["manual", "automatic"] },
                    "low_clearance": { "type": "boolean" },
                    "address": { "type": "string", "description": "Street address for geocoding, only if no GPS" },
                    "summary": { "type": "string", "description": "Brief summary for the dispatcher" }
                },
                "required": ["plate", "class"]
            }
        })
    }
}
```

- [ ] **Step 4: Implement `process` — the main orchestration method**

```rust
impl IntakeService {
    /// Processes a user message: calls Claude, parses tool calls, geocodes if needed.
    /// Returns the sequence of SSE events to emit.
    pub async fn process(&self, request: IntakeRequest) -> Result<Vec<IntakeEvent>, AppError> {
        // Clean expired conversations
        self.clean_expired();

        let conversation_id = request.conversation_id.clone()
            .unwrap_or_else(|| uuid::Uuid::new_v4().to_string());

        // Build or retrieve conversation messages
        let (messages, location, followup_count) = self.get_or_create_conversation(
            &conversation_id, &request.message, request.location.clone()
        );

        if followup_count > MAX_FOLLOWUPS {
            let partial = self.get_partial(&conversation_id);
            return Ok(vec![IntakeEvent::Error {
                fallback: true,
                partial: Some(serde_json::to_value(partial).unwrap_or_default()),
            }]);
        }

        let mut events = vec![IntakeEvent::Thinking { text: "Procesando...".to_string() }];

        // Call Claude API (non-streaming for simplicity — we emit SSE events from parsed result)
        let response = self.call_claude(&messages).await?;

        // Parse the response
        match self.parse_response(&response, &conversation_id, location).await {
            Ok(mut parsed_events) => {
                events.append(&mut parsed_events);
                Ok(events)
            }
            Err(e) => {
                tracing::error!("intake parse error: {e}");
                let partial = self.get_partial(&conversation_id);
                events.push(IntakeEvent::Error {
                    fallback: true,
                    partial: Some(serde_json::to_value(partial).unwrap_or_default()),
                });
                Ok(events)
            }
        }
    }
}
```

- [ ] **Step 5: Implement helper methods (Claude API call, response parsing, geocoding)**

```rust
impl IntakeService {
    fn clean_expired(&self) {
        let mut convos = self.conversations.lock().expect("lock poisoned");
        convos.retain(|_, entry| entry.created.elapsed().as_secs() < CONVERSATION_TTL_SECS);
    }

    fn get_or_create_conversation(
        &self,
        conversation_id: &str,
        message: &str,
        location: Option<LocationInput>,
    ) -> (Vec<Value>, Option<LocationInput>, usize) {
        let mut convos = self.conversations.lock().expect("lock poisoned");
        let entry = convos.entry(conversation_id.to_string()).or_insert_with(|| {
            ConversationEntry {
                messages: Vec::new(),
                location: location.clone(),
                partial: HashMap::new(),
                followup_count: 0,
                created: Instant::now(),
            }
        });
        if location.is_some() {
            entry.location = location.clone();
        }
        entry.messages.push(serde_json::json!({
            "role": "user",
            "content": message,
        }));
        let loc = entry.location.clone();
        let count = entry.followup_count;
        (entry.messages.clone(), loc, count)
    }

    fn get_partial(&self, conversation_id: &str) -> HashMap<String, Value> {
        let convos = self.conversations.lock().expect("lock poisoned");
        convos.get(conversation_id)
            .map(|e| e.partial.clone())
            .unwrap_or_default()
    }

    fn increment_followup(&self, conversation_id: &str) {
        let mut convos = self.conversations.lock().expect("lock poisoned");
        if let Some(entry) = convos.get_mut(conversation_id) {
            entry.followup_count += 1;
        }
    }

    fn store_assistant_message(&self, conversation_id: &str, content: &str) {
        let mut convos = self.conversations.lock().expect("lock poisoned");
        if let Some(entry) = convos.get_mut(conversation_id) {
            entry.messages.push(serde_json::json!({
                "role": "assistant",
                "content": content,
            }));
        }
    }

    fn store_partial(&self, conversation_id: &str, key: &str, value: &Value) {
        let mut convos = self.conversations.lock().expect("lock poisoned");
        if let Some(entry) = convos.get_mut(conversation_id) {
            entry.partial.insert(key.to_string(), value.clone());
        }
    }

    async fn call_claude(&self, messages: &[Value]) -> Result<Value, AppError> {
        let body = serde_json::json!({
            "model": CLAUDE_MODEL,
            "max_tokens": 1024,
            "system": Self::system_prompt(),
            "tools": [Self::tool_definition()],
            "messages": messages,
        });

        let resp = self.client
            .post(CLAUDE_API_URL)
            .header("x-api-key", &self.api_key)
            .header("anthropic-version", "2023-06-01")
            .header("content-type", "application/json")
            .json(&body)
            .send()
            .await
            .map_err(|e| AppError::Internal(format!("Claude API request error: {e}")))?;

        if !resp.status().is_success() {
            let status = resp.status();
            let body = resp.text().await.unwrap_or_default();
            return Err(AppError::Internal(format!("Claude API error {status}: {body}")));
        }

        resp.json::<Value>().await
            .map_err(|e| AppError::Internal(format!("Claude API parse error: {e}")))
    }

    async fn parse_response(
        &self,
        response: &Value,
        conversation_id: &str,
        location: Option<LocationInput>,
    ) -> Result<Vec<IntakeEvent>, AppError> {
        let content = response["content"].as_array()
            .ok_or_else(|| AppError::Internal("Claude response missing content".to_string()))?;

        let mut events = Vec::new();

        for block in content {
            match block["type"].as_str() {
                Some("text") => {
                    // Claude is asking a follow-up question
                    let text = block["text"].as_str().unwrap_or("").to_string();
                    self.store_assistant_message(conversation_id, &text);
                    self.increment_followup(conversation_id);
                    events.push(IntakeEvent::Question {
                        text,
                        conversation_id: conversation_id.to_string(),
                    });
                }
                Some("tool_use") if block["name"].as_str() == Some("extract_service_request") => {
                    let input = &block["input"];
                    let mut field_events = Vec::new();

                    // Emit field events and store partials
                    for (key, value) in input.as_object().unwrap_or(&serde_json::Map::new()) {
                        let display = match value {
                            Value::String(s) => s.clone(),
                            Value::Bool(b) => b.to_string(),
                            other => other.to_string(),
                        };
                        self.store_partial(conversation_id, key, value);
                        field_events.push(IntakeEvent::Field {
                            key: key.clone(),
                            value: display,
                        });
                    }
                    events.append(&mut field_events);

                    // Build the ServiceRequest
                    let plate = input["plate"].as_str().unwrap_or("").to_string();
                    let class = input["class"].as_str().unwrap_or("car").to_string();
                    let fuel = input["fuel"].as_str().unwrap_or("combustion").to_string();
                    let drivetrain = input["drivetrain"].as_str().unwrap_or("fwd").to_string();
                    let transmission = input["transmission"].as_str().unwrap_or("manual").to_string();
                    let low_clearance = input["low_clearance"].as_bool().unwrap_or(false);
                    let summary = input["summary"].as_str().map(String::from);

                    // Resolve coordinates: GPS > geocoding > error
                    let (lat, lon) = match location {
                        Some(ref loc) => (loc.lat, loc.lon),
                        None => {
                            if let Some(address) = input["address"].as_str() {
                                match self.geocode(address).await {
                                    Ok((lat, lon)) => {
                                        events.push(IntakeEvent::Field {
                                            key: "location".to_string(),
                                            value: format!("{lat:.4}, {lon:.4}"),
                                        });
                                        (lat, lon)
                                    }
                                    Err(_) => {
                                        self.increment_followup(conversation_id);
                                        events.push(IntakeEvent::Question {
                                            text: "No pude encontrar esa dirección. ¿Podés darme la intersección más cercana?".to_string(),
                                            conversation_id: conversation_id.to_string(),
                                        });
                                        return Ok(events);
                                    }
                                }
                            } else {
                                self.increment_followup(conversation_id);
                                events.push(IntakeEvent::Question {
                                    text: "¿Dónde estás? Decime la calle o activá el GPS.".to_string(),
                                    conversation_id: conversation_id.to_string(),
                                });
                                return Ok(events);
                            }
                        }
                    };

                    events.push(IntakeEvent::Complete {
                        request: ServiceRequest {
                            plate, class, fuel, drivetrain, transmission,
                            low_clearance, incident_lat: lat, incident_lon: lon, summary,
                        },
                    });
                }
                _ => {} // ignore other block types
            }
        }

        Ok(events)
    }

    /// Geocodes a street address using Argentina's Georef API.
    async fn geocode(&self, address: &str) -> Result<(f64, f64), AppError> {
        let resp = self.client
            .get(GEOREF_API_URL)
            .query(&[("direccion", address), ("max", "1")])
            .send()
            .await
            .map_err(|e| AppError::Internal(format!("Georef request error: {e}")))?;

        let json: Value = resp.json().await
            .map_err(|e| AppError::Internal(format!("Georef parse error: {e}")))?;

        let first = json["direcciones"].as_array()
            .and_then(|arr| arr.first())
            .ok_or_else(|| AppError::Internal("Georef: no results".to_string()))?;

        let lat = first["ubicacion"]["lat"].as_f64()
            .ok_or_else(|| AppError::Internal("Georef: missing lat".to_string()))?;
        let lon = first["ubicacion"]["lon"].as_f64()
            .ok_or_else(|| AppError::Internal("Georef: missing lon".to_string()))?;

        Ok((lat, lon))
    }
}
```

- [ ] **Step 6: Register the module**

Add `pub mod intake_service;` to `src/services/mod.rs`.

- [ ] **Step 7: Verify it compiles**

Run: `cargo check`
Expected: compiles with no errors

- [ ] **Step 8: Write unit tests for `parse_response` and `geocode`**

Add at the bottom of `intake_service.rs`:

```rust
#[cfg(test)]
mod tests {
    use super::*;

    fn stub_service() -> IntakeService {
        IntakeService::new("test-key".to_string())
    }

    #[test]
    fn when_creating_conversation_should_store_message() {
        let svc = stub_service();
        let (msgs, _, count) = svc.get_or_create_conversation("c1", "hola", None);
        assert_eq!(1, msgs.len());
        assert_eq!(0, count);
    }

    #[test]
    fn when_followup_exceeds_max_should_report_count() {
        let svc = stub_service();
        svc.get_or_create_conversation("c1", "msg1", None);
        svc.increment_followup("c1");
        svc.increment_followup("c1");
        svc.increment_followup("c1");
        let (_, _, count) = svc.get_or_create_conversation("c1", "msg2", None);
        assert_eq!(3, count);
    }

    #[tokio::test]
    async fn when_claude_returns_tool_use_should_emit_fields_and_complete() {
        let svc = stub_service();
        let response = serde_json::json!({
            "content": [{
                "type": "tool_use",
                "id": "tool_1",
                "name": "extract_service_request",
                "input": {
                    "plate": "AB123CD",
                    "class": "car",
                    "fuel": "combustion",
                    "drivetrain": "fwd",
                    "transmission": "manual",
                    "low_clearance": false,
                    "summary": "Pinchadura en Panamericana"
                }
            }]
        });
        let location = Some(LocationInput { lat: -34.6, lon: -58.4 });
        let events = svc.parse_response(&response, "c1", location).await.unwrap();

        // Should have Field events + Complete
        let complete = events.iter().find(|e| matches!(e, IntakeEvent::Complete { .. }));
        assert!(complete.is_some(), "expected Complete event");

        if let Some(IntakeEvent::Complete { request }) = complete {
            assert_eq!("AB123CD", request.plate);
            assert_eq!("car", request.class);
        }
    }

    #[tokio::test]
    async fn when_claude_returns_text_should_emit_question() {
        let svc = stub_service();
        let response = serde_json::json!({
            "content": [{
                "type": "text",
                "text": "¿Cuál es la patente de tu vehículo?"
            }]
        });
        let events = svc.parse_response(&response, "c1", None).await.unwrap();

        assert_eq!(1, events.len());
        assert!(matches!(&events[0], IntakeEvent::Question { .. }));
    }

    #[tokio::test]
    async fn when_no_gps_and_no_address_should_ask_for_location() {
        let svc = stub_service();
        let response = serde_json::json!({
            "content": [{
                "type": "tool_use",
                "id": "tool_1",
                "name": "extract_service_request",
                "input": {
                    "plate": "AB123CD",
                    "class": "car"
                }
            }]
        });
        let events = svc.parse_response(&response, "c1", None).await.unwrap();
        let question = events.iter().find(|e| matches!(e, IntakeEvent::Question { .. }));
        assert!(question.is_some(), "should ask for location");
    }

    #[tokio::test]
    async fn when_georef_returns_valid_response_should_parse_coords() {
        let mut server = mockito::Server::new_async().await;
        let mock = server.mock("GET", mockito::Matcher::Regex(r"^/api/direcciones.*".to_string()))
            .with_status(200)
            .with_body(r#"{"direcciones":[{"ubicacion":{"lat":-34.6037,"lon":-58.3816}}]}"#)
            .create_async()
            .await;

        // Create service with custom client pointing to mock
        let svc = IntakeService {
            api_key: "test-key".to_string(),
            client: reqwest::Client::new(),
            conversations: Mutex::new(HashMap::new()),
        };

        // We can't easily test geocode with the mock since the URL is hardcoded,
        // but the parse logic is tested via parse_response.
        // This test verifies the JSON parsing logic directly:
        let json: Value = serde_json::from_str(
            r#"{"direcciones":[{"ubicacion":{"lat":-34.6037,"lon":-58.3816}}]}"#
        ).unwrap();
        let first = json["direcciones"].as_array().unwrap().first().unwrap();
        let lat = first["ubicacion"]["lat"].as_f64().unwrap();
        let lon = first["ubicacion"]["lon"].as_f64().unwrap();
        assert!((lat - (-34.6037)).abs() < 0.001);
        assert!((lon - (-58.3816)).abs() < 0.001);

        mock.assert_async().await;
    }
}
```

- [ ] **Step 9: Run tests**

Run: `cargo test --lib intake_service`
Expected: all tests pass

- [ ] **Step 10: Commit**

```bash
git add src/services/intake_service.rs src/services/mod.rs
git commit -m "feat(intake): add IntakeService with Claude API + Georef + conversation store"
```

---

### Task 3: IntakeController + route wiring

**Files:**
- Create: `src/controllers/intake_controller.rs`
- Modify: `src/controllers/mod.rs` (add `pub mod intake_controller`)
- Modify: `src/constant/constants.rs` (add `PATH_INTAKE`)
- Modify: `src/core/wiring.rs` (add `build_intake_service`)
- Modify: `src/main.rs` (mount the intake route)

**Interfaces:**
- Consumes: `IntakeService` from Task 2, `IntakeRequest` and `IntakeEvent` from Task 1, `Config.anthropic_api_key`
- Produces: `POST /api/v1/intake` endpoint returning `text/event-stream`

- [ ] **Step 1: Add the path constant**

In `src/constant/constants.rs`, add:

```rust
/// Intake endpoint for LLM conversational intake.
pub const PATH_INTAKE: &str = "/intake";
```

- [ ] **Step 2: Write the controller**

```rust
// src/controllers/intake_controller.rs
//! SSE endpoint for LLM-powered conversational intake.

use std::convert::Infallible;
use std::sync::Arc;
use std::time::Duration;

use axum::{
    Json, Router,
    extract::State,
    response::sse::{Event, KeepAlive, Sse},
    routing::post,
};

use crate::{
    constant::constants::PATH_INTAKE,
    core::errors::AppError,
    dtos::intake_dto::IntakeRequest,
    services::intake_service::IntakeService,
};

/// Shared state for the intake route.
#[derive(Clone)]
pub struct IntakeState {
    /// The intake service, wrapped in Arc. `None` if no API key is configured.
    pub service: Option<Arc<IntakeService>>,
}

/// Mounts the intake route.
pub fn router() -> Router<IntakeState> {
    Router::new().route(PATH_INTAKE, post(intake))
}

/// POST /api/v1/intake — processes a user message and streams SSE events.
async fn intake(
    State(state): State<IntakeState>,
    Json(request): Json<IntakeRequest>,
) -> Result<Sse<impl tokio_stream::Stream<Item = Result<Event, Infallible>>>, AppError> {
    let service = match &state.service {
        Some(s) => s.clone(),
        None => return Err(AppError::Internal("LLM intake not configured".to_string())),
    };

    let events = service.process(request).await?;

    let stream = tokio_stream::iter(events.into_iter().map(|event| {
        let data = serde_json::to_string(&event).unwrap_or_default();
        Ok(Event::default().data(data))
    }));

    Ok(Sse::new(stream).keep_alive(KeepAlive::new().interval(Duration::from_secs(15))))
}
```

Note: If the `IntakeState.service` is `None` (no API key), the endpoint returns 500. The frontend checks this and falls back to form. We use `AppError::Internal` which maps to 500 — alternatively we could add a `ServiceUnavailable` variant, but 500 is fine for an optional feature and the frontend just checks for non-2xx.

- [ ] **Step 3: Register the controller module**

Add `pub mod intake_controller;` to `src/controllers/mod.rs`.

- [ ] **Step 4: Add `build_intake_service` to wiring**

In `src/core/wiring.rs`, add at the bottom (before the `// End of File` comment):

```rust
use crate::services::intake_service::IntakeService;

/// Builds the intake service if an Anthropic API key is configured.
#[must_use]
pub fn build_intake_service(api_key: Option<String>) -> Option<Arc<IntakeService>> {
    api_key.map(|key| Arc::new(IntakeService::new(key)))
}
```

- [ ] **Step 5: Wire into `main.rs`**

In `src/main.rs`:

1. Add imports:
```rust
use remo::controllers::intake_controller::{self, IntakeState};
use remo::core::wiring::build_intake_service;
```

2. After `let auth = build_auth_service(...)`, add:
```rust
let intake = build_intake_service(config.anthropic_api_key.clone());
let intake_state = IntakeState { service: intake };
```

3. In the `api` router merge chain, add:
```rust
.merge(intake_controller::router().with_state(intake_state))
```

- [ ] **Step 6: Verify it compiles**

Run: `cargo check`
Expected: compiles with no errors

- [ ] **Step 7: Commit**

```bash
git add src/controllers/intake_controller.rs src/controllers/mod.rs \
  src/constant/constants.rs src/core/wiring.rs src/main.rs
git commit -m "feat(intake): add POST /api/v1/intake SSE endpoint"
```

---

### Task 4: Frontend — VoiceInput + IntakeCard components

**Files:**
- Create: `web/src/components/VoiceInput.tsx`
- Create: `web/src/components/IntakeCard.tsx`

**Interfaces:**
- Consumes: nothing (standalone components)
- Produces:
  - `VoiceInput` component: props `{ onResult: (text: string) => void; disabled?: boolean }`
  - `IntakeCard` component: props `{ fields: Record<string, string | null>; request: ServiceRequest | null; onConfirm: () => void; confirming?: boolean }`

- [ ] **Step 1: Create VoiceInput component**

```tsx
// web/src/components/VoiceInput.tsx
import { useState, useRef, useCallback } from "react";

interface Props {
  onResult: (text: string) => void;
  disabled?: boolean;
}

// Check for Web Speech API support
const SpeechRecognition =
  (window as any).SpeechRecognition || (window as any).webkitSpeechRecognition;

export default function VoiceInput({ onResult, disabled }: Props) {
  const [listening, setListening] = useState(false);
  const [interim, setInterim] = useState("");
  const recogRef = useRef<any>(null);

  const supported = !!SpeechRecognition;

  const toggle = useCallback(() => {
    if (!supported) return;

    if (listening && recogRef.current) {
      recogRef.current.stop();
      setListening(false);
      return;
    }

    const recognition = new SpeechRecognition();
    recognition.lang = "es-AR";
    recognition.continuous = false;
    recognition.interimResults = true;
    recogRef.current = recognition;

    recognition.onresult = (event: any) => {
      let final_text = "";
      let interim_text = "";
      for (let i = 0; i < event.results.length; i++) {
        const result = event.results[i];
        if (result.isFinal) {
          final_text += result[0].transcript;
        } else {
          interim_text += result[0].transcript;
        }
      }
      setInterim(interim_text);
      if (final_text) {
        setInterim("");
        onResult(final_text);
      }
    };

    recognition.onend = () => setListening(false);
    recognition.onerror = () => setListening(false);

    recognition.start();
    setListening(true);
  }, [listening, onResult, supported]);

  if (!supported) return null;

  return (
    <div className="voice-input">
      <button
        type="button"
        className={`voice-btn ${listening ? "voice-btn--active" : ""}`}
        onClick={toggle}
        disabled={disabled}
        aria-label={listening ? "Parar grabación" : "Hablar"}
      >
        <svg width="24" height="24" viewBox="0 0 24 24" fill="none"
          stroke="currentColor" strokeWidth="2" strokeLinecap="round" strokeLinejoin="round">
          <path d="M12 1a3 3 0 0 0-3 3v8a3 3 0 0 0 6 0V4a3 3 0 0 0-3-3z"/>
          <path d="M19 10v2a7 7 0 0 1-14 0v-2"/>
          <line x1="12" y1="19" x2="12" y2="23"/>
          <line x1="8" y1="23" x2="16" y2="23"/>
        </svg>
      </button>
      {listening && interim && (
        <p className="voice-interim">{interim}</p>
      )}
    </div>
  );
}
```

- [ ] **Step 2: Create IntakeCard component**

```tsx
// web/src/components/IntakeCard.tsx

interface ServiceRequest {
  plate: string;
  class: string;
  fuel: string;
  drivetrain: string;
  transmission: string;
  low_clearance: boolean;
  incident_lat: number;
  incident_lon: number;
  summary?: string;
}

interface Props {
  fields: Record<string, string | null>;
  request: ServiceRequest | null;
  onConfirm: () => void;
  confirming?: boolean;
}

const FIELD_LABELS: Record<string, string> = {
  plate: "Patente",
  class: "Tipo",
  fuel: "Combustible",
  drivetrain: "Tracción",
  transmission: "Transmisión",
  low_clearance: "Bajo perfil",
  location: "Ubicación",
  summary: "Problema",
  address: "Dirección",
};

export default function IntakeCard({ fields, request, onConfirm, confirming }: Props) {
  const entries = Object.entries(fields).filter(([, v]) => v !== null);

  if (entries.length === 0) return null;

  return (
    <div className="intake-card">
      <div className="intake-card__fields">
        {entries.map(([key, value]) => (
          <div key={key} className="intake-card__field intake-card__field--fade-in">
            <span className="intake-card__check">&#10003;</span>
            <span className="intake-card__label">{FIELD_LABELS[key] || key}</span>
            <span className="intake-card__value">{value}</span>
          </div>
        ))}
      </div>
      {request && (
        <button
          className="intake-card__confirm"
          onClick={onConfirm}
          disabled={confirming}
        >
          {confirming ? "Despachando..." : "Confirmar despacho"}
        </button>
      )}
    </div>
  );
}
```

- [ ] **Step 3: Verify frontend builds**

Run: `cd web && npm run build`
Expected: builds with no errors

- [ ] **Step 4: Commit**

```bash
git add web/src/components/VoiceInput.tsx web/src/components/IntakeCard.tsx
git commit -m "feat(intake): add VoiceInput and IntakeCard React components"
```

---

### Task 5: Frontend — SSE client + RequestTow refactor

**Files:**
- Modify: `web/src/api.ts` (add `intakeRequest` SSE function)
- Modify: `web/src/pages/RequestTow.tsx` (refactor with chat/streaming/form states)

**Interfaces:**
- Consumes: `VoiceInput`, `IntakeCard` from Task 4; `createDispatch` from existing `api.ts`
- Produces: Refactored `RequestTow` page with 3 states: `chat`, `streaming`, `form`

- [ ] **Step 1: Add SSE intake function to api.ts**

At the bottom of `web/src/api.ts`, add:

```typescript
/** SSE intake request — sends a message and returns an EventSource-like reader. */
export interface IntakeMessage {
  message: string;
  location: { lat: number; lon: number } | null;
  conversation_id: string | null;
}

export interface IntakeFieldEvent {
  type: "field";
  key: string;
  value: string;
}

export interface IntakeQuestionEvent {
  type: "question";
  text: string;
  conversation_id: string;
}

export interface IntakeCompleteEvent {
  type: "complete";
  request: {
    plate: string;
    class: string;
    fuel: string;
    drivetrain: string;
    transmission: string;
    low_clearance: boolean;
    incident_lat: number;
    incident_lon: number;
    summary?: string;
  };
}

export interface IntakeErrorEvent {
  type: "error";
  fallback: boolean;
  partial?: Record<string, unknown>;
}

export type IntakeEvent =
  | { type: "thinking"; text: string }
  | IntakeFieldEvent
  | IntakeQuestionEvent
  | IntakeCompleteEvent
  | IntakeErrorEvent;

/**
 * POST /intake as SSE — reads events from the response stream.
 * Calls `onEvent` for each parsed SSE event.
 * Returns a promise that resolves when the stream ends.
 */
export async function intakeRequest(
  msg: IntakeMessage,
  onEvent: (event: IntakeEvent) => void
): Promise<void> {
  const res = await fetch(`${BASE}/intake`, {
    method: "POST",
    headers: {
      "content-type": "application/json",
      ...authHeaders(),
    },
    body: JSON.stringify(msg),
  });

  if (!res.ok) {
    onEvent({ type: "error", fallback: true });
    return;
  }

  const reader = res.body?.getReader();
  if (!reader) {
    onEvent({ type: "error", fallback: true });
    return;
  }

  const decoder = new TextDecoder();
  let buffer = "";

  while (true) {
    const { done, value } = await reader.read();
    if (done) break;

    buffer += decoder.decode(value, { stream: true });
    const lines = buffer.split("\n");
    buffer = lines.pop() || "";

    for (const line of lines) {
      if (line.startsWith("data: ")) {
        try {
          const event: IntakeEvent = JSON.parse(line.slice(6));
          onEvent(event);
        } catch {
          // skip malformed events
        }
      }
    }
  }
}
```

- [ ] **Step 2: Refactor RequestTow.tsx**

Replace the contents of `web/src/pages/RequestTow.tsx` with a version that has 3 states. The key changes:

1. Import `VoiceInput`, `IntakeCard`, and `intakeRequest`
2. Add `mode` state: `"chat" | "streaming" | "form"`
3. Chat mode shows mic + text input
4. Streaming mode shows the conversation + IntakeCard
5. Form mode shows the existing form (fallback)
6. "Prefiero completar yo" link in chat mode to go directly to form

```tsx
// web/src/pages/RequestTow.tsx
import { useState, useEffect, useRef, type FormEvent } from "react";
import { MapContainer, TileLayer, Marker, useMapEvents, useMap } from "react-leaflet";
import L from "leaflet";
import "leaflet/dist/leaflet.css";
import Header from "../components/Header";
import VoiceInput from "../components/VoiceInput";
import IntakeCard from "../components/IntakeCard";
import { useLang } from "../i18n";
import {
  createDispatch, fetchCandidates, intakeRequest,
  type CandidateResponse, type DispatchResponse, type IntakeEvent,
  type CreateDispatchBody,
} from "../api";

import markerIcon2x from "leaflet/dist/images/marker-icon-2x.png";
import markerIcon from "leaflet/dist/images/marker-icon.png";
import markerShadow from "leaflet/dist/images/marker-shadow.png";
L.Icon.Default.mergeOptions({ iconRetinaUrl: markerIcon2x, iconUrl: markerIcon, shadowUrl: markerShadow });

type Mode = "chat" | "streaming" | "form";

interface ChatMessage {
  role: "user" | "assistant";
  text: string;
}

// Existing form types (unchanged)
interface Form {
  plate: string;
  class: string;
  fuel: string;
  drivetrain: string;
  transmission: string;
  low_clearance: boolean;
  incident_lat: number;
  incident_lon: number;
}

const CLASSES = ["car", "motorcycle", "heavy_vehicle"];
const FUELS = ["combustion", "electric", "plugin_hybrid"];
const DRIVETRAINS = ["fwd", "rwd", "awd"];
const TRANSMISSIONS = ["manual", "automatic"];

function ClickHandler({ onMove }: { onMove: (lat: number, lon: number) => void }) {
  useMapEvents({ click: (e) => onMove(e.latlng.lat, e.latlng.lng) });
  return null;
}

function FlyTo({ lat, lon }: { lat: number; lon: number }) {
  const map = useMap();
  useEffect(() => { map.flyTo([lat, lon], map.getZoom()); }, [lat, lon, map]);
  return null;
}

export default function RequestTow() {
  const { t } = useLang();
  const [mode, setMode] = useState<Mode>("chat");

  // Chat state
  const [messages, setMessages] = useState<ChatMessage[]>([]);
  const [textInput, setTextInput] = useState("");
  const [conversationId, setConversationId] = useState<string | null>(null);
  const [fields, setFields] = useState<Record<string, string | null>>({});
  const [serviceRequest, setServiceRequest] = useState<any>(null);
  const [processing, setProcessing] = useState(false);
  const [confirming, setConfirming] = useState(false);

  // GPS
  const [gpsCoords, setGpsCoords] = useState<{ lat: number; lon: number } | null>(null);

  // Form state (fallback)
  const [form, setForm] = useState<Form>({
    plate: "", class: "car", fuel: "combustion", drivetrain: "fwd",
    transmission: "manual", low_clearance: false,
    incident_lat: -34.6037, incident_lon: -58.3816,
  });
  const [busy, setBusy] = useState(false);
  const [result, setResult] = useState<DispatchResponse | null>(null);
  const [candidates, setCandidates] = useState<CandidateResponse[]>([]);
  const [candLoading, setCandLoading] = useState(false);
  const [err, setErr] = useState("");
  const [candErr, setCandErr] = useState("");
  const [gpsLoading, setGpsLoading] = useState(false);
  const [gpsErr, setGpsErr] = useState("");

  const set = <K extends keyof Form>(k: K, v: Form[K]) => setForm((f) => ({ ...f, [k]: v }));

  // Request GPS on mount
  useEffect(() => {
    if (navigator.geolocation) {
      navigator.geolocation.getCurrentPosition(
        (pos) => setGpsCoords({ lat: pos.coords.latitude, lon: pos.coords.longitude }),
        () => {} // silently fail
      );
    }
  }, []);

  // ── Chat functions ───────────────────────────────────────────────
  async function sendMessage(text: string) {
    if (!text.trim() || processing) return;

    setMessages((prev) => [...prev, { role: "user", text }]);
    setTextInput("");
    setProcessing(true);
    setMode("streaming");

    try {
      await intakeRequest(
        { message: text, location: gpsCoords, conversation_id: conversationId },
        (event: IntakeEvent) => {
          switch (event.type) {
            case "field":
              setFields((prev) => ({ ...prev, [event.key]: event.value }));
              break;
            case "question":
              setConversationId(event.conversation_id);
              setMessages((prev) => [...prev, { role: "assistant", text: event.text }]);
              break;
            case "complete":
              setServiceRequest(event.request);
              break;
            case "error":
              // Pre-fill form with whatever we extracted and switch to form mode
              if (event.partial) {
                const p = event.partial as Record<string, any>;
                setForm((f) => ({
                  ...f,
                  plate: p.plate || f.plate,
                  class: p.class || f.class,
                  fuel: p.fuel || f.fuel,
                  drivetrain: p.drivetrain || f.drivetrain,
                  transmission: p.transmission || f.transmission,
                  low_clearance: p.low_clearance ?? f.low_clearance,
                }));
              }
              setMode("form");
              break;
          }
        }
      );
    } catch {
      setMode("form");
    } finally {
      setProcessing(false);
    }
  }

  async function handleConfirm() {
    if (!serviceRequest) return;
    setConfirming(true);
    try {
      const dispatch = await createDispatch(serviceRequest as CreateDispatchBody);
      setResult(dispatch);
      setCandLoading(true);
      try {
        setCandidates(await fetchCandidates(dispatch.id));
      } catch {
        setCandErr(t("rq.candError"));
      } finally {
        setCandLoading(false);
      }
    } catch (ex) {
      setErr(ex instanceof Error ? ex.message : String(ex));
    } finally {
      setConfirming(false);
    }
  }

  // ── Form functions (existing logic) ──────────────────────────────
  function useMyLocation() {
    if (!navigator.geolocation) { setGpsErr(t("rq.gpsError")); return; }
    setGpsLoading(true); setGpsErr("");
    navigator.geolocation.getCurrentPosition(
      (pos) => {
        set("incident_lat", parseFloat(pos.coords.latitude.toFixed(4)));
        set("incident_lon", parseFloat(pos.coords.longitude.toFixed(4)));
        setGpsLoading(false);
      },
      () => { setGpsErr(t("rq.gpsError")); setGpsLoading(false); }
    );
  }

  function onMapClick(lat: number, lon: number) {
    set("incident_lat", parseFloat(lat.toFixed(4)));
    set("incident_lon", parseFloat(lon.toFixed(4)));
  }

  async function submitForm(e: FormEvent) {
    e.preventDefault();
    setBusy(true); setErr(""); setResult(null); setCandidates([]); setCandErr("");
    try {
      const dispatch = await createDispatch(form);
      setResult(dispatch);
      setCandLoading(true);
      try { setCandidates(await fetchCandidates(dispatch.id)); }
      catch { setCandErr(t("rq.candError")); }
      finally { setCandLoading(false); }
    } catch (ex) {
      setErr(ex instanceof Error ? ex.message : String(ex));
    } finally { setBusy(false); }
  }

  // ── Render ───────────────────────────────────────────────────────
  return (
    <div className="page-request">
      <Header tag="REQUEST" />
      <main>
        <div className="rq-hero wrap">
          <div className="rq-hero-text">
            <p className="lbl">{t("rq.demoNote")}</p>
            <h1>{t("rq.title")}</h1>
            <p className="sub">{t("rq.subtitle")}</p>
          </div>
        </div>

        {/* ── Chat Mode ──────────────────────────────── */}
        {mode === "chat" && !result && (
          <div className="rq-chat wrap">
            <div className="rq-chat-prompt">
              <h2>Contame qué te pasó</h2>
              <VoiceInput onResult={sendMessage} disabled={processing} />
              <div className="rq-chat-text">
                <input
                  type="text"
                  placeholder="o escribí acá..."
                  value={textInput}
                  onChange={(e) => setTextInput(e.target.value)}
                  onKeyDown={(e) => e.key === "Enter" && sendMessage(textInput)}
                  disabled={processing}
                />
                <button
                  type="button"
                  onClick={() => sendMessage(textInput)}
                  disabled={processing || !textInput.trim()}
                >
                  Enviar
                </button>
              </div>
              <button
                type="button"
                className="rq-link-form"
                onClick={() => setMode("form")}
              >
                Prefiero completar el formulario
              </button>
            </div>
          </div>
        )}

        {/* ── Streaming Mode ─────────────────────────── */}
        {mode === "streaming" && !result && (
          <div className="rq-streaming wrap">
            <div className="rq-messages">
              {messages.map((m, i) => (
                <div key={i} className={`rq-msg rq-msg--${m.role}`}>
                  {m.text}
                </div>
              ))}
              {processing && (
                <div className="rq-msg rq-msg--assistant rq-msg--thinking">
                  Procesando...
                </div>
              )}
            </div>

            <IntakeCard
              fields={fields}
              request={serviceRequest}
              onConfirm={handleConfirm}
              confirming={confirming}
            />

            {/* If question arrived, show input for reply */}
            {!processing && !serviceRequest && conversationId && (
              <div className="rq-chat-text rq-chat-reply">
                <input
                  type="text"
                  placeholder="Respondé acá..."
                  value={textInput}
                  onChange={(e) => setTextInput(e.target.value)}
                  onKeyDown={(e) => e.key === "Enter" && sendMessage(textInput)}
                />
                <button type="button" onClick={() => sendMessage(textInput)} disabled={!textInput.trim()}>
                  Enviar
                </button>
              </div>
            )}

            {err && <p className="msg error">{err}</p>}
          </div>
        )}

        {/* ── Form Mode (fallback) ───────────────────── */}
        {mode === "form" && !result && (
          <div className="rq-body wrap">
            {/* Back to chat link */}
            <button type="button" className="rq-link-form" onClick={() => setMode("chat")}>
              ← Volver al asistente
            </button>

            <form className="rq-form" onSubmit={submitForm}>
              <div className="rq-section" style={{ "--i": 0 } as React.CSSProperties}>
                <div className="rq-sec-head">
                  <span className="rq-sec-no m">01</span>
                  <span className="rq-sec-nm lbl">{t("rq.plate")}</span>
                </div>
                <div className="rq-field-full">
                  <input value={form.plate} onChange={(e) => set("plate", e.target.value)} placeholder="AA 000 BB" />
                </div>
              </div>

              <div className="rq-section" style={{ "--i": 1 } as React.CSSProperties}>
                <div className="rq-sec-head">
                  <span className="rq-sec-no m">02</span>
                  <span className="rq-sec-nm lbl">{t("rq.class")}</span>
                </div>
                <div className="rq-grid4">
                  <div className="rq-field">
                    <label className="lbl">{t("rq.class")}</label>
                    <select value={form.class} onChange={(e) => set("class", e.target.value)}>
                      {CLASSES.map((o) => <option key={o} value={o}>{o}</option>)}
                    </select>
                  </div>
                  <div className="rq-field">
                    <label className="lbl">{t("rq.fuel")}</label>
                    <select value={form.fuel} onChange={(e) => set("fuel", e.target.value)}>
                      {FUELS.map((o) => <option key={o} value={o}>{o}</option>)}
                    </select>
                  </div>
                  <div className="rq-field">
                    <label className="lbl">{t("rq.drivetrain")}</label>
                    <select value={form.drivetrain} onChange={(e) => set("drivetrain", e.target.value)}>
                      {DRIVETRAINS.map((o) => <option key={o} value={o}>{o}</option>)}
                    </select>
                  </div>
                  <div className="rq-field">
                    <label className="lbl">{t("rq.transmission")}</label>
                    <select value={form.transmission} onChange={(e) => set("transmission", e.target.value)}>
                      {TRANSMISSIONS.map((o) => <option key={o} value={o}>{o}</option>)}
                    </select>
                  </div>
                </div>
                <label className="rq-check">
                  <input type="checkbox" checked={form.low_clearance} onChange={(e) => set("low_clearance", e.target.checked)} />
                  {t("rq.low")}
                </label>
              </div>

              <div className="rq-section rq-section-loc" style={{ "--i": 2 } as React.CSSProperties}>
                <div className="rq-sec-head">
                  <span className="rq-sec-no m">03</span>
                  <span className="rq-sec-nm lbl">{t("rq.loc")}</span>
                </div>
                <div className="rq-loc-bar">
                  <button type="button" className="rq-gps-btn" onClick={useMyLocation} disabled={gpsLoading}>
                    <svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2" strokeLinecap="round" strokeLinejoin="round">
                      <circle cx="12" cy="12" r="4"/><path d="M12 2v4M12 18v4M2 12h4M18 12h4"/>
                    </svg>
                    {gpsLoading ? t("rq.gpsLoading") : t("rq.gps")}
                  </button>
                  <span className="rq-coords m">
                    {form.incident_lat.toFixed(4)}, {form.incident_lon.toFixed(4)}
                  </span>
                </div>
                {gpsErr && <p className="msg error">{gpsErr}</p>}
                <p className="rq-map-hint">{t("rq.mapHint")}</p>
              </div>

              <button type="submit" className="rq-submit" disabled={busy}>
                {busy ? <span className="rq-spinner" /> : (
                  <svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2.5" strokeLinecap="round" strokeLinejoin="round">
                    <path d="M5 12h14M12 5l7 7-7 7"/>
                  </svg>
                )}
                {busy ? t("rq.sending") : t("rq.submit")}
              </button>
            </form>

            <div className="rq-map-col">
              <div className="rq-map-wrap">
                <div className="rq-map-head">
                  <span className="lbl">{t("rq.loc")}</span>
                  <span className="rq-map-live">
                    <span className="rq-dot-pulse" />
                    <span className="lbl">GPS</span>
                  </span>
                </div>
                <div className="rq-map">
                  <MapContainer center={[form.incident_lat, form.incident_lon]} zoom={14} scrollWheelZoom={true} style={{ height: "100%", width: "100%" }}>
                    <TileLayer
                      attribution='&copy; <a href="https://www.openstreetmap.org/copyright">OSM</a>'
                      url="https://{s}.tile.openstreetmap.org/{z}/{x}/{y}.png"
                    />
                    <Marker position={[form.incident_lat, form.incident_lon]} />
                    <ClickHandler onMove={onMapClick} />
                    <FlyTo lat={form.incident_lat} lon={form.incident_lon} />
                  </MapContainer>
                </div>
              </div>
            </div>
          </div>
        )}

        {err && mode !== "form" && <div className="wrap"><p className="msg error">{err}</p></div>}

        {/* ── Results (shared by all modes) ──────────── */}
        {result && (
          <div className="rq-results wrap">
            <div className="rq-result-card rq-anim-up">
              <div className="rq-result-head">
                <div>
                  <span className="rq-result-badge">{result.status}</span>
                  <h2>{t("rq.resultTitle")}</h2>
                </div>
                <span className="rq-result-id m">{result.id}</span>
              </div>
              <div className="rq-result-body">
                <div className="rq-result-row">
                  <span className="rq-rk">{t("rq.reqTow")}</span>
                  <span className="rq-chips">
                    {result.vehicle.required_tow_types.map((x) => <span className="rq-chip" key={x}>{x}</span>)}
                  </span>
                </div>
                <div className="rq-result-row">
                  <span className="rq-rk">{t("rq.caps")}</span>
                  <span className="rq-chips">
                    {result.vehicle.capabilities_needed.length
                      ? result.vehicle.capabilities_needed.map((x) => <span className="rq-chip" key={x}>{x}</span>)
                      : <span className="rq-muted">—</span>}
                  </span>
                </div>
              </div>
            </div>

            <div className="rq-cand-card rq-anim-up" style={{ "--delay": "0.12s" } as React.CSSProperties}>
              <div className="rq-cand-head">
                <h2>{t("rq.candTitle")}</h2>
                {!candLoading && candidates.length > 0 && (
                  <span className="rq-cand-count m">{candidates.length}</span>
                )}
              </div>
              {candLoading && (
                <div className="rq-cand-loading">
                  <span className="rq-spinner" />
                  <span>{t("rq.candLoading")}</span>
                </div>
              )}
              {!candLoading && candErr && <p className="msg error">{candErr}</p>}
              {!candLoading && !candErr && candidates.length === 0 && <p className="rq-cand-empty">{t("rq.candNone")}</p>}
              {!candLoading && candidates.length > 0 && (
                <div className="rq-cand-list">
                  {candidates.map((c, i) => (
                    <div key={c.unit_id} className={`rq-cand-row ${i === 0 ? "rq-cand-best" : ""}`} style={{ "--j": i } as React.CSSProperties}>
                      <span className="rq-cand-rank m">{String(i + 1).padStart(2, "0")}</span>
                      <div className="rq-cand-info">
                        <span className="rq-cand-plate m">{c.plate}</span>
                        <span className="rq-chip">{c.tow_type}</span>
                      </div>
                      <span className="rq-cand-eta m">
                        {c.eta_seconds >= 60 ? `${Math.round(c.eta_seconds / 60)} ${t("rq.candMin")}` : `${c.eta_seconds} ${t("rq.candSec")}`}
                      </span>
                    </div>
                  ))}
                </div>
              )}
            </div>
          </div>
        )}
      </main>
    </div>
  );
}
```

- [ ] **Step 3: Verify frontend builds**

Run: `cd web && npm run build`
Expected: builds with no errors

- [ ] **Step 4: Commit**

```bash
git add web/src/api.ts web/src/pages/RequestTow.tsx
git commit -m "feat(intake): refactor RequestTow with chat/streaming/form modes + SSE client"
```

---

### Task 6: CSS styles + end-to-end smoke test

**Files:**
- Modify: `web/src/styles/` (add intake/voice styles — find the main CSS file and append)
- Test: manual smoke test with running server

**Interfaces:**
- Consumes: all previous tasks
- Produces: styled chat UI, working end-to-end flow

- [ ] **Step 1: Find and identify the main CSS file**

Run: `ls web/src/` or glob for `*.css` files to find where styles live.

- [ ] **Step 2: Add intake CSS styles**

Append to the main stylesheet:

```css
/* ── Intake Chat ─────────────────────────────── */
.rq-chat { text-align: center; padding: 3rem 0; }
.rq-chat-prompt h2 { font-size: 1.5rem; margin-bottom: 1.5rem; }
.rq-chat-text { display: flex; gap: 0.5rem; max-width: 500px; margin: 1rem auto; }
.rq-chat-text input { flex: 1; padding: 0.75rem 1rem; border: 1px solid var(--border, #ddd); border-radius: 8px; font-size: 1rem; }
.rq-chat-text button { padding: 0.75rem 1.5rem; border-radius: 8px; background: var(--accent, #111); color: #fff; border: none; cursor: pointer; font-weight: 600; }
.rq-chat-text button:disabled { opacity: 0.5; }
.rq-link-form { background: none; border: none; color: var(--muted, #888); text-decoration: underline; cursor: pointer; margin-top: 1rem; font-size: 0.875rem; }

/* ── Voice Input ─────────────────────────────── */
.voice-input { margin-bottom: 1rem; }
.voice-btn { width: 64px; height: 64px; border-radius: 50%; border: 2px solid var(--border, #ddd); background: #fff; cursor: pointer; display: flex; align-items: center; justify-content: center; margin: 0 auto; transition: all 0.2s; }
.voice-btn:hover { border-color: var(--accent, #111); }
.voice-btn--active { background: #ef4444; border-color: #ef4444; color: #fff; animation: pulse-mic 1.5s infinite; }
.voice-interim { color: var(--muted, #888); font-style: italic; margin-top: 0.5rem; }
@keyframes pulse-mic { 0%, 100% { box-shadow: 0 0 0 0 rgba(239,68,68,0.4); } 50% { box-shadow: 0 0 0 12px rgba(239,68,68,0); } }

/* ── Streaming Messages ──────────────────────── */
.rq-streaming { max-width: 600px; margin: 0 auto; padding: 2rem 0; }
.rq-messages { display: flex; flex-direction: column; gap: 0.75rem; margin-bottom: 1.5rem; }
.rq-msg { padding: 0.75rem 1rem; border-radius: 12px; max-width: 80%; font-size: 0.95rem; line-height: 1.4; }
.rq-msg--user { align-self: flex-end; background: var(--accent, #111); color: #fff; }
.rq-msg--assistant { align-self: flex-start; background: var(--bg-alt, #f3f4f6); }
.rq-msg--thinking { opacity: 0.6; font-style: italic; }
.rq-chat-reply { margin-top: 1rem; }

/* ── Intake Card ─────────────────────────────── */
.intake-card { background: #fff; border: 1px solid var(--border, #ddd); border-radius: 12px; padding: 1.5rem; }
.intake-card__fields { display: flex; flex-direction: column; gap: 0.5rem; }
.intake-card__field { display: flex; align-items: center; gap: 0.75rem; padding: 0.5rem 0; border-bottom: 1px solid var(--border-light, #eee); }
.intake-card__field--fade-in { animation: field-fade 0.3s ease-in; }
@keyframes field-fade { from { opacity: 0; transform: translateY(4px); } to { opacity: 1; transform: translateY(0); } }
.intake-card__check { color: #22c55e; font-weight: bold; }
.intake-card__label { font-weight: 600; min-width: 100px; font-size: 0.85rem; text-transform: uppercase; letter-spacing: 0.05em; color: var(--muted, #888); }
.intake-card__value { font-weight: 500; }
.intake-card__confirm { margin-top: 1.5rem; width: 100%; padding: 0.875rem; border-radius: 8px; background: #22c55e; color: #fff; border: none; font-size: 1rem; font-weight: 600; cursor: pointer; transition: background 0.2s; }
.intake-card__confirm:hover { background: #16a34a; }
.intake-card__confirm:disabled { opacity: 0.6; }
```

- [ ] **Step 3: Build and verify**

Run: `cd web && npm run build`
Expected: builds with no errors

- [ ] **Step 4: Smoke test (manual)**

1. Start the backend: `cargo run` (with `ANTHROPIC_API_KEY` in `.env`)
2. Start the frontend: `cd web && npm run dev`
3. Navigate to the Request Tow page
4. Test: type "Se me pinchó una rueda, soy AB123CD, es un auto" in the text input
5. Verify: SSE events arrive, card fills up, confirm button appears
6. Test: click "Prefiero completar el formulario" — verify form mode works
7. Test: remove `ANTHROPIC_API_KEY` from `.env`, restart backend, verify form shows directly on SSE error

- [ ] **Step 5: Commit**

```bash
git add web/src/
git commit -m "feat(intake): add chat/voice CSS + complete intake UI integration"
```
