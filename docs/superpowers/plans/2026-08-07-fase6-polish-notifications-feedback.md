# Fase 6: Intake Polish, Operator Panel, Notifications, Feedback

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Polish the Gemini intake (retry, urgency, photo), build a full operator panel with map/navigation/history, add in-app notifications for offers, and create a conversational feedback system with anonymous suggestion wall.

**Architecture:** Four independent feature groups sharing the existing Axum + React stack. New DB tables for reviews and suggestions. Gemini reused for feedback conversations. SSE reused for real-time notifications. Leaflet reused for operator map.

**Tech Stack:** Rust/Axum, PostgreSQL, sqlx, React/TypeScript, Leaflet, Gemini 2.0 Flash API, Web Audio API, Web Speech API

## Global Constraints

- Rust edition 2021, axum 0.7, sqlx with compile-time checks off (runtime queries)
- All IDs are UUID v4 via `gen_random_uuid()` in Postgres
- Existing pattern: trait-based repositories with `Dyn*` type aliases (`Arc<dyn Trait>`)
- Frontend: React 18, Vite, no CSS framework (plain CSS in `styles.css`)
- All API routes under `/api/v1`, auth via JWT Bearer token
- Gemini API key from `GEMINI_API_KEY` env var (free tier)
- Commits follow `type: description` convention

---

### Task 1: Intake polish — retry, urgency, photo (backend)

**Files:**
- Modify: `src/services/intake_service.rs`
- Modify: `src/dtos/intake_dto.rs`

**Interfaces:**
- Consumes: existing `IntakeService::process()`, `IntakeRequest`, `IntakeEvent`, `ServiceRequest`
- Produces: updated `IntakeRequest` with `image: Option<ImageInput>`, updated `ServiceRequest` with `priority: String`, auto-retry on 429

- [ ] **Step 1: Add ImageInput and priority to DTOs**

In `src/dtos/intake_dto.rs`, add the image input struct and priority field:

```rust
/// Base64-encoded image from the user's camera/gallery.
#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct ImageInput {
    /// MIME type (e.g. "image/jpeg").
    pub mime_type: String,
    /// Base64-encoded image data.
    pub data: String,
}
```

Add `image: Option<ImageInput>` to `IntakeRequest`.
Add `priority: String` to `ServiceRequest` (default `"normal"`).

- [ ] **Step 2: Update Gemini tool definition with priority field**

In `src/services/intake_service.rs`, update `tool_definition()` to add:

```rust
"priority": {
    "type": "STRING",
    "enum": ["normal", "urgent"],
    "description": "Set to urgent if user mentions accident, fire, injury, or highway"
}
```

- [ ] **Step 3: Update system prompt for urgency detection**

In `intake_service.rs`, add to the system prompt:

```
- Si el usuario menciona accidente, choque, fuego, humo, herido, volcado
  o autopista, seteá priority a 'urgent'. Si no, usá 'normal'.
```

- [ ] **Step 4: Add auto-retry on 429 in call_gemini**

In `call_gemini()`, when receiving a 429, wait 3 seconds and retry once:

```rust
if resp.status() == reqwest::StatusCode::TOO_MANY_REQUESTS {
    tracing::warn!("Gemini rate limit hit, retrying in 3s...");
    tokio::time::sleep(std::time::Duration::from_secs(3)).await;
    // Retry the request once
    let resp = self.client.post(&url)
        .header("content-type", "application/json")
        .json(&body)
        .send()
        .await
        .map_err(|e| AppError::Internal(format!("Gemini retry error: {e}")))?;
    if !resp.status().is_success() {
        let status = resp.status();
        let body_text = resp.text().await.unwrap_or_default();
        return Err(AppError::Internal(format!("Gemini API error after retry {status}: {body_text}")));
    }
    return resp.json::<Value>().await
        .map_err(|e| AppError::Internal(format!("Gemini parse error: {e}")));
}
```

- [ ] **Step 5: Support image in Gemini request**

In `get_or_create_conversation()`, accept `image: Option<ImageInput>` parameter. When image is present, build the user message parts with both text and inline_data:

```rust
let mut parts = vec![serde_json::json!({ "text": message })];
if let Some(ref img) = image {
    parts.push(serde_json::json!({
        "inline_data": {
            "mime_type": img.mime_type,
            "data": img.data,
        }
    }));
}
entry.messages.push(serde_json::json!({
    "role": "user",
    "parts": parts,
}));
```

Update `process()` to pass `request.image` through.

- [ ] **Step 6: Parse priority from function call response**

In `parse_response()`, extract priority from args:

```rust
let priority = args["priority"].as_str().unwrap_or("normal").to_string();
```

Include it in the `ServiceRequest` construction.

- [ ] **Step 7: Run tests**

Run: `cargo test --lib intake`
Expected: all existing intake tests pass + new priority field has default "normal".

- [ ] **Step 8: Commit**

```bash
git add src/services/intake_service.rs src/dtos/intake_dto.rs
git commit -m "feat: intake retry on 429, urgency detection, photo support"
```

