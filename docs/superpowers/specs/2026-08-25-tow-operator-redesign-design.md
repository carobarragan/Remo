# Tow Operator App Redesign — Design Spec

**Date**: 2026-08-25
**Sub-project**: 2 of 4 (Tow Operator App)
**Branch**: main

---

## 1. Overview

Redesign the tow operator frontend from the monolithic `MyServices.tsx` (359 lines) into 7 focused page components following the mobile-first mockups. The operator flow splits into: daily operations (home, offers, active service), onboarding (4-step registration + review), and profile (legajo, receipts).

**Current state**: Operator lands on `/my-services` which mixes availability toggle, pending offers, active service tracking, state transitions, history, and stats in one file.

**Target state**: 7 dedicated routes under `/operator/*`, each with clear single responsibility, connected by `TowOperatorContext`. Touch targets minimum 44px (designed for one-handed use with gloves).

**`MyServices.tsx` remains** temporarily as fallback, same as `RequestTow.tsx` for drivers.

## 2. Architecture

### 2.1 Routing

All routes protected with `RoleGuard` for `tow_operator` role:

```
/operator                -> TowHome.tsx
/operator/offer          -> TowOffer.tsx
/operator/service/:id    -> TowService.tsx
/operator/onboarding     -> TowOnboarding.tsx
/operator/review         -> TowReview.tsx
/operator/legajo         -> TowLegajo.tsx
/operator/receipt/:id    -> TowReceipt.tsx
```

`roleHome()` for `tow_operator` changes from `/my-services` to `/operator`.

### 2.2 TowOperatorContext

A React Context wrapping all `/operator/*` routes. Pattern mirrors `DriverContext`:

```typescript
interface TowOperatorCtx {
  unit: TowUnitInfo | null;
  dispatch: DispatchResponse | null;
  available: boolean;
  offers: PendingOffer[];
  pendingCount: number;
  loading: boolean;
  setDispatch: (d: DispatchResponse | null) => void;
  setAvailable: (v: boolean) => void;
  acceptOffer: (offerId: string) => Promise<void>;
  rejectOffer: (offerId: string) => Promise<void>;
}
```

On mount:
- `GET /tow-units/mine` -> sets `unit`
- `GET /dispatches/my-active` -> if exists, auto-routes based on status
- Integrates `useNotifications` hook for offer polling

Auto-routing by dispatch status:
- `assigned` / `on_route` -> `/operator/service/:id`
- `on_site` -> `/operator/service/:id`
- `towing` -> `/operator/service/:id`
- `delivered` / `entered_shop` -> `/operator/receipt/:id`

If operator not approved -> `/operator/review`.
If no unit registered -> `/operator/onboarding`.

### 2.3 State Flow

```
TowHome              TowOffer              TowService
[toggle avail] ----> [fullscreen offer] -> [accept] -->
[offer inline]       [Aceptar/Paso]        |
[stats]                                    v
                                    on_route: navigation + "Llegue al lugar"
                                    on_site: fotos + codigo + "Iniciar traslado"
                                    towing: tracking en traslado
                                    vehicle_not_found: prueba llegada + timer
                                    cant_continue: motivos + liberar
                                           |
                                           v
                                    TowReceipt
                                    [desglose costos]
                                    [descargar comprobante]
```

## 3. Page Components

### 3.1 TowHome

**Route**: `/operator`
**Purpose**: Operator landing — availability, incoming offers, daily stats.

**UI elements**:
- Header: "REMO . GRUERO" left, operator name right (DM Sans)
- Availability toggle: large green toggle, "Disponible" / "No disponible", sub: "RECIBIENDO OFERTAS . {zona}" (Geist Mono uppercase)
- Offer card (when present):
  - Badge "OFERTA NUEVA" orange bg + countdown timer red (Geist Mono)
  - Vehicle: "{make} {model} {year}" (Syne bold) + "${price}" green (Geist Mono) + insurer label
  - Sub: "{tow_type} . {problem}" (Geist Mono uppercase)
  - Pickup: filled square orange + address + "a {N} km tuyo" gray
  - Destination: empty square + address + "{N} km"
  - Map placeholder (gray area)
  - Buttons: "Paso" ghost + "Aceptar" primary orange
- Daily stats (2 cards at bottom):
  - "HOY" / count (Syne 3xl) / "servicios"
  - "A COBRAR" / "$amount" green (Syne 3xl) / "esta semana"
- When no offer: orange block hidden, only toggle + stats

**Data**: unit from context, offers from useNotifications, stats from `GET /dispatches/my-history` (count today + sum amounts this week).

### 3.2 TowOffer

**Route**: `/operator/offer`
**Purpose**: Fullscreen offer notification — maximum visibility, operable with gloves.

