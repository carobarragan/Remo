//! src/services/intake_service.rs
//! Orchestrates Gemini API calls for conversational intake, parses function-call
//! responses, geocodes addresses via Georef, and produces SSE events.

use std::sync::Arc;

use async_trait::async_trait;
use serde_json::Value;
use tracing::{debug, error, info, warn};

use crate::constant::prompts;
use crate::core::errors::AppError;
use crate::dtos::intake_dto::{FeedbackEvent, IntakeEvent, IntakeRequest, LocationInput, ServiceRequest};
use crate::services::conversation_store::ConversationStore;
use crate::services::gemini_client::{extract_parts, DynGeminiClient};
use crate::services::geocoder;

const MAX_FOLLOWUPS: usize = 2;

/// Business logic for the conversational intake flow.
#[cfg_attr(test, mockall::automock)]
#[async_trait]
pub trait IntakeServiceTrait: Send + Sync {
    /// Processes a user message: calls Gemini, parses function calls, geocodes if needed.
    /// # Errors
    /// [`AppError::Internal`] if the Gemini API call or response parsing fails.
    async fn process(&self, request: IntakeRequest) -> Result<Vec<IntakeEvent>, AppError>;

    /// Processes a feedback message: calls Gemini with the feedback prompt.
    /// # Errors
    /// [`AppError::Internal`] if the Gemini API call or response parsing fails.
    async fn process_feedback(&self, request: IntakeRequest) -> Result<Vec<FeedbackEvent>, AppError>;
}

/// DI alias for the router state.
pub type DynIntakeService = Arc<dyn IntakeServiceTrait + Send + Sync>;

/// [`IntakeServiceTrait`] implementation over injected dependencies.
pub struct IntakeService {
    gemini: DynGeminiClient,
    store: ConversationStore,
    http_client: reqwest::Client,
}

impl IntakeService {
    /// Creates a new intake service with the given Gemini client.
    #[must_use]
    pub fn new(gemini: DynGeminiClient) -> Self {
        Self {
            gemini,
            store: ConversationStore::new(),
            http_client: reqwest::Client::new(),
        }
    }
}

#[async_trait]
impl IntakeServiceTrait for IntakeService {
    async fn process(&self, request: IntakeRequest) -> Result<Vec<IntakeEvent>, AppError> {
        info!("intake_process - start");
        self.store.clean_expired();

        let conversation_id = request
            .conversation_id
            .clone()
            .unwrap_or_else(|| uuid::Uuid::new_v4().to_string());

        let (messages, location, followup_count) = self.store.get_or_create(
            &conversation_id,
            &request.message,
            request.location.clone(),
            request.image.clone(),
        );

        match followup_count > MAX_FOLLOWUPS {
            true => {
                warn!("intake_process - max followups exceeded convo={conversation_id}");
                let partial = self.store.get_partial(&conversation_id);
                return Ok(vec![IntakeEvent::Error {
                    fallback: true,
                    partial: Some(serde_json::to_value(partial).unwrap_or_default()),
                }]);
            }
            false => {}
        }

        let mut events = vec![IntakeEvent::Thinking {
            text: "Procesando...".to_string(),
        }];

        let tools = prompts::intake_tool_definition();
        let response = self
            .gemini
            .generate(prompts::INTAKE_SYSTEM_PROMPT, &messages, &tools)
            .await?;

        match self
            .parse_response(&response, &conversation_id, location)
            .await
        {
            Ok(mut parsed_events) => {
                events.append(&mut parsed_events);
                info!("intake_process - completed convo={conversation_id} events={}", events.len());
                Ok(events)
            }
            Err(e) => {
                error!("intake_process - parse error: {e}");
                let partial = self.store.get_partial(&conversation_id);
                events.push(IntakeEvent::Error {
                    fallback: true,
                    partial: Some(serde_json::to_value(partial).unwrap_or_default()),
                });
                Ok(events)
            }
        }
    }

    async fn process_feedback(&self, request: IntakeRequest) -> Result<Vec<FeedbackEvent>, AppError> {
        info!("feedback_process - start");
        self.store.clean_expired();

        let conversation_id = request
            .conversation_id
            .clone()
            .unwrap_or_else(|| uuid::Uuid::new_v4().to_string());

        let (messages, _, _) = self.store.get_or_create(
            &conversation_id,
            &request.message,
            None,
            None,
        );

        let tools = prompts::feedback_tool_definition();
        let response = self
            .gemini
            .generate(prompts::FEEDBACK_SYSTEM_PROMPT, &messages, &tools)
            .await?;

        let result = self.parse_feedback_response(&response, &conversation_id)?;
        info!("feedback_process - completed convo={conversation_id} events={}", result.len());
        Ok(result)
    }
}

