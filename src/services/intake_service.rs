//! Orchestrates Gemini API calls for conversational intake, parses function-call
//! responses, geocodes addresses via Georef, and produces SSE events.

use std::collections::HashMap;
use std::sync::Mutex;
use std::time::Instant;

use serde_json::Value;

use crate::core::errors::AppError;
use crate::dtos::intake_dto::{FeedbackEvent, ImageInput, IntakeEvent, IntakeRequest, LocationInput, ServiceRequest};

const GEMINI_MODEL: &str = "gemini-2.0-flash";
const GEMINI_API_URL: &str = "https://generativelanguage.googleapis.com/v1beta/models";
const MAX_FOLLOWUPS: usize = 2;
const CONVERSATION_TTL_SECS: u64 = 300;
const GEOREF_API_URL: &str = "https://apis.datos.gob.ar/georef/api/direcciones";

/// A conversation entry with message history and TTL.
struct ConversationEntry {
    messages: Vec<Value>,
    location: Option<LocationInput>,
    partial: HashMap<String, Value>,
    photos: Vec<Value>,
    followup_count: usize,
    created: Instant,
}

/// Orchestrates the Gemini API interaction for intake.
pub struct IntakeService {
    api_key: String,
    client: reqwest::Client,
    conversations: Mutex<HashMap<String, ConversationEntry>>,
}