---

### Task 2: Intake polish — frontend (photo, retry UX)

**Files:**
- Modify: `web/src/pages/RequestTow.tsx`
- Modify: `web/src/api.ts`
- Modify: `web/src/styles.css`

**Interfaces:**
- Consumes: updated `IntakeMessage` with `image` field from api.ts
- Produces: photo upload button in chat, auto-scroll, typing indicator

- [ ] **Step 1: Add image field to IntakeMessage in api.ts**

```typescript
export interface IntakeMessage {
  message: string;
  location: { lat: number; lon: number } | null;
  conversation_id: string | null;
  image?: { mime_type: string; data: string };
}
```

- [ ] **Step 2: Add photo button component in RequestTow.tsx**

Add a file input ref and handler next to the voice button:

```typescript
const fileRef = useRef<HTMLInputElement>(null);

function handlePhoto(e: React.ChangeEvent<HTMLInputElement>) {
  const file = e.target.files?.[0];
  if (!file) return;
  const reader = new FileReader();
  reader.onload = () => {
    const base64 = (reader.result as string).split(",")[1];
    setPendingImage({ mime_type: file.type, data: base64 });
    // Show preview
    setMessages((prev) => [...prev, {
      role: "user",
      text: "[Foto enviada]",
      imageUrl: URL.createObjectURL(file),
    }]);
  };
  reader.readAsDataURL(file);
}
```

Render the camera button:

```tsx
<button type="button" className="photo-btn" onClick={() => fileRef.current?.click()} disabled={processing}>
  <svg width="24" height="24" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2">
    <path d="M23 19a2 2 0 0 1-2 2H3a2 2 0 0 1-2-2V8a2 2 0 0 1 2-2h4l2-3h6l2 3h4a2 2 0 0 1 2 2z"/>
    <circle cx="12" cy="13" r="4"/>
  </svg>
</button>
<input ref={fileRef} type="file" accept="image/*" capture="environment" hidden onChange={handlePhoto} />
```

- [ ] **Step 3: Pass image in sendMessage**

Update `sendMessage()` to include `pendingImage` in the `intakeRequest` call, then clear it after sending.

- [ ] **Step 4: Add auto-scroll to chat**

```typescript
const messagesEndRef = useRef<HTMLDivElement>(null);
useEffect(() => {
  messagesEndRef.current?.scrollIntoView({ behavior: "smooth" });
}, [messages, processing]);
```

Add `<div ref={messagesEndRef} />` at the end of `.rq-messages`.

- [ ] **Step 5: Add CSS for photo button and image preview**

```css
.photo-btn { background: none; border: none; color: var(--text2); cursor: pointer; padding: .5rem; }
.photo-btn:hover { color: var(--accent); }
.rq-msg__img { max-width: 200px; border-radius: 8px; margin-top: .5rem; }
```

- [ ] **Step 6: Verify in browser**

Open `/request`, attach a photo, send with a message. Confirm photo appears as preview and Gemini receives it.

- [ ] **Step 7: Commit**

```bash
git add web/src/pages/RequestTow.tsx web/src/api.ts web/src/styles.css
git commit -m "feat: intake photo upload, auto-scroll, typing indicator"
```

---

### Task 3: Operator availability toggle (backend)

**Files:**
- Create: `migrations/20260807_add_available_and_reviews.sql` (reference only, run manually)
- Modify: `src/models/tow_unit_models.rs`
- Modify: `src/repositories/tow_unit_repository.rs`
- Modify: `src/services/tow_unit_service.rs`
- Modify: `src/controllers/tow_unit_controller.rs`
- Modify: `src/services/matching_service.rs`
- Modify: `src/constant/constants.rs`

**Interfaces:**
- Consumes: `TowUnit` model, `TowUnitRepository` trait, `TowUnitService` trait
- Produces: `PUT /tow-units/:id/availability` endpoint, `available` field on `TowUnit`, matching filters by `available=true`

- [ ] **Step 1: SQL migration (run manually)**

```sql
ALTER TABLE tow_units ADD COLUMN available BOOLEAN NOT NULL DEFAULT true;

CREATE TABLE reviews (
  id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
  dispatch_id UUID NOT NULL REFERENCES dispatches(id),
  user_id UUID NOT NULL REFERENCES users(id),
  unit_id UUID REFERENCES tow_units(id),
  sentiment VARCHAR(20) NOT NULL DEFAULT 'neutral',
  score INTEGER NOT NULL CHECK (score BETWEEN 1 AND 10),
  tags TEXT[] NOT NULL DEFAULT '{}',
  summary TEXT,
  conversation JSONB,
  created_at TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE TABLE suggestions (
  id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
  user_id UUID NOT NULL REFERENCES users(id),
  category VARCHAR(50) NOT NULL DEFAULT 'general',
  message TEXT NOT NULL,
  votes INTEGER NOT NULL DEFAULT 0,
  created_at TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE TABLE suggestion_votes (
  suggestion_id UUID NOT NULL REFERENCES suggestions(id),
  user_id UUID NOT NULL REFERENCES users(id),
  PRIMARY KEY (suggestion_id, user_id)
);
```