// ─── Private helpers (single-purpose) ────────────────────────────────────────

/// Internal enum for extract flow control.
enum ExtractResult {
    Complete,
    NeedsMoreInfo,
}

impl IntakeService {
    /// Top-level response parser: dispatches each part to a dedicated handler.
    async fn parse_response(
        &self,
        response: &Value,
        conversation_id: &str,
        location: Option<LocationInput>,
    ) -> Result<Vec<IntakeEvent>, AppError> {
        let parts = extract_parts(response)?;
        let mut events = Vec::new();

        let has_describe_photo = parts.iter().any(|p| {
            p.get("functionCall")
                .and_then(|fc| fc["name"].as_str()) == Some("describe_photo")
        });

        for part in parts {
            match (part["text"].as_str(), part.get("functionCall")) {
                (Some(text), _) => {
                    self.handle_text_part(text, conversation_id, &mut events);
                }
                (_, Some(fc)) => {
                    let result = self
                        .handle_function_call(fc, conversation_id, location.clone(), has_describe_photo, &mut events)
                        .await?;
                    match result {
                        ExtractResult::NeedsMoreInfo => return Ok(events),
                        ExtractResult::Complete => {}
                    }
                }
                _ => {}
            }
        }

        Ok(events)
    }

    /// Stores a text follow-up from Gemini as a Question event.
    fn handle_text_part(&self, text: &str, conversation_id: &str, events: &mut Vec<IntakeEvent>) {
        debug!("intake_parse - text response");
        let text = text.to_string();
        self.store.store_assistant_message(conversation_id, &text);
        self.store.increment_followup(conversation_id);
        events.push(IntakeEvent::Question {
            text,
            conversation_id: conversation_id.to_string(),
        });
    }

    /// Routes a function call to the appropriate handler.
    async fn handle_function_call(
        &self,
        fc: &Value,
        conversation_id: &str,
        location: Option<LocationInput>,
        has_describe_photo: bool,
        events: &mut Vec<IntakeEvent>,
    ) -> Result<ExtractResult, AppError> {
        let fn_name = fc["name"].as_str().unwrap_or("");
        match fn_name {
            "describe_photo" => {
                self.handle_describe_photo(&fc["args"], conversation_id, events);
                Ok(ExtractResult::Complete)
            }
            "extract_service_request" if has_describe_photo => {
                debug!("intake_parse - extract skipped (describe_photo present)");
                self.store_partial_fields(&fc["args"], conversation_id);
                Ok(ExtractResult::Complete)
            }
            "extract_service_request" => {
                self.handle_extract(&fc["args"], conversation_id, location, events).await
            }
            _ => {
                warn!("intake_parse - unknown function call: {fn_name}");
                Ok(ExtractResult::Complete)
            }
        }
    }

    /// Tags the last photo with a description and emits a follow-up question.
    fn handle_describe_photo(&self, args: &Value, conversation_id: &str, events: &mut Vec<IntakeEvent>) {
        debug!("intake_parse - describe_photo call");
        let description = args["description"].as_str().unwrap_or("").to_string();
        let tags: Vec<String> = args["tags"]
            .as_array()
            .map(|arr| arr.iter().filter_map(|v| v.as_str().map(String::from)).collect())
            .unwrap_or_default();
        self.store.tag_last_photo(conversation_id, &description, &tags);
        let reply = format!("Recibi tu foto. {}. ¿Cual es la patente de tu vehiculo?", description);
        self.store.store_assistant_message(conversation_id, &reply);
        self.store.increment_followup(conversation_id);
        events.push(IntakeEvent::Question {
            text: reply,
            conversation_id: conversation_id.to_string(),
        });
    }

    /// Stores all fields from a function call as partial data.
    fn store_partial_fields(&self, args: &Value, conversation_id: &str) {
        let empty_map = serde_json::Map::new();
        let fields = args.as_object().unwrap_or(&empty_map);
        for (key, value) in fields {
            self.store.store_partial(conversation_id, key, value);
        }
    }

