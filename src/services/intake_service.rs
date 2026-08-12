//! Orchestrates Gemini API calls for conversational intake, parses function-call
//! responses, geocodes addresses via Georef, and produces SSE events.

use serde_json::Value;

use crate::core::errors::AppError;
use crate::dtos::intake_dto::{FeedbackEvent, IntakeEvent, IntakeRequest, LocationInput, ServiceRequest};

use super::conversation_store::ConversationStore;
use super::feedback_service::FeedbackService;
use super::gemini_client::GeminiClient;
use super::geocoder;

const MAX_FOLLOWUPS: usize = 2;

/// Orchestrates the Gemini API interaction for roadside assistance intake.
pub struct IntakeService {
    gemini: GeminiClient,
    store: ConversationStore,
    feedback: FeedbackService,
}

impl IntakeService {
    /// Creates a new intake service with the given Gemini API key.
    #[must_use]
    pub fn new(api_key: String) -> Self {
        Self {
            gemini: GeminiClient::new(api_key.clone()),
            store: ConversationStore::new(),
            feedback: FeedbackService::new(api_key),
        }
    }

    /// Processes a user message: calls Gemini, parses function calls, geocodes if needed.
    /// # Errors
    /// [`AppError::Internal`] if the Gemini API call or response parsing fails.
    pub async fn process(&self, request: IntakeRequest) -> Result<Vec<IntakeEvent>, AppError> {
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

        if followup_count > MAX_FOLLOWUPS {
            let partial = self.store.get_partial(&conversation_id);
            return Ok(vec![IntakeEvent::Error {
                fallback: true,
                partial: Some(serde_json::to_value(partial).unwrap_or_default()),
            }]);
        }

        let mut events = vec![IntakeEvent::Thinking {
            text: "Procesando...".to_string(),
        }];

        let response = self
            .gemini
            .generate(Self::system_prompt(), &messages, &Self::tool_definition())
            .await?;

        match self.parse_response(&response, &conversation_id, location).await {
            Ok(mut parsed_events) => {
                events.append(&mut parsed_events);
                Ok(events)
            }
            Err(e) => {
                tracing::error!("intake parse error: {e}");
                let partial = self.store.get_partial(&conversation_id);
                events.push(IntakeEvent::Error {
                    fallback: true,
                    partial: Some(serde_json::to_value(partial).unwrap_or_default()),
                });
                Ok(events)
            }
        }
    }

    /// Delegates feedback processing to the dedicated feedback service.
    /// # Errors
    /// [`AppError::Internal`] if the Gemini API call or response parsing fails.
    pub async fn process_feedback(&self, request: IntakeRequest) -> Result<Vec<FeedbackEvent>, AppError> {
        self.feedback.process(request).await
    }