Run: `psql -U remo -d remo -f migrations/20260807_add_available_and_reviews.sql`

- [ ] **Step 2: Add `available` field to TowUnit model**

In `src/models/tow_unit_models.rs`, add to `TowUnit`:

```rust
/// Whether the operator is accepting offers.
pub available: bool,
```

- [ ] **Step 3: Add repository methods**

In `src/repositories/tow_unit_repository.rs`, add to the trait:

```rust
/// Updates the availability flag for a tow unit.
async fn set_available(&self, id: Uuid, available: bool) -> Result<(), AppError>;
```

Implementation:

```rust
async fn set_available(&self, id: Uuid, available: bool) -> Result<(), AppError> {
    sqlx::query("UPDATE tow_units SET available = $1, dttm_updated = now() WHERE id = $2")
        .bind(available)
        .bind(id)
        .execute(&self.pool)
        .await
        .map_err(|e| AppError::Database(format!("set_available: {e}")))?;
    Ok(())
}
```

- [ ] **Step 4: Add service method**

In `src/services/tow_unit_service.rs`, add to the trait and implementation:

```rust
async fn set_available(&self, id: Uuid, available: bool) -> Result<(), AppError>;
```

- [ ] **Step 5: Add controller endpoint**

In `src/controllers/tow_unit_controller.rs`, add:

```rust
async fn set_availability(
    State(state): State<TowUnitState>,
    Path(id): Path<Uuid>,
    Json(body): Json<AvailabilityBody>,
) -> Result<StatusCode, AppError> {
    state.service.set_available(id, body.available).await?;
    Ok(StatusCode::NO_CONTENT)
}
```

Add route constant `PATH_TOW_UNIT_AVAILABILITY` = `"/tow-units/:id/availability"` in constants.rs.
Register as `.route(PATH_TOW_UNIT_AVAILABILITY, put(set_availability))`.

- [ ] **Step 6: Filter matching by available=true**

In `src/services/matching_service.rs`, where `find_available()` is called, the SQL already filters by status. Update `find_available()` in the repository to also filter `AND available = true`.

- [ ] **Step 7: Run tests**

Run: `cargo test`
Expected: all pass.

- [ ] **Step 8: Commit**

```bash
git add src/models/tow_unit_models.rs src/repositories/tow_unit_repository.rs \
  src/services/tow_unit_service.rs src/controllers/tow_unit_controller.rs \
  src/services/matching_service.rs src/constant/constants.rs
git commit -m "feat: operator availability toggle + filter matching"
```

---

### Task 4: Reviews and suggestions backend

**Files:**
- Create: `src/models/review_models.rs`
- Create: `src/repositories/review_repository.rs`
- Create: `src/services/review_service.rs`
- Create: `src/controllers/review_controller.rs`
- Create: `src/dtos/review_dto.rs`
- Modify: `src/models/mod.rs`
- Modify: `src/repositories/mod.rs`
- Modify: `src/services/mod.rs`
- Modify: `src/controllers/mod.rs`
- Modify: `src/dtos/mod.rs`
- Modify: `src/constant/constants.rs`
- Modify: `src/core/wiring.rs`
- Modify: `src/main.rs`

**Interfaces:**
- Consumes: `dispatches` and `users` tables via foreign keys
- Produces: `POST /reviews`, `GET /reviews`, `GET /reviews/stats`, `POST /suggestions`, `GET /suggestions`, `POST /suggestions/:id/vote`

- [ ] **Step 1: Create review models**

`src/models/review_models.rs`:

```rust
use chrono::{DateTime, Utc};
use sqlx::FromRow;
use uuid::Uuid;

#[derive(Debug, Clone, FromRow)]
pub struct Review {
    pub id: Uuid,
    pub dispatch_id: Uuid,
    pub user_id: Uuid,
    pub unit_id: Option<Uuid>,
    pub sentiment: String,
    pub score: i32,
    pub tags: Vec<String>,
    pub summary: Option<String>,
    pub conversation: Option<serde_json::Value>,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Clone, FromRow)]
pub struct Suggestion {
    pub id: Uuid,
    pub user_id: Uuid,
    pub category: String,
    pub message: String,
    pub votes: i32,
    pub created_at: DateTime<Utc>,
}
```

- [ ] **Step 2: Create review DTOs**

`src/dtos/review_dto.rs`:

```rust
use serde::{Deserialize, Serialize};
use uuid::Uuid;

#[derive(Debug, Deserialize)]
pub struct CreateReviewBody {
    pub dispatch_id: Uuid,
    pub unit_id: Option<Uuid>,
    pub sentiment: String,
    pub score: i32,
    pub tags: Vec<String>,
    pub summary: Option<String>,
    pub conversation: Option<serde_json::Value>,
}

#[derive(Debug, Serialize)]
pub struct ReviewResponse {
    pub id: Uuid,
    pub dispatch_id: Uuid,
    pub sentiment: String,
    pub score: i32,
    pub tags: Vec<String>,
    pub summary: Option<String>,
    pub created_at: String,
}

#[derive(Debug, Serialize)]
pub struct ReviewStats {
    pub avg_score: f64,
    pub total: i64,
    pub positive: i64,
    pub neutral: i64,
    pub negative: i64,
    pub top_tags: Vec<TagCount>,
}

#[derive(Debug, Serialize)]
pub struct TagCount {
    pub tag: String,
    pub count: i64,
}

#[derive(Debug, Deserialize)]
pub struct CreateSuggestionBody {
    pub category: String,
    pub message: String,
}

#[derive(Debug, Serialize)]
pub struct SuggestionResponse {
    pub id: Uuid,
    pub category: String,
    pub message: String,
    pub votes: i32,
    pub created_at: String,
    pub voted_by_me: bool,
}
```

- [ ] **Step 3: Create review repository**

`src/repositories/review_repository.rs` with trait `ReviewRepository`:

```rust
#[async_trait]
pub trait ReviewRepository: Send + Sync {
    async fn create_review(&self, user_id: Uuid, body: &CreateReviewBody) -> Result<Review, AppError>;
    async fn list_reviews(&self, days: Option<i32>) -> Result<Vec<Review>, AppError>;
    async fn review_stats(&self, days: i32) -> Result<ReviewStats, AppError>;
    async fn create_suggestion(&self, user_id: Uuid, body: &CreateSuggestionBody) -> Result<Suggestion, AppError>;
    async fn list_suggestions(&self, sort: &str, limit: i64) -> Result<Vec<Suggestion>, AppError>;
    async fn vote_suggestion(&self, suggestion_id: Uuid, user_id: Uuid) -> Result<(), AppError>;
    async fn user_voted_suggestions(&self, user_id: Uuid) -> Result<Vec<Uuid>, AppError>;
}
```

Implement `PgReviewRepository` with SQL queries for each method. The `review_stats` query uses:
```sql
SELECT
  COALESCE(AVG(score)::float, 0) as avg_score,
  COUNT(*) as total,
  COUNT(*) FILTER (WHERE sentiment = 'positive') as positive,
  COUNT(*) FILTER (WHERE sentiment = 'neutral') as neutral,
  COUNT(*) FILTER (WHERE sentiment = 'negative') as negative
FROM reviews
WHERE created_at > now() - ($1 || ' days')::interval
```

For top_tags, use `unnest(tags)` with `GROUP BY` and `ORDER BY count DESC LIMIT 10`.

For `vote_suggestion`, use `INSERT INTO suggestion_votes ... ON CONFLICT DO NOTHING` and then `UPDATE suggestions SET votes = votes + 1`.

- [ ] **Step 4: Create review service**

`src/services/review_service.rs`: thin wrapper delegating to repository. Type alias `pub type DynReviewService = Arc<dyn ReviewService>`.

- [ ] **Step 5: Create review controller**

`src/controllers/review_controller.rs` with routes:
- `POST /reviews` — auth required, creates review with `user_id` from token
- `GET /reviews` — auth required (dispatcher), optional `?days=30` query param
- `GET /reviews/stats` — auth required (dispatcher), optional `?days=30`
- `POST /suggestions` — auth required, creates suggestion
- `GET /suggestions` — auth required, optional `?sort=votes&limit=20`
- `POST /suggestions/:id/vote` — auth required, one vote per user

Add route constants to `constants.rs`:
```rust
pub const PATH_REVIEWS: &str = "/reviews";
pub const PATH_REVIEWS_STATS: &str = "/reviews/stats";
pub const PATH_SUGGESTIONS: &str = "/suggestions";
pub const PATH_SUGGESTION_VOTE: &str = "/suggestions/:id/vote";
```

- [ ] **Step 6: Wire into main.rs**

In `wiring.rs`, add `build_review_service()`. In `main.rs`, create the review state, merge the router.

- [ ] **Step 7: Register modules in mod.rs files**

Add `pub mod review_models;` to `src/models/mod.rs`.
Add `pub mod review_repository;` to `src/repositories/mod.rs`.
Add `pub mod review_service;` to `src/services/mod.rs`.
Add `pub mod review_controller;` to `src/controllers/mod.rs`.
Add `pub mod review_dto;` to `src/dtos/mod.rs`.

- [ ] **Step 8: Run tests**

Run: `cargo check && cargo test`
Expected: compiles and all tests pass.

- [ ] **Step 9: Commit**

```bash
git add src/models/review_models.rs src/repositories/review_repository.rs \
  src/services/review_service.rs src/controllers/review_controller.rs \
  src/dtos/review_dto.rs src/models/mod.rs src/repositories/mod.rs \
  src/services/mod.rs src/controllers/mod.rs src/dtos/mod.rs \
  src/constant/constants.rs src/core/wiring.rs src/main.rs
git commit -m "feat: reviews and suggestions backend (CRUD + stats + voting)"
```

---

