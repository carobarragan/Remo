# Console Shell + Portales — Design Spec

**Date**: 2026-08-26
**Sub-project**: 3 of 4 (Console Shell + Dispatch + Insurer Portal + Tow Company Portal)
**Branch**: main

---

## 1. Overview

Redesign the dispatcher console (`Console.tsx`, 667 lines) into a multi-tenant shell with workspace selector, shared chrome, and three workspace-specific portals. The shell follows the Stripe/Linear pattern: same top bar, search, notifications; navigation changes per workspace.

**Current state**: Single monolithic `Console.tsx` behind `RoleGuard roles={["dispatcher"]}`. No concept of organizations, multi-tenancy, or per-org permissions. `AccessScope` only has `Unrestricted` and `Driver`.

**Target state**: Shared shell component wrapping three workspace types — each with its own pages, data, and actions — isolated by organization. Users switch workspaces via a selector in the top bar. Data queries are scoped by `org_id`, not by role.

**`Console.tsx` remains** temporarily as fallback (same pattern as `MyServices.tsx` and `RequestTow.tsx`).

## 2. Multi-Tenant Data Model

### 2.1 Organizations

```
Organization {
  id: UUID,
  name: String,           -- "La Caja Seguros", "Grúas Chascomús", "Remo Operaciones"
  slug: String,           -- "lacaja", "grueschascomus", "remo" (unique, for subdomain)
  type: OrgType,          -- insurer | tow_company | operator
  created_at: DateTime,
}

enum OrgType {
  Insurer,      -- aseguradora (La Caja, Sancor)
  TowCompany,   -- empresa de grúas (Grúas Chascomús)
  Operator,     -- Remo itself (dispatching)
}
```

### 2.2 Membership

```
Membership {
  id: UUID,
  user_id: UUID,          -- FK users
  org_id: UUID,           -- FK organizations
  role: OrgRole,          -- what this user can do in this org
  created_at: DateTime,
}

enum OrgRole {
  Admin,        -- full access (manage users, approve payments, dispatch)
  Dispatch,     -- can dispatch and manage services, cannot approve payments
  ReadOnly,     -- can view everything, cannot take actions
  Billing,      -- can approve payments and manage conciliation
}
```

A user can have multiple memberships → multiple workspaces in the selector. Example: a master test user could have memberships in Remo Operaciones (Admin), La Caja (ReadOnly), and Grúas Chascomús (Admin).

### 2.3 AccessScope Extension

The existing `AccessScope` enum in `src/core/access_scope.rs` gains a new variant:

```rust
pub enum AccessScope {
    Unrestricted,                    // existing — Remo operator workspace
    Driver { user_id: Uuid },        // existing
    Organization { org_id: Uuid },   // NEW — scopes all queries to one org
}
```

Every API endpoint in the console portals receives `Organization { org_id }` from the JWT/session. The org_id comes from the active workspace selection, passed as a header (`X-Org-Id`) or query param, validated against the user's memberships.

### 2.4 Subdomain Routing

Subdomains (`lacaja.remo.app`) are **presentation only**. The shell reads `window.location.hostname`, extracts the slug, and sets the default workspace. If no subdomain match, falls back to workspace selector. Data isolation is always at `org_id` level, never at URL level.

## 3. Shell Architecture

### 3.1 ConsoleShell Component

A layout wrapper for all `/console/*` routes. Provides the shared chrome:

```
┌─────────────────────────────────────────────────────────────────┐
│ REMO │ [◉ Workspace ∨] │ Nav1 Nav2 Nav3 │ ⌘K Search │ 🔔 │ 👤 │
├─────────────────────────────────────────────────────────────────┤
│                                                                 │
│                    {workspace content}                           │
│                                                                 │
└─────────────────────────────────────────────────────────────────┘
```

**Top bar elements** (left to right):
1. **REMO** logo (amber, links to `/console`)
2. **Workspace selector** — dropdown showing current org name + type icon. Lists all user memberships. Switching sets active `org_id` in context.
3. **Navigation links** — change per workspace type (see §3.2)
4. **Global search** — `⌘K` shortcut, searches dispatches/services/operators by plate, service number, póliza
5. **EN LÍNEA badge** — green dot + "EN LÍNEA" (dispatcher only, shows live status)
6. **Notifications bell** — badge count, alerts per workspace
7. **User avatar** — dropdown with name, role label, logout