**UI elements**:
- Full-page background `--accent-hi` (#F5A623) — everything in black text
- "OFERTA NUEVA" label (Geist Mono) + countdown timer large (Geist Mono)
- Vehicle name enormous (Syne 5xl)
- "{tow_type} . {problem}" (Geist Mono)
- Pickup: black filled square + address + "A {N} KM . {M} MIN" sub
- Destination: empty square + address + "{N} KM DE TRASLADO" sub
- Insurer + payment terms + price enormous (Syne 5xl): "LA CAJA . PAGO A 15 DIAS $60.800"
- Button: black bg, orange text "Aceptar" (inverted primary)
- Link: "Paso" gray text

**Behavior**:
- Auto-navigates here when offer arrives and operator is on `/operator`
- Timer: starts at offer TTL (45s), counts down. If expires, auto-returns to `/operator`
- Accept: calls `POST /offers/{id}/respond {action: "accept"}`, on success -> `/operator/service/:dispatch_id`
- Paso: calls `POST /offers/{id}/respond {action: "reject"}`, returns to `/operator`

**Light mode**: amber darker `#B26A0C` for contrast.

### 3.3 TowService

**Route**: `/operator/service/:id`
**Purpose**: Active service handling — single page with views per dispatch status.

#### View: on_route (En camino)
- Navigation card: turn icon + instruction + road info (Geist Mono)
- Map area (placeholder or deep-link to Google Maps/Waze)
- Status: orange dot + "YENDO AL LUGAR" + "SERVICIO #{id}" right (Geist Mono)
- ETA: distance enormous (Syne 4xl) + "km . llegas {time}"
- Client info: name (DM Sans bold) + vehicle details (Geist Mono uppercase)
- Action buttons: phone call + chat (44px min touch)
- Client note: left border `--warn`, bg `--warn-dim`, quote text
- CTA: "Llegue al lugar" primary orange (full width, 56px height)

#### View: on_site (En el lugar — Antes de cargar)
- Header: "SERVICIO #{id} . EN EL LUGAR" (Geist Mono)
- Title: "Antes de cargar" (Syne)
- Photo grid: "FOTOS OBLIGATORIAS" label + "{n} DE 4" counter
  - 2x2 grid: FRENTE, LATERAL, ATRAS, TABLERO
  - Empty slots: dashed border, camera icon, label below
  - Filled slots: thumbnail preview
  - Tap to capture (camera API or file input)
  - Auto-compress before upload
- Delivery code: "CODIGO DEL CLIENTE" label (Geist Mono)
  - 4 input boxes, large (Geist Mono 4xl), spaced
  - "Pediselo a {client_name}. Confirma que entrego el vehiculo."
- CTA: "Iniciar traslado" primary orange — **DISABLED** until 4 photos uploaded + valid code entered
- Link: "Reportar un problema" red text -> shows cant_continue view

#### View: vehicle_not_found (No encuentro el vehiculo)
- Status: red dot + "NO ENCUENTRO EL VEHICULO"
- Title: "Estas en el punto y no esta el auto" (Syne)
- Subtitle: explanation about GPS proof + payment for false dispatch
- Proof of arrival:
  - Photo capture + "GPS OK" green badge (from device geolocation)
  - "OTRO ANGULO" — second photo slot
  - Coordinates (Geist Mono): lat/lon + time + distance from incident point
- Actions: "Llamar a {name}" + attempt counter badge, "Avisar al despacho"
- Warning: wait 10 minutes explanation (left border yellow)
- Timer: "MM:SS" enormous red (Geist Mono 4xl) + "de espera obligatoria"
- CTA: "Cerrar como traslado en falso" secondary — **DISABLED** until timer reaches 0

#### View: cant_continue (No puedo seguir)
- Header: "SERVICIO #{id}" (Geist Mono)
- Status: red dot + "NO PUEDO SEGUIR"
- Title: "Decinos que paso" (Syne)
- Subtitle: reassignment explanation + priority transparency
- 4 radio cards (RadioCard component):
  - "Se me rompio la unidad" + "No afecta tu prioridad . pedi auxilio"
  - "El auto no es el que decia" + "Es un 4x4 y no entra en la plancha"
  - "No puedo acceder al lugar" + "Camino cortado, subsuelo, barro"
  - "Situacion insegura" + "Se avisa a la policia y al despacho"
- CTA: "Liberar el servicio" danger button (bg `--bad-dim`, border `--bad`, text `--bad`)

#### View: towing (En traslado)
- Status: green dot + "EN TRASLADO"
- KPI: km remaining (Syne 4xl)
- Timeline: pickup completed + destination pending with ETA
- Destination card: shop name, address
- CTA: transition to next status when arrived

### 3.4 TowOnboarding

**Route**: `/operator/onboarding?step=N`
**Purpose**: 4-step operator registration.

**Step 1 — Datos personales**: name, CUIT, company name. CTA: "Siguiente".
**Step 2 — Tu unidad**:
- Radio cards for unit type: Plancha / Remolque de eje / Pesada (with descriptions)
- Unit data: plate (Geist Mono) + weight capacity
- Checkboxes: "Tiene cabrestante", "Puede cargar motos"
- Warning: capacity declaration impact (left border yellow)
- CTA: "Seguir con los papeles"
**Step 3 — Papeles**: upload licencia profesional, seguro de unidad, VTV. Each with file input.
**Step 4 — Confirmacion**: summary -> submits -> navigates to `/operator/review`

### 3.5 TowReview

**Route**: `/operator/review`
**Purpose**: Waiting screen while documents are reviewed.

**UI elements**:
- Status: orange dot + "EN REVISION"
- Title: "Estamos verificando todo" (Syne)
- Subtitle: "Suele tardar menos de un dia habil..."
- Document checklist:
  - Green check + "Datos personales" + "OK" green
  - Green check + "Unidad y capacidad" + "OK" green
  - Clock icon orange + "Licencia y seguro" + "REVISANDO" orange
  - Warning triangle red + "VTV" + error message red + "Subir" button outline red
- "MIENTRAS ESPERAS" section:
  - Practice tour description
  - Button: "Ver el recorrido de practica" secondary
- Button: "Hablar con soporte" secondary
- Footer: "Alta iniciada el {date} . legajo {code}" (Geist Mono muted)

### 3.6 TowLegajo

**Route**: `/operator/legajo`
**Purpose**: Operator profile — papers, stats, unit info.

**UI elements**:
- Header: "MI LEGAJO" (Geist Mono)
- Profile: avatar + name (Syne) + company + total services (Geist Mono)
- Stats cards (2):
  - "CALIFICACION" / rating + star orange
  - "LLEGADA" / avg minutes orange
- Papers section:
  - Each document: status icon + name + expiry date or warning
  - Expiring soon: orange/red warning + "Subir" button
- Warning: VTV expiry consequences (left border yellow)
- Unit card: image placeholder + type + plate + capacity + features
- CTA: "Ver mis liquidaciones" secondary full width

### 3.7 TowReceipt

**Route**: `/operator/receipt/:id`
**Purpose**: Service receipt with cost breakdown.

**UI elements**:
- Cost breakdown table:
  - "Costo del servicio" / "$amount"
  - "Cubrio {insurer}" / "-$coverage" green
  - "Pagaste" / "$total" green bold (separator line above)
- CTA: "Descargar comprobante" primary orange
- Button: "Descargar todos los comprobantes" secondary
- Link: "Reportar un problema con este servicio" muted

## 4. CSS Structure

- File: `web/src/styles/operator.css`
- Prefix: `.to-*` (tow operator)
- Imported in `index.css`
- All touch targets minimum 44px
- Follow DESIGN.md: 0px border-radius (except toggle), dark-first, amber accent
- Light mode via `@media (prefers-color-scheme: light)` with `--accent: #B26A0C`

## 5. Shared Components (new)

| Component | Purpose | Used in |
|-----------|---------|---------|
| `RadioCard` | Selectable card with title + description | TowOnboarding (unit type), TowService (cant_continue reasons) |
| `PhotoGrid` | 2x2 grid with named slots, counter, upload+compress | TowService (on_site) |
| `DeliveryCodeInput` | 4-digit mono input boxes | TowService (on_site) |
| `CountdownTimer` | mm:ss timer with onExpire callback | TowOffer, TowService (vehicle_not_found), TowHome (offer card) |
| `DocumentChecklist` | List of documents with status + action | TowReview, TowLegajo |

## 6. API Endpoints

### Existing (reuse)
- `GET /offers/pending` — poll for offers
- `POST /offers/{id}/respond` — accept/reject
- `GET /tow-units/mine` — operator's unit
- `PUT /tow-units/{id}/availability` — toggle
- `GET /dispatches/my-active` — active dispatch
- `GET /dispatches/my-history` — history
- `POST /dispatches/{id}/transitions` — state transitions

### New required
- `POST /dispatches/{id}/photos` — upload service photos (4 mandatory before towing)
- `POST /dispatches/{id}/verify-code` — verify delivery code from client
- `GET /operator/profile` — operator stats (rating, avg arrival time, total services, papers status)
- `POST /operator/onboarding` — submit registration (personal data + unit + documents)
- `GET /operator/onboarding/status` — check approval status + document feedback
- `POST /operator/documents/{type}` — upload/re-upload individual document
- `POST /dispatches/{id}/vehicle-not-found` — report vehicle not found with GPS proof
- `POST /dispatches/{id}/cant-continue` — report inability to continue with reason
- `GET /dispatches/{id}/receipt` — get cost breakdown for completed service

## 7. i18n

Namespace: `to.*` (tow operator). Added to `web/src/i18n/es.ts`.

## 8. Light Mode

Per mockup G5: same layout, auto-detected via `prefers-color-scheme: light`.
- Amber accent darker: `#B26A0C`
- Cards: white bg with subtle gray border
- Offer card: cream/beige background
- No manual toggle — ambient light only