### Task 5: Feedback conversation with Gemini

**Files:**
- Modify: `src/services/intake_service.rs`
- Modify: `src/dtos/intake_dto.rs`
- Modify: `src/controllers/intake_controller.rs`
- Modify: `src/constant/constants.rs`

**Interfaces:**
- Consumes: `IntakeService` (reusing Gemini infrastructure)
- Produces: `POST /feedback-chat` SSE endpoint that conducts review conversation

- [ ] **Step 1: Add feedback system prompt and tool definition**

In `intake_service.rs`, add:

```rust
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
```

- [ ] **Step 2: Add process_feedback method**

Similar to `process()` but uses `feedback_system_prompt()` and `feedback_tool_definition()`. Returns `FeedbackEvent` variants: `Question`, `ReviewComplete { sentiment, score, tags, summary }`, `Error`.

Add `FeedbackEvent` enum to `intake_dto.rs`:

```rust
#[derive(Debug, Clone, Serialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum FeedbackEvent {
    Question { text: String, conversation_id: String },
    ReviewComplete { sentiment: String, score: i32, tags: Vec<String>, summary: String },
    Error { message: String },
}
```

- [ ] **Step 3: Add feedback endpoint**

In `intake_controller.rs`, add `POST /feedback-chat` route:

```rust
async fn feedback_chat(
    State(state): State<IntakeState>,
    Json(request): Json<IntakeRequest>,
) -> Result<Sse<impl Stream<Item = Result<Event, Infallible>>>, AppError> {
    // Same pattern as intake() but calls process_feedback()
}
```

Add `PATH_FEEDBACK_CHAT: &str = "/feedback-chat"` to constants.

- [ ] **Step 4: Run tests**

Run: `cargo check && cargo test`

- [ ] **Step 5: Commit**

```bash
git add src/services/intake_service.rs src/dtos/intake_dto.rs \
  src/controllers/intake_controller.rs src/constant/constants.rs
git commit -m "feat: feedback conversation endpoint with Gemini"
```

---

### Task 6: Operator panel frontend (MyServices rewrite)

**Files:**
- Modify: `web/src/pages/MyServices.tsx`
- Modify: `web/src/api.ts`
- Modify: `web/src/styles.css`
- Modify: `web/src/i18n.tsx`

**Interfaces:**
- Consumes: `PUT /tow-units/:id/availability`, `GET /dispatches/my-history`, existing offer endpoints
- Produces: full operator panel with availability toggle, active service map, history, stats

- [ ] **Step 1: Add API functions**

In `api.ts`, add:

```typescript
export async function setAvailability(unitId: string, available: boolean): Promise<void> {
  await req<void>(`/tow-units/${unitId}/availability`, {
    method: "PUT",
    headers: { "content-type": "application/json", ...authHeaders() },
    body: JSON.stringify({ available }),
  });
}

export interface HistoryEntry {
  id: string;
  vehicle_plate: string;
  status: string;
  incident_lat: number | null;
  incident_lon: number | null;
  created_at: string;
  completed_at: string | null;
  review_score: number | null;
  review_tags: string[];
}

export async function fetchMyHistory(): Promise<HistoryEntry[]> {
  return req<HistoryEntry[]>("/dispatches/my-history", {
    method: "GET",
    headers: { ...authHeaders() },
  });
}
```

- [ ] **Step 2: Add availability toggle to header**

In `MyServices.tsx`, add a switch at the top:

```tsx
const [available, setAvailable] = useState(true);

async function toggleAvailability() {
  const next = !available;
  setAvailable(next);
  await setAvailability(unitId, next);
}

// Render:
<div className="ms-availability">
  <span>{available ? "Disponible" : "No disponible"}</span>
  <button className={`ms-toggle ${available ? "ms-toggle--on" : ""}`} onClick={toggleAvailability}>
    <span className="ms-toggle__dot" />
  </button>
</div>
```

- [ ] **Step 3: Add active service map**

