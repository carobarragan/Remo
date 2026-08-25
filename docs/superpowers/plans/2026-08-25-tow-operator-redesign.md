# Tow Operator App Redesign — Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Replace the monolithic `MyServices.tsx` with 7 focused tow operator pages connected by `TowOperatorContext`, following the G1-G5 mockups exactly.

**Architecture:** Tow operator flow through separate routes (`/operator` -> `/operator/offer` -> `/operator/service/:id`). Onboarding via `/operator/onboarding` (4 steps) -> `/operator/review`. Profile at `/operator/legajo`. Receipts at `/operator/receipt/:id`. Shared state via React Context integrating existing `useNotifications` hook. All touch targets 44px+ (designed for gloves).

**Tech Stack:** React 18, TypeScript, CSS custom properties, existing Rust/Axum backend (reuse endpoints)

**Spec:** `docs/superpowers/specs/2026-08-25-tow-operator-redesign-design.md`

## Global Constraints

- Frontend: dark-first theme, orange accent (#D4890A / #F5A623), fonts: DM Sans (body), Syne (display/KPIs), Geist Mono (labels/codes/data)
- Border-radius: 0px everywhere except availability toggle
- i18n: Spanish (es) primary, namespace `to.*`
- CSS prefix: `.to-*` in `web/src/styles/operator.css`
- Touch targets: minimum 44px height for all interactive elements
- Light mode: auto via `prefers-color-scheme: light`, amber `#B26A0C`
- No backend changes in this plan — all needed endpoints already exist (offers, units, dispatches, transitions, history)
- `MyServices.tsx` remains as fallback; not deleted

---

### Task 1: TowOperatorContext + Routing + i18n + operator.css base

**Files:**
- Create: `web/src/contexts/TowOperatorContext.tsx`
- Create: `web/src/styles/operator.css`
- Modify: `web/src/App.tsx`
- Modify: `web/src/auth.tsx` (roleHome)
- Modify: `web/src/i18n/es.ts`
- Modify: `web/src/i18n/en.ts`
- Modify: `web/src/styles/index.css`

**Interfaces:**
- Produces: `TowOperatorProvider` component, `useTowOperator()` hook
- Produces: `TowOperatorCtx` interface: `{ unit, dispatch, available, offers, pendingCount, loading, setDispatch, setAvailable, acceptOffer, rejectOffer }`
- Produces: All `/operator/*` routes in App.tsx
- Produces: `to.*` i18n keys
- Produces: `.to-*` CSS base classes

- [ ] **Step 1: Create TowOperatorContext**

Create `web/src/contexts/TowOperatorContext.tsx`:

```typescript
import { createContext, useContext, useState, useEffect, useCallback, type ReactNode } from "react";
import { useNavigate, useLocation } from "react-router-dom";
import {
  fetchMyActive,
  fetchMyUnits,
  fetchMyHistory,
  setAvailability,
  respondToOffer,
  type DispatchResponse,
  type TowUnitInfo,
} from "../api";
import { useNotifications } from "../hooks/useNotifications";

interface TowOperatorCtx {
  unit: TowUnitInfo | null;
  dispatch: DispatchResponse | null;
  available: boolean;
  offers: PendingOffer[];
  pendingCount: number;
  loading: boolean;
  setDispatch: (d: DispatchResponse | null) => void;
  setAvailable: (v: boolean) => void;
  acceptOffer: (offerId: string) => Promise<OfferRespondResult>;
  rejectOffer: (offerId: string) => Promise<void>;
  history: DispatchResponse[];
  refreshHistory: () => Promise<void>;
}

import { type PendingOffer, type OfferRespondResult } from "../api";

const Ctx = createContext<TowOperatorCtx | null>(null);

const STATUS_ROUTE: Record<string, (id: string) => string> = {
  assigned: (id) => `/operator/service/${id}`,
  on_route: (id) => `/operator/service/${id}`,
  on_site: (id) => `/operator/service/${id}`,
  towing: (id) => `/operator/service/${id}`,
  delivered: (id) => `/operator/receipt/${id}`,
  entered_shop: (id) => `/operator/receipt/${id}`,
};

export function TowOperatorProvider({ children }: { children: ReactNode }) {
  const [unit, setUnit] = useState<TowUnitInfo | null>(null);
  const [dispatch, setDispatch] = useState<DispatchResponse | null>(null);
  const [available, setAvailableState] = useState(false);
  const [history, setHistory] = useState<DispatchResponse[]>([]);
  const [loading, setLoading] = useState(true);
  const nav = useNavigate();
  const location = useLocation();
  const { offers, pendingCount, accept, reject } = useNotifications();

  const refreshHistory = useCallback(async () => {
    try {
      const h = await fetchMyHistory();
      setHistory(h);
    } catch { /* ignore */ }
  }, []);

  const handleSetAvailable = useCallback(async (v: boolean) => {
    setAvailableState(v);
    try {
      if (unit) await setAvailability(unit.id, v);
    } catch {
      setAvailableState(!v);
    }
  }, [unit]);

  const acceptOffer = useCallback(async (offerId: string) => {
    const result = await respondToOffer(offerId, "accept");
    return result;
  }, []);

  const rejectOffer = useCallback(async (offerId: string) => {
    await reject(offerId);
  }, [reject]);

  useEffect(() => {
    (async () => {
      try {
        const [units, active] = await Promise.all([
          fetchMyUnits(),
          fetchMyActive(),
        ]);
        if (units.length > 0) {
          setUnit(units[0]);
          setAvailableState(units[0].available);
        }
        setDispatch(active);
        await refreshHistory();
        if (active && location.pathname === "/operator") {
          const routeFn = STATUS_ROUTE[active.status];
          if (routeFn) nav(routeFn(active.id), { replace: true });
        }
      } catch { /* ignore */ }
      finally { setLoading(false); }
    })();
  }, []);

  return (
    <Ctx.Provider value={{
      unit, dispatch, available, offers, pendingCount, loading,
      setDispatch, setAvailable: handleSetAvailable,
      acceptOffer, rejectOffer, history, refreshHistory,
    }}>
      {children}
    </Ctx.Provider>
  );
}

export function useTowOperator(): TowOperatorCtx {
  const ctx = useContext(Ctx);
  if (!ctx) throw new Error("useTowOperator must be used within TowOperatorProvider");
  return ctx;
}
```

- [ ] **Step 2: Create operator.css base**

Create `web/src/styles/operator.css` with base layout classes. All classes prefixed `.to-`:

```css
/* ═══════════════════════════════════════════════════
   Tow Operator App
   Design tokens only. 0px border-radius (except toggle).
   Min touch target: 44px. Designed for gloves.
   ═══════════════════════════════════════════════════ */

/* ── Page layout ── */
.to-page {
  min-height: 100dvh; background: var(--void); color: var(--ink);
  font-family: var(--font-sans); padding: 16px;
  display: flex; flex-direction: column;
}
.to-header {
  display: flex; justify-content: space-between; align-items: center;
  padding: 12px 0; margin-bottom: 16px;
}
.to-header-brand {
  font-family: var(--font-mono); font-size: 11px; letter-spacing: 0.12em;
  color: var(--muted); text-transform: uppercase;
}
.to-header-name {
  font-family: var(--font-sans); font-size: 14px; color: var(--ink-secondary);
}

/* ── Availability toggle ── */
.to-avail {
  display: flex; align-items: center; gap: 16px;
  padding: 20px; background: var(--surface); border: 1px solid var(--border);
  margin-bottom: 16px;
}
.to-avail-toggle {
  width: 56px; height: 32px; border-radius: 16px;
  background: var(--faint); border: none; cursor: pointer;
  position: relative; transition: background 0.2s;
  min-height: 44px; min-width: 56px;
}
.to-avail-toggle--on { background: var(--ok); }
.to-avail-toggle__dot {
  position: absolute; top: 4px; left: 4px;
  width: 24px; height: 24px; border-radius: 50%;
  background: white; transition: transform 0.2s;
}
.to-avail-toggle--on .to-avail-toggle__dot { transform: translateX(24px); }
.to-avail-label {
  font-family: var(--font-sans); font-size: 16px; font-weight: 600;
}
.to-avail-sub {
  font-family: var(--font-mono); font-size: 11px; letter-spacing: 0.04em;
  color: var(--muted); text-transform: uppercase;
}

/* ── Status dots ── */
.to-dot { width: 8px; height: 8px; border-radius: 50%; display: inline-block; margin-right: 8px; }
.to-dot--green { background: var(--ok); }
.to-dot--orange { background: var(--accent-hi); }
.to-dot--red { background: var(--bad); }
.to-dot--pulse { animation: to-pulse 2s infinite; }
@keyframes to-pulse {
  0%, 100% { opacity: 1; }
  50% { opacity: 0.4; }
}

/* ── CTA buttons ── */
.to-cta {
  display: block; width: 100%; padding: 16px;
  background: var(--accent); color: #000; border: none; cursor: pointer;
  font-family: var(--font-sans); font-size: 16px; font-weight: 600;
  text-align: center; min-height: 56px;
  transition: background 0.1s;
}
.to-cta:hover { background: var(--accent-hi); }
.to-cta:active { transform: scale(0.96); }
.to-cta:disabled { opacity: 0.4; cursor: not-allowed; transform: none; }

.to-cta--secondary {
  display: block; width: 100%; padding: 16px;
  background: transparent; color: var(--ink); border: 1px solid var(--faint);
  font-family: var(--font-sans); font-size: 16px; font-weight: 500;
  text-align: center; min-height: 56px; cursor: pointer;
}
.to-cta--secondary:hover { border-color: var(--accent); color: var(--accent-hi); }

.to-cta--danger {
  display: block; width: 100%; padding: 16px;
  background: var(--bad-dim); color: var(--bad); border: 1px solid var(--bad);
  font-family: var(--font-sans); font-size: 16px; font-weight: 600;
  text-align: center; min-height: 56px; cursor: pointer;
}
.to-cta--danger:disabled { opacity: 0.4; cursor: not-allowed; }

/* ── Ghost button ── */
.to-ghost {
  background: none; border: none; color: var(--muted);
  font-family: var(--font-sans); font-size: 16px; cursor: pointer;
  min-height: 44px; padding: 8px 24px;
}
.to-ghost:hover { color: var(--ink); }

/* ── Cards ── */
.to-card {
  background: var(--surface); border: 1px solid var(--border); padding: 16px;
  margin-bottom: 12px;
}

/* ── Stats row ── */
.to-stats {
  display: grid; grid-template-columns: 1fr 1fr; gap: 12px;
  margin-top: 16px;
}
.to-stat {
  background: var(--surface); border: 1px solid var(--border); padding: 16px;
}
.to-stat-label {
  font-family: var(--font-mono); font-size: 11px; letter-spacing: 0.08em;
  color: var(--muted); text-transform: uppercase; margin-bottom: 4px;
}
.to-stat-value {
  font-family: var(--font-display); font-size: 36px; font-weight: 700; line-height: 1;
}
.to-stat-value--green { color: var(--ok); }
.to-stat-sub {
  font-family: var(--font-sans); font-size: 13px; color: var(--ink-secondary);
  margin-top: 4px;
}

/* ── Mono labels ── */
.to-mono {
  font-family: var(--font-mono); font-size: 11px; letter-spacing: 0.04em;
  color: var(--muted); text-transform: uppercase;
}

/* ── Warning box ── */
.to-warning {
  border-left: 2px solid var(--warn); background: var(--warn-dim);
  padding: 12px 16px; margin: 16px 0;
  font-family: var(--font-sans); font-size: 14px; color: var(--ink-secondary);
}

/* ── Section title ── */
.to-section-label {
  font-family: var(--font-mono); font-size: 11px; letter-spacing: 0.08em;
  color: var(--muted); text-transform: uppercase; margin-bottom: 12px;
}

/* ── Light mode ── */
@media (prefers-color-scheme: light) {
  .to-page { --accent: #B26A0C; --accent-hi: #D4890A; }
  .to-card, .to-stat, .to-avail { background: var(--surface); }
}
```

- [ ] **Step 3: Add i18n keys to es.ts**

Add to `web/src/i18n/es.ts`:

```typescript
// Tow Operator
"to.brand": "REMO . GRUERO",
"to.available": "Disponible",
"to.unavailable": "No disponible",
"to.receivingOffers": "Recibiendo ofertas",
"to.offerNew": "OFERTA NUEVA",
"to.accept": "Aceptar",
"to.pass": "Paso",
"to.today": "HOY",
"to.services": "servicios",
"to.toCollect": "A COBRAR",
"to.thisWeek": "esta semana",
// Service
"to.goingToLocation": "YENDO AL LUGAR",
"to.service": "SERVICIO",
"to.arrivedAt": "llegas",
"to.km": "km",
"to.arrivedBtn": "Llegue al lugar",
"to.atLocation": "EN EL LUGAR",
"to.beforeLoading": "Antes de cargar",
"to.photosRequired": "FOTOS OBLIGATORIAS",
"to.photoFront": "FRENTE",
"to.photoSide": "LATERAL",
"to.photoBack": "ATRAS",
"to.photoDash": "TABLERO",
"to.clientCode": "CODIGO DEL CLIENTE",
"to.askCode": "Pediselo a {name}. Confirma que entrego el vehiculo.",
"to.startTow": "Iniciar traslado",
"to.reportProblem": "Reportar un problema",
// Vehicle not found
"to.vehicleNotFound": "NO ENCUENTRO EL VEHICULO",
"to.notFoundTitle": "Estas en el punto y no esta el auto",
"to.notFoundSub": "Registra que llegaste. Con la foto y el GPS queda probado, y el traslado en falso se te paga igual.",
"to.proofOfArrival": "PRUEBA DE LLEGADA",
"to.gpsOk": "GPS OK",
"to.otherAngle": "OTRO ANGULO",
"to.callClient": "Llamar a {name}",
"to.attempts": "INTENTOS",
"to.notifyDispatch": "Avisar al despacho",
"to.waitWarning": "Espera 10 minutos antes de cerrar. El cliente puede haber ido a buscar agua o estar sin senal.",
"to.mandatoryWait": "de espera obligatoria",
"to.closeFalse": "Cerrar como traslado en falso",
// Cant continue
"to.cantContinue": "NO PUEDO SEGUIR",
"to.cantContinueTitle": "Decinos que paso",
"to.cantContinueSub": "El despacho reasigna al toque. Cancelar por rotura no te baja la prioridad; hacerlo sin motivo si.",
"to.reasonBroken": "Se me rompio la unidad",
"to.reasonBrokenSub": "No afecta tu prioridad . pedi auxilio",
"to.reasonWrongCar": "El auto no es el que decia",
"to.reasonWrongCarSub": "Es un 4x4 y no entra en la plancha",
"to.reasonNoAccess": "No puedo acceder al lugar",
"to.reasonNoAccessSub": "Camino cortado, subsuelo, barro",
"to.reasonUnsafe": "Situacion insegura",
"to.reasonUnsafeSub": "Se avisa a la policia y al despacho",
"to.releaseService": "Liberar el servicio",
// Towing
"to.inTransit": "EN TRASLADO",
"to.kmRemaining": "km hasta destino",
// Onboarding
"to.onboardingStep": "ALTA DE GRUERO . PASO {n} DE 4",
"to.step1Title": "Tus datos",
"to.step2Title": "Tu unidad",
"to.typePlancha": "Plancha",
"to.typePlanchaSub": "El auto viaja arriba, sin tocar el piso",
"to.typeRemolque": "Remolque de eje",
"to.typeRemolqueSub": "Levanta un eje; no sirve para 4x4 ni automaticos",
"to.typePesada": "Pesada",
"to.typePesadaSub": "Camionetas, utilitarios, hasta 6.000 kg",
"to.unitData": "DATOS DE LA UNIDAD",
"to.hasWinch": "Tiene cabrestante",
"to.canLoadMotos": "Puede cargar motos",
"to.capacityWarning": "Con esto el sistema sabe que ofertas mandarte. Si declaras mal la capacidad, vas a recibir viajes que no podes hacer.",
"to.nextPapers": "Seguir con los papeles",
"to.step3Title": "Tus papeles",
"to.step4Title": "Confirmacion",
// Review
"to.inReview": "EN REVISION",
"to.reviewTitle": "Estamos verificando todo",
"to.reviewSub": "Suele tardar menos de un dia habil. Te avisamos cuando puedas empezar a recibir ofertas.",
"to.personalData": "Datos personales",
"to.unitAndCapacity": "Unidad y capacidad",
"to.licenseAndInsurance": "Licencia y seguro",
"to.vtv": "VTV",
"to.statusOk": "OK",
"to.statusReviewing": "REVISANDO",
"to.upload": "Subir",
"to.whileYouWait": "MIENTRAS ESPERAS",
"to.practiceDesc": "Podes mirar como funciona una oferta y como se cargan las fotos de un servicio. Son 3 minutos.",
"to.practiceBtn": "Ver el recorrido de practica",
"to.talkSupport": "Hablar con soporte",
"to.registrationStarted": "Alta iniciada el {date} . legajo {code}",
// Legajo
"to.myLegajo": "MI LEGAJO",
"to.rating": "CALIFICACION",
"to.avgArrival": "LLEGADA",
"to.papers": "PAPELES",
"to.proLicense": "Licencia profesional",
"to.unitInsurance": "Seguro de la unidad",
"to.expires": "VENCE",
"to.expiresIn": "VENCE EN {n} DIAS",
"to.vtvWarning": "Si la VTV vence, dejas de recibir ofertas hasta que la subas. Te avisamos 30, 15 y 5 dias antes.",
"to.myUnit": "MI UNIDAD",
"to.viewSettlements": "Ver mis liquidaciones",
// Receipt
"to.serviceCost": "Costo del servicio",
"to.coveredBy": "Cubrio {name}",
"to.youPaid": "Pagaste",
"to.downloadReceipt": "Descargar comprobante",
"to.downloadAll": "Descargar todos los comprobantes",
"to.reportServiceProblem": "Reportar un problema con este servicio",
// Offer fullscreen
"to.offerVehicle": "PLANCHA . NO ARRANCA",
"to.pickup": "Punto de recogida",
"to.destination": "Destino",
"to.kmFromYou": "a {n} km tuyo",
"to.kmTransfer": "KM DE TRASLADO",
"to.payTerms": "PAGO A 15 DIAS",
// Navigation
"to.navGoogle": "Google Maps",
"to.navWaze": "Waze",
"to.clientNote": "Nota del cliente",
```

Add equivalent English translations to `en.ts`.

- [ ] **Step 4: Update App.tsx routing**

Add imports and routes for all 7 tow operator pages. Wrap each in `TowOperatorProvider`:

```tsx
import { TowOperatorProvider } from "./contexts/TowOperatorContext";
import TowHome from "./pages/TowHome";
import TowOffer from "./pages/TowOffer";
import TowService from "./pages/TowService";
import TowOnboarding from "./pages/TowOnboarding";
import TowReview from "./pages/TowReview";
import TowLegajo from "./pages/TowLegajo";
import TowReceipt from "./pages/TowReceipt";

// Add routes (keep /my-services as fallback):
<Route path="/operator" element={<RoleGuard roles={["tow_operator"]}><TowOperatorProvider><TowHome /></TowOperatorProvider></RoleGuard>} />
<Route path="/operator/offer" element={<RoleGuard roles={["tow_operator"]}><TowOperatorProvider><TowOffer /></TowOperatorProvider></RoleGuard>} />
<Route path="/operator/service/:id" element={<RoleGuard roles={["tow_operator"]}><TowOperatorProvider><TowService /></TowOperatorProvider></RoleGuard>} />
<Route path="/operator/onboarding" element={<RoleGuard roles={["tow_operator"]}><TowOperatorProvider><TowOnboarding /></TowOperatorProvider></RoleGuard>} />
<Route path="/operator/review" element={<RoleGuard roles={["tow_operator"]}><TowOperatorProvider><TowReview /></TowOperatorProvider></RoleGuard>} />
<Route path="/operator/legajo" element={<RoleGuard roles={["tow_operator"]}><TowOperatorProvider><TowLegajo /></TowOperatorProvider></RoleGuard>} />
<Route path="/operator/receipt/:id" element={<RoleGuard roles={["tow_operator"]}><TowOperatorProvider><TowReceipt /></TowOperatorProvider></RoleGuard>} />
```

- [ ] **Step 5: Update roleHome in auth.tsx**

Change line 38 of `web/src/auth.tsx`:

```typescript
// Before:
if (r.includes("tow_operator")) return "/my-services";
// After:
if (r.includes("tow_operator")) return "/operator";
```

- [ ] **Step 6: Import operator.css in index.css**

Add to `web/src/styles/index.css`:

```css
@import "./operator.css";
```

- [ ] **Step 7: Create placeholder pages for TypeScript compilation**

Create minimal placeholder files for all 7 pages so the routes compile:

`web/src/pages/TowHome.tsx`:
```tsx
export default function TowHome() { return <div className="to-page">TowHome</div>; }
```

Same pattern for TowOffer, TowService, TowOnboarding, TowReview, TowLegajo, TowReceipt.

- [ ] **Step 8: Verify TypeScript compiles**

Run: `cd web && npx tsc --noEmit`

- [ ] **Step 9: Commit**

```bash
git add web/src/contexts/TowOperatorContext.tsx web/src/styles/operator.css web/src/App.tsx web/src/auth.tsx web/src/i18n/es.ts web/src/i18n/en.ts web/src/styles/index.css web/src/pages/TowHome.tsx web/src/pages/TowOffer.tsx web/src/pages/TowService.tsx web/src/pages/TowOnboarding.tsx web/src/pages/TowReview.tsx web/src/pages/TowLegajo.tsx web/src/pages/TowReceipt.tsx
git commit -m "feat: tow operator foundation (context, routing, i18n, CSS base)"
```

---

### Task 2: Shared Components (RadioCard, CountdownTimer, PhotoGrid, DeliveryCodeInput, DocumentChecklist)

**Files:**
- Create: `web/src/components/RadioCard.tsx`
- Create: `web/src/components/CountdownTimer.tsx`
- Create: `web/src/components/PhotoGrid.tsx`
- Create: `web/src/components/DeliveryCodeInput.tsx`
- Create: `web/src/components/DocumentChecklist.tsx`
- Modify: `web/src/styles/operator.css` (add component styles)

**Interfaces:**
- Produces: `RadioCard` — `{ title: string, description: string, selected: boolean, onClick: () => void }`
- Produces: `CountdownTimer` — `{ expiresAt: string, ttl?: number, onExpire?: () => void, className?: string }`
- Produces: `PhotoGrid` — `{ slots: { label: string, key: string }[], photos: Record<string, string>, onCapture: (key: string) => void }`
- Produces: `DeliveryCodeInput` — `{ value: string, onChange: (v: string) => void }`
- Produces: `DocumentChecklist` — `{ items: { name: string, status: "ok" | "reviewing" | "error", detail?: string, onAction?: () => void }[] }`

- [ ] **Step 1: Create RadioCard**

Create `web/src/components/RadioCard.tsx`:

```tsx
interface RadioCardProps {
  title: string;
  description: string;
  selected: boolean;
  onClick: () => void;
}

export default function RadioCard({ title, description, selected, onClick }: RadioCardProps) {
  return (
    <button
      className={`to-radio-card${selected ? " to-radio-card--selected" : ""}`}
      onClick={onClick}
      type="button"
    >
      <div className="to-radio-card-content">
        <strong className="to-radio-card-title">{title}</strong>
        <span className="to-radio-card-desc">{description}</span>
      </div>
      {selected && <span className="to-radio-card-check">&#10003;</span>}
    </button>
  );
}
```

- [ ] **Step 2: Create CountdownTimer**

Create `web/src/components/CountdownTimer.tsx`:

```tsx
import { useState, useEffect } from "react";

interface CountdownTimerProps {
  expiresAt: string;
  ttl?: number;
  onExpire?: () => void;
  className?: string;
  format?: "seconds" | "mmss";
}

export default function CountdownTimer({ expiresAt, ttl = 45, onExpire, className, format = "seconds" }: CountdownTimerProps) {
  const [remaining, setRemaining] = useState(() => secondsLeft(expiresAt));

  useEffect(() => {
    const id = setInterval(() => {
      const left = secondsLeft(expiresAt);
      setRemaining(left);
      if (left <= 0 && onExpire) onExpire();
    }, 1_000);
    return () => clearInterval(id);
  }, [expiresAt, onExpire]);

  const expired = remaining <= 0;
  const display = format === "mmss"
    ? `${String(Math.floor(remaining / 60)).padStart(2, "0")}:${String(remaining % 60).padStart(2, "0")}`
    : `${remaining}`;

  return (
    <span className={`to-timer${expired ? " to-timer--expired" : ""} ${className ?? ""}`}>
      {expired ? "0:00" : display}
    </span>
  );
}

function secondsLeft(expiresAt: string): number {
  const diff = new Date(expiresAt).getTime() - Date.now();
  return Math.max(0, Math.ceil(diff / 1_000));
}
```

- [ ] **Step 3: Create PhotoGrid**

Create `web/src/components/PhotoGrid.tsx`:

```tsx
import { useRef } from "react";

interface PhotoSlot {
  label: string;
  key: string;
}

interface PhotoGridProps {
  slots: PhotoSlot[];
  photos: Record<string, string>;
  onCapture: (key: string, dataUrl: string) => void;
  count: number;
  total: number;
}

export default function PhotoGrid({ slots, photos, onCapture, count, total }: PhotoGridProps) {
  return (
    <div className="to-photo-section">
      <div className="to-photo-header">
        <span className="to-section-label">FOTOS OBLIGATORIAS</span>
        <span className="to-photo-counter">{count} DE {total}</span>
      </div>
      <div className="to-photo-grid">
        {slots.map((slot) => (
          <PhotoSlotCell
            key={slot.key}
            slot={slot}
            photo={photos[slot.key]}
            onCapture={(dataUrl) => onCapture(slot.key, dataUrl)}
          />
        ))}
      </div>
    </div>
  );
}

function PhotoSlotCell({ slot, photo, onCapture }: { slot: PhotoSlot; photo?: string; onCapture: (dataUrl: string) => void }) {
  const inputRef = useRef<HTMLInputElement>(null);

  function handleFile(e: React.ChangeEvent<HTMLInputElement>) {
    const file = e.target.files?.[0];
    if (!file) return;
    const reader = new FileReader();
    reader.onload = () => {
      const img = new Image();
      img.onload = () => {
        const canvas = document.createElement("canvas");
        const max = 1024;
        let w = img.width, h = img.height;
        if (w > max || h > max) {
          const ratio = Math.min(max / w, max / h);
          w = Math.round(w * ratio);
          h = Math.round(h * ratio);
        }
        canvas.width = w; canvas.height = h;
        canvas.getContext("2d")!.drawImage(img, 0, 0, w, h);
        onCapture(canvas.toDataURL("image/jpeg", 0.7));
      };
      img.src = reader.result as string;
    };
    reader.readAsDataURL(file);
  }

  return (
    <button className={`to-photo-slot${photo ? " to-photo-slot--filled" : ""}`} onClick={() => inputRef.current?.click()}>
      {photo ? (
        <img src={photo} alt={slot.label} className="to-photo-slot-img" />
      ) : (
        <div className="to-photo-slot-empty">
          <svg width="24" height="24" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="1.5"><rect x="3" y="5" width="18" height="14" /><circle cx="12" cy="12" r="3" /><path d="M7 5V3h10v2" /></svg>
        </div>
      )}
      <span className="to-photo-slot-label">{slot.label}</span>
      <input ref={inputRef} type="file" accept="image/*" capture="environment" style={{ display: "none" }} onChange={handleFile} />
    </button>
  );
}
```

- [ ] **Step 4: Create DeliveryCodeInput**

Create `web/src/components/DeliveryCodeInput.tsx`:

```tsx
import { useRef } from "react";

interface DeliveryCodeInputProps {
  value: string;
  onChange: (v: string) => void;
}

export default function DeliveryCodeInput({ value, onChange }: DeliveryCodeInputProps) {
  const refs = [useRef<HTMLInputElement>(null), useRef<HTMLInputElement>(null), useRef<HTMLInputElement>(null), useRef<HTMLInputElement>(null)];
  const digits = value.padEnd(4, " ").split("").slice(0, 4);

  function handleChange(index: number, char: string) {
    const filtered = char.replace(/\D/g, "").slice(0, 1);
    const arr = [...digits.map((d) => d.trim())];
    arr[index] = filtered;
    onChange(arr.join(""));
    if (filtered && index < 3) refs[index + 1].current?.focus();
  }

  function handleKeyDown(index: number, e: React.KeyboardEvent) {
    if (e.key === "Backspace" && !digits[index].trim() && index > 0) {
      refs[index - 1].current?.focus();
    }
  }

  return (
    <div className="to-code-inputs">
      {digits.map((d, i) => (
        <input
          key={i}
          ref={refs[i]}
          className="to-code-digit"
          type="tel"
          inputMode="numeric"
          maxLength={1}
          value={d.trim()}
          onChange={(e) => handleChange(i, e.target.value)}
          onKeyDown={(e) => handleKeyDown(i, e)}
        />
      ))}
    </div>
  );
}
```

- [ ] **Step 5: Create DocumentChecklist**

Create `web/src/components/DocumentChecklist.tsx`:

```tsx
interface DocItem {
  name: string;
  status: "ok" | "reviewing" | "error";
  detail?: string;
  onAction?: () => void;
  actionLabel?: string;
}

interface DocumentChecklistProps {
  items: DocItem[];
}

export default function DocumentChecklist({ items }: DocumentChecklistProps) {
  return (
    <div className="to-doc-checklist">
      {items.map((item) => (
        <div key={item.name} className={`to-doc-item to-doc-item--${item.status}`}>
          <span className="to-doc-icon">
            {item.status === "ok" && <span className="to-doc-check">&#10003;</span>}
            {item.status === "reviewing" && <span className="to-doc-clock">&#9201;</span>}
            {item.status === "error" && <span className="to-doc-warn">&#9888;</span>}
          </span>
          <div className="to-doc-info">
            <span className="to-doc-name">{item.name}</span>
            {item.detail && <span className="to-doc-detail">{item.detail}</span>}
          </div>
          <div className="to-doc-right">
            {item.status === "ok" && <span className="to-doc-status to-doc-status--ok">OK</span>}
            {item.status === "reviewing" && <span className="to-doc-status to-doc-status--reviewing">REVISANDO</span>}
            {item.onAction && (
              <button className="to-doc-action" onClick={item.onAction}>
                {item.actionLabel ?? "Subir"}
              </button>
            )}
          </div>
        </div>
      ))}
    </div>
  );
}
```

- [ ] **Step 6: Add component CSS to operator.css**

Append to `web/src/styles/operator.css`:

```css
/* ── RadioCard ── */
.to-radio-card {
  display: flex; align-items: center; gap: 12px; width: 100%;
  padding: 16px; background: var(--surface); border: 1px solid var(--border);
  cursor: pointer; text-align: left; min-height: 60px; margin-bottom: 8px;
}
.to-radio-card--selected { border-color: var(--accent); background: var(--accent-glow); }
.to-radio-card-content { flex: 1; }
.to-radio-card-title { display: block; font-family: var(--font-sans); font-size: 16px; font-weight: 600; color: var(--ink); }
.to-radio-card-desc { display: block; font-family: var(--font-sans); font-size: 13px; color: var(--ink-secondary); margin-top: 2px; }
.to-radio-card-check { font-size: 18px; color: var(--accent-hi); }

/* ── CountdownTimer ── */
.to-timer { font-family: var(--font-mono); font-weight: 600; color: var(--bad); }
.to-timer--expired { opacity: 0.5; }

/* ── PhotoGrid ── */
.to-photo-header { display: flex; justify-content: space-between; align-items: center; margin-bottom: 12px; }
.to-photo-counter { font-family: var(--font-mono); font-size: 13px; color: var(--accent-hi); }
.to-photo-grid { display: grid; grid-template-columns: 1fr 1fr; gap: 8px; }
.to-photo-slot {
  aspect-ratio: 4/3; background: var(--surface); border: 1px dashed var(--faint);
  display: flex; flex-direction: column; align-items: center; justify-content: center;
  gap: 8px; cursor: pointer; min-height: 100px; color: var(--muted);
}
.to-photo-slot--filled { border-style: solid; border-color: var(--ok); }
.to-photo-slot-img { width: 100%; height: 100%; object-fit: cover; }
.to-photo-slot-label { font-family: var(--font-mono); font-size: 10px; letter-spacing: 0.06em; text-transform: uppercase; }
.to-photo-slot-empty svg { opacity: 0.4; }

/* ── DeliveryCodeInput ── */
.to-code-inputs { display: flex; gap: 12px; justify-content: center; }
.to-code-digit {
  width: 64px; height: 72px; text-align: center;
  font-family: var(--font-mono); font-size: 36px; font-weight: 700;
  background: var(--surface); border: 1px solid var(--border); color: var(--ink);
}
.to-code-digit:focus { border-color: var(--accent); outline: none; box-shadow: 0 0 0 2px var(--accent-glow); }

/* ── DocumentChecklist ── */
.to-doc-checklist { display: flex; flex-direction: column; gap: 4px; }
.to-doc-item {
  display: flex; align-items: center; gap: 12px;
  padding: 12px 0; border-bottom: 1px solid var(--border);
}
.to-doc-icon { width: 24px; text-align: center; font-size: 16px; }
.to-doc-check { color: var(--ok); }
.to-doc-clock { color: var(--accent-hi); }
.to-doc-warn { color: var(--bad); }
.to-doc-info { flex: 1; }
.to-doc-name { font-family: var(--font-sans); font-size: 15px; color: var(--ink); display: block; }
.to-doc-detail { font-family: var(--font-sans); font-size: 13px; color: var(--bad); display: block; margin-top: 2px; }
.to-doc-right { display: flex; align-items: center; gap: 8px; }
.to-doc-status { font-family: var(--font-mono); font-size: 11px; letter-spacing: 0.04em; }
.to-doc-status--ok { color: var(--ok); }
.to-doc-status--reviewing { color: var(--accent-hi); }
.to-doc-action {
  font-family: var(--font-sans); font-size: 13px; font-weight: 600;
  color: var(--bad); background: transparent; border: 1px solid var(--bad);
  padding: 6px 16px; cursor: pointer; min-height: 44px;
}
```

- [ ] **Step 7: Verify TypeScript compiles and commit**

Run: `cd web && npx tsc --noEmit`

```bash
git add web/src/components/RadioCard.tsx web/src/components/CountdownTimer.tsx web/src/components/PhotoGrid.tsx web/src/components/DeliveryCodeInput.tsx web/src/components/DocumentChecklist.tsx web/src/styles/operator.css
git commit -m "feat: add shared components (RadioCard, CountdownTimer, PhotoGrid, DeliveryCodeInput, DocumentChecklist)"
```

---

### Task 3: TowHome page

**Files:**
- Modify: `web/src/pages/TowHome.tsx` (replace placeholder)
- Modify: `web/src/styles/operator.css` (add home-specific styles)

**Interfaces:**
- Consumes: `useTowOperator()` — `{ unit, available, offers, setAvailable, acceptOffer, rejectOffer, history }`
- Consumes: `CountdownTimer` component
- Consumes: `useLang()`, `useNavigate()`, `useAuth()`
- Produces: `/operator` page matching G1 screen 1 mockup

- [ ] **Step 1: Implement TowHome**

Replace `web/src/pages/TowHome.tsx` with full implementation:

```tsx
import { useMemo } from "react";
import { useNavigate } from "react-router-dom";
import { useLang } from "../i18n";
import { useAuth } from "../auth";
import { useTowOperator } from "../contexts/TowOperatorContext";
import CountdownTimer from "../components/CountdownTimer";
import { useToast } from "../components/Toast";

export default function TowHome() {
  const { t } = useLang();
  const nav = useNavigate();
  const { user } = useAuth();
  const { toast } = useToast();
  const { unit, available, offers, setAvailable, acceptOffer, rejectOffer, setDispatch, history } = useTowOperator();

  // Stats: today's count + this week's earnings
  const todayCount = useMemo(() => {
    const today = new Date().toDateString();
    return history.filter((h) => new Date(h.dttm_created).toDateString() === today && h.status === "exited_shop").length;
  }, [history]);

  const weekTotal = useMemo(() => {
    const now = new Date();
    const weekAgo = new Date(now.getTime() - 7 * 24 * 60 * 60 * 1000);
    return history
      .filter((h) => new Date(h.dttm_created) >= weekAgo && h.status === "exited_shop")
      .length * 15200; // placeholder pricing
  }, [history]);

  const currentOffer = offers[0] ?? null;

  async function handleAccept() {
    if (!currentOffer) return;
    try {
      const result = await acceptOffer(currentOffer.offer_id);
      setDispatch({ id: result.dispatch_id } as any);
      nav(`/operator/service/${result.dispatch_id}`);
    } catch (e: unknown) {
      toast(e instanceof Error ? e.message : String(e), "error");
    }
  }

  async function handlePass() {
    if (!currentOffer) return;
    try {
      await rejectOffer(currentOffer.offer_id);
    } catch (e: unknown) {
      toast(e instanceof Error ? e.message : String(e), "error");
    }
  }

  function handleOfferTap() {
    if (currentOffer) nav("/operator/offer");
  }

  return (
    <div className="to-page to-home">
      {/* Header */}
      <div className="to-header">
        <span className="to-header-brand">{t("to.brand")}</span>
        <span className="to-header-name">{user?.userId?.slice(0, 8) ?? ""}</span>
      </div>

      {/* Availability toggle */}
      <div className="to-avail">
        <button
          className={`to-avail-toggle${available ? " to-avail-toggle--on" : ""}`}
          onClick={() => setAvailable(!available)}
        >
          <span className="to-avail-toggle__dot" />
        </button>
        <div>
          <div className="to-avail-label">{available ? t("to.available") : t("to.unavailable")}</div>
          {available && unit && (
            <div className="to-avail-sub">{t("to.receivingOffers")} . {unit.plate}</div>
          )}
        </div>
      </div>

      {/* Offer card (inline) */}
      {currentOffer && (
        <div className="to-offer-card" onClick={handleOfferTap}>
          <div className="to-offer-card-header">
            <span className="to-offer-badge">{t("to.offerNew")}</span>
            <CountdownTimer expiresAt={currentOffer.expires_at} className="to-offer-timer" />
          </div>
          <div className="to-offer-card-body">
            <div className="to-offer-vehicle">
              <span className="to-offer-vehicle-name">{currentOffer.vehicle_plate}</span>
            </div>
            {currentOffer.incident_lat != null && currentOffer.incident_lon != null && (
              <div className="to-offer-location">
                <span className="to-offer-pickup-dot" />
                <span>{currentOffer.incident_lat.toFixed(4)}, {currentOffer.incident_lon.toFixed(4)}</span>
              </div>
            )}
          </div>
          <div className="to-offer-card-actions">
            <button className="to-ghost" onClick={(e) => { e.stopPropagation(); handlePass(); }}>
              {t("to.pass")}
            </button>
            <button className="to-cta to-offer-accept-btn" onClick={(e) => { e.stopPropagation(); handleAccept(); }}>
              {t("to.accept")}
            </button>
          </div>
        </div>
      )}

      {/* Daily stats */}
      <div className="to-stats">
        <div className="to-stat">
          <div className="to-stat-label">{t("to.today")}</div>
          <div className="to-stat-value">{todayCount}</div>
          <div className="to-stat-sub">{t("to.services")}</div>
        </div>
        <div className="to-stat">
          <div className="to-stat-label">{t("to.toCollect")}</div>
          <div className="to-stat-value to-stat-value--green">$ {weekTotal.toLocaleString("es-AR")}</div>
          <div className="to-stat-sub">{t("to.thisWeek")}</div>
        </div>
      </div>
    </div>
  );
}
```

- [ ] **Step 2: Add offer card CSS**

Append to `web/src/styles/operator.css`:

```css
/* ── TowHome: Offer card ── */
.to-offer-card {
  background: var(--surface); border: 1px solid var(--border);
  border-left: 3px solid var(--accent); padding: 16px; margin-bottom: 16px;
  cursor: pointer;
}
.to-offer-card-header {
  display: flex; justify-content: space-between; align-items: center;
  margin-bottom: 12px;
}
.to-offer-badge {
  font-family: var(--font-mono); font-size: 11px; letter-spacing: 0.06em;
  text-transform: uppercase; color: #000; background: var(--accent);
  padding: 4px 8px; font-weight: 600;
}
.to-offer-timer { font-size: 20px; }
.to-offer-vehicle-name {
  font-family: var(--font-display); font-size: 24px; font-weight: 700;
}
.to-offer-location {
  font-family: var(--font-sans); font-size: 14px; color: var(--ink-secondary);
  display: flex; align-items: center; gap: 8px; margin-top: 8px;
}
.to-offer-pickup-dot {
  width: 10px; height: 10px; background: var(--accent); display: inline-block;
}
.to-offer-card-actions {
  display: flex; gap: 12px; margin-top: 16px; align-items: center;
  justify-content: flex-end;
}
.to-offer-accept-btn { width: auto; min-width: 120px; }
```

- [ ] **Step 3: Verify and commit**

Run: `cd web && npx tsc --noEmit`

```bash
git add web/src/pages/TowHome.tsx web/src/styles/operator.css
git commit -m "feat: implement TowHome page (availability toggle, offer card, daily stats)"
```

---

### Task 4: TowOffer page (fullscreen yellow)

**Files:**
- Modify: `web/src/pages/TowOffer.tsx` (replace placeholder)
- Modify: `web/src/styles/operator.css` (add offer fullscreen styles)

**Interfaces:**
- Consumes: `useTowOperator()` — `{ offers, acceptOffer, rejectOffer, setDispatch }`
- Consumes: `CountdownTimer` component
- Produces: `/operator/offer` page matching G2 mockup — fullscreen amber background

- [ ] **Step 1: Implement TowOffer**

Replace `web/src/pages/TowOffer.tsx`:

```tsx
import { useEffect } from "react";
import { useNavigate } from "react-router-dom";
import { useLang } from "../i18n";
import { useTowOperator } from "../contexts/TowOperatorContext";
import CountdownTimer from "../components/CountdownTimer";
import { useToast } from "../components/Toast";

export default function TowOffer() {
  const { t } = useLang();
  const nav = useNavigate();
  const { toast } = useToast();
  const { offers, acceptOffer, rejectOffer, setDispatch } = useTowOperator();
  const offer = offers[0] ?? null;

  useEffect(() => {
    if (!offer) nav("/operator", { replace: true });
  }, [offer, nav]);

  if (!offer) return null;

  async function handleAccept() {
    try {
      const result = await acceptOffer(offer!.offer_id);
      setDispatch({ id: result.dispatch_id } as any);
      nav(`/operator/service/${result.dispatch_id}`);
    } catch (e: unknown) {
      toast(e instanceof Error ? e.message : String(e), "error");
    }
  }

  async function handlePass() {
    try {
      await rejectOffer(offer!.offer_id);
      nav("/operator", { replace: true });
    } catch (e: unknown) {
      toast(e instanceof Error ? e.message : String(e), "error");
    }
  }

  function handleExpire() {
    nav("/operator", { replace: true });
  }

  return (
    <div className="to-offer-fullscreen">
      <div className="to-offer-fs-header">
        <span className="to-offer-fs-label">{t("to.offerNew")}</span>
        <CountdownTimer
          expiresAt={offer.expires_at}
          onExpire={handleExpire}
          className="to-offer-fs-timer"
        />
      </div>

      <div className="to-offer-fs-body">
        <h1 className="to-offer-fs-vehicle">{offer.vehicle_plate}</h1>

        {offer.incident_lat != null && offer.incident_lon != null && (
          <div className="to-offer-fs-locations">
            <div className="to-offer-fs-loc">
              <span className="to-offer-fs-dot to-offer-fs-dot--filled" />
              <div>
                <strong>{offer.incident_lat.toFixed(4)}, {offer.incident_lon.toFixed(4)}</strong>
              </div>
            </div>
          </div>
        )}
      </div>

      <div className="to-offer-fs-footer">
        <button className="to-offer-fs-accept" onClick={handleAccept}>
          {t("to.accept")}
        </button>
        <button className="to-offer-fs-pass" onClick={handlePass}>
          {t("to.pass")}
        </button>
      </div>
    </div>
  );
}
```

- [ ] **Step 2: Add fullscreen offer CSS**

```css
/* ── TowOffer: Fullscreen ── */
.to-offer-fullscreen {
  min-height: 100dvh; background: var(--accent-hi); color: #000;
  display: flex; flex-direction: column; padding: 24px;
  font-family: var(--font-sans);
}
.to-offer-fs-header {
  display: flex; justify-content: space-between; align-items: center;
}
.to-offer-fs-label {
  font-family: var(--font-mono); font-size: 11px; letter-spacing: 0.08em;
  text-transform: uppercase;
}
.to-offer-fs-timer {
  font-family: var(--font-mono); font-size: 28px; font-weight: 700;
  color: #000;
}
.to-offer-fs-body { flex: 1; display: flex; flex-direction: column; justify-content: center; }
.to-offer-fs-vehicle {
  font-family: var(--font-display); font-size: 48px; font-weight: 800;
  line-height: 1.1; margin-bottom: 16px;
}
.to-offer-fs-locations { margin-top: 24px; }
.to-offer-fs-loc {
  display: flex; align-items: flex-start; gap: 12px; margin-bottom: 16px;
  font-size: 16px;
}
.to-offer-fs-dot {
  width: 12px; height: 12px; margin-top: 4px; flex-shrink: 0;
}
.to-offer-fs-dot--filled { background: #000; }
.to-offer-fs-dot--empty { border: 2px solid #000; }
.to-offer-fs-footer { margin-top: auto; }
.to-offer-fs-accept {
  display: block; width: 100%; padding: 20px;
  background: #000; color: var(--accent-hi); border: none;
  font-family: var(--font-sans); font-size: 18px; font-weight: 600;
  text-align: center; min-height: 64px; cursor: pointer;
}
.to-offer-fs-pass {
  display: block; width: 100%; padding: 16px;
  background: none; border: none; color: rgba(0,0,0,0.5);
  font-family: var(--font-sans); font-size: 16px;
  text-align: center; min-height: 44px; cursor: pointer;
}

@media (prefers-color-scheme: light) {
  .to-offer-fullscreen { background: #B26A0C; color: #000; }
  .to-offer-fs-accept { color: #B26A0C; }
}
```

- [ ] **Step 3: Verify and commit**

Run: `cd web && npx tsc --noEmit`

```bash
git add web/src/pages/TowOffer.tsx web/src/styles/operator.css
git commit -m "feat: implement TowOffer fullscreen page (amber bg, countdown, accept/pass)"
```

---

### Task 5: TowService page (on_route + on_site + vehicle_not_found + cant_continue + towing views)

**Files:**
- Modify: `web/src/pages/TowService.tsx` (replace placeholder)
- Modify: `web/src/styles/operator.css` (add service view styles)

**Interfaces:**
- Consumes: `useTowOperator()`, `fetchDispatch()`, `transitionDispatch()`
- Consumes: `PhotoGrid`, `DeliveryCodeInput`, `CountdownTimer`, `RadioCard`
- Produces: `/operator/service/:id` page matching G1 screens 2-3 and G4 screens

- [ ] **Step 1: Implement TowService**

Replace `web/src/pages/TowService.tsx`. This is the largest page (~350 lines). Structure:

```tsx
import { useState, useEffect, useCallback } from "react";
import { useParams, useNavigate } from "react-router-dom";
import { useLang } from "../i18n";
import { useTowOperator } from "../contexts/TowOperatorContext";
import { fetchDispatch, transitionDispatch } from "../api";
import PhotoGrid from "../components/PhotoGrid";
import DeliveryCodeInput from "../components/DeliveryCodeInput";
import CountdownTimer from "../components/CountdownTimer";
import RadioCard from "../components/RadioCard";
import { useToast } from "../components/Toast";
import type { DispatchResponse } from "../api";

const PHOTO_SLOTS = [
  { label: "FRENTE", key: "front" },
  { label: "LATERAL", key: "side" },
  { label: "ATRAS", key: "back" },
  { label: "TABLERO", key: "dash" },
];

const CANT_REASONS = [
  { id: "broken", titleKey: "to.reasonBroken", descKey: "to.reasonBrokenSub" },
  { id: "wrong_car", titleKey: "to.reasonWrongCar", descKey: "to.reasonWrongCarSub" },
  { id: "no_access", titleKey: "to.reasonNoAccess", descKey: "to.reasonNoAccessSub" },
  { id: "unsafe", titleKey: "to.reasonUnsafe", descKey: "to.reasonUnsafeSub" },
];

const WAIT_SECONDS = 600; // 10 minutes mandatory wait

export default function TowService() {
  const { id } = useParams<{ id: string }>();
  const nav = useNavigate();
  const { t } = useLang();
  const { toast } = useToast();
  const { setDispatch } = useTowOperator();

  const [dispatch, setLocalDispatch] = useState<DispatchResponse | null>(null);
  const [transitioning, setTransitioning] = useState(false);

  // on_site state
  const [photos, setPhotos] = useState<Record<string, string>>({});
  const [code, setCode] = useState("");

  // vehicle_not_found state
  const [view, setView] = useState<"normal" | "not_found" | "cant_continue">("normal");
  const [waitStart] = useState(() => new Date(Date.now() + WAIT_SECONDS * 1000).toISOString());
  const [waitExpired, setWaitExpired] = useState(false);
  const [callAttempts, setCallAttempts] = useState(0);

  // cant_continue state
  const [selectedReason, setSelectedReason] = useState<string | null>(null);

  const refresh = useCallback(async () => {
    if (!id) return;
    try {
      const d = await fetchDispatch(id);
      setLocalDispatch(d);
      // Auto-navigate on terminal states
      const terminal = new Set(["delivered", "entered_shop", "exited_shop"]);
      if (terminal.has(d.status)) nav(`/operator/receipt/${id}`, { replace: true });
    } catch { /* ignore */ }
  }, [id, nav]);

  useEffect(() => {
    refresh();
    const interval = setInterval(refresh, 5_000);
    return () => clearInterval(interval);
  }, [refresh]);

  async function handleTransition(to: string) {
    if (!id || transitioning) return;
    setTransitioning(true);
    try {
      const updated = await transitionDispatch(id, to);
      setLocalDispatch(updated);
      setDispatch(updated);
    } catch (e: unknown) {
      toast(e instanceof Error ? e.message : String(e), "error");
    } finally {
      setTransitioning(false);
    }
  }

  function handleCapture(key: string, dataUrl: string) {
    setPhotos((prev) => ({ ...prev, [key]: dataUrl }));
  }

  function openNav(app: "google" | "waze") {
    if (!dispatch?.incident_lat || !dispatch?.incident_lon) return;
    const url = app === "google"
      ? `https://www.google.com/maps/dir/?api=1&destination=${dispatch.incident_lat},${dispatch.incident_lon}`
      : `https://waze.com/ul?ll=${dispatch.incident_lat},${dispatch.incident_lon}&navigate=yes`;
    window.open(url, "_blank");
  }

  if (!dispatch) return <div className="to-page"><div className="to-mono">Cargando...</div></div>;

  const photoCount = Object.keys(photos).length;
  const canStartTow = photoCount >= 4 && code.length === 4;
  const status = dispatch.status;

  // ── Vehicle not found view ──
  if (view === "not_found") {
    return (
      <div className="to-page to-service">
        <div className="to-service-status">
          <span className="to-dot to-dot--red" />
          <span className="to-mono">{t("to.vehicleNotFound")}</span>
        </div>
        <h1 className="to-service-title">{t("to.notFoundTitle")}</h1>
        <p className="to-service-sub">{t("to.notFoundSub")}</p>

        <div className="to-card">
          <div className="to-section-label">{t("to.proofOfArrival")}</div>
          <div className="to-nf-proof">
            <span className="to-nf-gps-badge">{t("to.gpsOk")}</span>
          </div>
          {dispatch.incident_lat != null && (
            <div className="to-mono" style={{ marginTop: 8 }}>
              {dispatch.incident_lat.toFixed(4)} / {dispatch.incident_lon?.toFixed(4)}
            </div>
          )}
        </div>

        <button className="to-cta--secondary" onClick={() => setCallAttempts((c) => c + 1)} style={{ marginBottom: 12 }}>
          {t("to.callClient").replace("{name}", dispatch.assigned_operator_name ?? "")} &middot; {callAttempts} {t("to.attempts")}
        </button>
        <button className="to-cta--secondary" style={{ marginBottom: 16 }}>
          {t("to.notifyDispatch")}
        </button>

        <div className="to-warning">{t("to.waitWarning")}</div>

        <div className="to-nf-timer">
          <CountdownTimer
            expiresAt={waitStart}
            format="mmss"
            onExpire={() => setWaitExpired(true)}
            className="to-nf-timer-display"
          />
          <span className="to-nf-timer-label">{t("to.mandatoryWait")}</span>
        </div>

        <button className="to-cta--secondary" disabled={!waitExpired} style={{ marginTop: 16 }}>
          {t("to.closeFalse")}
        </button>
      </div>
    );
  }

  // ── Can't continue view ──
  if (view === "cant_continue") {
    return (
      <div className="to-page to-service">
        <div className="to-service-status">
          <span className="to-mono">{t("to.service")} #{dispatch.id.slice(0, 4)}</span>
        </div>
        <div className="to-service-status" style={{ marginTop: 8 }}>
          <span className="to-dot to-dot--red" />
          <span className="to-mono">{t("to.cantContinue")}</span>
        </div>
        <h1 className="to-service-title">{t("to.cantContinueTitle")}</h1>
        <p className="to-service-sub">{t("to.cantContinueSub")}</p>

        {CANT_REASONS.map((r) => (
          <RadioCard
            key={r.id}
            title={t(r.titleKey)}
            description={t(r.descKey)}
            selected={selectedReason === r.id}
            onClick={() => setSelectedReason(r.id)}
          />
        ))}

        <button
          className="to-cta--danger"
          disabled={!selectedReason}
          onClick={() => handleTransition("cancelled")}
          style={{ marginTop: 16 }}
        >
          {t("to.releaseService")}
        </button>
      </div>
    );
  }

  // ── On route view ──
  if (status === "assigned" || status === "on_route") {
    return (
      <div className="to-page to-service">
        {/* Navigation card */}
        <div className="to-service-nav-card">
          <div className="to-service-nav-icon">↱</div>
          <div className="to-service-nav-buttons">
            <button className="to-cta--secondary" onClick={() => openNav("google")} style={{ flex: 1 }}>
              {t("to.navGoogle")}
            </button>
            <button className="to-cta--secondary" onClick={() => openNav("waze")} style={{ flex: 1 }}>
              {t("to.navWaze")}
            </button>
          </div>
        </div>

        <div className="to-service-status">
          <span className="to-dot to-dot--orange to-dot--pulse" />
          <span className="to-mono">{t("to.goingToLocation")}</span>
          <span className="to-mono" style={{ marginLeft: "auto" }}>{t("to.service")} #{dispatch.id.slice(0, 4)}</span>
        </div>

        {/* Client info */}
        {dispatch.assigned_operator_name && (
          <div className="to-service-client">
            <strong>{dispatch.assigned_operator_name}</strong>
            <div className="to-mono">{dispatch.vehicle.plate} . {dispatch.vehicle.class}</div>
          </div>
        )}

        {/* Client note placeholder */}
        <div className="to-warning" style={{ borderLeftColor: "var(--warn)" }}>
          {t("to.clientNote")}
        </div>

        {/* Action buttons */}
        <div className="to-service-actions">
          <a href="tel:" className="to-cta--secondary" style={{ flex: 1, display: "flex", alignItems: "center", justifyContent: "center", textDecoration: "none" }}>
            &#128222;
          </a>
        </div>

        <div style={{ marginTop: "auto", paddingTop: 24 }}>
          {status === "assigned" && (
            <button className="to-cta" onClick={() => handleTransition("on_route")} disabled={transitioning}>
              {t("to.goingToLocation")}
            </button>
          )}
          {status === "on_route" && (
            <button className="to-cta" onClick={() => handleTransition("on_site")} disabled={transitioning}>
              {t("to.arrivedBtn")}
            </button>
          )}
        </div>
      </div>
    );
  }

  // ── On site view ──
  if (status === "on_site") {
    return (
      <div className="to-page to-service">
        <div className="to-service-status">
          <span className="to-mono">{t("to.service")} #{dispatch.id.slice(0, 4)} . {t("to.atLocation")}</span>
        </div>
        <h1 className="to-service-title">{t("to.beforeLoading")}</h1>

        <PhotoGrid
          slots={PHOTO_SLOTS}
          photos={photos}
          onCapture={handleCapture}
          count={photoCount}
          total={4}
        />

        <div style={{ marginTop: 24 }}>
          <div className="to-section-label">{t("to.clientCode")}</div>
          <DeliveryCodeInput value={code} onChange={setCode} />
          <p className="to-service-code-hint">
            {t("to.askCode").replace("{name}", dispatch.assigned_operator_name ?? "")}
          </p>
        </div>

        <div style={{ marginTop: "auto", paddingTop: 24 }}>
          <button className="to-cta" disabled={!canStartTow || transitioning} onClick={() => handleTransition("towing")}>
            {t("to.startTow")}
          </button>
          <button
            className="to-service-report-link"
            onClick={() => setView("cant_continue")}
          >
            {t("to.reportProblem")}
          </button>
        </div>
      </div>
    );
  }

  // ── Towing view ──
  if (status === "towing") {
    return (
      <div className="to-page to-service">
        <div className="to-service-status">
          <span className="to-dot to-dot--green" />
          <span className="to-mono">{t("to.inTransit")}</span>
          <span className="to-mono" style={{ marginLeft: "auto" }}>{t("to.service")} #{dispatch.id.slice(0, 4)}</span>
        </div>
        <div className="to-service-towing-kpi">
          <span className="to-service-towing-km">—</span>
          <span className="to-service-towing-label">{t("to.kmRemaining")}</span>
        </div>
        <div style={{ marginTop: "auto", paddingTop: 24 }}>
          <button className="to-cta" onClick={() => handleTransition("delivered")} disabled={transitioning}>
            Llegue al destino
          </button>
        </div>
      </div>
    );
  }

  return <div className="to-page"><div className="to-mono">Estado: {status}</div></div>;
}
```

- [ ] **Step 2: Add service view CSS**

```css
/* ── TowService views ── */
.to-service { display: flex; flex-direction: column; min-height: 100dvh; }
.to-service-status {
  display: flex; align-items: center; gap: 8px; margin-bottom: 8px;
}
.to-service-title {
  font-family: var(--font-display); font-size: 28px; font-weight: 700;
  margin-bottom: 8px;
}
.to-service-sub {
  font-family: var(--font-sans); font-size: 15px; color: var(--ink-secondary);
  margin-bottom: 20px;
}
.to-service-nav-card {
  background: var(--surface); border: 1px solid var(--border); padding: 16px;
  margin-bottom: 16px;
}
.to-service-nav-icon {
  font-size: 24px; margin-bottom: 12px; color: var(--ink);
}
.to-service-nav-buttons { display: flex; gap: 8px; }
.to-service-client { margin: 16px 0; }
.to-service-client strong { font-size: 18px; display: block; margin-bottom: 4px; }
.to-service-actions { display: flex; gap: 8px; margin: 16px 0; }
.to-service-code-hint {
  font-family: var(--font-sans); font-size: 14px; color: var(--ink-secondary);
  text-align: center; margin-top: 12px;
}
.to-service-report-link {
  display: block; width: 100%; margin-top: 12px; padding: 12px;
  background: none; border: none; color: var(--bad);
  font-family: var(--font-sans); font-size: 14px; text-align: center; cursor: pointer;
}
.to-service-towing-kpi { text-align: center; margin: 48px 0; }
.to-service-towing-km {
  font-family: var(--font-display); font-size: 56px; font-weight: 800; display: block;
}
.to-service-towing-label {
  font-family: var(--font-sans); font-size: 16px; color: var(--ink-secondary);
}