impl IntakeService {
    /// Creates a new intake service with the given Gemini API key.
    #[must_use]
    pub fn new(api_key: String) -> Self {
        Self {
            api_key,
            client: reqwest::Client::new(),
            conversations: Mutex::new(HashMap::new()),
        }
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

    /// Processes a user message: calls Gemini, parses function calls, geocodes if needed.
    /// Returns the sequence of SSE events to emit.
    /// # Errors
    /// [`AppError::Internal`] if the Gemini API call or response parsing fails.
    pub async fn process(&self, request: IntakeRequest) -> Result<Vec<IntakeEvent>, AppError> {
        self.clean_expired();

        let conversation_id = request
            .conversation_id
            .clone()
            .unwrap_or_else(|| uuid::Uuid::new_v4().to_string());

        let (messages, location, followup_count) = self.get_or_create_conversation(
            &conversation_id,
            &request.message,
            request.location.clone(),
            request.image.clone(),
        );

        if followup_count > MAX_FOLLOWUPS {
            let partial = self.get_partial(&conversation_id);
            return Ok(vec![IntakeEvent::Error {
                fallback: true,
                partial: Some(serde_json::to_value(partial).unwrap_or_default()),
            }]);
        }

        let mut events = vec![IntakeEvent::Thinking {
            text: "Procesando...".to_string(),
        }];

        let response = self.call_gemini(&messages).await?;

        match self
            .parse_response(&response, &conversation_id, location)
            .await
        {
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

    fn clean_expired(&self) {
        let Ok(mut convos) = self.conversations.lock() else { return };
        convos.retain(|_, entry| entry.created.elapsed().as_secs() < CONVERSATION_TTL_SECS);
    }

    fn get_or_create_conversation(
        &self,
        conversation_id: &str,
        message: &str,
        location: Option<LocationInput>,
        image: Option<ImageInput>,
    ) -> (Vec<Value>, Option<LocationInput>, usize) {
        let Ok(mut convos) = self.conversations.lock() else {
            return (Vec::new(), None, 0);
        };
        let entry = convos
            .entry(conversation_id.to_string())
            .or_insert_with(|| ConversationEntry {
                messages: Vec::new(),
                location: location.clone(),
                partial: HashMap::new(),
                photos: Vec::new(),
                followup_count: 0,
                created: Instant::now(),
            });
        if location.is_some() {
            entry.location = location;
        }
        let mut parts = vec![serde_json::json!({ "text": message })];
        if let Some(ref img) = image {
            parts.push(serde_json::json!({
                "inline_data": {
                    "mime_type": img.mime_type,
                    "data": img.data,
                }
            }));
            // Store photo for later persistence in the dispatch
            entry.photos.push(serde_json::json!({
                "mime_type": img.mime_type,
                "data": img.data,
            }));
        }
        entry.messages.push(serde_json::json!({
            "role": "user",
            "parts": parts,
        }));
        let loc = entry.location.clone();
        let count = entry.followup_count;
        (entry.messages.clone(), loc, count)
    }

    fn get_partial(&self, conversation_id: &str) -> HashMap<String, Value> {
        let Ok(convos) = self.conversations.lock() else { return HashMap::new() };
        convos
            .get(conversation_id)
            .map(|e| e.partial.clone())
            .unwrap_or_default()
    }

    fn increment_followup(&self, conversation_id: &str) {
        let Ok(mut convos) = self.conversations.lock() else { return };
        if let Some(entry) = convos.get_mut(conversation_id) {
            entry.followup_count += 1;
        }
    }

    fn store_assistant_message(&self, conversation_id: &str, content: &str) {
        let Ok(mut convos) = self.conversations.lock() else { return };
        if let Some(entry) = convos.get_mut(conversation_id) {
            entry.messages.push(serde_json::json!({
                "role": "model",
                "parts": [{ "text": content }],
            }));
        }
    }

    fn store_partial(&self, conversation_id: &str, key: &str, value: &Value) {
        let Ok(mut convos) = self.conversations.lock() else { return };
        if let Some(entry) = convos.get_mut(conversation_id) {
            entry.partial.insert(key.to_string(), value.clone());
        }
    }

    /// Returns collected photos for this conversation.
    fn get_photos(&self, conversation_id: &str) -> Vec<Value> {
        let Ok(convos) = self.conversations.lock() else { return Vec::new() };
        convos
            .get(conversation_id)
            .map(|e| e.photos.clone())
            .unwrap_or_default()
    }

    /// Adds a description from the LLM to the most recent photo.
    fn tag_last_photo(&self, conversation_id: &str, description: &str, tags: &[String]) {
        let Ok(mut convos) = self.conversations.lock() else { return };
        if let Some(entry) = convos.get_mut(conversation_id)
            && let Some(last) = entry.photos.last_mut()
            && let Some(obj) = last.as_object_mut()
        {
            obj.insert("description".to_string(), Value::String(description.to_string()));
            obj.insert("tags".to_string(), serde_json::json!(tags));
        }
    }

    async fn call_gemini(&self, messages: &[Value]) -> Result<Value, AppError> {
        let url = format!(
            "{GEMINI_API_URL}/{GEMINI_MODEL}:generateContent?key={}",
            self.api_key
        );

        let body = serde_json::json!({
            "system_instruction": {
                "parts": [{ "text": Self::system_prompt() }]
            },
            "contents": messages,
            "tools": [Self::tool_definition()],
        });

        let mut attempt = 0u8;
        loop {
            let resp = self
                .client
                .post(&url)
                .header("content-type", "application/json")
                .json(&body)
                .send()
                .await
                .map_err(|e| AppError::Internal(format!("Gemini API request error: {e}")))?;

            if resp.status() == reqwest::StatusCode::TOO_MANY_REQUESTS {
                if attempt == 0 {
                    tracing::warn!("Gemini rate limit hit (429), retrying in 3s");
                    tokio::time::sleep(std::time::Duration::from_secs(3)).await;
                    attempt += 1;
                    continue;
                }
                return Err(AppError::Internal(
                    "rate_limit: Demasiadas solicitudes. Esperá un momento y volvé a intentar."
                        .to_string(),
                ));
            }

            if !resp.status().is_success() {
                let status = resp.status();
                let body = resp.text().await.unwrap_or_default();
                return Err(AppError::Internal(format!(
                    "Gemini API error {status}: {body}"
                )));
            }

            return resp
                .json::<Value>()
                .await
                .map_err(|e| AppError::Internal(format!("Gemini API parse error: {e}")));
        }
    }

    /// Parses a Gemini response into SSE events.
    /// Gemini returns `candidates[0].content.parts[]` where each part is either
    /// `{ "text": "..." }` or `{ "functionCall": { "name": "...", "args": {...} } }`.
    async fn parse_response(
        &self,
        response: &Value,
        conversation_id: &str,
        location: Option<LocationInput>,
    ) -> Result<Vec<IntakeEvent>, AppError> {
        let parts = response["candidates"][0]["content"]["parts"]
            .as_array()
            .ok_or_else(|| AppError::Internal("Gemini response missing parts".to_string()))?;

        let mut events = Vec::new();

        // Pre-scan: if Gemini returned describe_photo in ANY part, we must
        // handle only the photo description and ignore extract_service_request
        // in the same response. This prevents Gemini from skipping the photo
        // flow and jumping straight to the form.
        let has_describe_photo = parts.iter().any(|p| {
            p.get("functionCall")
                .and_then(|fc| fc["name"].as_str()) == Some("describe_photo")
        });

        for part in parts {
            if let Some(text) = part["text"].as_str() {
                // Gemini is asking a follow-up question
                let text = text.to_string();
                self.store_assistant_message(conversation_id, &text);
                self.increment_followup(conversation_id);
                events.push(IntakeEvent::Question {
                    text,
                    conversation_id: conversation_id.to_string(),
                });
            } else if let Some(fc) = part.get("functionCall") {
                let fn_name = fc["name"].as_str().unwrap_or("");
                match fn_name {
                "describe_photo" => {
                    let args = &fc["args"];
                    let description = args["description"].as_str().unwrap_or("").to_string();
                    let tags: Vec<String> = args["tags"]
                        .as_array()
                        .map(|arr| arr.iter().filter_map(|v| v.as_str().map(String::from)).collect())
                        .unwrap_or_default();
                    self.tag_last_photo(conversation_id, &description, &tags);
                    let reply = format!(
                        "Recibi tu foto. {}. ¿Cual es la patente de tu vehiculo?",
                        description
                    );
                    self.store_assistant_message(conversation_id, &reply);
                    self.increment_followup(conversation_id);
                    events.push(IntakeEvent::Question {
                        text: reply,
                        conversation_id: conversation_id.to_string(),
                    });
                }
                "extract_service_request" if has_describe_photo => {
                    // Gemini tried to extract AND describe in the same turn.
                    // We already responded with the photo description above;
                    // store partial data but don't complete — wait for the plate.
                    let args = &fc["args"];
                    let empty_map = serde_json::Map::new();
                    let fields = args.as_object().unwrap_or(&empty_map);
                    for (key, value) in fields {
                        self.store_partial(conversation_id, key, value);
                    }
                }
                "extract_service_request" => {
                    let args = &fc["args"];
                    let plate = args["plate"].as_str().unwrap_or("").to_string();

                    // Guard: don't complete without a plate — ask for it
                    if plate.is_empty() || plate.len() < 4 {
                        // Store whatever partial data we got
                        let empty_map = serde_json::Map::new();
                        let fields = args.as_object().unwrap_or(&empty_map);
                        for (key, value) in fields {
                            self.store_partial(conversation_id, key, value);
                        }
                        let reply = "Ya casi! Necesito la patente de tu vehiculo para completar la solicitud. ¿Cual es?".to_string();
                        self.store_assistant_message(conversation_id, &reply);
                        self.increment_followup(conversation_id);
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
                        self.store_partial(conversation_id, key, value);
                        events.push(IntakeEvent::Field {
                            key: key.clone(),
                            value: display,
                        });
                    }
                    let class = args["class"].as_str().unwrap_or("car").to_string();
                    let fuel = args["fuel"].as_str().unwrap_or("combustion").to_string();
                    let drivetrain = args["drivetrain"].as_str().unwrap_or("fwd").to_string();
                    let transmission =
                        args["transmission"].as_str().unwrap_or("manual").to_string();
                    let low_clearance = args["low_clearance"].as_bool().unwrap_or(false);
                    let summary = args["summary"].as_str().map(String::from);
                    let priority = args["priority"].as_str().unwrap_or("normal").to_string();

                    let (lat, lon) = match location {
                        Some(ref loc) => (loc.lat, loc.lon),
                        None => {
                            if let Some(address) = args["address"].as_str() {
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
                                    text: "¿Dónde estás? Decime la calle o activá el GPS."
                                        .to_string(),
                                    conversation_id: conversation_id.to_string(),
                                });
                                return Ok(events);
                            }
                        }
                    };

                    let photos = self.get_photos(conversation_id);
                    let photos_json = match photos.is_empty() {
                        true => None,
                        false => Some(Value::Array(photos)),
                    };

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
                }
                _ => {} // unknown function call — ignore
                } // match fn_name
            }
        }

        Ok(events)
    }

    fn feedback_system_prompt() -> &'static str {
        "Sos el asistente de feedback de Remo. El usuario acaba de usar el \
         servicio de grua. Preguntale como le fue en 2-3 mensajes cortos y \
         amigables. Extrae los datos usando la funcion extract_review.\n\n\
         Reglas:\n\
         - Empeza preguntando 'Como te fue con la grua?'\n\
         - Si dice algo positivo, pedile que cuente que le gusto.\n\
         - Si dice algo negativo, pedile que cuente que se puede mejorar.\n\
         - Maximo 3 mensajes antes de llamar a la funcion.\n\
         - Se calido y breve. Espanol rioplatense."
    }