**Styling**: Same design system as the rest of Remo — dark-first, `--void` background, `--accent` amber, 0px border-radius, Geist Mono for labels, DM Sans for body, Syne for display numbers.

### 3.2 Navigation Per Workspace

| Workspace Type | Nav Links |
|---------------|-----------|
| `operator` (Remo) | Despachos \| Flota \| Talleres \| Facturación \| Administración |
| `insurer` (La Caja) | Resumen \| Servicios \| Reclamos \| Conciliación |
| `tow_company` (Grúas) | Resumen \| Servicios \| Unidades \| Cobranzas |

### 3.3 ConsoleContext

```typescript
interface ConsoleCtx {
  orgs: OrgMembership[];           // user's memberships
  activeOrg: OrgMembership | null; // currently selected workspace
  setActiveOrg: (orgId: string) => void;
  orgType: OrgType | null;         // shortcut: activeOrg.org.type
  role: OrgRole | null;            // shortcut: activeOrg.role
  loading: boolean;
}

interface OrgMembership {
  id: string;
  org: { id: string; name: string; slug: string; type: OrgType };
  role: OrgRole;
}

type OrgType = "operator" | "insurer" | "tow_company";
type OrgRole = "admin" | "dispatch" | "read_only" | "billing";
```

On mount: `GET /console/memberships` → populates `orgs`. If subdomain matches a slug, auto-selects that org. Otherwise, selects the first membership. Stores active org in `localStorage` for persistence.

### 3.4 Routing

All routes under `/console/*`, wrapped in `ConsoleShell`:

```
/console                        → redirect based on orgType
/console/dispatch               → DispatchCenter (operator only)
/console/fleet                  → FleetView (operator only)
/console/shops                  → ShopsAdmin (operator only)
/console/billing                → Billing (operator only)
/console/admin                  → AdminPanel (operator + insurer)
/console/summary                → Summary (insurer + tow_company)
/console/services               → Services (insurer + tow_company)
/console/claims                 → Claims (insurer only)
/console/conciliation           → Conciliation (insurer only)
/console/units                  → Units (tow_company only)
/console/payments               → Payments (tow_company only)
```

Each route checks `orgType` and `role` from context. Wrong orgType → redirect to `/console`. Insufficient role → permission wall (mockup 11a "No tenés permiso").

## 4. Shared Page Components

### 4.1 PageHeader

Breadcrumb + title + optional action buttons. Used by every page.

```
DESPACHOS · HOY
Centro de operaciones          [Exportar turno] [Asignar el más viejo]
```

- Breadcrumb: Geist Mono 11px uppercase, muted
- Title: Syne 28px bold
- Actions: right-aligned buttons (primary amber + secondary)

### 4.2 KpiRow

Row of 3-5 KPI cards. Used by dispatch, insurer summary, tow company summary.

```
┌──────────────┐ ┌──────────────┐ ┌──────────────┐
│ LABEL (mono) │ │ LABEL        │ │ LABEL        │
│ VALUE (Syne) │ │ VALUE        │ │ VALUE        │
│ sub (sans)   │ │ sub          │ │ sub          │
└──────────────┘ └──────────────┘ └──────────────┘
```

- Label: Geist Mono 11px uppercase, muted
- Value: Syne 42-64px bold. Color-coded: green (ok), amber (warn), red (bad), default (ink)
- Sub: DM Sans 13px, ink-secondary
- Background: `--surface`, border `--border`
- Active KPI: subtle amber glow pulse (3s)

### 4.3 DataTable

Filterable table with tabs + auto-refresh. Used by dispatch, services, conciliation, performance.

- Filter tabs: pill-style buttons (SIN ASIGNAR 3 | EN CURSO 11 | TODOS 56)
- "ACTUALIZADO HACE {N} S" right-aligned, Geist Mono
- Table: Geist Mono for IDs and data, DM Sans for names
- Row hover: border-color accent, subtle glow
- Selected row: left border accent, background accent-glow
- Status badges: dot + uppercase text (color-coded)
- Empty state: centered message + illustration

### 4.4 DetailPanel

Right sidebar panel that opens when selecting a table row. Used by dispatch (assign), services (timeline), conciliation (review).

