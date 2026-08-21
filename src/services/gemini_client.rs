//! src/services/gemini_client.rs
//! HTTP client for the Gemini API with retry-on-429 logic.

use std::sync::Arc;

use async_trait::async_trait;
use serde_json::Value;
use tracing::{debug, error, info, warn};

use crate::core::errors::AppError;

const GEMINI_MODEL: &str = "gemini-3.6-flash";
const GEMINI_API_URL: &str = "https://generativelanguage.googleapis.com/v1beta/models";

/// Business logic for calling the Gemini generative AI API.
#[cfg_attr(test, mockall::automock)]
#[async_trait]
pub trait GeminiClientTrait: Send + Sync {
    /// Calls Gemini with the given system prompt, messages, and tool definitions.
    /// Retries once on 429 (rate limit).
    /// # Errors
    /// [`AppError::Internal`] on network, rate-limit, or parse failure.
    async fn generate(
        &self,
        system_prompt: &str,
        messages: &[Value],
        tools: &Value,
    ) -> Result<Value, AppError>;
}

/// DI alias for the router state.
pub type DynGeminiClient = Arc<dyn GeminiClientTrait + Send + Sync>;

/// HTTP client for the Gemini generative AI API.
pub struct GeminiClient {
    api_key: String,
    client: reqwest::Client,
}

impl GeminiClient {
    /// Creates a new client with the given API key.
    #[must_use]
    pub fn new(api_key: String) -> Self {
        Self {
            api_key,
            client: reqwest::Client::new(),
        }
    }
}

#[async_trait]
impl GeminiClientTrait for GeminiClient {
    async fn generate(
        &self,
        system_prompt: &str,
        messages: &[Value],
        tools: &Value,
    ) -> Result<Value, AppError> {
        info!("gemini_generate - start model={GEMINI_MODEL}");
        let url = format!(
            "{GEMINI_API_URL}/{GEMINI_MODEL}:generateContent?key={}",
            self.api_key
        );

        let body = serde_json::json!({
            "system_instruction": {
                "parts": [{ "text": system_prompt }]
            },
            "contents": messages,
            "tools": [tools],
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
                .map_err(|e| {
                    error!("gemini_generate - request error: {e}");
                    AppError::Internal(format!("Gemini API request error: {e}"))
                })?;

            match resp.status() {
                status if status == reqwest::StatusCode::TOO_MANY_REQUESTS
                    || status == reqwest::StatusCode::INTERNAL_SERVER_ERROR
                    || status == reqwest::StatusCode::SERVICE_UNAVAILABLE =>
                {
                    match attempt {
                        0 => {
                            warn!("gemini_generate - transient {status}, retrying in 3s");
                            tokio::time::sleep(std::time::Duration::from_secs(3)).await;
                            attempt += 1;
                            continue;
                        }
                        _ => {
                            error!("gemini_generate - transient {status} after retry");
                            return Err(AppError::Internal(format!(
                                "Gemini API error {status} after retry. Intentá de nuevo en unos segundos."
                            )));
                        }
                    }
                }
                status if !status.is_success() => {
                    let body = resp.text().await.unwrap_or_default();
                    error!("gemini_generate - API error {status}: {body}");
                    return Err(AppError::Internal(format!(
                        "Gemini API error {status}: {body}"
                    )));
                }
                _ => {
                    debug!("gemini_generate - success");
                    return resp
                        .json::<Value>()
                        .await
                        .map_err(|e| {
                            error!("gemini_generate - parse error: {e}");
                            AppError::Internal(format!("Gemini API parse error: {e}"))
                        });
                }
            }
        }
    }
}

/// Extracts `candidates[0].content.parts[]` from a Gemini response.
/// # Errors
/// [`AppError::Internal`] if the response structure is missing parts.
pub fn extract_parts(response: &Value) -> Result<&Vec<Value>, AppError> {
    response["candidates"][0]["content"]["parts"]
        .as_array()
        .ok_or_else(|| AppError::Internal("Gemini response missing parts".to_string()))
}

// End of File