/* ── Vehicle not found ── */
.to-nf-proof {
  display: flex; align-items: center; gap: 12px;
}
.to-nf-gps-badge {
  font-family: var(--font-mono); font-size: 11px; letter-spacing: 0.04em;
  color: var(--ok); background: var(--ok-dim); padding: 4px 8px;
}
.to-nf-timer { text-align: center; margin: 24px 0; }
.to-nf-timer-display {
  font-family: var(--font-mono); font-size: 48px; font-weight: 700;
  color: var(--bad); display: block;
}
.to-nf-timer-label {
  font-family: var(--font-sans); font-size: 14px; color: var(--ink-secondary);
}
```

- [ ] **Step 3: Verify and commit**

Run: `cd web && npx tsc --noEmit`

```bash
git add web/src/pages/TowService.tsx web/src/styles/operator.css
git commit -m "feat: implement TowService page (on_route, on_site, vehicle_not_found, cant_continue, towing)"
```

---

### Task 6: TowOnboarding page (4-step registration)

**Files:**
- Modify: `web/src/pages/TowOnboarding.tsx` (replace placeholder)
- Modify: `web/src/styles/operator.css` (add onboarding styles)

**Interfaces:**
- Consumes: `RadioCard` component
- Consumes: `useLang()`, `useNavigate()`
- Produces: `/operator/onboarding?step=N` page matching G3 screen 5 mockup

- [ ] **Step 1: Implement TowOnboarding**

Replace `web/src/pages/TowOnboarding.tsx`:

```tsx
import { useState } from "react";
import { useNavigate, useSearchParams } from "react-router-dom";
import { useLang } from "../i18n";
import RadioCard from "../components/RadioCard";

