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

impl Entry {
    fn new(location: Option<LocationInput>) -> Self {
        Self {
            messages: Vec::new(),
            location,
            partial: HashMap::new(),
            photos: Vec::new(),
            followup_count: 0,
            created: Instant::now(),
        }
    }

    fn is_expired(&self) -> bool {
        self.created.elapsed().as_secs() >= CONVERSATION_TTL_SECS
    }

    fn update_location(&mut self, location: Option<LocationInput>) {
        match location {
            Some(loc) => self.location = Some(loc),
            None => {}
        }
    }

    fn build_user_parts(message: &str, image: &Option<ImageInput>) -> Vec<Value> {
        let text_part = serde_json::json!({ "text": message });
        match image {
            Some(img) => vec![
                text_part,
                serde_json::json!({
                    "inline_data": {
                        "mime_type": img.mime_type,
                        "data": img.data,
                    }
                }),
            ],
            None => vec![text_part],
        }
    }

    fn store_photo(&mut self, image: &Option<ImageInput>) {
        match image {
            Some(img) => {
                self.photos.push(serde_json::json!({
                    "mime_type": img.mime_type,
                    "data": img.data,
                }));
            }
            None => {}
        }
    }

    fn push_user_message(&mut self, message: &str, image: &Option<ImageInput>) {
        let parts = Self::build_user_parts(message, image);
        self.store_photo(image);
        self.messages.push(serde_json::json!({
            "role": "user",
            "parts": parts,
        }));
    }

    fn push_assistant_message(&mut self, content: &str) {
        self.messages.push(serde_json::json!({
            "role": "model",
            "parts": [{ "text": content }],
        }));
    }

    fn tag_last_photo(&mut self, description: &str, tags: &[String]) {
        let last = match self.photos.last_mut() {
            Some(p) => p,
            None => return,
        };
        let obj = match last.as_object_mut() {
            Some(o) => o,
            None => return,
        };
        obj.insert("description".to_string(), Value::String(description.to_string()));
        obj.insert("tags".to_string(), serde_json::json!(tags));
    }

    fn snapshot(&self) -> (Vec<Value>, Option<LocationInput>, usize) {
        (self.messages.clone(), self.location.clone(), self.followup_count)
    }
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
        convos.retain(|_, entry| !entry.is_expired());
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
            .or_insert_with(|| Entry::new(location.clone()));
        entry.update_location(location);
        entry.push_user_message(message, &image);
        entry.snapshot()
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
        let Some(entry) = convos.get_mut(conversation_id) else { return };
        entry.followup_count += 1;
    }

    /// Appends a model message to the conversation history.
    pub fn store_assistant_message(&self, conversation_id: &str, content: &str) {
        let Ok(mut convos) = self.conversations.lock() else { return };
        let Some(entry) = convos.get_mut(conversation_id) else { return };
        entry.push_assistant_message(content);
    }

    /// Stores a partial field extracted from a function call.
    pub fn store_partial(&self, conversation_id: &str, key: &str, value: &Value) {
        let Ok(mut convos) = self.conversations.lock() else { return };
        let Some(entry) = convos.get_mut(conversation_id) else { return };
        entry.partial.insert(key.to_string(), value.clone());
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
        let Some(entry) = convos.get_mut(conversation_id) else { return };
        entry.tag_last_photo(description, tags);
    }
}

// ─── Tests ───────────────────────────────────────────────────────────────────

/// Unit test cases
#[cfg(test)]
mod tests {
    use super::*;

    const STUB_CONVO_ID: &str = "convo-001";
    const STUB_MESSAGE: &str = "hola";
    const STUB_ASSISTANT_MSG: &str = "como te fue?";

    fn stub_location() -> LocationInput {
        LocationInput {
            lat: -34.6,
            lon: -58.4,
        }
    }

    fn stub_image() -> ImageInput {
        ImageInput {
            mime_type: "image/png".to_string(),
            data: "base64data".to_string(),
        }
    }

    // ── Entry ────────────────────────────────────────────────────────────────────

    /// Scenario:
    /// A new entry is created without location
    /// Expectation:
    /// All fields are at their defaults
    #[test]
    fn when_entry_new_without_location_should_have_defaults() {
        let entry = Entry::new(None);
        assert!(entry.messages.is_empty());
        assert!(entry.location.is_none());
        assert!(entry.partial.is_empty());
        assert!(entry.photos.is_empty());
        assert_eq!(0, entry.followup_count);
    }