    /// Validates the plate, resolves location, and builds the service request.
    async fn handle_extract(
        &self,
        args: &Value,
        conversation_id: &str,
        location: Option<LocationInput>,
        events: &mut Vec<IntakeEvent>,
    ) -> Result<ExtractResult, AppError> {
        debug!("intake_parse - extract_service_request call");
        let plate = args["plate"].as_str().unwrap_or("").to_string();

        match plate.len() >= 4 {
            false => {
                self.store_partial_fields(args, conversation_id);
                self.ask_question(
                    conversation_id,
                    "Ya casi! Necesito la patente de tu vehiculo para completar la solicitud. ¿Cual es?",
                    events,
                );
                return Ok(ExtractResult::NeedsMoreInfo);
            }
            true => {}
        }

        self.emit_field_events(args, conversation_id, events);

        let (lat, lon) = match self.resolve_location(args, conversation_id, location, events).await {
            Some(coords) => coords,
            None => return Ok(ExtractResult::NeedsMoreInfo),
        };

        events.push(IntakeEvent::Complete {
            request: self.build_service_request(args, plate, lat, lon, conversation_id),
        });

        Ok(ExtractResult::Complete)
    }

    /// Emits Field events for each key-value pair in the function call args.
    fn emit_field_events(&self, args: &Value, conversation_id: &str, events: &mut Vec<IntakeEvent>) {
        let empty_map = serde_json::Map::new();
        let fields = args.as_object().unwrap_or(&empty_map);
        for (key, value) in fields {
            let display = match value {
                Value::String(s) => s.clone(),
                Value::Bool(b) => b.to_string(),
                other => other.to_string(),
            };
            self.store.store_partial(conversation_id, key, value);
            events.push(IntakeEvent::Field {
                key: key.clone(),
                value: display,
            });
        }
    }

    /// Resolves the incident location from GPS, address geocoding, or asks the user.
    /// Returns `None` if a follow-up question was emitted instead.
    async fn resolve_location(
        &self,
        args: &Value,
        conversation_id: &str,
        location: Option<LocationInput>,
        events: &mut Vec<IntakeEvent>,
    ) -> Option<(f64, f64)> {
        match location {
            Some(ref loc) => Some((loc.lat, loc.lon)),
            None => {
                match args["address"].as_str() {
                    Some(address) => {
                        match geocoder::geocode(&self.http_client, address).await {
                            Ok((lat, lon)) => {
                                events.push(IntakeEvent::Field {
                                    key: "location".to_string(),
                                    value: format!("{lat:.4}, {lon:.4}"),
                                });
                                Some((lat, lon))
                            }
                            Err(_) => {
                                self.ask_question(
                                    conversation_id,
                                    "No pude encontrar esa dirección. ¿Podés darme la intersección más cercana?",
                                    events,
                                );
                                None
                            }
                        }
                    }
                    None => {
                        self.ask_question(
                            conversation_id,
                            "¿Dónde estás? Decime la calle o activá el GPS.",
                            events,
                        );
                        None
                    }
                }
            }
        }
    }

    /// Builds the final `ServiceRequest` from the extracted args.
    fn build_service_request(
        &self,
        args: &Value,
        plate: String,
        lat: f64,
        lon: f64,
        conversation_id: &str,
    ) -> ServiceRequest {
        let photos = self.store.get_photos(conversation_id);
        let photos_json = match photos.is_empty() {
            true => None,
            false => Some(Value::Array(photos)),
        };
        ServiceRequest {
            plate,
            class: args["class"].as_str().unwrap_or("car").to_string(),
            fuel: args["fuel"].as_str().unwrap_or("combustion").to_string(),
            drivetrain: args["drivetrain"].as_str().unwrap_or("fwd").to_string(),
            transmission: args["transmission"].as_str().unwrap_or("manual").to_string(),
            low_clearance: args["low_clearance"].as_bool().unwrap_or(false),
            incident_lat: lat,
            incident_lon: lon,
            summary: args["summary"].as_str().map(String::from),
            priority: args["priority"].as_str().unwrap_or("normal").to_string(),
            photos: photos_json,
        }
    }

    /// Emits a follow-up question and increments the followup counter.
    fn ask_question(&self, conversation_id: &str, text: &str, events: &mut Vec<IntakeEvent>) {
        self.store.store_assistant_message(conversation_id, text);
        self.store.increment_followup(conversation_id);
        events.push(IntakeEvent::Question {
            text: text.to_string(),
            conversation_id: conversation_id.to_string(),
        });
    }