- Width: ~400px fixed on desktop
- Header: service ID + type badge
- Sections divided by subtle border
- Scrollable independently from table
- Close on ESC or clicking outside

### 4.5 HorizontalBarChart

For "ESPERA POR ZONA" and "POR ASEGURADORA" charts.

- Label left, value right, bar in between
- Bar color: semantic (green/amber/red based on thresholds) or amber for revenue
- Background: surface-2 for track

### 4.6 PermissionWall

Full-page block when user lacks permission for an action.

- Centered: lock icon + title (Syne) + explanation (DM Sans)
- Two buttons: "Ver sin editar" (secondary) + "Pedir acceso a {admin_name}" (amber outline)
- Nav shows role badge: "N. FERRER · SOLO LECTURA"

### 4.7 EmptyState

For workspaces with no data yet.

- Centered: dashed-border rectangle icon + title (Syne) + explanation (DM Sans)
- Two buttons: "Ver datos de ejemplo" (amber) + "Invitar a mi equipo" (secondary)

### 4.8 SessionExpired

When session times out (30 min inactivity).

- REMO logo + "Se cerró tu sesión" (Syne) + explanation
- Buttons: "Volver a entrar" (amber) + "Descargar el borrador" (secondary)
- Footer: "BORRADOR: {N} SERVICIOS APROBADOS SIN ENVIAR" mono

## 5. Workspace: Dispatcher (Remo Operaciones)

### 5.1 DispatchCenter (/console/dispatch)

**Purpose**: Real-time dispatch operations — assign operators to services.