const UNIT_TYPES = [
  { id: "plancha", titleKey: "to.typePlancha", descKey: "to.typePlanchaSub" },
  { id: "remolque", titleKey: "to.typeRemolque", descKey: "to.typeRemolqueSub" },
  { id: "pesada", titleKey: "to.typePesada", descKey: "to.typePesadaSub" },
];

export default function TowOnboarding() {
  const { t } = useLang();
  const nav = useNavigate();
  const [searchParams] = useSearchParams();

  const startStep = Number(searchParams.get("step")) || 1;
  const [step, setStep] = useState(startStep);

  // Step 1 — personal data
  const [name, setName] = useState("");
  const [cuit, setCuit] = useState("");
  const [company, setCompany] = useState("");

  // Step 2 — unit
  const [unitType, setUnitType] = useState<string | null>(null);
  const [plate, setPlate] = useState("");
  const [weight, setWeight] = useState("");
  const [hasWinch, setHasWinch] = useState(false);
  const [canLoadMotos, setCanLoadMotos] = useState(false);

  // Step 3 — papers
  const [license, setLicense] = useState<File | null>(null);
  const [insurance, setInsurance] = useState<File | null>(null);
  const [vtv, setVtv] = useState<File | null>(null);

  function handleStep1() {
    if (!name.trim() || !cuit.trim()) return;
    setStep(2);
  }

  function handleStep2() {
    if (!unitType || !plate.trim()) return;
    setStep(3);
  }

  function handleStep3() {
    setStep(4);
  }

  function handleFinish() {
    nav("/operator/review", { replace: true });
  }

  return (
    <div className="to-page to-onboarding">
      <div className="to-mono" style={{ marginBottom: 8 }}>
        {t("to.onboardingStep").replace("{n}", String(step))}
      </div>

      {step === 1 && (
        <>
          <h1 className="to-onboarding-title">{t("to.step1Title")}</h1>
          <div className="to-onboarding-content">
            <div className="to-section-label">NOMBRE COMPLETO</div>
            <input className="to-input" value={name} onChange={(e) => setName(e.target.value)} placeholder="Martin Quiroga" />
            <div className="to-section-label">CUIT</div>
            <input className="to-input" value={cuit} onChange={(e) => setCuit(e.target.value)} placeholder="20-12345678-9" />
            <div className="to-section-label">EMPRESA</div>
            <input className="to-input" value={company} onChange={(e) => setCompany(e.target.value)} placeholder="Gruas Chascomus" />
          </div>
          <div className="to-onboarding-bottom">
            <button className="to-cta" onClick={handleStep1} disabled={!name.trim() || !cuit.trim()}>
              Siguiente
            </button>
          </div>
        </>
      )}

      {step === 2 && (
        <>
          <h1 className="to-onboarding-title">{t("to.step2Title")}</h1>
          <div className="to-onboarding-content">
            {UNIT_TYPES.map((ut) => (
              <RadioCard
                key={ut.id}
                title={t(ut.titleKey)}
                description={t(ut.descKey)}
                selected={unitType === ut.id}
                onClick={() => setUnitType(ut.id)}
              />
            ))}

            <div className="to-section-label" style={{ marginTop: 24 }}>{t("to.unitData")}</div>
            <div className="to-onboarding-unit-row">
              <input className="to-input to-input--mono" value={plate} onChange={(e) => setPlate(e.target.value.toUpperCase())} placeholder="AB 421 KJ" />
              <input className="to-input to-input--mono" value={weight} onChange={(e) => setWeight(e.target.value)} placeholder="2.800 kg" />
            </div>

            <label className="to-checkbox">
              <input type="checkbox" checked={hasWinch} onChange={() => setHasWinch(!hasWinch)} />
              <span className={`to-checkbox-box${hasWinch ? " to-checkbox-box--checked" : ""}`}>
                {hasWinch && "✓"}
              </span>
              {t("to.hasWinch")}
            </label>
            <label className="to-checkbox">
              <input type="checkbox" checked={canLoadMotos} onChange={() => setCanLoadMotos(!canLoadMotos)} />
              <span className={`to-checkbox-box${canLoadMotos ? " to-checkbox-box--checked" : ""}`}>
                {canLoadMotos && "✓"}
              </span>
              {t("to.canLoadMotos")}
            </label>

            <div className="to-warning">{t("to.capacityWarning")}</div>
          </div>
          <div className="to-onboarding-bottom">
            <button className="to-cta" onClick={handleStep2} disabled={!unitType || !plate.trim()}>
              {t("to.nextPapers")}
            </button>
          </div>
        </>
      )}

      {step === 3 && (
        <>
          <h1 className="to-onboarding-title">{t("to.step3Title")}</h1>
          <div className="to-onboarding-content">
            <div className="to-upload-row">
              <div className="to-section-label">{t("to.proLicense")}</div>
              <label className="to-upload-btn">
                {license ? license.name : t("to.upload")}
                <input type="file" accept="image/*,.pdf" style={{ display: "none" }} onChange={(e) => setLicense(e.target.files?.[0] ?? null)} />
              </label>
            </div>
            <div className="to-upload-row">
              <div className="to-section-label">{t("to.unitInsurance")}</div>
              <label className="to-upload-btn">
                {insurance ? insurance.name : t("to.upload")}
                <input type="file" accept="image/*,.pdf" style={{ display: "none" }} onChange={(e) => setInsurance(e.target.files?.[0] ?? null)} />
              </label>
            </div>
            <div className="to-upload-row">
              <div className="to-section-label">{t("to.vtv")}</div>
              <label className="to-upload-btn">
                {vtv ? vtv.name : t("to.upload")}
                <input type="file" accept="image/*,.pdf" style={{ display: "none" }} onChange={(e) => setVtv(e.target.files?.[0] ?? null)} />
              </label>
            </div>
          </div>
          <div className="to-onboarding-bottom">
            <button className="to-cta" onClick={handleStep3}>
              Siguiente
            </button>
          </div>
        </>
      )}

      {step === 4 && (
        <>
          <h1 className="to-onboarding-title">{t("to.step4Title")}</h1>
          <div className="to-onboarding-content">
            <div className="to-card">
              <p>Tipo: {unitType}</p>
              <p>Patente: {plate}</p>
              <p>Capacidad: {weight}</p>
              <p>Cabrestante: {hasWinch ? "Si" : "No"}</p>
            </div>
          </div>
          <div className="to-onboarding-bottom">
            <button className="to-cta" onClick={handleFinish}>
              Enviar alta
            </button>
          </div>
        </>
      )}
    </div>
  );
}
```

- [ ] **Step 2: Add onboarding + form CSS**

```css
/* ── TowOnboarding ── */
.to-onboarding { display: flex; flex-direction: column; min-height: 100dvh; }
.to-onboarding-title {
  font-family: var(--font-display); font-size: 28px; font-weight: 700;
  margin-bottom: 16px;
}
.to-onboarding-content { flex: 1; }
.to-onboarding-bottom { margin-top: auto; padding-top: 24px; }
.to-onboarding-unit-row { display: flex; gap: 8px; margin-bottom: 16px; }

