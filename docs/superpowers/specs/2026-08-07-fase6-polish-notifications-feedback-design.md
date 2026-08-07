# Fase 6: Intake polish, operator panel, notifications, feedback

Date: 2026-08-07
Status: approved
Branch: feat/fase6-polish-notifications-feedback

## Overview

Four interconnected improvements to Remo: polish the Gemini intake (urgency
detection + photo analysis), build a full operator panel, add in-app
notifications for offers, and create a non-generic feedback system with
conversational reviews and an anonymous suggestion wall.

---

## 1. Intake LLM improvements

### 1.1 Chat polish

- Retry on rate limit (429): wait 3 seconds, retry once automatically before
  showing error to user. Counter resets per conversation.
- Typing indicator while waiting for Gemini response (animated dots).
- Auto-scroll chat to bottom on new messages.
- Clear error state when user sends a new message.

### 1.2 Urgency detection

Gemini system prompt updated to detect urgency keywords: "accidente",
"choque", "fuego", "humo", "herido", "volcado", "autopista".

Tool definition gets a new field:
```
"priority": {
  "type": "STRING",
  "enum": ["normal", "urgent"],
  "description": "Set to urgent if the user mentions an accident, fire, injury, or highway situation"
}
```

Backend: `ServiceRequest` gains `priority: String` field (default "normal").
When `priority == "urgent"`, the dispatch is created with priority flag.
Frontend: urgent dispatches show a red badge in the dispatcher console.

### 1.3 Photo upload (Gemini Vision)

Frontend:
- New button in chat (camera icon) next to the voice button.
- Uses `<input type="file" accept="image/*" capture="environment">` for
  mobile camera or gallery.
- Image is converted to base64 and sent in the request body as
  `image: { mime_type: string, data: string }`.
- Preview thumbnail shown in the chat as a user message.

Backend:
- `IntakeRequest` gains optional `image: Option<ImageInput>` where
  `ImageInput { mime_type: String, data: String }`.
- When image is present, it is sent to Gemini as an `inline_data` part
  alongside the text part.
- Gemini can extract plate from photo, identify vehicle type, and describe
  the situation for the summary field.

Gemini API payload with image:
```json
{
  "contents": [{
    "role": "user",
    "parts": [
      { "text": "user message" },
      { "inline_data": { "mime_type": "image/jpeg", "data": "base64..." } }
    ]
  }]
}
```

No additional cost: images are part of the free Gemini 2.0 Flash tier.

---

## 2. Operator panel (MyServices)

### 2.1 Availability toggle

- New boolean column `available` in `tow_units` table (default true).
- `PUT /tow-units/:id/availability` endpoint: `{ "available": bool }`.
- Toggle switch in the operator header. Green = available, grey = off.
- When `available = false`, the matching service skips this unit.

Migration:
```sql
ALTER TABLE tow_units ADD COLUMN available BOOLEAN NOT NULL DEFAULT true;
```

### 2.2 Active service view

When the operator has an accepted offer / active dispatch:
- Full-screen map (Leaflet) showing:
  - Operator's live position (blue marker, updated via GPS watchPosition).
  - Incident location (red marker).
  - Straight line between both (dashed).
- Info card overlay with: vehicle plate, class, problem summary, distance.
- Navigation buttons:
  - "Ir con Google Maps": opens `https://www.google.com/maps/dir/?api=1&destination={lat},{lon}`
  - "Ir con Waze": opens `https://waze.com/ul?ll={lat},{lon}&navigate=yes`
- Status transition buttons: "En camino" -> "En sitio" -> "Completado".
  Each button calls `POST /dispatches/:id/transitions`.

### 2.3 Service history

- `GET /dispatches/my-history` endpoint: returns completed dispatches for the
  current operator, newest first. Includes review data (rating, tags) if
  available.
- UI: scrollable list of past services with date, plate, duration, and
  star rating received.

### 2.4 Statistics cards

Computed from history data on the frontend:
- Total services completed (count).
- Average response time (from offered_at to arrived status).
- Average rating (from reviews).
- Displayed as 3 cards at the top of the history section.

---

## 3. In-app notifications

### 3.1 Offer notification toast

- When SSE delivers a new offer event on `/offers/pending` stream, show a
  toast/banner at the top of the screen.
- Toast content: vehicle plate, approximate address or distance, urgency badge
  if priority=urgent.
- Two buttons inline: "Aceptar" / "Rechazar" (call existing offer respond
  endpoint).
- Toast auto-dismisses after 30 seconds (offer TTL) or on user action.

### 3.2 Notification sound

- Short beep using Web Audio API (OscillatorNode, 800Hz, 200ms).
- No external audio files needed.
- Double beep for urgent dispatches.
- Respects browser audio policy: first user interaction unlocks audio context.

### 3.3 Badge counter

- Red circle badge on the header bell icon showing count of pending offers.
- Updates in real-time via SSE stream.
- Clears when all offers are responded to or expired.

### 3.4 useNotifications hook

Encapsulate all notification logic in a reusable hook:
```typescript
function useNotifications() {
  // Connects to SSE, manages offer state, plays sound, shows toast
  // Returns: { pendingCount, offers, accept, reject, dismiss }
}
```
Future: this hook can be extended to register a Service Worker for real
push notifications without changing the UI components.

---

## 4. Feedback system

### 4.1 Conversational post-service review