    /// Parses a feedback response into `FeedbackEvent`s.
    fn parse_feedback_response(
        &self,
        response: &Value,
        conversation_id: &str,
    ) -> Result<Vec<FeedbackEvent>, AppError> {
        let parts = extract_parts(response)?;
        let mut events = Vec::new();

        for part in parts {
            match (part["text"].as_str(), part.get("functionCall")) {
                (Some(text), _) => {
                    debug!("feedback_parse - text response");
                    let text = text.to_string();
                    self.store.store_assistant_message(conversation_id, &text);
                    self.store.increment_followup(conversation_id);
                    events.push(FeedbackEvent::Question {
                        text,
                        conversation_id: conversation_id.to_string(),
                    });
                }
                (_, Some(fc)) if fc["name"].as_str() == Some("extract_review") => {
                    debug!("feedback_parse - extract_review call");
                    events.push(self.build_review_event(&fc["args"]));
                }
                _ => {}
            }
        }

        Ok(events)
    }

    /// Builds a `ReviewComplete` event from the extract_review args.
    fn build_review_event(&self, args: &Value) -> FeedbackEvent {
        FeedbackEvent::ReviewComplete {
            sentiment: args["sentiment"].as_str().unwrap_or("neutral").to_string(),
            score: args["score"].as_i64().unwrap_or(5) as i32,
            tags: args["tags"]
                .as_array()
                .map(|arr| arr.iter().filter_map(|v| v.as_str().map(String::from)).collect())
                .unwrap_or_default(),
            summary: args["summary"].as_str().unwrap_or("").to_string(),
        }
    }
}

// ─── Tests ───────────────────────────────────────────────────────────────────

#[cfg(test)]
mod tests {
    use super::*;
    use crate::services::gemini_client::MockGeminiClientTrait;

    fn stub_gemini_mock() -> MockGeminiClientTrait {
        MockGeminiClientTrait::new()
    }

    fn stub_service_with(mock: MockGeminiClientTrait) -> IntakeService {
        IntakeService::new(Arc::new(mock))
    }

    fn stub_service() -> IntakeService {
        stub_service_with(stub_gemini_mock())
    }

    /// Scenario:
    /// Se crea una conversación nueva con un mensaje
    /// Expectation:
    /// El mensaje se almacena y el followup_count arranca en 0
    #[test]
    fn when_creating_conversation_should_store_message() {
        let svc = stub_service();
        let (msgs, _, count) = svc.store.get_or_create("c1", "hola", None, None);
        assert_eq!(1, msgs.len());
        assert_eq!(0, count);
    }

    /// Scenario:
    /// Se incrementan los followups más allá del máximo
    /// Expectation:
    /// El count se reporta correctamente
    #[test]
    fn when_followup_exceeds_max_should_report_count() {
        let svc = stub_service();
        svc.store.get_or_create("c1", "msg1", None, None);
        svc.store.increment_followup("c1");
        svc.store.increment_followup("c1");
        svc.store.increment_followup("c1");
        let (_, _, count) = svc.store.get_or_create("c1", "msg2", None, None);
        assert_eq!(3, count);
    }

    /// Scenario:
    /// Gemini returns a function call with all fields and GPS location
    /// Expectation:
    /// The service emits Field events and a Complete event
    #[tokio::test]
    async fn when_gemini_returns_function_call_should_emit_fields_and_complete() {
        let svc = stub_service();
        let response = serde_json::json!({
            "candidates": [{
                "content": {
                    "parts": [{
                        "functionCall": {
                            "name": "extract_service_request",
                            "args": {
                                "plate": "AB123CD",
                                "class": "car",
                                "fuel": "combustion",
                                "drivetrain": "fwd",
                                "transmission": "manual",
                                "low_clearance": false,
                                "summary": "Pinchadura en Panamericana"
                            }
                        }
                    }]
                }
            }]
        });
        let location = Some(LocationInput { lat: -34.6, lon: -58.4 });
        let events = svc.parse_response(&response, "c1", location).await.unwrap();

        let complete = events.iter().find(|e| matches!(e, IntakeEvent::Complete { .. }));
        assert!(complete.is_some(), "expected Complete event");
        match complete {
            Some(IntakeEvent::Complete { request }) => {
                assert_eq!("AB123CD", request.plate);
                assert_eq!("car", request.class);
            }
            _ => panic!("expected Complete event"),
        }
    }

    /// Scenario:
    /// Gemini returns a text response (follow-up question)
    /// Expectation:
    /// The service emits a Question event
    #[tokio::test]
    async fn when_gemini_returns_text_should_emit_question() {
        let svc = stub_service();
        let response = serde_json::json!({
            "candidates": [{
                "content": {
                    "parts": [{ "text": "¿Cuál es la patente de tu vehículo?" }]
                }
            }]
        });
        let events = svc.parse_response(&response, "c1", None).await.unwrap();
        assert_eq!(1, events.len());
        assert!(matches!(&events[0], IntakeEvent::Question { .. }));
    }