/* ── Inputs ── */
.to-input {
  width: 100%; padding: 14px 16px;
  background: var(--void); border: 1px solid var(--border); color: var(--ink);
  font-family: var(--font-sans); font-size: 16px;
  margin-bottom: 16px; min-height: 48px;
}
.to-input--mono { font-family: var(--font-mono); letter-spacing: 0.04em; }
.to-input:focus { border-color: var(--accent); outline: none; box-shadow: 0 0 0 2px var(--accent-glow); }

/* ── Checkbox ── */
.to-checkbox {
  display: flex; align-items: center; gap: 12px; cursor: pointer;
  font-family: var(--font-sans); font-size: 15px; margin-bottom: 12px;
  min-height: 44px;
}
.to-checkbox input { display: none; }
.to-checkbox-box {
  width: 24px; height: 24px; border: 2px solid var(--faint);
  display: flex; align-items: center; justify-content: center;
  font-size: 14px; color: #000; flex-shrink: 0;
}
.to-checkbox-box--checked { background: var(--accent); border-color: var(--accent); }

/* ── File upload ── */
.to-upload-row {
  display: flex; justify-content: space-between; align-items: center;
  padding: 16px 0; border-bottom: 1px solid var(--border);
}
.to-upload-btn {
  font-family: var(--font-sans); font-size: 14px; font-weight: 600;
  color: var(--accent-hi); background: transparent; border: 1px solid var(--accent);
  padding: 8px 20px; cursor: pointer; min-height: 44px;
  display: flex; align-items: center;
}
```

- [ ] **Step 3: Verify and commit**

Run: `cd web && npx tsc --noEmit`

```bash
git add web/src/pages/TowOnboarding.tsx web/src/styles/operator.css
git commit -m "feat: implement TowOnboarding page (4-step registration with radio cards)"
```

---

### Task 7: TowReview page (document review waiting screen)

**Files:**
- Modify: `web/src/pages/TowReview.tsx` (replace placeholder)

**Interfaces:**
- Consumes: `DocumentChecklist` component
- Consumes: `useLang()`
- Produces: `/operator/review` page matching G3 screen 6 mockup

- [ ] **Step 1: Implement TowReview**

Replace `web/src/pages/TowReview.tsx`:

```tsx
import { useLang } from "../i18n";
import DocumentChecklist from "../components/DocumentChecklist";