    fn system_prompt() -> &'static str {
        "Sos el asistente virtual de Remo, un servicio de grúas. Tu rol es ayudar \
         al usuario a solicitar una grúa de forma rápida y amigable.\n\n\
         Flujo de conversación:\n\
         1. Si el usuario te saluda o dice que necesita ayuda, preguntale amablemente \
            qué le pasó con su vehículo (ej: pinchadura, no arranca, accidente, etc).\n\
         2. Una vez que sabés el problema, pedile la patente del vehículo.\n\
         3. Preguntá qué tipo de vehículo es (auto, moto, vehículo pesado) si no lo mencionó.\n\
         4. Cuando tengas la patente y el tipo, llamá a extract_service_request.\n\n\
         Fotos:\n\
         - Si el usuario manda una foto, PRIMERO llamá a describe_photo para describirla \
           y etiquetarla. DESPUES respondele comentando lo que ves en la foto y preguntale \
           qué necesita (ej: 'Veo tu auto con una rueda pinchada. ¿Necesitas una grúa?').\n\
         - NUNCA llames a extract_service_request solo por una foto. Siempre necesitas \
           la patente del usuario antes de extraer los datos.\n\
         - Si ves la patente en la foto, mencionala y preguntá si es correcta.\n\n\
         Reglas:\n\
         - Sé conversacional, cálido y breve. Máximo 2 oraciones por mensaje.\n\
         - Hacé UNA sola pregunta por mensaje, nunca más.\n\
         - Para campos que el usuario no mencionó, usá defaults razonables: \
           fuel=combustion, drivetrain=fwd, transmission=manual, low_clearance=false.\n\
         - Si el usuario mencionó una dirección, extraela en el campo address.\n\
         - El campo summary es un resumen breve del problema para el despachante.\n\
         - Respondé siempre en español rioplatense (vos, ¿dale?).\n\
         - Si el usuario dice 'sí' a solicitar una grúa, empezá a pedirle los datos.\n\
         - Si el usuario menciona accidente, choque, fuego, humo, herido, volcado\n\
           o autopista, setea priority a 'urgent'. Si no, usa 'normal'."
    }

    fn tool_definition() -> Value {
        serde_json::json!({
            "function_declarations": [{
                "name": "extract_service_request",
                "description": "Extracts structured vehicle service request data from the user's natural language description of their roadside situation.",
                "parameters": {
                    "type": "OBJECT",
                    "properties": {
                        "plate": { "type": "STRING", "description": "Argentine vehicle plate (e.g. AB123CD)" },
                        "class": { "type": "STRING", "enum": ["car", "motorcycle", "heavy_vehicle"], "description": "Vehicle class" },
                        "fuel": { "type": "STRING", "enum": ["combustion", "electric", "plugin_hybrid"], "description": "Fuel type" },
                        "drivetrain": { "type": "STRING", "enum": ["fwd", "rwd", "awd"], "description": "Drivetrain type" },
                        "transmission": { "type": "STRING", "enum": ["manual", "automatic"], "description": "Transmission type" },
                        "low_clearance": { "type": "BOOLEAN", "description": "Whether the vehicle has low/sport clearance" },
                        "address": { "type": "STRING", "description": "Street address for geocoding, only if no GPS" },
                        "summary": { "type": "STRING", "description": "Brief summary for the dispatcher" },
                        "priority": {
                            "type": "STRING",
                            "enum": ["normal", "urgent"],
                            "description": "Set to urgent if user mentions accident, fire, injury, or highway"
                        }
                    },
                    "required": ["plate", "class"]
                }
            }, {
                "name": "describe_photo",
                "description": "Describes a photo uploaded by the user. Call this when the user sends a photo to tag and classify it for the dispatch history.",
                "parameters": {
                    "type": "OBJECT",
                    "properties": {
                        "description": { "type": "STRING", "description": "Brief description of what the photo shows (vehicle condition, damage, location)" },
                        "tags": { "type": "ARRAY", "items": { "type": "STRING" }, "description": "Tags: damage, flat_tire, accident, tow_needed, vehicle_front, vehicle_rear, license_plate, road, etc" }
                    },
                    "required": ["description", "tags"]
                }
            }]
        })
    }

    async fn parse_response(
        &self,
        response: &Value,
        conversation_id: &str,
        location: Option<LocationInput>,
    ) -> Result<Vec<IntakeEvent>, AppError> {
        let parts = GeminiClient::extract_parts(response)?;
        let mut events = Vec::new();

        let has_describe_photo = parts.iter().any(|p| {
            p.get("functionCall")
                .and_then(|fc| fc["name"].as_str()) == Some("describe_photo")
        });

        for part in parts {
            if let Some(text) = part["text"].as_str() {
                let text = text.to_string();
                self.store.store_assistant_message(conversation_id, &text);
                self.store.increment_followup(conversation_id);
                events.push(IntakeEvent::Question {
                    text,
                    conversation_id: conversation_id.to_string(),
                });
            } else if let Some(fc) = part.get("functionCall") {
                let fn_name = fc["name"].as_str().unwrap_or("");
                match fn_name {
                "describe_photo" => {
                    self.handle_describe_photo(fc, conversation_id, &mut events);
                }
                "extract_service_request" if has_describe_photo => {
                    self.store_all_partials(fc, conversation_id);
                }
                "extract_service_request" => {
                    return self
                        .handle_extract_request(fc, conversation_id, location, events)
                        .await;
                }
                _ => {}
                }
            }
        }

        Ok(events)
    }

    fn handle_describe_photo(
        &self,
        fc: &Value,
        conversation_id: &str,
        events: &mut Vec<IntakeEvent>,
    ) {
        let args = &fc["args"];
        let description = args["description"].as_str().unwrap_or("").to_string();
        let tags: Vec<String> = args["tags"]
            .as_array()
            .map(|arr| arr.iter().filter_map(|v| v.as_str().map(String::from)).collect())
            .unwrap_or_default();
        self.store.tag_last_photo(conversation_id, &description, &tags);
        let reply = format!(
            "Recibi tu foto. {}. ¿Cual es la patente de tu vehiculo?",
            description
        );
        self.store.store_assistant_message(conversation_id, &reply);
        self.store.increment_followup(conversation_id);
        events.push(IntakeEvent::Question {
            text: reply,
            conversation_id: conversation_id.to_string(),
        });
    }

    fn store_all_partials(&self, fc: &Value, conversation_id: &str) {
        let empty_map = serde_json::Map::new();
        let fields = fc["args"].as_object().unwrap_or(&empty_map);
        for (key, value) in fields {
            self.store.store_partial(conversation_id, key, value);
        }
    }

    async fn handle_extract_request(
        &self,
        fc: &Value,
        conversation_id: &str,
        location: Option<LocationInput>,
        mut events: Vec<IntakeEvent>,
    ) -> Result<Vec<IntakeEvent>, AppError> {
        let args = &fc["args"];
        let plate = args["plate"].as_str().unwrap_or("").to_string();

        if plate.is_empty() || plate.len() < 4 {
            self.store_all_partials(fc, conversation_id);
            let reply = "Ya casi! Necesito la patente de tu vehiculo para completar la solicitud. ¿Cual es?".to_string();
            self.store.store_assistant_message(conversation_id, &reply);
            self.store.increment_followup(conversation_id);
            events.push(IntakeEvent::Question {
                text: reply,
                conversation_id: conversation_id.to_string(),
            });
            return Ok(events);
        }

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

        let class = args["class"].as_str().unwrap_or("car").to_string();
        let fuel = args["fuel"].as_str().unwrap_or("combustion").to_string();
        let drivetrain = args["drivetrain"].as_str().unwrap_or("fwd").to_string();
        let transmission = args["transmission"].as_str().unwrap_or("manual").to_string();
        let low_clearance = args["low_clearance"].as_bool().unwrap_or(false);
        let summary = args["summary"].as_str().map(String::from);
        let priority = args["priority"].as_str().unwrap_or("normal").to_string();

        let (lat, lon) = match location {
            Some(ref loc) => (loc.lat, loc.lon),
            None => {
                match self.resolve_location(args, conversation_id, &mut events).await {
                    Some(coords) => coords,
                    None => return Ok(events),
                }
            }
        };

        let photos = self.store.get_photos(conversation_id);
        let photos_json = if photos.is_empty() { None } else { Some(Value::Array(photos)) };

        events.push(IntakeEvent::Complete {
            request: ServiceRequest {
                plate,
                class,
                fuel,
                drivetrain,
                transmission,
                low_clearance,
                incident_lat: lat,
                incident_lon: lon,
                summary,
                priority,
                photos: photos_json,
            },
        });

        Ok(events)
    }

    async fn resolve_location(
        &self,
        args: &Value,
        conversation_id: &str,
        events: &mut Vec<IntakeEvent>,
    ) -> Option<(f64, f64)> {
        if let Some(address) = args["address"].as_str() {
            match geocoder::geocode(self.gemini.http(), address).await {
                Ok((lat, lon)) => {
                    events.push(IntakeEvent::Field {
                        key: "location".to_string(),
                        value: format!("{lat:.4}, {lon:.4}"),
                    });
                    Some((lat, lon))
                }
                Err(_) => {
                    self.store.increment_followup(conversation_id);
                    events.push(IntakeEvent::Question {
                        text: "No pude encontrar esa dirección. ¿Podés darme la intersección más cercana?".to_string(),
                        conversation_id: conversation_id.to_string(),
                    });
                    None
                }
            }
        } else {
            self.store.increment_followup(conversation_id);
            events.push(IntakeEvent::Question {
                text: "¿Dónde estás? Decime la calle o activá el GPS.".to_string(),
                conversation_id: conversation_id.to_string(),
            });
            None
        }
    }
}