**UI elements**:
- PageHeader: "DESPACHOS · HOY" / "Centro de operaciones" + "Exportar turno" + "Asignar el más viejo"
- KpiRow (5): SIN ASIGNAR (red if > 4 min), EN CURSO, GRÚAS LIBRES (X/Y), ESPERA PROM, CERRADOS HOY
- DataTable:
  - Filters: SIN ASIGNAR | EN CURSO | TODOS
  - Columns: SERVICIO (#id), VEHÍCULO (make + plate + type), ORIGEN (route + destination), ESPERA (colored by threshold), ESTADO (badge), actions
  - SIN ASIGNAR rows: "Asignar grúa" amber button + "..." overflow menu
  - EN CAMINO/TRASLADO rows: operator name + overflow
  - ENTREGADO rows: operator name
- DetailPanel "Asignar #{id}":
  - Header: vehicle info (FORD KA · PLANCHA)
  - Map placeholder: "MAPA · {N} GRÚAS LIBRES"
  - Candidate list "GRÚAS QUE SIRVEN · POR CERCANÍA":
    - Each: avatar + name + TYPE · {N} KM · ★ {rating} + "Asignar" button
    - Top candidate gets amber primary button, rest secondary
  - Service detail: Cliente, Cobertura, Tarifa estimada

**Data**: `GET /dispatches` (scoped to org), `GET /dispatches/{id}/candidates`, `POST /dispatches/{id}/assign`

**Auto-refresh**: every 4 seconds (matches "ACTUALIZADO HACE 4 S" label)

**Light mode**: mockup 12a shows dispatcher in light mode "para oficinas con ventanal". Auto-detected via `prefers-color-scheme: light`. Amber darker to `#B26A0C`.

### 5.2 FleetView (/console/fleet)

Fleet management — units, positions, availability. Reuses existing `LiveMap` component.

### 5.3 ShopsAdmin (/console/shops)

**Purpose**: Manage destination shops/yards.

**UI elements** (from mockup 10c left side):
- Table: TALLER | ZONA | HORARIO | ESPECIALIDAD | ESTADO
- Status: ACTIVO (green), CERRADO, VACACIONES
- Button: "Agregar taller" (amber)
- Note: "Un taller cerrado no se ofrece como destino..."

### 5.4 AdminPanel (/console/admin)

**Purpose**: Users, permissions, activity log.

**UI elements** (from mockup 10c right side):
- "Usuarios y permisos" section
- User list: avatar + name + email + role badge (APRUEBA PAGOS green, SOLO LECTURA, DESPACHA)
- Warning: "Aprobar pagos y despachar son permisos distintos a propósito..."
- Buttons: "Invitar a alguien" (secondary) + "Ver registro de actividad" (secondary)

## 6. Workspace: Insurer Portal

### 6.1 Summary (/console/summary)

**Purpose**: Monthly KPI dashboard for the insurer.

**UI elements** (from mockup 7a):
- PageHeader: org name + period selector (AGOSTO 2026)
- KpiRow (5): CUMPLIMIENTO DE SLA (% green, vs previous month, contractual objective), ESPERA PROMEDIO (min, "Antes de Remo: X min"), COSTO PROMEDIO ($, count), RECLAMOS ABIERTOS (count, detail), SATISFACCIÓN (★ rating, count)
- DataTable "Servicios del mes":
  - Filters: FUERA DE SLA | TODOS
  - Columns: PÓLIZA | ASEGURADO | ORIGEN | ESPERA (color-coded) | COSTO | EVIDENCIA (photo thumbnails)
- DetailPanel "Servicio {póliza}":
  - Badge: "FUERA DE SLA" if applicable
  - Timeline vertical: events with timestamps, automatic vs manual labels, cause of SLA breach
  - Photo evidence grid: "EVIDENCIA FOTOGRÁFICA · ANTES Y DESPUÉS" with timestamps
  - Note: "Con fecha, hora y GPS. Es lo que cierra un reclamo por daño sin peritaje."
  - Buttons: "Descargar informe del servicio" (amber) + "Abrir un reclamo" (secondary)
- HorizontalBarChart "ESPERA POR ZONA · {MONTH}":
  - Zones with colored bars (green/amber/red by SLA threshold)
  - Note about problem zones

### 6.2 Services (/console/services — insurer)

Detailed service list with filters by date, zone, status, SLA compliance.

### 6.3 Claims (/console/claims)

**Purpose**: Manage damage claims between insurer, tow company, and client.

**UI elements** (from reclamo detail mockup):
- Photo evidence with "+N" indicator for additional photos
- Quote blocks with left border:
  - "LO QUE DICE LA CLIENTA · {time}" — client's statement
  - "LO QUE DICE EL GRUERO · {time}" — operator's statement
- Action buttons:
  - "Cubrir el arreglo · ${amount}" (amber primary)
  - "Cargar a la empresa de grúas" (secondary)
  - "Rechazar con la evidencia" (secondary)
  - "Pedir peritaje" (secondary)

### 6.4 Conciliation (/console/conciliation)

**Purpose**: Monthly payment approval — insurer reviews and approves service charges.

**UI elements** (from mockup 8a):
- PageHeader: "Conciliación" + period selector
- KpiRow (3): A APROBAR · {MONTH} ($total, count + deadline), EN ORDEN (count green, $amount), OBSERVADOS (count amber, $amount)
- Action buttons: "Exportar para SAP" (secondary) + "Aprobar los {N} en orden" (amber)
- DataTable:
  - Filters: OBSERVADOS | EN ORDEN | YA APROBADOS
  - Note: "Todo lo observado tiene su evidencia adjunta."
  - Columns: PÓLIZA | ASEGURADO | OBSERVACIÓN | FACTURADO | RECONOCIDO | EVIDENCIA | actions
  - Row types by observation:
    - km exceedance: partial approval amount + "Aprobar ${amount}" + "Discutir"
    - wrong vehicle type: full approval + "Aprobar completo" + "Discutir"
    - damage claim (retained): "retenido" red + "Ver el reclamo" (amber) + "Comparar fotos"
    - missing photo: approved amount + "Aprobar igual" + "Pedir la foto"
- Footer totals: RECONOCIDO HASTA AHORA ${amount} | RETENIDO ${amount} (red)
- Permission: requires `billing` or `admin` role. `read_only` sees PermissionWall.

## 7. Workspace: Tow Company Portal

### 7.1 Summary (/console/summary — tow_company)

**Purpose**: Monthly performance and revenue dashboard.

**UI elements** (from mockup 9b):
- PageHeader: org name + period selector
- KpiRow (5): A COBRAR ($amount green, payment date), EN REVISIÓN ($amount amber, observed + claims), SERVICIOS (count, vs previous month), OFERTAS ACEPTADAS (%, priority warning), LLEGADA PROMEDIO (min, insurer objective)
- DataTable "Rendimiento por unidad":
  - Columns: GRUERO | UNIDAD (type · plate) | SERVICIOS | LLEGADA (color-coded) | ★ | FACTURADO
- HorizontalBarChart "POR ASEGURADORA": revenue per insurer (amber bars)
- Right sidebar:
  - Alert card "RECLAMO ABIERTO" (red border): service detail + "Ver la evidencia y responder" (amber link)
  - "VENCIMIENTOS DE LA FLOTA": document expiry list with urgency badges (EN 9 DÍAS red, EN 34 DÍAS amber, EN 7 MESES muted)
  - Note: "Una unidad con papeles vencidos no recibe ofertas."
- Buttons: "Descargar liquidación de {month}" (amber) + "Agregar una unidad" (secondary)

### 7.2 Units (/console/units)

Unit management — add/edit units, upload documents, track expiry.

### 7.3 Payments (/console/payments)

Payment history, settlement downloads, invoice tracking.

## 8. CSS Structure

- File: `web/src/styles/console-shell.css` — shared shell + components (replaces `console.css` over time)
- Prefix: `.cs-*` (console shell) for shared, `.cd-*` (console dispatch), `.ci-*` (console insurer), `.ct-*` (console tow company)
- Imported in `index.css`
- Desktop-first (min-width: 1024px for full layout, responsive down to tablet)
- Follow DESIGN.md: 0px border-radius, dark-first, amber accent
- Light mode via `@media (prefers-color-scheme: light)` — dispatcher mockup shows light mode for office use

## 9. API Endpoints

### New Required (backend sub-project 4)

**Organizations & Membership:**
- `GET /console/memberships` — user's org memberships (for workspace selector)
- `GET /orgs/{id}` — org details
- `GET /orgs/{id}/members` — org members + roles (for admin panel)
- `POST /orgs/{id}/invite` — invite user to org
- `PUT /orgs/{id}/members/{user_id}` — change member role

**Dispatch (operator workspace):**
- `GET /dispatches` (existing, add org scope)
- `GET /dispatches/{id}/candidates` (existing)
- `POST /dispatches/{id}/assign` — assign specific operator

**Insurer workspace:**
- `GET /console/summary?org_id=X&month=Y` — KPI dashboard data
- `GET /console/services?org_id=X&month=Y` — services list with SLA info
- `GET /console/services/{id}/timeline` — service timeline with events
- `GET /console/services/{id}/evidence` — photos with GPS/timestamps
- `GET /console/claims?org_id=X` — open claims
- `POST /console/claims/{id}/resolve` — resolve claim (cover, charge, reject, peritaje)
- `GET /console/conciliation?org_id=X&month=Y` — conciliation data
- `POST /console/conciliation/approve` — batch approve services
- `POST /console/conciliation/{id}/approve` — approve single service
- `POST /console/conciliation/{id}/discuss` — flag for discussion

**Tow company workspace:**
- `GET /console/performance?org_id=X&month=Y` — unit performance data
- `GET /console/fleet-expiry?org_id=X` — document expiry warnings
- `GET /console/settlements?org_id=X&month=Y` — settlement/payment data

**Shops (operator workspace):**
- `GET /shops?org_id=X` — destination shops
- `POST /shops` — create shop
- `PUT /shops/{id}` — update shop (hours, status)

### Existing (reuse)
- `GET /dispatches` — dispatch list (add org_id filter)
- `GET /dispatches/{id}` — dispatch detail
- `POST /dispatches/{id}/transitions` — state transitions
- `GET /tow-units/mine` — fleet positions
- `fleetPositionsUrl()` — SSE for live map

## 10. i18n

Namespace: `cs.*` (console shell shared), `cd.*` (dispatch), `ci.*` (insurer), `ct.*` (tow company). Added to `web/src/i18n/es.ts` and `en.ts`.

## 11. Build Order

The shell must be designed knowing all three workspaces, but built incrementally:

1. **Shell + shared components** — ConsoleShell, ConsoleContext, workspace selector, PageHeader, KpiRow, DataTable, DetailPanel, routing
2. **3a: Dispatch workspace** — DispatchCenter (replaces Console.tsx), FleetView, ShopsAdmin, AdminPanel
3. **3c: Insurer workspace** — Summary, Services, Claims, Conciliation, PermissionWall, SessionExpired, EmptyState
4. **3b: Tow company workspace** — Summary, Units, Payments

Each workspace is independently deployable behind feature flags (orgType check in routing).
