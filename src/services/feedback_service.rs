//! Feedback conversation flow — collects post-service reviews via Gemini.

use serde_json::Value;

use crate::core::errors::AppError;
use crate::dtos::intake_dto::{FeedbackEvent, IntakeRequest};

use super::conversation_store::ConversationStore;
use super::gemini_client::GeminiClient;

/// Handles the post-service feedback conversation flow.
pub struct FeedbackService {
    gemini: GeminiClient,
    store: ConversationStore,
}

impl FeedbackService {
    /// Creates a new feedback service with the given Gemini API key.
    #[must_use]
    pub fn new(api_key: String) -> Self {
        Self {
            gemini: GeminiClient::new(api_key),
            store: ConversationStore::new(),
        }
    }

    /// Processes a feedback message and returns SSE events.
    /// # Errors
    /// [`AppError::Internal`] if the Gemini API call or response parsing fails.
    pub async fn process(&self, request: IntakeRequest) -> Result<Vec<FeedbackEvent>, AppError> {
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

        let response = self
            .gemini
            .generate(Self::system_prompt(), &messages, &Self::tool_definition())
            .await?;

        self.parse_response(&response, &conversation_id)
    }

    fn system_prompt() -> &'static str {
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

    fn tool_definition() -> Value {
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

    fn parse_response(
        &self,
        response: &Value,
        conversation_id: &str,
    ) -> Result<Vec<FeedbackEvent>, AppError> {
        let parts = GeminiClient::extract_parts(response)?;
        let mut events = Vec::new();

        for part in parts {
            if let Some(text) = part["text"].as_str() {
                let text = text.to_string();
                self.store.store_assistant_message(conversation_id, &text);
                self.store.increment_followup(conversation_id);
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
}

// End of File