    /// Scenario:
    /// No GPS and no address provided
    /// Expectation:
    /// The service asks for the location
    #[tokio::test]
    async fn when_no_gps_and_no_address_should_ask_for_location() {
        let svc = stub_service();
        let response = serde_json::json!({
            "candidates": [{
                "content": {
                    "parts": [{
                        "functionCall": {
                            "name": "extract_service_request",
                            "args": { "plate": "AB123CD", "class": "car" }
                        }
                    }]
                }
            }]
        });
        let events = svc.parse_response(&response, "c1", None).await.unwrap();
        let question = events.iter().find(|e| matches!(e, IntakeEvent::Question { .. }));
        assert!(question.is_some(), "should ask for location");
    }

    /// Scenario:
    /// Gemini sets priority to urgent
    /// Expectation:
    /// The service request has priority "urgent"
    #[tokio::test]
    async fn when_function_call_has_urgent_priority_should_set_priority() {
        let svc = stub_service();
        let response = serde_json::json!({
            "candidates": [{
                "content": {
                    "parts": [{
                        "functionCall": {
                            "name": "extract_service_request",
                            "args": { "plate": "XY999ZZ", "class": "car", "priority": "urgent", "summary": "Accidente" }
                        }
                    }]
                }
            }]
        });
        let location = Some(LocationInput { lat: -34.6, lon: -58.4 });
        let events = svc.parse_response(&response, "c1", location).await.unwrap();
        let complete = events.iter().find(|e| matches!(e, IntakeEvent::Complete { .. }));
        match complete {
            Some(IntakeEvent::Complete { request }) => assert_eq!("urgent", request.priority),
            _ => panic!("expected Complete event"),
        }
    }

    /// Scenario:
    /// Gemini does not set priority
    /// Expectation:
    /// The service request defaults to "normal"
    #[tokio::test]
    async fn when_function_call_missing_priority_should_default_to_normal() {
        let svc = stub_service();
        let response = serde_json::json!({
            "candidates": [{
                "content": {
                    "parts": [{
                        "functionCall": {
                            "name": "extract_service_request",
                            "args": { "plate": "AB123CD", "class": "car" }
                        }
                    }]
                }
            }]
        });
        let location = Some(LocationInput { lat: -34.6, lon: -58.4 });
        let events = svc.parse_response(&response, "c1", location).await.unwrap();
        let complete = events.iter().find(|e| matches!(e, IntakeEvent::Complete { .. }));
        match complete {
            Some(IntakeEvent::Complete { request }) => assert_eq!("normal", request.priority),
            _ => panic!("expected Complete event"),
        }
    }

    /// Scenario:
    /// User sends a message with an image
    /// Expectation:
    /// The inline_data part is added to the message
    #[test]
    fn when_image_provided_should_add_inline_data_part() {
        let svc = stub_service();
        let img = crate::dtos::intake_dto::ImageInput {
            mime_type: "image/jpeg".to_string(),
            data: "base64data==".to_string(),
        };
        let (msgs, _, _) = svc.store.get_or_create("c2", "foto del auto", None, Some(img));
        assert_eq!(1, msgs.len());
        let parts = msgs[0]["parts"].as_array().unwrap();
        assert_eq!(2, parts.len());
        assert_eq!("foto del auto", parts[0]["text"].as_str().unwrap());
        assert_eq!("image/jpeg", parts[1]["inline_data"]["mime_type"].as_str().unwrap());
    }

    /// Scenario:
    /// A valid Georef JSON is returned
    /// Expectation:
    /// The coordinates are parsed correctly
    #[test]
    fn when_georef_json_valid_should_parse_coords() {
        let json: Value = serde_json::from_str(
            r#"{"direcciones":[{"ubicacion":{"lat":-34.6037,"lon":-58.3816}}]}"#,
        )
        .unwrap();
        let first = json["direcciones"].as_array().unwrap().first().unwrap();
        let lat = first["ubicacion"]["lat"].as_f64().unwrap();
        let lon = first["ubicacion"]["lon"].as_f64().unwrap();
        assert!((lat - (-34.6037)).abs() < 0.001);
        assert!((lon - (-58.3816)).abs() < 0.001);
    }

