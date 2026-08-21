# Driver App Redesign — Design Spec

**Date**: 2026-08-21
**Sub-project**: 1 of 4 (Driver App)
**Branch**: main

---

## 1. Overview

Redesign the driver-facing frontend from a single monolithic `RequestTow.tsx` (874 lines) into 6 focused page components following the mobile-first mockups. The driver flow becomes a linear journey through dedicated routes, connected by a shared `DriverContext`.

**Current state**: Driver lands on `/request` which mixes chat, form fallback, candidates, tracking, and confirmation in one file.

**Target state**: 6 dedicated routes, each ~150-220 lines, with clear single responsibility.

## 2. Auth Decision

Keep email OTP auth (already working, secure). Add vehicle association post-login. The home screen shows "Hola {name}" with the user's associated vehicle, matching the mockup aesthetic without changing the auth flow.

## 3. Architecture

### 3.1 Routing

All routes protected with `RoleGuard` for `driver` role:

```
/home             -> DriverHome.tsx
/request/chat     -> DriverChat.tsx
/request/search   -> DriverSearch.tsx
/tracking/:id     -> DriverTracking.tsx
/delivery/:id     -> DriverDelivery.tsx
/review/:id       -> DriverReview.tsx
```

`RequestTow.tsx` remains temporarily as fallback for dispatchers using `/request` directly. Deprecated after sub-project 3 (Console redesign).

### 3.2 DriverContext

A React Context wrapping all driver routes. Responsibilities:

- Stores active dispatch (`DispatchResponse | null`) and user's vehicle
- On mount, calls `GET /dispatches/my-active` to recover in-progress dispatch
- If active dispatch exists, redirects to the correct screen based on status:
  - `requested` / `offered` -> `/request/search`
  - `assigned` / `on_route` / `on_site` -> `/tracking/:id`
  - `towing` / `delivered` -> `/delivery/:id`
  - `entered_shop` / `exited_shop` -> `/review/:id`
- Provides `setDispatch()` for child pages to update state on transitions
- Provides `vehicle` and `setVehicle()` for the user's default vehicle

### 3.3 State Flow

```
DriverHome          DriverChat          DriverSearch
[Pedir grua] -----> [Chat + intake] --> [createDispatch] -->
                    [quick replies]     [poll offers]
                    [confirm]           [grua acepta]
                                              |
                                              v
DriverReview  <---- DriverDelivery <--- DriverTracking
[stars+tags]        [codigo 4 dig]      [mapa en vivo]
[cost summary]      [fotos gruista]     [ETA + barra]
[enviar -> /home]   [timeline]          [info gruista]
```

## 4. Page Components

### 4.1 DriverHome

**Route**: `/home`
**Purpose**: Driver landing page — greeting, vehicle, quick actions, history.

**UI elements**:
- Greeting: "Hola {name}" (name from JWT claims or `/auth/me`)
- "Necesitas una grua?" headline
- Vehicle card: "{make} {year} . {plate} . {fuel} . {transmission}" + CAMBIAR button
- If no vehicle associated: inline form to add one (plate, class, fuel, transmission)
- CTA "Pedir grua ahora" -> navigates to `/request/chat`
- CTA "Hablar con Remo" -> navigates to `/request/chat` in freeform mode
- SOS button (top-right corner)
- "Servicios anteriores" section: list of completed dispatches (location, date, tow type, cost)

**Data sources**:
- `GET /vehicles/mine` (new) — user's associated vehicles
- `GET /dispatches/my-history` (exists) — completed dispatches
- `DriverContext` — active dispatch check on mount

**Estimated size**: ~150 lines

### 4.2 DriverChat

**Route**: `/request/chat`
**Purpose**: Conversational AI intake — the user describes their problem via chat.

**UI elements**:
- Header: "Asistente Remo" + "EN LINEA" indicator + SOS button
- Initial assistant bubble: "Hola {name}. Te ubico en {location}. Que le paso al {vehicle}?"
- Quick reply buttons: "Se apago y no arranca", "Rueda pinchada", "Tuve un choque", "Otra cosa"
- Chat bubbles (user right, assistant left) — streaming from intake API
- Input bar (bottom): text field + camera button + send button
- Photo upload via camera button (compress + base64, existing logic)
- When intake completes, action buttons: "Pedir la grua" / "Cuanto sale?"
- On confirm: calls `createDispatch`, stores in context, navigates to `/request/search`

**Data sources**:
- `intakeRequest` streaming (exists) — conversational AI
- `createDispatch` (exists) — create the dispatch
- `DriverContext` — vehicle and location
- GPS geolocation (existing logic)

**No backend changes needed.**

**Estimated size**: ~200 lines

### 4.3 DriverSearch

**Route**: `/request/search`
**Purpose**: Show dispatch search progress — which tow operators were notified and their status.