export default function TowReview() {
  const { t } = useLang();

  // Placeholder data — will come from GET /operator/onboarding/status
  const docs = [
    { name: t("to.personalData"), status: "ok" as const },
    { name: t("to.unitAndCapacity"), status: "ok" as const },
    { name: t("to.licenseAndInsurance"), status: "reviewing" as const },
    { name: t("to.vtv"), status: "error" as const, detail: "La foto salio borrosa, no se lee la fecha", onAction: () => {}, actionLabel: t("to.upload") },
  ];

  return (
    <div className="to-page to-review">
      <div className="to-review-status">
        <span className="to-dot to-dot--orange to-dot--pulse" />
        <span className="to-mono">{t("to.inReview")}</span>
      </div>

      <h1 className="to-review-title">{t("to.reviewTitle")}</h1>
      <p className="to-review-sub">{t("to.reviewSub")}</p>

      <DocumentChecklist items={docs} />

      <div className="to-review-while-wait">
        <div className="to-section-label">{t("to.whileYouWait")}</div>
        <p className="to-review-practice-desc">{t("to.practiceDesc")}</p>
        <button className="to-cta--secondary">{t("to.practiceBtn")}</button>
      </div>

      <button className="to-cta--secondary" style={{ marginTop: 16 }}>
        {t("to.talkSupport")}
      </button>

      <div className="to-review-footer">
        {t("to.registrationStarted").replace("{date}", "21/08").replace("{code}", "GR-1187")}
      </div>
    </div>
  );
}
```

- [ ] **Step 2: Add review CSS**

```css
/* ── TowReview ── */
.to-review-status { display: flex; align-items: center; gap: 8px; margin-bottom: 16px; }
.to-review-title {
  font-family: var(--font-display); font-size: 28px; font-weight: 700;
  margin-bottom: 8px;
}
.to-review-sub {
  font-family: var(--font-sans); font-size: 15px; color: var(--ink-secondary);
  margin-bottom: 24px;
}
.to-review-while-wait {
  background: var(--surface); border: 1px solid var(--border);
  padding: 16px; margin-top: 32px;
}
.to-review-practice-desc {
  font-family: var(--font-sans); font-size: 14px; color: var(--ink-secondary);
  margin: 12px 0;
}
.to-review-footer {
  font-family: var(--font-mono); font-size: 11px; letter-spacing: 0.04em;
  color: var(--muted); text-align: center; margin-top: 32px; padding: 16px 0;
}
```

- [ ] **Step 3: Verify and commit**

Run: `cd web && npx tsc --noEmit`

```bash
git add web/src/pages/TowReview.tsx web/src/styles/operator.css
git commit -m "feat: implement TowReview page (document review checklist + waiting screen)"
```

---

### Task 8: TowLegajo page (operator profile)

**Files:**
- Modify: `web/src/pages/TowLegajo.tsx` (replace placeholder)

**Interfaces:**
- Consumes: `DocumentChecklist` component
- Consumes: `useTowOperator()` — `{ unit, history }`
- Consumes: `useLang()`
- Produces: `/operator/legajo` page matching G3 screen 7 mockup

- [ ] **Step 1: Implement TowLegajo**

Replace `web/src/pages/TowLegajo.tsx`:

```tsx
import { useMemo } from "react";
import { useLang } from "../i18n";
import { useTowOperator } from "../contexts/TowOperatorContext";
import DocumentChecklist from "../components/DocumentChecklist";