When a dispatch transitions to "completed", the driver/user sees a chat
screen (reusing the same chat UI from intake) where Gemini conducts a
brief conversation:

System prompt for feedback:
```
Sos el asistente de feedback de Remo. El usuario acaba de usar el
servicio de grua. Preguntale como le fue en 2-3 mensajes cortos y
amigables. Extrae los datos usando la funcion extract_review.

Reglas:
- Empeza preguntando "Como te fue con la grua?"
- Si el usuario dice algo positivo, pedile que cuente que le gusto.
- Si dice algo negativo, pedile que cuente que se puede mejorar.
- Maximo 3 mensajes antes de llamar a la funcion.
- Se calido y breve. Espanol rioplatense.
```

Gemini tool definition for feedback:
```json
{
  "name": "extract_review",
  "parameters": {
    "sentiment": { "type": "STRING", "enum": ["positive", "neutral", "negative"] },
    "score": { "type": "INTEGER", "description": "1-10 score derived from conversation" },
    "tags": { "type": "ARRAY", "items": { "type": "STRING" }, "description": "Tags like puntual, amable, tardo, caro, profesional" },
    "summary": { "type": "STRING", "description": "One-line summary of the feedback" }
  }
}
```

Backend: new `POST /reviews` endpoint. Stores in `reviews` table.

### 4.2 Quick reaction cards

Alternative to the conversational review for users who prefer speed:
- Below the chat prompt, show tappable cards:
  "Llego volando" | "Muy copado" | "Me salvo" | "Todo perfecto" |
  "Tardo bastante" | "No me gusto el trato" | "Podria mejorar"
- Each card has a color (green/yellow/red family) and icon.
- User can tap multiple cards. Tapping submits directly as tags.
- If user taps cards without chatting, the review is created with those tags,
  a derived score (positive cards = 8, mixed = 5, negative = 3), and
  sentiment auto-derived from tag colors.
- Can be combined: chat first, then add reaction cards, or vice versa.

### 4.3 Anonymous suggestion wall

New page `/feedback` accessible from the main menu (all logged-in users).

Database table `suggestions`:
```sql
CREATE TABLE suggestions (
  id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
  user_id UUID NOT NULL REFERENCES users(id),
  category VARCHAR(50) NOT NULL DEFAULT 'general',
  message TEXT NOT NULL,
  votes INTEGER NOT NULL DEFAULT 0,
  created_at TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE TABLE suggestion_votes (
  suggestion_id UUID REFERENCES suggestions(id),
  user_id UUID REFERENCES users(id),
  PRIMARY KEY (suggestion_id, user_id)
);
```

Categories: "ux", "funcionalidad", "bug", "otro".

Endpoints:
- `POST /suggestions` — create a suggestion (voice or text).
- `GET /suggestions` — list all, sorted by votes desc. Paginated.
- `POST /suggestions/:id/vote` — "yo tambien" (+1). One vote per user.

Frontend:
- Feed-style layout showing suggestion cards with vote count, category badge,
  and time ago.
- "Yo tambien" button with count (like a lightweight upvote).
- Input at top: text field + voice button to post new suggestion.
- All suggestions are anonymous (username not shown, only "Usuario" label).
- User's own suggestions are subtly highlighted.

### 4.4 Dispatcher feedback dashboard

New tab "Opiniones" in the dispatcher console.

- **Mood gauge**: animated semicircle gauge showing overall sentiment
  (percentage of positive reviews in last 30 days). Green/yellow/red zones.
- **Trending tags**: horizontal bar chart of most frequent tags in last 30 days.
  Positive tags in green, negative in red.
- **Recent reviews**: scrollable list with score, tags, summary, and date.
  Clickable to see the full conversation.
- **Top suggestions**: the 5 most-voted suggestions from the wall.
- **Weekly trend**: simple sparkline showing average score per day (last 7 days).

Endpoints:
- `GET /reviews` — list reviews (dispatcher only). Supports `?days=30` filter.
- `GET /reviews/stats` — returns `{ avg_score, total, sentiment_breakdown, top_tags }`.
- `GET /suggestions?sort=votes&limit=5` — top voted suggestions.

### 4.5 Database: reviews table

```sql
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
```

---

## Data flow summary

```
User completes service
  -> Chat with Gemini (feedback mode) OR tap reaction cards
  -> extract_review function call OR derived from cards
  -> POST /reviews -> reviews table
  -> Dispatcher sees in Opiniones tab

Any user, any time
  -> /feedback page -> voice/text suggestion
  -> POST /suggestions -> suggestions table
  -> Other users vote "yo tambien"
  -> Dispatcher sees top suggestions

Operator gets offer
  -> SSE event -> useNotifications hook
  -> Toast + sound -> Accept/Reject inline
  -> Active service map with navigation
  -> Status transitions -> Completion triggers review for user
```

---

## Tech decisions

- Gemini 2.0 Flash for both intake improvements and feedback conversation
  (same API key, same free tier).
- Leaflet for operator map (already in the project).
- Web Audio API for notification sounds (no external files).
- SSE for real-time notifications (already exists for tracking).
- No new external services or paid APIs.
- All new tables use UUID primary keys (consistent with existing schema).

---

## Out of scope

- Push notifications via Service Worker (prepared but not implemented).
- Operator earnings/payment tracking.
- Admin moderation panel for suggestions.
- Multi-language support for feedback prompts.