**UI elements**:
- Header: "PEDIDO #{number}" + SOS button
- Status indicator: "BUSCANDO GRUA" (pulsing green dot)
- Large title: "Avisamos a {N} gruas cerca tuyo"
- Subtitle: "Normalmente una acepta en menos de 3 minutos."
- List of notified operators/companies with status each:
  - AVISADA (pending)
  - VIENDO LA OFERTA (viewing)
- "MIENTRAS TANTO" section: contextual safety tip
- "Hablar con un operador" button (links to dispatcher chat)
- "Estoy en peligro . SOS" red button
- "Cancelar pedido" link
- Polls every 5s. When a tow operator accepts -> navigate to `/tracking/:id`

**Error states** (from mockups):
- All tow trucks busy: "Las 6 gruas cercanas estan ocupadas" + "Ampliar a 60 km" option
- "Hablar con un operador" + "Avisame cuando haya una"

**Data sources**:
- `GET /dispatches/:id/offers/status` (new) — offers with operator name and status
- `fetchDispatch` polling (exists) — detect when status changes to `assigned`

**Backend new**:
- `GET /dispatches/:id/offers/status` — returns list of `{ operator_name: String, company_name: Option<String>, status: String (pending/viewing/accepted/rejected/expired) }`
- Alternative: extend existing `GET /dispatches/:id/offers` to include operator/company name

**Estimated size**: ~180 lines

### 4.4 DriverTracking

**Route**: `/tracking/:id`
**Purpose**: Live tracking of the assigned tow truck.

**UI elements**:
- Header: "+ CHAT" button (return to chat) + SOS button
- Live map (top half) — Leaflet, tow truck position via SSE, incident marker
- Status with colored dot: "EN CAMINO" / "EN SITIO"
- Large ETA: "12 minutos para que llegue"
- 3-step progress bar: ASIGNADA -> EN CAMINO -> EN SITIO (active step in orange)
- Tow operator card: name, tow type, plate, call button + message button
- Destination section: "Taller Sur, Chascomus" + CAMBIAR button
- "Compartir viaje con alguien" button
- Polls dispatch status every 5s. When status -> `on_site`/`delivered` -> navigate to `/delivery/:id`

**Data sources**:
- `fetchDispatch` polling (exists)
- SSE fleet positions (exists, `fleetPositionsUrl`) — filter by `assigned_unit_id`
- Dispatch response fields (need additions, see below)

**Backend modify**:
- Add to `DispatchResponse`: `assigned_operator_name: Option<String>`, `assigned_unit_tow_type: Option<String>`
- `assigned_unit_plate` already exists

**Estimated size**: ~200 lines

### 4.5 DriverDelivery

**Route**: `/delivery/:id`
**Purpose**: Handoff between driver and tow operator — delivery code and pre-load photos.

**UI elements — "LA GRUA LLEGO" (on_site)**:
- Status: "LA GRUA LLEGO" (orange dot)
- Large title: "{operator_name} esta en el lugar"
- Delivery code 4 digits, huge monospace: **4 7 1 9**
- Instruction: "Decile este numero al gruero antes de que cargue el auto."
- "FOTOS ANTES DE CARGAR" section: grid of 4 thumbnails (uploaded by tow operator, visible to driver)
- Buttons: "Llamar a {name}" + SOS

**UI elements — "EN TRASLADO" (towing)**:
- Status: "EN TRASLADO" (green dot)
- Large KPI: "{N} km hasta el taller"
- Vertical timeline:
  - Filled square: "Cargado en {origin}" — {time} (completed)
  - Empty square: "Llegada a {destination}" — ESTIMADO {time} (pending)
- Shop card: name, address, hours
- Buttons: "Compartir viaje" + "Chat"
- When status -> `entered_shop`/`exited_shop` -> navigate to `/review/:id`

**Data sources**:
- `fetchDispatch` polling (exists) — status, location, photos
- `DriverContext` — dispatch data

**Backend new**:
- `delivery_code` column in `dispatch` table — 4-digit random code, generated on dispatch creation
- Add `delivery_code` to `DispatchResponse` (visible only to dispatch owner and assigned operator)
- Photos already supported — tow operator uploads via existing photo endpoints

**Estimated size**: ~220 lines

### 4.6 DriverReview

**Route**: `/review/:id`
**Purpose**: Rate the tow operator and show cost summary.

**UI elements**:
- Status: "SERVICIO TERMINADO" (green dot)
- Large title: "Tu auto esta en el taller"
- Review card:
  - Operator avatar/photo
  - "Como estuvo {name}?"
  - 5 selectable stars
  - Quick tags (toggleable): "Llego rapido", "Cuido el auto", "Muy amable"
- "DETALLE DEL SERVICIO" section:
  - Traslado {N} km — ${amount}
  - Cubre {insurance} — -${coverage}
  - **Pagas — ${user_pays}**
- Primary button: "Enviar"
- Link: "Descargar comprobante"
- On submit: `createReview` + navigate to `/home`

**Data sources**:
- `fetchDispatch` (exists) — dispatch details
- `createReview` (exists) — POST /reviews with score + tags