    /// Scenario:
    /// A new entry is created with location
    /// Expectation:
    /// The location is stored
    #[test]
    fn when_entry_new_with_location_should_store_it() {
        let entry = Entry::new(Some(stub_location()));
        assert!(entry.location.is_some());
    }

    /// Scenario:
    /// update_location is called with Some
    /// Expectation:
    /// The location is updated
    #[test]
    fn when_update_location_with_some_should_update() {
        let mut entry = Entry::new(None);
        entry.update_location(Some(stub_location()));
        assert!(entry.location.is_some());
    }

    /// Scenario:
    /// update_location is called with None
    /// Expectation:
    /// The existing location is preserved
    #[test]
    fn when_update_location_with_none_should_preserve_existing() {
        let mut entry = Entry::new(Some(stub_location()));
        entry.update_location(None);
        assert!(entry.location.is_some());
    }

    /// Scenario:
    /// build_user_parts is called without an image
    /// Expectation:
    /// Only the text part is returned
    #[test]
    fn when_build_user_parts_without_image_should_return_text_only() {
        let parts = Entry::build_user_parts(STUB_MESSAGE, &None);
        assert_eq!(1, parts.len());
        assert_eq!(STUB_MESSAGE, parts[0]["text"].as_str().unwrap_or(""));
    }

    /// Scenario:
    /// build_user_parts is called with an image
    /// Expectation:
    /// Text and inline_data parts are returned
    #[test]
    fn when_build_user_parts_with_image_should_return_text_and_inline_data() {
        let parts = Entry::build_user_parts(STUB_MESSAGE, &Some(stub_image()));
        assert_eq!(2, parts.len());
        assert!(parts[1].get("inline_data").is_some());
    }

    /// Scenario:
    /// store_photo is called with an image
    /// Expectation:
    /// The photo is added to the photos vec
    #[test]
    fn when_store_photo_with_image_should_add_photo() {
        let mut entry = Entry::new(None);
        entry.store_photo(&Some(stub_image()));
        assert_eq!(1, entry.photos.len());
    }

    /// Scenario:
    /// store_photo is called without an image
    /// Expectation:
    /// The photos vec remains empty
    #[test]
    fn when_store_photo_without_image_should_not_add() {
        let mut entry = Entry::new(None);
        entry.store_photo(&None);
        assert!(entry.photos.is_empty());
    }

    /// Scenario:
    /// push_user_message is called
    /// Expectation:
    /// A user role message is added to messages
    #[test]
    fn when_push_user_message_should_add_user_role() {
        let mut entry = Entry::new(None);
        entry.push_user_message(STUB_MESSAGE, &None);
        assert_eq!(1, entry.messages.len());
        assert_eq!("user", entry.messages[0]["role"].as_str().unwrap_or(""));
    }

    /// Scenario:
    /// push_assistant_message is called
    /// Expectation:
    /// A model role message is added to messages
    #[test]
    fn when_push_assistant_message_should_add_model_role() {
        let mut entry = Entry::new(None);
        entry.push_assistant_message(STUB_ASSISTANT_MSG);
        assert_eq!(1, entry.messages.len());
        assert_eq!("model", entry.messages[0]["role"].as_str().unwrap_or(""));
    }

    /// Scenario:
    /// tag_last_photo is called with a photo present
    /// Expectation:
    /// Description and tags are added to the last photo
    #[test]
    fn when_tag_last_photo_with_photo_should_add_metadata() {
        let mut entry = Entry::new(None);
        entry.store_photo(&Some(stub_image()));
        entry.tag_last_photo("good", &["rapido".to_string()]);
        let last = entry.photos.last().unwrap();
        assert_eq!("good", last["description"].as_str().unwrap_or(""));
        assert_eq!(1, last["tags"].as_array().unwrap().len());
    }

    /// Scenario:
    /// tag_last_photo is called with no photos
    /// Expectation:
    /// Nothing happens (no panic)
    #[test]
    fn when_tag_last_photo_without_photos_should_noop() {
        let mut entry = Entry::new(None);
        entry.tag_last_photo("desc", &[]);
        assert!(entry.photos.is_empty());
    }

