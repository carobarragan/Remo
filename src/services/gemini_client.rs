//! HTTP client for the Gemini API with retry-on-429 logic.

use serde_json::Value;

use crate::core::errors::AppError;

const GEMINI_MODEL: &str = "gemini-2.0-flash";
const GEMINI_API_URL: &str = "https://generativelanguage.googleapis.com/v1beta/models";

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

    /// Calls Gemini with the given system prompt, messages, and tool definitions.
    /// Retries once on 429 (rate limit).
    /// # Errors
    /// [`AppError::Internal`] on network, rate-limit, or parse failure.
    pub async fn generate(
        &self,
        system_prompt: &str,
        messages: &[Value],
        tools: &Value,
    ) -> Result<Value, AppError> {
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

    /// Returns the inner HTTP client for other API calls (e.g. geocoding).
    #[must_use]
    pub fn http(&self) -> &reqwest::Client {
        &self.client
    }

    /// Extracts `candidates[0].content.parts[]` from a Gemini response.
    /// # Errors
    /// [`AppError::Internal`] if the response structure is missing parts.
    pub fn extract_parts(response: &Value) -> Result<&Vec<Value>, AppError> {
        response["candidates"][0]["content"]["parts"]
            .as_array()
            .ok_or_else(|| AppError::Internal("Gemini response missing parts".to_string()))
    }
}

// End of File