export default function TowLegajo() {
  const { t } = useLang();
  const { unit, history } = useTowOperator();

  const completed = useMemo(() => history.filter((h) => h.status === "exited_shop"), [history]);
  const totalServices = completed.length;
  const scored = completed.filter((h) => h.review_score != null);
  const avgRating = scored.length > 0
    ? (scored.reduce((sum, h) => sum + (h.review_score ?? 0), 0) / scored.length).toFixed(1)
    : "—";

  // Placeholder paper data — will come from GET /operator/profile
  const papers = [
    { name: t("to.proLicense"), status: "ok" as const, detail: "VENCE 03/2027" },
    { name: t("to.unitInsurance"), status: "ok" as const, detail: "VENCE 11/2026" },
    { name: t("to.vtv"), status: "error" as const, detail: "VENCE EN 9 DIAS", onAction: () => {}, actionLabel: t("to.upload") },
  ];

  return (
    <div className="to-page to-legajo">
      <div className="to-mono" style={{ marginBottom: 16 }}>{t("to.myLegajo")}</div>

      {/* Profile card */}
      <div className="to-legajo-profile">
        <div className="to-legajo-avatar" />
        <div>
          <h1 className="to-legajo-name">Martin Quiroga</h1>
          <div className="to-mono">GRUAS CHASCOMUS . {totalServices} SERVICIOS</div>
        </div>
      </div>

      {/* Stats */}
      <div className="to-stats">
        <div className="to-stat">
          <div className="to-stat-label">{t("to.rating")}</div>
          <div className="to-stat-value">{avgRating} <span style={{ color: "var(--accent-hi)", fontSize: 20 }}>★</span></div>
        </div>
        <div className="to-stat">
          <div className="to-stat-label">{t("to.avgArrival")}</div>
          <div className="to-stat-value" style={{ color: "var(--accent-hi)" }}>22 min</div>
        </div>
      </div>

      {/* Papers */}
      <div className="to-section-label" style={{ marginTop: 24 }}>{t("to.papers")}</div>
      <DocumentChecklist items={papers} />

      <div className="to-warning">{t("to.vtvWarning")}</div>

      {/* Unit card */}
      {unit && (
        <>
          <div className="to-section-label">{t("to.myUnit")}</div>
          <div className="to-card">
            <div className="to-legajo-unit">
              <div className="to-legajo-unit-img" />
              <div>
                <strong>{unit.tow_type} . {unit.plate}</strong>
                <div className="to-mono">HASTA 2.800 KG . CABRESTANTE</div>
              </div>
            </div>
          </div>
        </>
      )}

      <button className="to-cta--secondary" style={{ marginTop: 24 }}>
        {t("to.viewSettlements")}
      </button>
    </div>
  );
}
```

- [ ] **Step 2: Add legajo CSS**

```css
/* ── TowLegajo ── */
.to-legajo-profile {
  display: flex; align-items: center; gap: 16px; margin-bottom: 24px;
}
.to-legajo-avatar {
  width: 64px; height: 64px; background: var(--surface-2); border-radius: 50%; flex-shrink: 0;
}
.to-legajo-name {
  font-family: var(--font-display); font-size: 24px; font-weight: 700;
  margin-bottom: 4px;
}
.to-legajo-unit {
  display: flex; align-items: center; gap: 16px;
}
.to-legajo-unit-img {
  width: 80px; height: 56px; background: var(--surface-2); flex-shrink: 0;
}
```

- [ ] **Step 3: Verify and commit**

Run: `cd web && npx tsc --noEmit`

```bash
git add web/src/pages/TowLegajo.tsx web/src/styles/operator.css
git commit -m "feat: implement TowLegajo page (operator profile, papers, stats, unit)"
```

---

### Task 9: TowReceipt page + final integration

**Files:**
- Modify: `web/src/pages/TowReceipt.tsx` (replace placeholder)
- Modify: `web/src/styles/operator.css` (add receipt styles)

**Interfaces:**
- Consumes: `fetchDispatch()`, `useLang()`
- Produces: `/operator/receipt/:id` page matching comprobante mockup

- [ ] **Step 1: Implement TowReceipt**

Replace `web/src/pages/TowReceipt.tsx`:

```tsx
import { useState, useEffect } from "react";
import { useParams, useNavigate } from "react-router-dom";
import { useLang } from "../i18n";
import { fetchDispatch, type DispatchResponse } from "../api";