**Backend — V1 vs V2**:
- V1: Stars + tags review (already works). Cost summary shows basic info from dispatch.
- V2 (sub-project 4): Full `cost_breakdown` with `{ base_cost, distance_km, total, insurance_name, insurance_coverage, user_pays }`.

**Estimated size**: ~150 lines

## 5. Backend Changes Summary

### 5.1 New Endpoints

| Endpoint | Method | Purpose |
|---|---|---|
| `/dispatches/my-active` | GET | Return driver's active (non-terminal) dispatch |
| `/vehicles/mine` | GET | Return user's associated vehicles |
| `/vehicles` | POST | Associate a vehicle to the user |
| `/dispatches/:id/offers/status` | GET | Offers with operator names and status |

### 5.2 New Database

| Table | Columns | Purpose |
|---|---|---|
| `user_vehicle` | id, user_id, plate, vehicle_class, fuel, transmission, is_default, dttm_created | User's associated vehicles |

### 5.3 Modified Responses

| Response | New Fields |
|---|---|
| `DispatchResponse` | `assigned_operator_name`, `assigned_unit_tow_type`, `delivery_code` |

### 5.4 Modified Tables

| Table | New Column | Type | Purpose |
|---|---|---|---|
| `dispatch` | `delivery_code` | VARCHAR(4) | 4-digit random code for driver-operator handoff |

## 6. Frontend Files Summary

### 6.1 New Files

| File | Est. Lines | Purpose |
|---|---|---|
| `pages/DriverHome.tsx` | 150 | Landing page with vehicle + history |
| `pages/DriverChat.tsx` | 200 | Conversational AI intake |
| `pages/DriverSearch.tsx` | 180 | Search progress with operator list |
| `pages/DriverTracking.tsx` | 200 | Live tracking with map + ETA |
| `pages/DriverDelivery.tsx` | 220 | Delivery code + photos + transit |
| `pages/DriverReview.tsx` | 150 | Review + cost summary |
| `contexts/DriverContext.tsx` | 80 | Shared state for active dispatch + vehicle |
| `styles/driver.css` | 400 | Mobile-first styles for all driver pages |
| `api/vehicle.api.ts` | 30 | Vehicle CRUD API calls |

### 6.2 Modified Files

| File | Change |
|---|---|
| `App.tsx` | Add new routes, wrap with DriverContext |
| `i18n/es.ts` | ~60 new keys for driver pages |
| `i18n/en.ts` | ~60 new keys for driver pages |
| `api/dispatch.api.ts` | Add `fetchMyActive`, `fetchOffersStatus` |
| `api/index.ts` | Export new API functions |

### 6.3 Deprecated

| File | Reason |
|---|---|
| `pages/RequestTow.tsx` | Replaced by DriverChat + DriverSearch. Keep temporarily for dispatcher fallback. |
| `pages/Tracking.tsx` | Replaced by DriverTracking with real data (old one was demo/hardcoded). |

## 7. CSS Approach

Single `driver.css` file with mobile-first design:
- Base: 320px-480px mobile (primary target)
- Dark theme following existing `tokens.css` variables
- Orange accent (#D4890A / #F5A623) for CTAs, status dots, progress bars
- Monospace (Geist Mono) for codes, IDs, coordinates
- Display font (Syne) for large titles and KPIs
- Body font (DM Sans) for text and buttons
- Status dot color coding: green (ok), orange (in-progress), red (error)

## 8. i18n Key Namespaces

New namespace `dr.*` for all driver pages:
- `dr.greeting`, `dr.needTow`, `dr.requestNow`, `dr.talkToRemo`
- `dr.chat.*` — assistant name, online, quick replies, confirm buttons
- `dr.search.*` — searching, notified, operators status, tips, cancel
- `dr.track.*` — status labels, eta, progress steps, share, destination
- `dr.delivery.*` — arrived, code instruction, photos, transit, timeline
- `dr.review.*` — how was, tags, cost labels, send, download receipt

## 9. Scope Boundaries

**In scope (this spec)**:
- 6 driver page components + context + CSS + i18n
- Backend: my-active endpoint, vehicle CRUD, delivery_code, offers/status, response field additions
- Migration: new `user_vehicle` table, `delivery_code` column on `dispatch`

**Out of scope (future sub-projects)**:
- Tow operator app redesign (sub-project 2)
- Dispatcher console redesign (sub-project 3)
- Pricing/insurance backend (sub-project 4)
- Offline mode / SMS fallback
- Push notifications
- Payment integration
- Search zone expansion (ampliar a 60 km)
- Tow operator cancellation + reasignment flow
- SOS emergency flow implementation (button rendered but action is placeholder)

## 10. Testing Strategy

- Unit tests for `DriverContext` (state transitions, redirect logic)
- Backend: unit tests for new endpoints following existing patterns (trait + mock + DynAlias)
- Backend: integration tests for `GET /dispatches/my-active` and vehicle CRUD
- Manual QA on mobile viewport (Chrome DevTools 375px width)
- Each page component can be tested in isolation since state comes from context