    /// Scenario:
    /// snapshot is called after adding a message
    /// Expectation:
    /// Returns cloned messages, location, and followup_count
    #[test]
    fn when_snapshot_should_return_current_state() {
        let mut entry = Entry::new(Some(stub_location()));
        entry.push_user_message(STUB_MESSAGE, &None);
        entry.followup_count = 2;
        let (msgs, loc, count) = entry.snapshot();
        assert_eq!(1, msgs.len());
        assert!(loc.is_some());
        assert_eq!(2, count);
    }

    // ── ConversationStore ────────────────────────────────────────────────────────

    /// Scenario:
    /// get_or_create is called for a new conversation
    /// Expectation:
    /// A new entry is created and the user message is stored
    #[test]
    fn when_get_or_create_new_convo_should_create_entry() {
        let store = ConversationStore::new();
        let (msgs, _, count) = store.get_or_create(STUB_CONVO_ID, STUB_MESSAGE, None, None);
        assert_eq!(1, msgs.len());
        assert_eq!(0, count);
    }

    /// Scenario:
    /// get_or_create is called twice for the same conversation
    /// Expectation:
    /// Both messages are accumulated
    #[test]
    fn when_get_or_create_existing_convo_should_accumulate() {
        let store = ConversationStore::new();
        store.get_or_create(STUB_CONVO_ID, "primero", None, None);
        let (msgs, _, _) = store.get_or_create(STUB_CONVO_ID, "segundo", None, None);
        assert_eq!(2, msgs.len());
    }

    /// Scenario:
    /// store_assistant_message is called for an existing conversation
    /// Expectation:
    /// The assistant message is appended
    #[test]
    fn when_store_assistant_message_should_append() {
        let store = ConversationStore::new();
        store.get_or_create(STUB_CONVO_ID, STUB_MESSAGE, None, None);
        store.store_assistant_message(STUB_CONVO_ID, STUB_ASSISTANT_MSG);
        let (msgs, _, _) = store.get_or_create(STUB_CONVO_ID, "otro", None, None);
        assert_eq!(3, msgs.len());
        assert_eq!("model", msgs[1]["role"].as_str().unwrap_or(""));
    }

    /// Scenario:
    /// increment_followup is called
    /// Expectation:
    /// The followup_count increases by 1
    #[test]
    fn when_increment_followup_should_increase_count() {
        let store = ConversationStore::new();
        store.get_or_create(STUB_CONVO_ID, STUB_MESSAGE, None, None);
        store.increment_followup(STUB_CONVO_ID);
        let (_, _, count) = store.get_or_create(STUB_CONVO_ID, "otro", None, None);
        assert_eq!(1, count);
    }

    /// Scenario:
    /// store_partial and get_partial are used
    /// Expectation:
    /// The partial field is stored and retrievable
    #[test]
    fn when_store_partial_should_be_retrievable() {
        let store = ConversationStore::new();
        store.get_or_create(STUB_CONVO_ID, STUB_MESSAGE, None, None);
        store.store_partial(STUB_CONVO_ID, "plate", &serde_json::json!("AB123CD"));
        let partial = store.get_partial(STUB_CONVO_ID);
        assert_eq!("AB123CD", partial["plate"].as_str().unwrap_or(""));
    }

    /// Scenario:
    /// get_partial is called for a non-existent conversation
    /// Expectation:
    /// An empty map is returned
    #[test]
    fn when_get_partial_unknown_convo_should_return_empty() {
        let store = ConversationStore::new();
        let partial = store.get_partial("unknown");
        assert!(partial.is_empty());
    }

    /// Scenario:
    /// get_or_create is called with an image
    /// Expectation:
    /// The photo is stored and retrievable
    #[test]
    fn when_get_or_create_with_image_should_store_photo() {
        let store = ConversationStore::new();
        store.get_or_create(STUB_CONVO_ID, STUB_MESSAGE, None, Some(stub_image()));
        let photos = store.get_photos(STUB_CONVO_ID);
        assert_eq!(1, photos.len());
    }

    /// Scenario:
    /// tag_last_photo is called via the store
    /// Expectation:
    /// The last photo gets tagged
    #[test]
    fn when_tag_last_photo_via_store_should_tag() {
        let store = ConversationStore::new();
        store.get_or_create(STUB_CONVO_ID, STUB_MESSAGE, None, Some(stub_image()));
        store.tag_last_photo(STUB_CONVO_ID, "daño", &["choque".to_string()]);
        let photos = store.get_photos(STUB_CONVO_ID);
        assert_eq!("daño", photos[0]["description"].as_str().unwrap_or(""));
    }
}

// End of File