// ─── Tests ───────────────────────────────────────────────────────────────────

#[cfg(test)]
mod tests {
    use super::*;
    use crate::dtos::intake_dto::ImageInput;

    fn stub_service() -> IntakeService {
        IntakeService::new("test-key".to_string())
    }

    #[test]
    fn when_creating_conversation_should_store_message() {
        let svc = stub_service();
        let (msgs, _, count) = svc.store.get_or_create("c1", "hola", None, None);
        assert_eq!(1, msgs.len());
        assert_eq!(0, count);
    }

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

        if let Some(IntakeEvent::Complete { request }) = complete {
            assert_eq!("AB123CD", request.plate);
            assert_eq!("car", request.class);
        }
    }

    #[tokio::test]
    async fn when_gemini_returns_text_should_emit_question() {
        let svc = stub_service();
        let response = serde_json::json!({
            "candidates": [{
                "content": {
                    "parts": [{
                        "text": "¿Cuál es la patente de tu vehículo?"
                    }]
                }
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
            "candidates": [{
                "content": {
                    "parts": [{
                        "functionCall": {
                            "name": "extract_service_request",
                            "args": {
                                "plate": "AB123CD",
                                "class": "car"
                            }
                        }
                    }]
                }
            }]
        });
        let events = svc.parse_response(&response, "c1", None).await.unwrap();
        let question = events.iter().find(|e| matches!(e, IntakeEvent::Question { .. }));
        assert!(question.is_some(), "should ask for location");
    }

    #[tokio::test]
    async fn when_function_call_has_urgent_priority_should_set_priority() {
        let svc = stub_service();
        let response = serde_json::json!({
            "candidates": [{
                "content": {
                    "parts": [{
                        "functionCall": {
                            "name": "extract_service_request",
                            "args": {
                                "plate": "XY999ZZ",
                                "class": "car",
                                "priority": "urgent",
                                "summary": "Accidente en autopista"
                            }
                        }
                    }]
                }
            }]
        });
        let location = Some(LocationInput { lat: -34.6, lon: -58.4 });
        let events = svc.parse_response(&response, "c1", location).await.unwrap();
        let complete = events.iter().find(|e| matches!(e, IntakeEvent::Complete { .. }));
        assert!(complete.is_some());
        if let Some(IntakeEvent::Complete { request }) = complete {
            assert_eq!("urgent", request.priority);
        }
    }

    #[tokio::test]
    async fn when_function_call_missing_priority_should_default_to_normal() {
        let svc = stub_service();
        let response = serde_json::json!({
            "candidates": [{
                "content": {
                    "parts": [{
                        "functionCall": {
                            "name": "extract_service_request",
                            "args": {
                                "plate": "AB123CD",
                                "class": "car"
                            }
                        }
                    }]
                }
            }]
        });
        let location = Some(LocationInput { lat: -34.6, lon: -58.4 });
        let events = svc.parse_response(&response, "c1", location).await.unwrap();
        let complete = events.iter().find(|e| matches!(e, IntakeEvent::Complete { .. }));
        assert!(complete.is_some());
        if let Some(IntakeEvent::Complete { request }) = complete {
            assert_eq!("normal", request.priority);
        }
    }

    #[test]
    fn when_image_provided_should_add_inline_data_part() {
        let svc = stub_service();
        let img = ImageInput {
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
}

// End of File