    fn feedback_tool_definition() -> Value {
        serde_json::json!({
            "function_declarations": [{
                "name": "extract_review",
                "description": "Extracts structured review data from the feedback conversation.",
                "parameters": {
                    "type": "OBJECT",
                    "properties": {
                        "sentiment": { "type": "STRING", "enum": ["positive", "neutral", "negative"] },
                        "score": { "type": "INTEGER", "description": "1-10 score from conversation tone" },
                        "tags": { "type": "ARRAY", "items": { "type": "STRING" }, "description": "Tags: puntual, amable, tardo, caro, profesional, etc" },
                        "summary": { "type": "STRING", "description": "One-line summary of the feedback" }
                    },
                    "required": ["sentiment", "score", "tags", "summary"]
                }
            }]
        })
    }

    /// Processes a feedback message: calls Gemini with the feedback prompt,
    /// parses the extract_review function call.
    /// # Errors
    /// [`AppError::Internal`] if the Gemini API call or response parsing fails.
    pub async fn process_feedback(&self, request: IntakeRequest) -> Result<Vec<FeedbackEvent>, AppError> {
        self.clean_expired();

        let conversation_id = request
            .conversation_id
            .clone()
            .unwrap_or_else(|| uuid::Uuid::new_v4().to_string());

        let (messages, _, _) = self.get_or_create_conversation(
            &conversation_id,
            &request.message,
            None,
            None,
        );

        let response = self.call_gemini_feedback(&messages).await?;

        self.parse_feedback_response(&response, &conversation_id)
    }

