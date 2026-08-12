//! In-memory conversation state with TTL for multi-turn Gemini interactions.

use std::collections::HashMap;
use std::sync::Mutex;
use std::time::Instant;

use serde_json::Value;

use crate::dtos::intake_dto::{ImageInput, LocationInput};

const CONVERSATION_TTL_SECS: u64 = 300;

struct Entry {
    messages: Vec<Value>,
    location: Option<LocationInput>,
    partial: HashMap<String, Value>,
    photos: Vec<Value>,
    followup_count: usize,
    created: Instant,
}

/// Thread-safe store for active conversations with automatic TTL expiry.
pub struct ConversationStore {
    conversations: Mutex<HashMap<String, Entry>>,
}

impl Default for ConversationStore {
    fn default() -> Self {
        Self::new()
    }
}

impl ConversationStore {
    /// Creates an empty store.
    #[must_use]
    pub fn new() -> Self {
        Self {
            conversations: Mutex::new(HashMap::new()),
        }
    }

    /// Removes conversations older than the TTL.
    pub fn clean_expired(&self) {
        let Ok(mut convos) = self.conversations.lock() else { return };
        convos.retain(|_, entry| entry.created.elapsed().as_secs() < CONVERSATION_TTL_SECS);
    }

    /// Returns (messages, location, followup_count) for the conversation, creating it if needed.
    pub fn get_or_create(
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
            .or_insert_with(|| Entry {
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

    /// Returns accumulated partial fields for the conversation.
    #[must_use]
    pub fn get_partial(&self, conversation_id: &str) -> HashMap<String, Value> {
        let Ok(convos) = self.conversations.lock() else { return HashMap::new() };
        convos
            .get(conversation_id)
            .map(|e| e.partial.clone())
            .unwrap_or_default()
    }

    /// Increments the follow-up counter for the conversation.
    pub fn increment_followup(&self, conversation_id: &str) {
        let Ok(mut convos) = self.conversations.lock() else { return };
        if let Some(entry) = convos.get_mut(conversation_id) {
            entry.followup_count += 1;
        }
    }

    /// Appends a model message to the conversation history.
    pub fn store_assistant_message(&self, conversation_id: &str, content: &str) {
        let Ok(mut convos) = self.conversations.lock() else { return };
        if let Some(entry) = convos.get_mut(conversation_id) {
            entry.messages.push(serde_json::json!({
                "role": "model",
                "parts": [{ "text": content }],
            }));
        }
    }

    /// Stores a partial field extracted from a function call.
    pub fn store_partial(&self, conversation_id: &str, key: &str, value: &Value) {
        let Ok(mut convos) = self.conversations.lock() else { return };
        if let Some(entry) = convos.get_mut(conversation_id) {
            entry.partial.insert(key.to_string(), value.clone());
        }
    }

    /// Returns collected photos for this conversation.
    #[must_use]
    pub fn get_photos(&self, conversation_id: &str) -> Vec<Value> {
        let Ok(convos) = self.conversations.lock() else { return Vec::new() };
        convos
            .get(conversation_id)
            .map(|e| e.photos.clone())
            .unwrap_or_default()
    }

    /// Tags the most recent photo with a description and tags from the LLM.
    pub fn tag_last_photo(&self, conversation_id: &str, description: &str, tags: &[String]) {
        let Ok(mut convos) = self.conversations.lock() else { return };
        if let Some(entry) = convos.get_mut(conversation_id)
            && let Some(last) = entry.photos.last_mut()
            && let Some(obj) = last.as_object_mut()
        {
            obj.insert("description".to_string(), Value::String(description.to_string()));
            obj.insert("tags".to_string(), serde_json::json!(tags));
        }
    }
}

// End of File