When the operator has accepted an offer, show a Leaflet map with:
- Blue marker: operator position (from `navigator.geolocation.watchPosition`)
- Red marker: incident location (from accepted offer's `incident_lat/lon`)
- Navigation buttons opening Google Maps / Waze URLs

```tsx
function openNavigation(lat: number, lon: number, app: "google" | "waze") {
  const url = app === "google"
    ? `https://www.google.com/maps/dir/?api=1&destination=${lat},${lon}`
    : `https://waze.com/ul?ll=${lat},${lon}&navigate=yes`;
  window.open(url, "_blank");
}
```

- [ ] **Step 4: Add status transition buttons**

When service is active, show buttons for "En camino" -> "En sitio" -> "Completado", calling `transitionDispatch()` from api.ts.

- [ ] **Step 5: Add history section**

Below the active service, show a list of completed dispatches with date, plate, duration, and review score. Use `fetchMyHistory()`.

- [ ] **Step 6: Add statistics cards**

Three cards at top of history: total services, avg response time, avg rating. Computed from history data.

- [ ] **Step 7: Add CSS for operator panel**

```css
.ms-availability { display: flex; align-items: center; gap: 1rem; }
.ms-toggle { width: 48px; height: 26px; border-radius: 13px; background: var(--bg3); border: none; cursor: pointer; position: relative; transition: background .2s; }
.ms-toggle--on { background: #22c55e; }
.ms-toggle__dot { width: 22px; height: 22px; border-radius: 50%; background: white; position: absolute; top: 2px; left: 2px; transition: transform .2s; }
.ms-toggle--on .ms-toggle__dot { transform: translateX(22px); }
.ms-nav-btns { display: flex; gap: .5rem; }
.ms-nav-btn { padding: .5rem 1rem; border-radius: 8px; border: none; cursor: pointer; font-weight: 600; }
.ms-nav-btn--google { background: #4285f4; color: white; }
.ms-nav-btn--waze { background: #33ccff; color: white; }
.ms-stats { display: grid; grid-template-columns: repeat(3, 1fr); gap: 1rem; margin: 2rem 0; }
.ms-stat-card { background: var(--bg2); border-radius: 12px; padding: 1.5rem; text-align: center; }
.ms-stat-value { font-size: 2rem; font-weight: 700; color: var(--accent); }
.ms-stat-label { font-size: .75rem; text-transform: uppercase; color: var(--text2); }
```

- [ ] **Step 8: Verify in browser**

Log in as tow_operator, check availability toggle, history, and stats render.

- [ ] **Step 9: Commit**

```bash
git add web/src/pages/MyServices.tsx web/src/api.ts web/src/styles.css web/src/i18n.tsx
git commit -m "feat: operator panel with availability, map, navigation, history, stats"
```

---

### Task 7: In-app notifications (useNotifications hook)

**Files:**
- Create: `web/src/hooks/useNotifications.ts`
- Modify: `web/src/pages/MyServices.tsx`
- Modify: `web/src/components/Header.tsx`
- Modify: `web/src/styles.css`

**Interfaces:**
- Consumes: existing SSE + polling for offers, `respondToOffer()` from api.ts
- Produces: `useNotifications()` hook returning `{ pendingCount, offers, accept, reject }`, toast with sound, badge in header

- [ ] **Step 1: Create useNotifications hook**

`web/src/hooks/useNotifications.ts`:

```typescript
import { useState, useEffect, useRef, useCallback } from "react";
import { fetchPendingOffers, respondToOffer, type PendingOffer } from "../api";

const POLL_MS = 3_000;

function playBeep(urgent = false) {
  try {
    const ctx = new AudioContext();
    const osc = ctx.createOscillator();
    const gain = ctx.createGain();
    osc.frequency.value = urgent ? 1000 : 800;
    gain.gain.value = 0.15;
    osc.connect(gain).connect(ctx.destination);
    osc.start();
    osc.stop(ctx.currentTime + 0.15);
    if (urgent) {
      // double beep
      const osc2 = ctx.createOscillator();
      osc2.frequency.value = 1000;
      osc2.connect(gain);
      osc2.start(ctx.currentTime + 0.25);
      osc2.stop(ctx.currentTime + 0.4);
    }
    setTimeout(() => ctx.close(), 600);
  } catch { /* audio not available */ }
}

export function useNotifications() {
  const [offers, setOffers] = useState<PendingOffer[]>([]);
  const knownIds = useRef<Set<string>>(new Set());

  const load = useCallback(async () => {
    try {
      const data = await fetchPendingOffers();
      const hasNew = data.some((o) => !knownIds.current.has(o.offer_id));
      if (hasNew && knownIds.current.size > 0) {
        playBeep();
        if (navigator.vibrate) navigator.vibrate([200, 100, 200]);
      }
      knownIds.current = new Set(data.map((o) => o.offer_id));
      setOffers(data);
    } catch { /* silent */ }
  }, []);

  useEffect(() => {
    load();
    const id = setInterval(load, POLL_MS);
    return () => clearInterval(id);
  }, [load]);

  const accept = async (offerId: string) => {
    await respondToOffer(offerId, "accept");
    setOffers((prev) => prev.filter((o) => o.offer_id !== offerId));
  };

  const reject = async (offerId: string) => {
    await respondToOffer(offerId, "reject");
    setOffers((prev) => prev.filter((o) => o.offer_id !== offerId));
  };

  return { offers, pendingCount: offers.length, accept, reject };
}
```

- [ ] **Step 2: Add badge to Header**

In `Header.tsx`, accept optional `badgeCount` prop. Render a red circle with the count:

```tsx
{badgeCount > 0 && <span className="header-badge">{badgeCount}</span>}
```

- [ ] **Step 3: Integrate hook into MyServices**

Replace the existing polling logic in `MyServices.tsx` with `useNotifications()`. Pass `pendingCount` to `Header`.

- [ ] **Step 4: Add notification CSS**

```css
.header-badge { background: #ef4444; color: white; font-size: .7rem; font-weight: 700; border-radius: 50%; width: 20px; height: 20px; display: flex; align-items: center; justify-content: center; position: absolute; top: -4px; right: -4px; }
```

- [ ] **Step 5: Verify**

Log in as operator, create a dispatch from another tab, verify beep + badge appears.

- [ ] **Step 6: Commit**

```bash
git add web/src/hooks/useNotifications.ts web/src/pages/MyServices.tsx \
  web/src/components/Header.tsx web/src/styles.css
git commit -m "feat: in-app notifications with sound, badge, useNotifications hook"
```

---

### Task 8: Feedback frontend (conversational review + reaction cards + suggestion wall)

**Files:**
- Create: `web/src/pages/Feedback.tsx`
- Create: `web/src/components/ReactionCards.tsx`
- Create: `web/src/components/ReviewChat.tsx`
- Create: `web/src/components/MoodGauge.tsx`
- Modify: `web/src/api.ts`
- Modify: `web/src/App.tsx`
- Modify: `web/src/styles.css`
- Modify: `web/src/i18n.tsx`

**Interfaces:**
- Consumes: `POST /feedback-chat` (SSE), `POST /reviews`, `POST /suggestions`, `GET /suggestions`, `POST /suggestions/:id/vote`, `GET /reviews/stats`
- Produces: `/feedback` page with suggestion wall, review chat triggered post-service, dispatcher feedback dashboard tab

- [ ] **Step 1: Add API functions for feedback**

In `api.ts`:

```typescript
export interface CreateReviewBody {
  dispatch_id: string;
  unit_id?: string;
  sentiment: string;
  score: number;
  tags: string[];
  summary?: string;
  conversation?: any;
}

export async function createReview(body: CreateReviewBody): Promise<void> {
  await req<void>("/reviews", {
    method: "POST",
    headers: { "content-type": "application/json", ...authHeaders() },
    body: JSON.stringify(body),
  });
}

export interface SuggestionResponse {
  id: string; category: string; message: string; votes: number;
  created_at: string; voted_by_me: boolean;
}

export async function fetchSuggestions(): Promise<SuggestionResponse[]> {
  return req<SuggestionResponse[]>("/suggestions?sort=votes&limit=50", {
    method: "GET", headers: { ...authHeaders() },
  });
}

export async function createSuggestion(category: string, message: string): Promise<void> {
  await req<void>("/suggestions", {
    method: "POST",
    headers: { "content-type": "application/json", ...authHeaders() },
    body: JSON.stringify({ category, message }),
  });
}

export async function voteSuggestion(id: string): Promise<void> {
  await req<void>(`/suggestions/${id}/vote`, {
    method: "POST", headers: { ...authHeaders() },
  });
}

export interface ReviewStatsResponse {
  avg_score: number; total: number;
  positive: number; neutral: number; negative: number;
  top_tags: { tag: string; count: number }[];
}

export async function fetchReviewStats(days?: number): Promise<ReviewStatsResponse> {
  const q = days ? `?days=${days}` : "";
  return req<ReviewStatsResponse>(`/reviews/stats${q}`, {
    method: "GET", headers: { ...authHeaders() },
  });
}

export async function feedbackChat(
  msg: IntakeMessage,
  onEvent: (event: any) => void
): Promise<void> {
  // Same pattern as intakeRequest but POST /feedback-chat
  const res = await fetch(`${BASE}/feedback-chat`, {
    method: "POST",
    headers: { "content-type": "application/json", ...authHeaders() },
    body: JSON.stringify(msg),
  });
  // SSE reader same as intakeRequest
  if (!res.ok) { onEvent({ type: "error", message: "Error" }); return; }
  const reader = res.body?.getReader();
  if (!reader) { onEvent({ type: "error", message: "Error" }); return; }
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
        try { onEvent(JSON.parse(line.slice(6))); } catch {}
      }
    }
  }
}
```

- [ ] **Step 2: Create ReactionCards component**

`web/src/components/ReactionCards.tsx`:

```tsx
const REACTIONS = [
  { label: "Llego volando", color: "#22c55e", icon: "rocket" },
  { label: "Muy copado", color: "#22c55e", icon: "thumbsup" },
  { label: "Me salvo", color: "#22c55e", icon: "heart" },
  { label: "Todo perfecto", color: "#22c55e", icon: "star" },
  { label: "Tardo bastante", color: "#f59e0b", icon: "clock" },
  { label: "No me gusto el trato", color: "#ef4444", icon: "frown" },
  { label: "Podria mejorar", color: "#f59e0b", icon: "tool" },
];

interface Props {
  selected: string[];
  onToggle: (label: string) => void;
}

export default function ReactionCards({ selected, onToggle }: Props) {
  return (
    <div className="reaction-cards">
      {REACTIONS.map((r) => (
        <button
          key={r.label}
          className={`reaction-card ${selected.includes(r.label) ? "reaction-card--active" : ""}`}
          style={{ "--card-color": r.color } as React.CSSProperties}
          onClick={() => onToggle(r.label)}
        >
          {r.label}
        </button>
      ))}
    </div>
  );
}
```

- [ ] **Step 3: Create ReviewChat component**

`web/src/components/ReviewChat.tsx`:

Reuses the same chat UI pattern from intake. Calls `feedbackChat()` SSE endpoint. When `review_complete` event arrives, calls `createReview()` with the extracted data.

Shows ReactionCards below the chat. User can combine chat + cards. Submit button saves the review.

- [ ] **Step 4: Create Feedback page (suggestion wall)**

`web/src/pages/Feedback.tsx`:

- Top: input field + VoiceInput to post suggestions with category selector
- Feed of suggestion cards sorted by votes
- Each card shows message, category badge, vote count, "Yo tambien" button
- Calls `fetchSuggestions()`, `createSuggestion()`, `voteSuggestion()`

- [ ] **Step 5: Create MoodGauge component**

`web/src/components/MoodGauge.tsx`:

SVG semicircle gauge showing percentage of positive reviews. Animated on load. Green (>70%), yellow (40-70%), red (<40%).

- [ ] **Step 6: Add dispatcher feedback tab in Console**

In `Console.tsx`, add an "Opiniones" tab with:
- MoodGauge component
- Top tags bar chart (simple CSS bars)
- Top 5 suggestions from the wall
- Recent reviews list

- [ ] **Step 7: Add routes in App.tsx**

```tsx
import Feedback from "./pages/Feedback";

<Route path="/feedback" element={<RoleGuard roles={["driver", "tow_operator", "dispatcher"]}><Feedback /></RoleGuard>} />
```

- [ ] **Step 8: Add CSS for feedback components**

```css
.reaction-cards { display: flex; flex-wrap: wrap; gap: .5rem; margin: 1rem 0; }
.reaction-card { padding: .5rem 1rem; border-radius: 20px; border: 2px solid var(--bg3); background: none; color: var(--text1); cursor: pointer; font-size: .85rem; transition: all .2s; }
.reaction-card--active { border-color: var(--card-color); background: var(--card-color); color: white; }
.suggestion-card { background: var(--bg2); border-radius: 12px; padding: 1rem; margin-bottom: .75rem; }
.suggestion-votes { display: flex; align-items: center; gap: .5rem; }
.suggestion-vote-btn { background: none; border: 1px solid var(--bg3); border-radius: 8px; padding: .25rem .75rem; cursor: pointer; color: var(--text2); }
.suggestion-vote-btn--voted { border-color: var(--accent); color: var(--accent); }
.mood-gauge { width: 200px; height: 100px; margin: 0 auto; }
```

- [ ] **Step 9: Add i18n keys**

In `i18n.tsx`, add keys for feedback section labels.

- [ ] **Step 10: Verify in browser**

- Post-service: complete a dispatch, verify review chat appears
- `/feedback`: post a suggestion, verify it appears, vote on it
- Console "Opiniones" tab: verify gauge and top suggestions render

- [ ] **Step 11: Commit**

```bash
git add web/src/pages/Feedback.tsx web/src/components/ReactionCards.tsx \
  web/src/components/ReviewChat.tsx web/src/components/MoodGauge.tsx \
  web/src/api.ts web/src/App.tsx web/src/pages/Console.tsx \
  web/src/pages/MyServices.tsx web/src/styles.css web/src/i18n.tsx
git commit -m "feat: feedback UI with conversational review, reaction cards, suggestion wall, mood gauge"
```

---

### Task 9: Dispatch history endpoint for operator

**Files:**
- Modify: `src/controllers/dispatch_controller.rs`
- Modify: `src/services/dispatch_service.rs`
- Modify: `src/repositories/dispatch_repository.rs`
- Modify: `src/constant/constants.rs`

**Interfaces:**
- Consumes: `dispatches` table, `reviews` table, auth token (operator user_id)
- Produces: `GET /dispatches/my-history` returning completed dispatches with review data

- [ ] **Step 1: Add repository method**

In `dispatch_repository.rs`, add:

```rust
async fn find_by_operator(&self, operator_user_id: Uuid) -> Result<Vec<Dispatch>, AppError>;
```

SQL:
```sql
SELECT d.* FROM dispatches d
JOIN tow_units tu ON tu.id = d.assigned_unit_id
WHERE tu.operator_user_id = $1 AND d.status = 'completed'
ORDER BY d.dttm_updated DESC
LIMIT 100
```

- [ ] **Step 2: Add service method**

In `dispatch_service.rs`: delegate to repository.

- [ ] **Step 3: Add controller endpoint**

Route: `GET /dispatches/my-history`, extracts user_id from auth token.

Add `PATH_DISPATCHES_MY_HISTORY: &str = "/dispatches/my-history"` to constants.

- [ ] **Step 4: Run tests**

Run: `cargo check && cargo test`

- [ ] **Step 5: Commit**

```bash
git add src/controllers/dispatch_controller.rs src/services/dispatch_service.rs \
  src/repositories/dispatch_repository.rs src/constant/constants.rs
git commit -m "feat: GET /dispatches/my-history for operator service history"
```