export default function TowReceipt() {
  const { id } = useParams<{ id: string }>();
  const { t } = useLang();
  const nav = useNavigate();
  const [dispatch, setDispatch] = useState<DispatchResponse | null>(null);

  useEffect(() => {
    if (id) fetchDispatch(id).then(setDispatch).catch(() => {});
  }, [id]);

  if (!dispatch) return <div className="to-page"><div className="to-mono">Cargando...</div></div>;

  // Placeholder pricing
  const serviceCost = 60800;
  const covered = serviceCost;
  const total = 0;

  return (
    <div className="to-page to-receipt">
      <button className="to-receipt-back" onClick={() => nav("/operator")}>
        &#8249;
      </button>

      <div className="to-receipt-breakdown">
        <div className="to-receipt-row">
          <span>{t("to.serviceCost")}</span>
          <span>$ {serviceCost.toLocaleString("es-AR")}</span>
        </div>
        <div className="to-receipt-row to-receipt-row--green">
          <span>{t("to.coveredBy").replace("{name}", "La Caja")}</span>
          <span>- $ {covered.toLocaleString("es-AR")}</span>
        </div>
        <div className="to-receipt-divider" />
        <div className="to-receipt-row to-receipt-row--total">
          <span>{t("to.youPaid")}</span>
          <span className="to-receipt-total">$ {total.toLocaleString("es-AR")}</span>
        </div>
      </div>

      <button className="to-cta" style={{ marginTop: 24 }}>
        {t("to.downloadReceipt")}
      </button>
      <button className="to-cta--secondary" style={{ marginTop: 12 }}>
        {t("to.downloadAll")}
      </button>
      <button className="to-service-report-link" style={{ marginTop: 8 }}>
        {t("to.reportServiceProblem")}
      </button>
    </div>
  );
}
```

- [ ] **Step 2: Add receipt CSS**

```css
/* ── TowReceipt ── */
.to-receipt-back {
  background: none; border: none; color: var(--ink); font-size: 28px;
  cursor: pointer; padding: 8px; min-height: 44px; min-width: 44px;
  margin-bottom: 24px;
}
.to-receipt-breakdown {
  background: var(--surface); border: 1px solid var(--border); padding: 20px;
}
.to-receipt-row {
  display: flex; justify-content: space-between; padding: 12px 0;
  font-family: var(--font-sans); font-size: 15px;
}
.to-receipt-row--green span:last-child { color: var(--ok); }
.to-receipt-divider {
  height: 1px; background: var(--border); margin: 8px 0;
}
.to-receipt-row--total {
  font-weight: 700; font-size: 18px;
}
.to-receipt-total {
  font-family: var(--font-display); font-size: 24px; font-weight: 800;
  color: var(--ok);
}
```

- [ ] **Step 3: Final verification**

Run: `cd web && npx tsc --noEmit`

Verify all routes work by opening the app:
- `/operator` — TowHome with toggle + stats
- `/operator/offer` — redirects to `/operator` if no offer
- `/operator/service/:id` — shows correct view per status
- `/operator/onboarding` — 4 steps work
- `/operator/review` — shows checklist
- `/operator/legajo` — shows profile
- `/operator/receipt/:id` — shows breakdown

- [ ] **Step 4: Commit**

```bash
git add web/src/pages/TowReceipt.tsx web/src/styles/operator.css
git commit -m "feat: implement TowReceipt page (cost breakdown + download)"
```

- [ ] **Step 5: Final commit with all pages**

```bash
git add -A
git commit -m "feat: implement tow operator app redesign (9 tasks)"
```