    async fn call_gemini_feedback(&self, messages: &[Value]) -> Result<Value, AppError> {
        let url = format!(
            "{GEMINI_API_URL}/{GEMINI_MODEL}:generateContent?key={}",
            self.api_key
        );

        let body = serde_json::json!({
            "system_instruction": {
                "parts": [{ "text": Self::feedback_system_prompt() }]
            },
            "contents": messages,
            "tools": [Self::feedback_tool_definition()],
        });

        let mut attempt = 0u8;
        loop {
            let resp = self
                .client
                .post(&url)
                .header("content-type", "application/json")
                .json(&body)
                .send()
                .await
                .map_err(|e| AppError::Internal(format!("Gemini API request error: {e}")))?;

            if resp.status() == reqwest::StatusCode::TOO_MANY_REQUESTS {
                if attempt == 0 {
                    tracing::warn!("Gemini feedback rate limit hit (429), retrying in 3s");
                    tokio::time::sleep(std::time::Duration::from_secs(3)).await;
                    attempt += 1;
                    continue;
                }
                return Err(AppError::Internal(
                    "rate_limit: Demasiadas solicitudes. Esperá un momento.".to_string(),
                ));
            }

            if !resp.status().is_success() {
                let status = resp.status();
                let body = resp.text().await.unwrap_or_default();
                return Err(AppError::Internal(format!(
                    "Gemini API error {status}: {body}"
                )));
            }

            return resp
                .json::<Value>()
                .await
                .map_err(|e| AppError::Internal(format!("Gemini API parse error: {e}")));
        }
    }