    /// Scenario:
    /// Gemini returns a describe_photo function call
    /// Expectation:
    /// The service emits a Question with the photo description
    #[tokio::test]
    async fn when_describe_photo_should_emit_question_with_description() {
        let svc = stub_service();
        svc.store.get_or_create("c1", "foto", None, Some(crate::dtos::intake_dto::ImageInput {
            mime_type: "image/jpeg".to_string(),
            data: "base64".to_string(),
        }));

        let response = serde_json::json!({
            "candidates": [{
                "content": {
                    "parts": [{
                        "functionCall": {
                            "name": "describe_photo",
                            "args": { "description": "Auto con rueda pinchada", "tags": ["flat_tire", "damage"] }
                        }
                    }]
                }
            }]
        });
        let events = svc.parse_response(&response, "c1", None).await.unwrap();
        assert_eq!(1, events.len());
        match &events[0] {
            IntakeEvent::Question { text, .. } => assert!(text.contains("Auto con rueda pinchada")),
            _ => panic!("expected Question event"),
        }
    }

    /// Scenario:
    /// Gemini returns extract_review in a feedback flow
    /// Expectation:
    /// The service emits a ReviewComplete event
    #[test]
    fn when_feedback_extract_review_should_emit_review_complete() {
        let svc = stub_service();
        let response = serde_json::json!({
            "candidates": [{
                "content": {
                    "parts": [{
                        "functionCall": {
                            "name": "extract_review",
                            "args": { "sentiment": "positive", "score": 9, "tags": ["puntual", "amable"], "summary": "Excelente servicio" }
                        }
                    }]
                }
            }]
        });
        let events = svc.parse_feedback_response(&response, "c1").unwrap();
        assert_eq!(1, events.len());
        match &events[0] {
            FeedbackEvent::ReviewComplete { sentiment, score, tags, summary } => {
                assert_eq!("positive", sentiment);
                assert_eq!(9, *score);
                assert_eq!(2, tags.len());
                assert_eq!("Excelente servicio", summary);
            }
            _ => panic!("expected ReviewComplete event"),
        }
    }

    /// Scenario:
    /// Plate is too short (less than 4 chars)
    /// Expectation:
    /// The service asks for the plate instead of completing
    #[tokio::test]
    async fn when_plate_too_short_should_ask_for_plate() {
        let svc = stub_service();
        let response = serde_json::json!({
            "candidates": [{
                "content": {
                    "parts": [{
                        "functionCall": {
                            "name": "extract_service_request",
                            "args": { "plate": "AB", "class": "car" }
                        }
                    }]
                }
            }]
        });
        let location = Some(LocationInput { lat: -34.6, lon: -58.4 });
        let events = svc.parse_response(&response, "c1", location).await.unwrap();
        let question = events.iter().find(|e| matches!(e, IntakeEvent::Question { .. }));
        assert!(question.is_some(), "should ask for plate");
    }

    /// Scenario:
    /// build_review_event is called with valid args
    /// Expectation:
    /// Returns a correctly populated ReviewComplete event
    #[test]
    fn when_build_review_event_should_populate_fields() {
        let svc = stub_service();
        let args = serde_json::json!({
            "sentiment": "negative",
            "score": 3,
            "tags": ["tardo"],
            "summary": "Llegó tarde"
        });
        match svc.build_review_event(&args) {
            FeedbackEvent::ReviewComplete { sentiment, score, .. } => {
                assert_eq!("negative", sentiment);
                assert_eq!(3, score);
            }
            _ => panic!("expected ReviewComplete"),
        }
    }

    /// Scenario:
    /// build_service_request is called with complete args
    /// Expectation:
    /// Returns a correctly populated ServiceRequest
    #[test]
    fn when_build_service_request_should_populate_all_fields() {
        let svc = stub_service();
        let args = serde_json::json!({
            "class": "motorcycle",
            "fuel": "electric",
            "drivetrain": "rwd",
            "transmission": "automatic",
            "low_clearance": true,
            "summary": "Batería agotada",
            "priority": "urgent"
        });
        let req = svc.build_service_request(&args, "XY999ZZ".to_string(), -34.6, -58.4, "c1");
        assert_eq!("XY999ZZ", req.plate);
        assert_eq!("motorcycle", req.class);
        assert_eq!("electric", req.fuel);
        assert_eq!("rwd", req.drivetrain);
        assert_eq!("automatic", req.transmission);
        assert!(req.low_clearance);
        assert_eq!("urgent", req.priority);
        assert_eq!(Some("Batería agotada".to_string()), req.summary);
    }
}

// End of File