    fn parse_feedback_response(
        &self,
        response: &Value,
        conversation_id: &str,
    ) -> Result<Vec<FeedbackEvent>, AppError> {
        let parts = response["candidates"][0]["content"]["parts"]
            .as_array()
            .ok_or_else(|| AppError::Internal("Gemini response missing parts".to_string()))?;

        let mut events = Vec::new();

        for part in parts {
            if let Some(text) = part["text"].as_str() {
                let text = text.to_string();
                self.store_assistant_message(conversation_id, &text);
                self.increment_followup(conversation_id);
                events.push(FeedbackEvent::Question {
                    text,
                    conversation_id: conversation_id.to_string(),
                });
            } else if let Some(fc) = part.get("functionCall")
                && fc["name"].as_str() == Some("extract_review")
            {
                    let args = &fc["args"];
                    let sentiment = args["sentiment"].as_str().unwrap_or("neutral").to_string();
                    let score = args["score"].as_i64().unwrap_or(5) as i32;
                    let tags = args["tags"]
                        .as_array()
                        .map(|arr| {
                            arr.iter()
                                .filter_map(|v| v.as_str().map(String::from))
                                .collect()
                        })
                        .unwrap_or_default();
                    let summary = args["summary"].as_str().unwrap_or("").to_string();

                    events.push(FeedbackEvent::ReviewComplete {
                        sentiment,
                        score,
                        tags,
                        summary,
                    });
            }
        }

        Ok(events)
    }

    /// Geocodes a street address using Argentina's Georef API.
    async fn geocode(&self, address: &str) -> Result<(f64, f64), AppError> {
        let resp = self
            .client
            .get(GEOREF_API_URL)
            .query(&[("direccion", address), ("max", "1")])
            .send()
            .await
            .map_err(|e| AppError::Internal(format!("Georef request error: {e}")))?;

        let json: Value = resp
            .json()
            .await
            .map_err(|e| AppError::Internal(format!("Georef parse error: {e}")))?;

        let first = json["direcciones"]
            .as_array()
            .and_then(|arr| arr.first())
            .ok_or_else(|| AppError::Internal("Georef: no results".to_string()))?;

        let lat = first["ubicacion"]["lat"]
            .as_f64()
            .ok_or_else(|| AppError::Internal("Georef: missing lat".to_string()))?;
        let lon = first["ubicacion"]["lon"]
            .as_f64()
            .ok_or_else(|| AppError::Internal("Georef: missing lon".to_string()))?;

        Ok((lat, lon))
    }
}

// ─── Tests ───────────────────────────────────────────────────────────────────

#[cfg(test)]
mod tests {
    use super::*;

    fn stub_service() -> IntakeService {
        IntakeService::new("test-key".to_string())
    }

    /// Scenario:
    /// Se crea una conversación nueva con un mensaje
    /// Expectation:
    /// El mensaje se almacena y el followup_count arranca en 0
    #[test]
    fn when_creating_conversation_should_store_message() {
        let svc = stub_service();
        let (msgs, _, count) = svc.get_or_create_conversation("c1", "hola", None, None);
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
        svc.get_or_create_conversation("c1", "msg1", None, None);
        svc.increment_followup("c1");
        svc.increment_followup("c1");
        svc.increment_followup("c1");
        let (_, _, count) = svc.get_or_create_conversation("c1", "msg2", None, None);
        assert_eq!(3, count);
    }

    #[tokio::test]
    async fn when_gemini_returns_function_call_should_emit_fields_and_complete() {
        let svc = stub_service();
        // Gemini response format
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
        let location = Some(LocationInput {
            lat: -34.6,
            lon: -58.4,
        });
        let events = svc
            .parse_response(&response, "c1", location)
            .await
            .unwrap();

        let complete = events
            .iter()
            .find(|e| matches!(e, IntakeEvent::Complete { .. }));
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
        let question = events
            .iter()
            .find(|e| matches!(e, IntakeEvent::Question { .. }));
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
        let (msgs, _, _) = svc.get_or_create_conversation("c2", "foto del auto", None, Some(img));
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
