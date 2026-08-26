# Console Shell + Portales Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Replace the monolithic `Console.tsx` with a multi-tenant shell + workspace selector + 3 workspace portals (dispatch, insurer, tow company).

**Architecture:** Shared `ConsoleShell` layout wraps all `/console/*` routes. `ConsoleContext` manages active organization/workspace. Navigation changes per org type. Reusable page components (PageHeader, KpiRow, DataTable, DetailPanel) are shared across workspaces. Data isolation via `org_id` header on every API call.

**Tech Stack:** React 18, React Router 6, TypeScript, CSS (no framework), framer-motion (existing), existing `req()` API client.

**Spec:** `docs/superpowers/specs/2026-08-26-console-shell-design.md`

## Global Constraints

- 0px border-radius everywhere (except status dots which are circular)
- Dark-first, amber accent `--accent: #D4890A` / `--accent-hi: #F5A623`
- Light mode via `@media (prefers-color-scheme: light)` with `--accent: #B5720A`
- Fonts: DM Sans (body), Syne (display/numbers), Geist Mono (labels/data)
- Desktop-first (min-width: 1024px full layout, responsive to tablet)
- CSS prefix: `.cs-*` (shell shared), `.cd-*` (dispatch), `.ci-*` (insurer), `.ct-*` (tow company)
- i18n namespaces: `cs.*`, `cd.*`, `ci.*`, `ct.*` in `web/src/i18n/es.ts` and `en.ts`
- All API calls include `X-Org-Id` header from active workspace
- `Console.tsx` remains as fallback at `/console-legacy`

---

### Task 1: Console foundation (context, routing, shell layout, CSS base, i18n)

**Files:**
- Create: `web/src/contexts/ConsoleContext.tsx`
- Create: `web/src/layouts/ConsoleShell.tsx`
- Create: `web/src/styles/console-shell.css`
- Create: `web/src/api/console.api.ts`
- Modify: `web/src/App.tsx` — add `/console/*` routes, move old `/console` to `/console-legacy`
- Modify: `web/src/auth.tsx` — change `roleHome()` for dispatcher to `/console/dispatch`
- Modify: `web/src/styles/index.css` — add `@import "./console-shell.css";`
- Modify: `web/src/i18n/es.ts` — add `cs.*` keys
- Modify: `web/src/i18n/en.ts` — add `cs.*` keys

**Interfaces:**
- Consumes: `req()`, `authHeaders()` from `../api/client`
- Produces: `useConsole()` hook, `ConsoleProvider`, `ConsoleShell` layout, `fetchMemberships()` API, placeholder pages for all routes

- [ ] **Step 1: Create console API module**

Create `web/src/api/console.api.ts`:

```typescript
import { req, authHeaders } from "./client";

export type OrgType = "operator" | "insurer" | "tow_company";
export type OrgRole = "admin" | "dispatch" | "read_only" | "billing";

export interface OrgInfo {
  id: string;
  name: string;
  slug: string;
  type: OrgType;
}

export interface OrgMembership {
  id: string;
  org: OrgInfo;
  role: OrgRole;
}

// Until backend implements GET /console/memberships, return mock data
export async function fetchMemberships(): Promise<OrgMembership[]> {
  try {
    return await req<OrgMembership[]>("/console/memberships", {
      headers: { ...authHeaders(), "content-type": "application/json" },
    });
  } catch {
    // Fallback: mock single "operator" org so the shell works before backend
    return [{
      id: "mock-membership",
      org: { id: "mock-org", name: "Remo Operaciones", slug: "remo", type: "operator" },
      role: "admin",
    }];
  }
}

export function orgHeaders(orgId: string): Record<string, string> {
  return { ...authHeaders(), "x-org-id": orgId, "content-type": "application/json" };
}
```

- [ ] **Step 2: Create ConsoleContext**

Create `web/src/contexts/ConsoleContext.tsx`:

```tsx
import { createContext, useContext, useState, useEffect, useCallback, type ReactNode } from "react";
import { fetchMemberships, type OrgMembership, type OrgType, type OrgRole } from "../api/console.api";

const ORG_KEY = "remo-active-org";

interface ConsoleCtx {
  orgs: OrgMembership[];
  activeOrg: OrgMembership | null;
  setActiveOrg: (orgId: string) => void;
  orgType: OrgType | null;
  role: OrgRole | null;
  loading: boolean;
}

const Ctx = createContext<ConsoleCtx | null>(null);

export function ConsoleProvider({ children }: { children: ReactNode }) {
  const [orgs, setOrgs] = useState<OrgMembership[]>([]);
  const [activeOrg, setActiveOrgState] = useState<OrgMembership | null>(null);
  const [loading, setLoading] = useState(true);

  const setActiveOrg = useCallback((orgId: string) => {
    const found = orgs.find((m) => m.org.id === orgId);
    if (found) {
      setActiveOrgState(found);
      localStorage.setItem(ORG_KEY, orgId);
    }
  }, [orgs]);

  useEffect(() => {
    (async () => {
      try {
        const memberships = await fetchMemberships();
        setOrgs(memberships);

        // Auto-select: check subdomain, then localStorage, then first
        const hostname = window.location.hostname;
        const slug = hostname.split(".")[0];
        const bySlug = memberships.find((m) => m.org.slug === slug);
        const savedId = localStorage.getItem(ORG_KEY);
        const bySaved = savedId ? memberships.find((m) => m.org.id === savedId) : null;
        setActiveOrgState(bySlug ?? bySaved ?? memberships[0] ?? null);
      } catch { /* ignore */ }
      finally { setLoading(false); }
    })();
  }, []);

  return (
    <Ctx.Provider value={{
      orgs, activeOrg, setActiveOrg,
      orgType: activeOrg?.org.type ?? null,
      role: activeOrg?.role ?? null,
      loading,
    }}>
      {children}
    </Ctx.Provider>
  );
}

export function useConsole(): ConsoleCtx {
  const ctx = useContext(Ctx);
  if (!ctx) throw new Error("useConsole must be used within ConsoleProvider");
  return ctx;
}
```

- [ ] **Step 3: Create ConsoleShell layout**

Create `web/src/layouts/ConsoleShell.tsx`:

```tsx
import { Outlet, Link, NavLink, useNavigate } from "react-router-dom";
import { useConsole } from "../contexts/ConsoleContext";
import { useLang } from "../i18n";
import { useAuth } from "../auth";
import { useState } from "react";

const NAV_BY_TYPE: Record<string, { to: string; labelKey: string }[]> = {
  operator: [
    { to: "/console/dispatch", labelKey: "cs.navDispatch" },
    { to: "/console/fleet", labelKey: "cs.navFleet" },
    { to: "/console/shops", labelKey: "cs.navShops" },
    { to: "/console/billing", labelKey: "cs.navBilling" },
    { to: "/console/admin", labelKey: "cs.navAdmin" },
  ],
  insurer: [
    { to: "/console/summary", labelKey: "cs.navSummary" },
    { to: "/console/services", labelKey: "cs.navServices" },
    { to: "/console/claims", labelKey: "cs.navClaims" },
    { to: "/console/conciliation", labelKey: "cs.navConciliation" },
  ],
  tow_company: [
    { to: "/console/summary", labelKey: "cs.navSummary" },
    { to: "/console/services", labelKey: "cs.navServices" },
    { to: "/console/units", labelKey: "cs.navUnits" },
    { to: "/console/payments", labelKey: "cs.navPayments" },
  ],
};

export default function ConsoleShell() {
  const { t } = useLang();
  const { logout } = useAuth();
  const nav = useNavigate();
  const { orgs, activeOrg, setActiveOrg, orgType, loading } = useConsole();
  const [selectorOpen, setSelectorOpen] = useState(false);

  const navLinks = orgType ? NAV_BY_TYPE[orgType] ?? [] : [];

  const handleLogout = () => { logout(); nav("/login"); };
  const handleSwitch = (orgId: string) => {
    setActiveOrg(orgId);
    setSelectorOpen(false);
    // Navigate to default page for new org type
    const newOrg = orgs.find((m) => m.org.id === orgId);
    const defaultRoute = newOrg?.org.type === "operator" ? "/console/dispatch" : "/console/summary";
    nav(defaultRoute);
  };

  if (loading) return <div className="cs-shell"><div className="cs-loading">{t("cs.loading")}</div></div>;

  return (
    <div className="cs-shell">
      <header className="cs-topbar">
        <div className="cs-topbar-inner">
          {/* Left: logo + workspace selector + nav */}
          <div className="cs-topbar-left">
            <Link to="/console" className="cs-logo">REMO</Link>

            {/* Workspace selector */}
            <div className="cs-ws-selector">
              <button
                className="cs-ws-trigger"
                onClick={() => setSelectorOpen(!selectorOpen)}
              >
                <span className="cs-ws-icon" data-type={activeOrg?.org.type ?? "operator"} />
                <span className="cs-ws-name">{activeOrg?.org.name ?? "—"}</span>
                <span className="cs-ws-chevron">&#9662;</span>
              </button>
              {selectorOpen && (
                <div className="cs-ws-dropdown">
                  {orgs.map((m) => (
                    <button
                      key={m.org.id}
                      className={`cs-ws-option${m.org.id === activeOrg?.org.id ? " cs-ws-option--active" : ""}`}
                      onClick={() => handleSwitch(m.org.id)}
                    >
                      <span className="cs-ws-icon" data-type={m.org.type} />
                      <div className="cs-ws-option-info">
                        <span className="cs-ws-option-name">{m.org.name}</span>
                        <span className="cs-ws-option-role">{m.role.replace(/_/g, " ")}</span>
                      </div>
                    </button>
                  ))}
                </div>
              )}
            </div>

            {/* Navigation */}
            <nav className="cs-nav">
              {navLinks.map((link) => (
                <NavLink
                  key={link.to}
                  to={link.to}
                  className={({ isActive }) => `cs-nav-link${isActive ? " cs-nav-link--active" : ""}`}
                >
                  {t(link.labelKey)}
                </NavLink>
              ))}
            </nav>
          </div>

          {/* Right: search + status + bell + avatar */}
          <div className="cs-topbar-right">
            <button className="cs-search-trigger">
              <span className="cs-search-icon">&#x1F50D;</span>
              <span className="cs-search-placeholder">{t("cs.searchPlaceholder")}</span>
              <kbd className="cs-search-kbd">⌘K</kbd>
            </button>

            {orgType === "operator" && (
              <span className="cs-online-badge">
                <span className="cs-online-dot" />
                {t("cs.online")}
              </span>
            )}

            <button className="cs-bell">
              &#128276;
            </button>

            <button className="cs-avatar" onClick={handleLogout} title={t("cs.logout")}>
              <span className="cs-avatar-icon">&#9679;</span>
            </button>
          </div>
        </div>
      </header>

      <main className="cs-main">
        <div className="cs-content">
          <Outlet />
        </div>
      </main>
    </div>
  );
}
```

- [ ] **Step 4: Create placeholder pages for all routes**

Create these files, each as a single-line placeholder:

`web/src/pages/console/DispatchCenter.tsx`:
```tsx
export default function DispatchCenter() { return <div className="cs-page">DispatchCenter</div>; }
```

`web/src/pages/console/FleetView.tsx`:
```tsx
export default function FleetView() { return <div className="cs-page">FleetView</div>; }
```

`web/src/pages/console/ShopsAdmin.tsx`:
```tsx
export default function ShopsAdmin() { return <div className="cs-page">ShopsAdmin</div>; }
```

`web/src/pages/console/BillingView.tsx`:
```tsx
export default function BillingView() { return <div className="cs-page">BillingView</div>; }
```

`web/src/pages/console/AdminPanel.tsx`:
```tsx
export default function AdminPanel() { return <div className="cs-page">AdminPanel</div>; }
```

`web/src/pages/console/Summary.tsx`:
```tsx
export default function Summary() { return <div className="cs-page">Summary</div>; }
```

`web/src/pages/console/ServicesList.tsx`:
```tsx
export default function ServicesList() { return <div className="cs-page">ServicesList</div>; }
```

`web/src/pages/console/Claims.tsx`:
```tsx
export default function Claims() { return <div className="cs-page">Claims</div>; }
```

`web/src/pages/console/Conciliation.tsx`:
```tsx
export default function Conciliation() { return <div className="cs-page">Conciliation</div>; }
```

`web/src/pages/console/UnitsView.tsx`:
```tsx
export default function UnitsView() { return <div className="cs-page">UnitsView</div>; }
```

`web/src/pages/console/PaymentsView.tsx`:
```tsx
export default function PaymentsView() { return <div className="cs-page">PaymentsView</div>; }
```

- [ ] **Step 5: Wire routing in App.tsx**

Modify `web/src/App.tsx`:

1. Add imports for `ConsoleProvider`, `ConsoleShell`, and all placeholder pages.
2. Change the existing `/console` route to `/console-legacy` (keep `Console` as fallback).
3. Add new routes:

```tsx
import { ConsoleProvider } from "./contexts/ConsoleContext";
import ConsoleShell from "./layouts/ConsoleShell";
import DispatchCenter from "./pages/console/DispatchCenter";
import FleetView from "./pages/console/FleetView";
import ShopsAdmin from "./pages/console/ShopsAdmin";
import BillingView from "./pages/console/BillingView";
import AdminPanel from "./pages/console/AdminPanel";
import Summary from "./pages/console/Summary";
import ServicesList from "./pages/console/ServicesList";
import Claims from "./pages/console/Claims";
import Conciliation from "./pages/console/Conciliation";
import UnitsView from "./pages/console/UnitsView";
import PaymentsView from "./pages/console/PaymentsView";

// Inside <Routes>:
<Route path="/console-legacy" element={<RoleGuard roles={["dispatcher"]}><Console /></RoleGuard>} />
<Route path="/console" element={<RoleGuard roles={["dispatcher"]}><ConsoleProvider><ConsoleShell /></ConsoleProvider></RoleGuard>}>
  <Route index element={<Navigate to="dispatch" replace />} />
  <Route path="dispatch" element={<DispatchCenter />} />
  <Route path="fleet" element={<FleetView />} />
  <Route path="shops" element={<ShopsAdmin />} />
  <Route path="billing" element={<BillingView />} />
  <Route path="admin" element={<AdminPanel />} />
  <Route path="summary" element={<Summary />} />
  <Route path="services" element={<ServicesList />} />
  <Route path="claims" element={<Claims />} />
  <Route path="conciliation" element={<Conciliation />} />
  <Route path="units" element={<UnitsView />} />
  <Route path="payments" element={<PaymentsView />} />
</Route>
```

4. In `auth.tsx`, change `roleHome()` for dispatcher from `"/console"` to `"/console/dispatch"`.

- [ ] **Step 6: Add i18n keys**

Add to `web/src/i18n/es.ts`:
```typescript
// Console Shell
"cs.loading": "Cargando...",
"cs.navDispatch": "Despachos",
"cs.navFleet": "Flota",
"cs.navShops": "Talleres",
"cs.navBilling": "Facturación",
"cs.navAdmin": "Administración",
"cs.navSummary": "Resumen",
"cs.navServices": "Servicios",
"cs.navClaims": "Reclamos",
"cs.navConciliation": "Conciliación",
"cs.navUnits": "Unidades",
"cs.navPayments": "Cobranzas",
"cs.searchPlaceholder": "Patente, servicio, póliza",
"cs.online": "EN LÍNEA",
"cs.logout": "Salir",
```

Add the same keys to `en.ts` with English translations.

- [ ] **Step 7: Create console-shell.css base**

Create `web/src/styles/console-shell.css`:

```css
/* ═══════════════════════════════════════════════════
   Console Shell — Shared chrome for all workspaces
   Desktop-first. 0px border-radius. Dark-first.
   ═══════════════════════════════════════════════════ */

/* ── Shell layout ── */
.cs-shell { background: var(--void); min-height: 100vh; min-height: 100dvh; display: flex; flex-direction: column; }
.cs-main { flex: 1; }
.cs-content { max-width: 1400px; margin-inline: auto; padding: 24px clamp(16px, 3vw, 32px); }
.cs-page { min-height: 60vh; }
.cs-loading {
  display: flex; align-items: center; justify-content: center;
  min-height: 100vh; font-family: var(--font-mono); font-size: 11px;
  color: var(--muted); letter-spacing: 0.08em; text-transform: uppercase;
}

/* ── Top bar ── */
.cs-topbar {
  position: sticky; top: 0; z-index: 50;
  background: color-mix(in srgb, var(--void) 90%, transparent);
  backdrop-filter: blur(16px); -webkit-backdrop-filter: blur(16px);
  border-bottom: 1px solid var(--border);
}
.cs-topbar-inner {
  max-width: 1400px; margin-inline: auto;
  padding: 0 clamp(16px, 3vw, 32px);
  height: 48px; display: flex; align-items: center; justify-content: space-between;
}
.cs-topbar-left { display: flex; align-items: center; gap: 0; }
.cs-topbar-right { display: flex; align-items: center; gap: 8px; }

/* ── Logo ── */
.cs-logo {
  font-family: var(--font-mono); font-size: 13px; font-weight: 700;
  letter-spacing: 0.12em; color: var(--accent-hi);
  text-decoration: none; padding: 0 16px 0 0;
}

/* ── Workspace selector ── */
.cs-ws-selector { position: relative; }
.cs-ws-trigger {
  display: flex; align-items: center; gap: 8px;
  padding: 6px 12px; background: none; border: 1px solid var(--border);
  color: var(--ink); cursor: pointer; font-family: var(--font-sans);
  font-size: 14px; font-weight: 600;
}
.cs-ws-trigger:hover { border-color: var(--faint); }
.cs-ws-icon {
  width: 20px; height: 20px; border-radius: 4px;
  display: inline-block; flex-shrink: 0;
}
.cs-ws-icon[data-type="operator"] { background: var(--accent); }
.cs-ws-icon[data-type="insurer"] { background: var(--ok); }
.cs-ws-icon[data-type="tow_company"] { background: var(--warn); }
.cs-ws-chevron { font-size: 10px; color: var(--muted); }
.cs-ws-dropdown {
  position: absolute; top: calc(100% + 4px); left: 0;
  min-width: 280px; background: var(--surface);
  border: 1px solid var(--border); z-index: 60;
  box-shadow: 0 8px 24px rgba(0,0,0,0.4);
}
.cs-ws-option {
  display: flex; align-items: center; gap: 12px;
  width: 100%; padding: 12px 16px; background: none; border: none;
  color: var(--ink); cursor: pointer; text-align: left;
  border-bottom: 1px solid var(--border);
}
.cs-ws-option:last-child { border-bottom: none; }
.cs-ws-option:hover { background: var(--surface-2); }
.cs-ws-option--active { background: var(--accent-glow); border-left: 2px solid var(--accent); }
.cs-ws-option-info { display: flex; flex-direction: column; }
.cs-ws-option-name { font-family: var(--font-sans); font-size: 14px; font-weight: 600; }
.cs-ws-option-role {
  font-family: var(--font-mono); font-size: 11px; letter-spacing: 0.04em;
  color: var(--muted); text-transform: uppercase;
}

/* ── Navigation ── */
.cs-nav { display: flex; gap: 0; margin-left: 16px; }
.cs-nav-link {
  font-family: var(--font-sans); font-size: 14px; font-weight: 500;
  color: var(--ink-secondary); text-decoration: none;
  padding: 14px 16px; border-bottom: 2px solid transparent;
  transition: color 0.15s, border-color 0.15s;
}
.cs-nav-link:hover { color: var(--ink); }
.cs-nav-link--active { color: var(--ink); border-bottom-color: var(--accent); font-weight: 600; }

/* ── Search trigger ── */
.cs-search-trigger {
  display: flex; align-items: center; gap: 8px;
  padding: 6px 12px; background: var(--surface); border: 1px solid var(--border);
  color: var(--muted); cursor: pointer; font-family: var(--font-sans); font-size: 13px;
  min-width: 200px;
}
.cs-search-trigger:hover { border-color: var(--faint); }
.cs-search-icon { font-size: 12px; }
.cs-search-placeholder { flex: 1; text-align: left; }
.cs-search-kbd {
  font-family: var(--font-mono); font-size: 10px;
  background: var(--surface-2); padding: 2px 6px; color: var(--muted);
}

/* ── Online badge ── */
.cs-online-badge {
  display: flex; align-items: center; gap: 6px;
  padding: 4px 10px; border: 1px solid var(--ok);
  font-family: var(--font-mono); font-size: 11px; letter-spacing: 0.06em;
  color: var(--ok); text-transform: uppercase;
}
.cs-online-dot {
  width: 6px; height: 6px; border-radius: 50%;
  background: var(--ok); box-shadow: 0 0 6px var(--ok-dim);
  animation: cs-pulse 2s ease-in-out infinite;
}
@keyframes cs-pulse {
  0%, 100% { opacity: 1; }
  50% { opacity: 0.5; }
}

/* ── Bell + Avatar ── */
.cs-bell {
  background: none; border: 1px solid var(--border); padding: 6px 10px;
  cursor: pointer; font-size: 14px; color: var(--muted);
  position: relative;
}
.cs-bell:hover { border-color: var(--faint); color: var(--ink); }
.cs-avatar {
  background: none; border: 1px solid var(--border); padding: 6px 10px;
  cursor: pointer; color: var(--muted);
}
.cs-avatar:hover { border-color: var(--bad); color: var(--bad); }
.cs-avatar-icon { font-size: 14px; }

/* ── Light mode ── */
@media (prefers-color-scheme: light) {
  .cs-topbar { background: color-mix(in srgb, var(--void) 95%, transparent); }
  .cs-ws-dropdown { box-shadow: 0 8px 24px rgba(0,0,0,0.1); }
}
```

- [ ] **Step 8: Import CSS and export API**

Add to `web/src/styles/index.css`:
```css
@import "./console-shell.css";
```

Add to `web/src/api/index.ts`:
```typescript
export { fetchMemberships, orgHeaders } from "./console.api";
export type { OrgType, OrgRole, OrgInfo, OrgMembership } from "./console.api";
```

- [ ] **Step 9: Verify and commit**

Run: `cd web && npx tsc --noEmit`

```bash
git add web/src/contexts/ConsoleContext.tsx web/src/layouts/ConsoleShell.tsx \
  web/src/styles/console-shell.css web/src/api/console.api.ts \
  web/src/pages/console/ web/src/App.tsx web/src/auth.tsx \
  web/src/styles/index.css web/src/i18n/es.ts web/src/i18n/en.ts \
  web/src/api/index.ts
git commit -m "feat: console shell foundation (context, routing, shell layout, i18n)"
```

---

### Task 2: Shared page components (PageHeader, KpiRow, DataTable, DetailPanel)

**Files:**
- Create: `web/src/components/console/PageHeader.tsx`
- Create: `web/src/components/console/KpiRow.tsx`
- Create: `web/src/components/console/DataTable.tsx`
- Create: `web/src/components/console/DetailPanel.tsx`
- Create: `web/src/components/console/HorizontalBarChart.tsx`
- Create: `web/src/components/console/PermissionWall.tsx`
- Create: `web/src/components/console/EmptyState.tsx`
- Modify: `web/src/styles/console-shell.css` — append shared component styles

**Interfaces:**
- Consumes: `useLang()` from `../i18n`
- Produces: All shared console components used by Tasks 3-7

- [ ] **Step 1: Create PageHeader**

Create `web/src/components/console/PageHeader.tsx`:

```tsx
interface PageHeaderProps {
  breadcrumb: string;
  title: string;
  actions?: React.ReactNode;
}

export default function PageHeader({ breadcrumb, title, actions }: PageHeaderProps) {
  return (
    <div className="cs-page-header">
      <div>
        <span className="cs-page-breadcrumb">{breadcrumb}</span>
        <h1 className="cs-page-title">{title}</h1>
      </div>
      {actions && <div className="cs-page-actions">{actions}</div>}
    </div>
  );
}
```

- [ ] **Step 2: Create KpiRow**

Create `web/src/components/console/KpiRow.tsx`:

```tsx
interface KpiItem {
  label: string;
  value: string | number;
  sub?: string;
  color?: "default" | "green" | "amber" | "red";
  pulse?: boolean;
}

interface KpiRowProps {
  items: KpiItem[];
}

export default function KpiRow({ items }: KpiRowProps) {
  return (
    <div className="cs-kpi-row" style={{ gridTemplateColumns: `repeat(${items.length}, 1fr)` }}>
      {items.map((item, i) => (
        <div key={i} className={`cs-kpi${item.pulse ? " cs-kpi--pulse" : ""}`}>
          <span className="cs-kpi-label">{item.label}</span>
          <span className={`cs-kpi-value cs-kpi-value--${item.color ?? "default"}`}>
            {item.value}
          </span>
          {item.sub && <span className="cs-kpi-sub">{item.sub}</span>}
        </div>
      ))}
    </div>
  );
}
```

- [ ] **Step 3: Create DataTable**

Create `web/src/components/console/DataTable.tsx`:

```tsx
import { useState } from "react";

interface FilterTab {
  key: string;
  label: string;
  count?: number;
}

interface Column<T> {
  key: string;
  header: string;
  render: (row: T) => React.ReactNode;
  className?: string;
}

interface DataTableProps<T> {
  filters?: FilterTab[];
  activeFilter?: string;
  onFilterChange?: (key: string) => void;
  columns: Column<T>[];
  data: T[];
  rowKey: (row: T) => string;
  onRowClick?: (row: T) => void;
  selectedKey?: string | null;
  refreshLabel?: string;
  emptyMessage?: string;
}

export default function DataTable<T>({
  filters, activeFilter, onFilterChange,
  columns, data, rowKey, onRowClick, selectedKey,
  refreshLabel, emptyMessage,
}: DataTableProps<T>) {
  return (
    <div className="cs-datatable">
      {(filters || refreshLabel) && (
        <div className="cs-datatable-toolbar">
          {filters && (
            <div className="cs-datatable-filters">
              {filters.map((f) => (
                <button
                  key={f.key}
                  className={`cs-filter-tab${activeFilter === f.key ? " cs-filter-tab--active" : ""}`}
                  onClick={() => onFilterChange?.(f.key)}
                >
                  {f.label}{f.count != null ? ` ${f.count}` : ""}
                </button>
              ))}
            </div>
          )}
          {refreshLabel && <span className="cs-datatable-refresh">{refreshLabel}</span>}
        </div>
      )}
      <div className="cs-datatable-scroll">
        <table className="cs-table">
          <thead>
            <tr>
              {columns.map((col) => (
                <th key={col.key} className={col.className}>{col.header}</th>
              ))}
            </tr>
          </thead>
          <tbody>
            {data.map((row) => {
              const key = rowKey(row);
              return (
                <tr
                  key={key}
                  className={`cs-table-row${selectedKey === key ? " cs-table-row--selected" : ""}${onRowClick ? " cs-table-row--clickable" : ""}`}
                  onClick={() => onRowClick?.(row)}
                >
                  {columns.map((col) => (
                    <td key={col.key} className={col.className}>{col.render(row)}</td>
                  ))}
                </tr>
              );
            })}
          </tbody>
        </table>
        {data.length === 0 && emptyMessage && (
          <div className="cs-table-empty">{emptyMessage}</div>
        )}
      </div>
    </div>
  );
}
```

- [ ] **Step 4: Create DetailPanel**

Create `web/src/components/console/DetailPanel.tsx`:

```tsx
import { useEffect, useCallback } from "react";

interface DetailPanelProps {
  title: string;
  badge?: string;
  children: React.ReactNode;
  onClose: () => void;
}

export default function DetailPanel({ title, badge, children, onClose }: DetailPanelProps) {
  const handleKey = useCallback((e: KeyboardEvent) => {
    if (e.key === "Escape") onClose();
  }, [onClose]);

  useEffect(() => {
    document.addEventListener("keydown", handleKey);
    return () => document.removeEventListener("keydown", handleKey);
  }, [handleKey]);

  return (
    <aside className="cs-detail-panel">
      <div className="cs-detail-header">
        <span className="cs-detail-title">{title}</span>
        {badge && <span className="cs-detail-badge">{badge}</span>}
      </div>
      <div className="cs-detail-body">
        {children}
      </div>
    </aside>
  );
}
```

- [ ] **Step 5: Create HorizontalBarChart**

Create `web/src/components/console/HorizontalBarChart.tsx`:

```tsx
interface BarItem {
  label: string;
  value: number;
  display: string;
  color?: "green" | "amber" | "red" | "default";
}

interface HorizontalBarChartProps {
  title: string;
  items: BarItem[];
}

export default function HorizontalBarChart({ title, items }: HorizontalBarChartProps) {
  const maxVal = Math.max(...items.map((i) => i.value), 1);
  return (
    <div className="cs-barchart">
      <span className="cs-barchart-title">{title}</span>
      {items.map((item, i) => (
        <div key={i} className="cs-barchart-row">
          <span className="cs-barchart-label">{item.label}</span>
          <div className="cs-barchart-track">
            <div
              className={`cs-barchart-bar cs-barchart-bar--${item.color ?? "default"}`}
              style={{ width: `${(item.value / maxVal) * 100}%` }}
            />
          </div>
          <span className="cs-barchart-value">{item.display}</span>
        </div>
      ))}
    </div>
  );
}
```

- [ ] **Step 6: Create PermissionWall and EmptyState**

Create `web/src/components/console/PermissionWall.tsx`:

```tsx
interface PermissionWallProps {
  title: string;
  description: string;
  adminName?: string;
  onViewReadOnly?: () => void;
  onRequestAccess?: () => void;
}

export default function PermissionWall({ title, description, adminName, onViewReadOnly, onRequestAccess }: PermissionWallProps) {
  return (
    <div className="cs-wall">
      <div className="cs-wall-icon">&#128274;</div>
      <h1 className="cs-wall-title">{title}</h1>
      <p className="cs-wall-desc">{description}</p>
      <div className="cs-wall-actions">
        {onViewReadOnly && <button className="cs-btn--secondary" onClick={onViewReadOnly}>Ver sin editar</button>}
        {onRequestAccess && adminName && (
          <button className="cs-btn--outline" onClick={onRequestAccess}>
            Pedir acceso a {adminName}
          </button>
        )}
      </div>
    </div>
  );
}
```

Create `web/src/components/console/EmptyState.tsx`:

```tsx
interface EmptyStateProps {
  title: string;
  description: string;
  primaryLabel?: string;
  secondaryLabel?: string;
  onPrimary?: () => void;
  onSecondary?: () => void;
}

export default function EmptyState({ title, description, primaryLabel, secondaryLabel, onPrimary, onSecondary }: EmptyStateProps) {
  return (
    <div className="cs-empty">
      <div className="cs-empty-icon" />
      <h1 className="cs-empty-title">{title}</h1>
      <p className="cs-empty-desc">{description}</p>
      <div className="cs-empty-actions">
        {primaryLabel && <button className="cs-btn--primary" onClick={onPrimary}>{primaryLabel}</button>}
        {secondaryLabel && <button className="cs-btn--secondary" onClick={onSecondary}>{secondaryLabel}</button>}
      </div>
    </div>
  );
}
```

- [ ] **Step 7: Append shared component CSS**

Append to `web/src/styles/console-shell.css`:

```css
/* ── PageHeader ── */
.cs-page-header {
  display: flex; align-items: flex-end; justify-content: space-between;
  margin-bottom: 24px; gap: 16px; flex-wrap: wrap;
}
.cs-page-breadcrumb {
  font-family: var(--font-mono); font-size: 11px; letter-spacing: 0.08em;
  color: var(--muted); text-transform: uppercase; display: block; margin-bottom: 4px;
}
.cs-page-title {
  font-family: var(--font-display); font-size: 28px; font-weight: 700;
  color: var(--ink);
}
.cs-page-actions { display: flex; gap: 8px; }

/* ── Buttons ── */
.cs-btn--primary {
  padding: 12px 24px; background: var(--accent); color: #000; border: none;
  font-family: var(--font-sans); font-size: 14px; font-weight: 600; cursor: pointer;
  min-height: 44px;
}
.cs-btn--primary:hover { background: var(--accent-hi); }
.cs-btn--secondary {
  padding: 12px 24px; background: transparent; color: var(--ink);
  border: 1px solid var(--faint); font-family: var(--font-sans);
  font-size: 14px; font-weight: 500; cursor: pointer; min-height: 44px;
}
.cs-btn--secondary:hover { border-color: var(--accent); color: var(--accent-hi); }
.cs-btn--outline {
  padding: 12px 24px; background: transparent; color: var(--accent-hi);
  border: 1px solid var(--accent); font-family: var(--font-sans);
  font-size: 14px; font-weight: 600; cursor: pointer; min-height: 44px;
}

/* ── KPI Row ── */
.cs-kpi-row {
  display: grid; gap: 0; border: 1px solid var(--border); margin-bottom: 24px;
}
.cs-kpi {
  padding: 20px; background: var(--surface);
  border-left: 1px solid var(--border);
  display: flex; flex-direction: column; gap: 4px;
}
.cs-kpi:first-child { border-left: 0; }
.cs-kpi--pulse { animation: cs-kpi-glow 3s ease-in-out infinite; }
@keyframes cs-kpi-glow {
  0%, 100% { box-shadow: none; }
  50% { box-shadow: inset 0 0 20px var(--accent-glow); }
}
.cs-kpi-label {
  font-family: var(--font-mono); font-size: 11px; letter-spacing: 0.08em;
  color: var(--muted); text-transform: uppercase;
}
.cs-kpi-value {
  font-family: var(--font-display); font-size: 42px; font-weight: 700;
  line-height: 1; color: var(--ink);
}
.cs-kpi-value--green { color: var(--ok); }
.cs-kpi-value--amber { color: var(--accent-hi); }
.cs-kpi-value--red { color: var(--bad); }
.cs-kpi-sub {
  font-family: var(--font-sans); font-size: 13px; color: var(--ink-secondary);
}

/* ── DataTable ── */
.cs-datatable { margin-bottom: 24px; }
.cs-datatable-toolbar {
  display: flex; align-items: center; justify-content: space-between;
  margin-bottom: 12px; gap: 16px;
}
.cs-datatable-filters { display: flex; gap: 0; }
.cs-filter-tab {
  padding: 8px 16px; background: none; border: 1px solid var(--border);
  font-family: var(--font-mono); font-size: 11px; letter-spacing: 0.04em;
  color: var(--muted); cursor: pointer; text-transform: uppercase;
}
.cs-filter-tab + .cs-filter-tab { border-left: 0; }
.cs-filter-tab--active { background: var(--surface-2); color: var(--ink); border-color: var(--faint); }
.cs-filter-tab:hover { color: var(--ink); }
.cs-datatable-refresh {
  font-family: var(--font-mono); font-size: 11px; color: var(--muted);
  letter-spacing: 0.04em; text-transform: uppercase;
}
.cs-datatable-scroll { overflow-x: auto; }
.cs-table { width: 100%; border-collapse: collapse; }
.cs-table th {
  font-family: var(--font-mono); font-size: 11px; letter-spacing: 0.06em;
  color: var(--muted); text-transform: uppercase; text-align: left;
  padding: 12px 16px; border-bottom: 1px solid var(--border);
}
.cs-table td { padding: 14px 16px; border-bottom: 1px solid var(--border); font-size: 14px; }
.cs-table-row--clickable { cursor: pointer; }
.cs-table-row--clickable:hover { background: var(--surface); }
.cs-table-row--selected { background: var(--accent-glow); border-left: 2px solid var(--accent); }
.cs-table-empty {
  text-align: center; padding: 48px; color: var(--muted);
  font-family: var(--font-sans); font-size: 15px;
}

/* ── Status badge ── */
.cs-badge {
  display: inline-flex; align-items: center; gap: 6px;
  font-family: var(--font-mono); font-size: 11px; letter-spacing: 0.04em;
  text-transform: uppercase; padding: 4px 8px;
}
.cs-badge--live { color: var(--accent-hi); background: var(--accent-glow); }
.cs-badge--ok { color: var(--ok); background: var(--ok-dim); }
.cs-badge--warn { color: var(--warn); }
.cs-badge--bad { color: var(--bad); background: var(--bad-dim); }
.cs-badge-dot {
  width: 6px; height: 6px; border-radius: 50%; background: currentColor;
}

/* ── Detail panel ── */
.cs-detail-panel {
  width: 400px; flex-shrink: 0; border-left: 1px solid var(--border);
  background: var(--surface); overflow-y: auto; max-height: calc(100vh - 120px);
}
.cs-detail-header {
  display: flex; align-items: center; justify-content: space-between;
  padding: 16px 20px; border-bottom: 1px solid var(--border);
}
.cs-detail-title {
  font-family: var(--font-sans); font-size: 16px; font-weight: 600;
}
.cs-detail-badge {
  font-family: var(--font-mono); font-size: 11px; letter-spacing: 0.04em;
  color: var(--muted); text-transform: uppercase;
}
.cs-detail-body { padding: 20px; }

/* ── Bar chart ── */
.cs-barchart { margin: 24px 0; }
.cs-barchart-title {
  font-family: var(--font-mono); font-size: 11px; letter-spacing: 0.08em;
  color: var(--muted); text-transform: uppercase; display: block; margin-bottom: 16px;
}
.cs-barchart-row { display: flex; align-items: center; gap: 12px; margin-bottom: 8px; }
.cs-barchart-label { font-family: var(--font-sans); font-size: 14px; width: 100px; flex-shrink: 0; }
.cs-barchart-track { flex: 1; height: 8px; background: var(--surface-2); }
.cs-barchart-bar { height: 100%; transition: width 0.5s ease; }
.cs-barchart-bar--default { background: var(--accent); }
.cs-barchart-bar--green { background: var(--ok); }
.cs-barchart-bar--amber { background: var(--accent-hi); }
.cs-barchart-bar--red { background: var(--bad); }
.cs-barchart-value {
  font-family: var(--font-mono); font-size: 13px; color: var(--ink-secondary);
  width: 80px; text-align: right; flex-shrink: 0;
}

/* ── Permission wall ── */
.cs-wall {
  display: flex; flex-direction: column; align-items: center; justify-content: center;
  min-height: 60vh; text-align: center; padding: 48px;
}
.cs-wall-icon { font-size: 48px; margin-bottom: 24px; color: var(--muted); }
.cs-wall-title {
  font-family: var(--font-display); font-size: 28px; font-weight: 700;
  margin-bottom: 12px;
}
.cs-wall-desc {
  font-family: var(--font-sans); font-size: 15px; color: var(--ink-secondary);
  max-width: 480px; margin-bottom: 24px;
}
.cs-wall-actions { display: flex; gap: 12px; }

/* ── Empty state ── */
.cs-empty {
  display: flex; flex-direction: column; align-items: center; justify-content: center;
  min-height: 50vh; text-align: center; padding: 48px;
}
.cs-empty-icon {
  width: 80px; height: 64px; border: 1px dashed var(--faint);
  margin-bottom: 24px;
}
.cs-empty-title {
  font-family: var(--font-display); font-size: 24px; font-weight: 700;
  margin-bottom: 12px;
}
.cs-empty-desc {
  font-family: var(--font-sans); font-size: 15px; color: var(--ink-secondary);
  max-width: 520px; margin-bottom: 24px;
}
.cs-empty-actions { display: flex; gap: 12px; }

/* ── Layout: table + detail side-by-side ── */
.cs-split { display: flex; gap: 0; }
.cs-split-main { flex: 1; min-width: 0; }
```

- [ ] **Step 8: Verify and commit**

Run: `cd web && npx tsc --noEmit`

```bash
git add web/src/components/console/ web/src/styles/console-shell.css
git commit -m "feat: shared console components (PageHeader, KpiRow, DataTable, DetailPanel, BarChart, PermissionWall, EmptyState)"
```

---

### Task 3: DispatchCenter page (operator workspace — main view)

**Files:**
- Modify: `web/src/pages/console/DispatchCenter.tsx` (replace placeholder)
- Modify: `web/src/styles/console-shell.css` (append dispatch-specific styles)
- Modify: `web/src/i18n/es.ts` — add `cd.*` keys
- Modify: `web/src/i18n/en.ts` — add `cd.*` keys

**Interfaces:**
- Consumes: `useConsole()`, `PageHeader`, `KpiRow`, `DataTable`, `DetailPanel`
- Consumes: `fetchDispatches()`, `fetchCandidates()`, `transitionDispatch()` from existing API
- Produces: `/console/dispatch` page matching mockup 12a

- [ ] **Step 1: Implement DispatchCenter**

Replace `web/src/pages/console/DispatchCenter.tsx`:

```tsx
import { useState, useEffect, useCallback, useMemo } from "react";
import { useLang } from "../../i18n";
import { useConsole } from "../../contexts/ConsoleContext";
import { fetchDispatches, fetchCandidates, type DispatchResponse, type CandidateResponse } from "../../api";
import PageHeader from "../../components/console/PageHeader";
import KpiRow from "../../components/console/KpiRow";
import DataTable from "../../components/console/DataTable";
import DetailPanel from "../../components/console/DetailPanel";

type Filter = "unassigned" | "active" | "all";

const STATUS_BADGE: Record<string, { cls: string; label: string }> = {
  requested: { cls: "bad", label: "SIN ASIGNAR" },
  offered: { cls: "bad", label: "SIN ASIGNAR" },
  assigned: { cls: "live", label: "ASIGNADA" },
  on_route: { cls: "live", label: "EN CAMINO" },
  on_site: { cls: "live", label: "EN EL LUGAR" },
  towing: { cls: "live", label: "EN TRASLADO" },
  delivered: { cls: "ok", label: "ENTREGADO" },
  entered_shop: { cls: "ok", label: "EN TALLER" },
  exited_shop: { cls: "ok", label: "RETIRADO" },
  cancelled: { cls: "warn", label: "CANCELADO" },
};

function elapsed(dttm: number): string {
  const mins = Math.floor((Date.now() - dttm) / 60_000);
  if (mins < 60) return `${mins} min`;
  return `${Math.floor(mins / 60)}h ${mins % 60}m`;
}

export default function DispatchCenter() {
  const { t } = useLang();
  const { activeOrg } = useConsole();
  const [dispatches, setDispatches] = useState<DispatchResponse[]>([]);
  const [filter, setFilter] = useState<Filter>("unassigned");
  const [selectedId, setSelectedId] = useState<string | null>(null);
  const [candidates, setCandidates] = useState<CandidateResponse[]>([]);
  const [lastRefresh, setLastRefresh] = useState(0);
  const [, setTick] = useState(0);

  const load = useCallback(async () => {
    try {
      const data = await fetchDispatches();
      setDispatches(data);
      setLastRefresh(Date.now());
    } catch { /* ignore */ }
  }, []);

  useEffect(() => { load(); const id = setInterval(load, 4_000); return () => clearInterval(id); }, [load]);
  useEffect(() => { const id = setInterval(() => setTick((t) => t + 1), 1_000); return () => clearInterval(id); }, []);

  const unassigned = useMemo(() => dispatches.filter((d) => d.status === "requested" || d.status === "offered"), [dispatches]);
  const active = useMemo(() => dispatches.filter((d) => ["assigned", "on_route", "on_site", "towing"].includes(d.status)), [dispatches]);
  const today = useMemo(() => {
    const start = new Date(); start.setHours(0, 0, 0, 0);
    return dispatches.filter((d) => ["delivered", "entered_shop", "exited_shop"].includes(d.status) && d.dttm_created >= start.getTime());
  }, [dispatches]);

  const filtered = useMemo(() => {
    switch (filter) {
      case "unassigned": return unassigned;
      case "active": return active;
      default: return dispatches;
    }
  }, [filter, unassigned, active, dispatches]);

  const selectedDispatch = useMemo(() => dispatches.find((d) => d.id === selectedId) ?? null, [dispatches, selectedId]);

  useEffect(() => {
    if (!selectedId) { setCandidates([]); return; }
    fetchCandidates(selectedId).then(setCandidates).catch(() => setCandidates([]));
  }, [selectedId]);

  const refreshAgo = Math.max(0, Math.floor((Date.now() - lastRefresh) / 1_000));

  const overFourMin = unassigned.filter((d) => (Date.now() - d.dttm_created) > 4 * 60_000).length;

  return (
    <>
      <PageHeader
        breadcrumb={t("cd.breadcrumb")}
        title={t("cd.title")}
        actions={
          <>
            <button className="cs-btn--secondary">{t("cd.exportShift")}</button>
            <button className="cs-btn--primary">{t("cd.assignOldest")}</button>
          </>
        }
      />

      <KpiRow items={[
        { label: t("cd.unassigned"), value: unassigned.length, sub: overFourMin > 0 ? `MÁS DE 4 MIN` : undefined, color: unassigned.length > 0 ? "red" : "default" },
        { label: t("cd.active"), value: active.length, color: "default" },
        { label: t("cd.freeUnits"), value: `—`, sub: `DE —` },
        { label: t("cd.avgWait"), value: `—`, sub: "MIN" },
        { label: t("cd.closedToday"), value: today.length },
      ]} />

      <div className="cs-split">
        <div className="cs-split-main">
          <DataTable<DispatchResponse>
            filters={[
              { key: "unassigned", label: `${t("cd.unassigned")} ${unassigned.length}` },
              { key: "active", label: `${t("cd.active")} ${active.length}` },
              { key: "all", label: `${t("cd.all")} ${dispatches.length}` },
            ]}
            activeFilter={filter}
            onFilterChange={(k) => setFilter(k as Filter)}
            refreshLabel={`ACTUALIZADO HACE ${refreshAgo} S`}
            columns={[
              { key: "id", header: t("cd.colService"), render: (d) => <span className="cs-mono">#{d.id.slice(0, 4)}</span> },
              { key: "vehicle", header: t("cd.colVehicle"), render: (d) => (
                <div>
                  <strong>{d.vehicle.plate}</strong>
                  <div className="cs-mono" style={{ fontSize: 11 }}>{d.vehicle.class}</div>
                </div>
              )},
              { key: "origin", header: t("cd.colOrigin"), render: (d) => (
                <span>{d.incident_lat ? `${d.incident_lat.toFixed(2)}, ${d.incident_lon?.toFixed(2)}` : "—"}</span>
              )},
              { key: "wait", header: t("cd.colWait"), render: (d) => {
                const mins = Math.floor((Date.now() - d.dttm_created) / 60_000);
                const isLong = mins > 4;
                return <span style={{ color: isLong ? "var(--bad)" : undefined, fontFamily: "var(--font-mono)" }}>{elapsed(d.dttm_created)}</span>;
              }},
              { key: "status", header: t("cd.colStatus"), render: (d) => {
                const badge = STATUS_BADGE[d.status] ?? { cls: "warn", label: d.status };
                return <span className={`cs-badge cs-badge--${badge.cls}`}><span className="cs-badge-dot" />{badge.label}</span>;
              }},
              { key: "actions", header: "", render: (d) => {
                const isUnassigned = d.status === "requested" || d.status === "offered";
                return (
                  <div style={{ display: "flex", gap: 8, justifyContent: "flex-end" }}>
                    {isUnassigned && (
                      <button className="cs-btn--primary" style={{ padding: "6px 16px", fontSize: 13, minHeight: 36 }} onClick={(e) => { e.stopPropagation(); setSelectedId(d.id); }}>
                        {t("cd.assignBtn")}
                      </button>
                    )}
                    {d.assigned_operator_name && <span style={{ color: "var(--ink-secondary)", fontSize: 13 }}>{d.assigned_operator_name}</span>}
                    <button className="cs-btn--secondary" style={{ padding: "6px 8px", minHeight: 36, minWidth: 36 }}>…</button>
                  </div>
                );
              }},
            ]}
            data={filtered}
            rowKey={(d) => d.id}
            onRowClick={(d) => setSelectedId(d.id === selectedId ? null : d.id)}
            selectedKey={selectedId}
            emptyMessage={t("cd.noDispatches")}
          />
        </div>

        {selectedDispatch && (
          <DetailPanel
            title={`Asignar #${selectedDispatch.id.slice(0, 4)}`}
            badge={`${selectedDispatch.vehicle.plate} · ${selectedDispatch.vehicle.class}`}
            onClose={() => setSelectedId(null)}
          >
            {/* Map placeholder */}
            <div className="cd-map-placeholder">
              <span className="cs-mono">MAPA · {candidates.length} GRÚAS LIBRES</span>
            </div>

            {/* Candidates */}
            <div className="cs-mono" style={{ margin: "16px 0 12px" }}>GRÚAS QUE SIRVEN · POR CERCANÍA</div>
            {candidates.map((c, i) => (
              <div key={c.unit_id} className="cd-candidate">
                <div className="cd-candidate-avatar" />
                <div className="cd-candidate-info">
                  <strong>{c.operator_name ?? c.unit_id.slice(0, 8)}</strong>
                  <div className="cs-mono">{c.tow_type} · {c.distance_km?.toFixed(0) ?? "?"} KM · ★ {c.rating?.toFixed(1) ?? "—"}</div>
                </div>
                <button className={i === 0 ? "cs-btn--primary" : "cs-btn--secondary"} style={{ padding: "8px 20px", fontSize: 13, minHeight: 36 }}>
                  Asignar
                </button>
              </div>
            ))}

            {/* Service detail */}
            <div style={{ borderTop: "1px solid var(--border)", marginTop: 16, paddingTop: 16 }}>
              <div className="cd-detail-row">
                <span className="cd-detail-label">Cliente</span>
                <span>{selectedDispatch.assigned_operator_name ?? "—"}</span>
              </div>
              <div className="cd-detail-row">
                <span className="cd-detail-label">Tarifa estimada</span>
                <span style={{ fontWeight: 600 }}>$ 60.800</span>
              </div>
            </div>
          </DetailPanel>
        )}
      </div>
    </>
  );
}
```

- [ ] **Step 2: Add dispatch-specific CSS**

Append to `web/src/styles/console-shell.css`:

```css
/* ── Dispatch-specific (cd-*) ── */
.cd-map-placeholder {
  height: 160px; background: var(--surface-2); display: flex;
  align-items: center; justify-content: center; margin-bottom: 16px;
}
.cd-candidate {
  display: flex; align-items: center; gap: 12px; padding: 12px 0;
  border-bottom: 1px solid var(--border);
}
.cd-candidate-avatar {
  width: 40px; height: 40px; background: var(--surface-2);
  border-radius: 50%; flex-shrink: 0;
}
.cd-candidate-info { flex: 1; }
.cd-candidate-info strong { display: block; font-size: 15px; margin-bottom: 2px; }
.cd-detail-row {
  display: flex; justify-content: space-between; padding: 8px 0;
  font-size: 14px;
}
.cd-detail-label { color: var(--ink-secondary); }
.cs-mono {
  font-family: var(--font-mono); font-size: 11px; letter-spacing: 0.04em;
  color: var(--muted); text-transform: uppercase;
}
```

- [ ] **Step 3: Add i18n keys**

Add to `web/src/i18n/es.ts`:
```typescript
// Console Dispatch
"cd.breadcrumb": "DESPACHOS · HOY",
"cd.title": "Centro de operaciones",
"cd.exportShift": "Exportar turno",
"cd.assignOldest": "Asignar el más viejo",
"cd.unassigned": "SIN ASIGNAR",
"cd.active": "EN CURSO",
"cd.freeUnits": "GRÚAS LIBRES",
"cd.avgWait": "ESPERA PROM.",
"cd.closedToday": "CERRADOS HOY",
"cd.all": "TODOS",
"cd.colService": "SERVICIO",
"cd.colVehicle": "VEHÍCULO",
"cd.colOrigin": "ORIGEN",
"cd.colWait": "ESPERA",
"cd.colStatus": "ESTADO",
"cd.assignBtn": "Asignar grúa",
"cd.noDispatches": "Sin despachos activos",
```

Add same keys to `en.ts` with English translations.

- [ ] **Step 4: Verify and commit**

Run: `cd web && npx tsc --noEmit`

```bash
git add web/src/pages/console/DispatchCenter.tsx web/src/styles/console-shell.css web/src/i18n/es.ts web/src/i18n/en.ts
git commit -m "feat: implement DispatchCenter page (dispatch table, candidate panel, KPIs)"
```

---

### Task 4: ShopsAdmin + AdminPanel pages (operator workspace)

**Files:**
- Modify: `web/src/pages/console/ShopsAdmin.tsx` (replace placeholder)
- Modify: `web/src/pages/console/AdminPanel.tsx` (replace placeholder)
- Modify: `web/src/styles/console-shell.css` (append admin styles)
- Modify: `web/src/i18n/es.ts` — add `cd.admin*` and `cd.shop*` keys
- Modify: `web/src/i18n/en.ts` — add same keys

**Interfaces:**
- Consumes: `useConsole()`, `PageHeader`, `DataTable`
- Produces: `/console/shops` and `/console/admin` pages matching mockup 10c

- [ ] **Step 1: Implement ShopsAdmin**

Replace `web/src/pages/console/ShopsAdmin.tsx`:

```tsx
import { useLang } from "../../i18n";
import PageHeader from "../../components/console/PageHeader";
import DataTable from "../../components/console/DataTable";

interface Shop {
  id: string;
  name: string;
  address: string;
  zone: string;
  hours: string;
  specialty: string;
  status: "active" | "closed" | "vacation";
}

// Placeholder data matching mockup 10c — will come from GET /shops
const MOCK_SHOPS: Shop[] = [
  { id: "1", name: "Taller Sur", address: "Av. Lastra 890", zone: "Chascomús", hours: "08-19 · L A S", specialty: "Multimarca", status: "active" },
  { id: "2", name: "Concesionaria Fiat", address: "Ruta 2 km 41", zone: "Ruta 2", hours: "09-18 · L A V", specialty: "Fiat oficial", status: "active" },
  { id: "3", name: "Taller Norte", address: "Belgrano 250", zone: "Ruta 11", hours: "CERRADO", specialty: "Chapa y pintura", status: "vacation" },
  { id: "4", name: "Playa de guarda La Plata", address: "Camino Centenario 4400", zone: "La Plata", hours: "24 HS", specialty: "Guarda", status: "active" },
];

export default function ShopsAdmin() {
  const { t } = useLang();

  return (
    <div className="cs-split">
      <div className="cs-split-main">
        <PageHeader
          breadcrumb={t("cd.shopsBreadcrumb")}
          title={t("cd.shopsTitle")}
          actions={<button className="cs-btn--primary">{t("cd.addShop")}</button>}
        />
        <DataTable<Shop>
          columns={[
            { key: "name", header: "TALLER", render: (s) => <div><strong>{s.name}</strong><div className="cs-mono">{s.address}</div></div> },
            { key: "zone", header: "ZONA", render: (s) => s.zone },
            { key: "hours", header: "HORARIO", render: (s) => <span className="cs-mono">{s.hours}</span> },
            { key: "specialty", header: "ESPECIALIDAD", render: (s) => s.specialty },
            { key: "status", header: "ESTADO", render: (s) => (
              <span className={`cs-badge cs-badge--${s.status === "active" ? "ok" : "warn"}`}>
                {s.status === "active" ? "ACTIVO" : s.status === "vacation" ? "VACACIONES" : "CERRADO"}
              </span>
            )},
          ]}
          data={MOCK_SHOPS}
          rowKey={(s) => s.id}
        />
        <p className="cs-footnote">{t("cd.shopsNote")}</p>
      </div>
    </div>
  );
}
```

- [ ] **Step 2: Implement AdminPanel**

Replace `web/src/pages/console/AdminPanel.tsx`:

```tsx
import { useLang } from "../../i18n";
import PageHeader from "../../components/console/PageHeader";

interface Member {
  id: string;
  name: string;
  email: string;
  role: string;
  roleLabel: string;
  roleColor: string;
}

// Placeholder data matching mockup 10c
const MOCK_MEMBERS: Member[] = [
  { id: "1", name: "Sofía Ledesma", email: "sledesma@lacaja.com.ar", role: "billing", roleLabel: "APRUEBA PAGOS", roleColor: "var(--ok)" },
  { id: "2", name: "Nicolás Ferrer", email: "nferrer@lacaja.com.ar", role: "read_only", roleLabel: "SOLO LECTURA", roleColor: "var(--muted)" },
  { id: "3", name: "Mesa de operaciones", email: "4 personas · turnos rotativos", role: "dispatch", roleLabel: "DESPACHA", roleColor: "var(--ink)" },
];

export default function AdminPanel() {
  const { t } = useLang();

  return (
    <>
      <PageHeader breadcrumb={t("cd.adminBreadcrumb")} title={t("cd.adminTitle")} />

      <div className="cd-admin-section">
        <h2 className="cd-admin-subtitle">{t("cd.usersPermissions")}</h2>
        <div className="cd-members-list">
          {MOCK_MEMBERS.map((m) => (
            <div key={m.id} className="cd-member">
              <div className="cd-member-avatar" />
              <div className="cd-member-info">
                <strong>{m.name}</strong>
                <span className="cs-mono">{m.email}</span>
              </div>
              <span className="cs-mono" style={{ color: m.roleColor }}>{m.roleLabel}</span>
            </div>
          ))}
        </div>

        <div className="cs-warning" style={{ borderLeft: "2px solid var(--warn)", background: "var(--warn-dim)", padding: "12px 16px", margin: "16px 0" }}>
          {t("cd.permissionWarning")}
        </div>

        <div style={{ display: "flex", gap: 12 }}>
          <button className="cs-btn--secondary">{t("cd.inviteSomeone")}</button>
          <button className="cs-btn--secondary">{t("cd.viewActivity")}</button>
        </div>
      </div>
    </>
  );
}
```

- [ ] **Step 3: Add admin CSS and i18n keys**

Append to `web/src/styles/console-shell.css`:
```css
/* ── Admin panel ── */
.cd-admin-section { max-width: 600px; }
.cd-admin-subtitle { font-family: var(--font-sans); font-size: 18px; font-weight: 600; margin-bottom: 16px; }
.cd-members-list { display: flex; flex-direction: column; gap: 0; }
.cd-member {
  display: flex; align-items: center; gap: 12px; padding: 16px 0;
  border-bottom: 1px solid var(--border);
}
.cd-member-avatar { width: 40px; height: 40px; background: var(--surface-2); border-radius: 50%; flex-shrink: 0; }
.cd-member-info { flex: 1; }
.cd-member-info strong { display: block; font-size: 15px; margin-bottom: 2px; }
.cs-footnote {
  font-family: var(--font-sans); font-size: 13px; color: var(--ink-secondary);
  margin-top: 16px; max-width: 600px;
}
```

Add i18n keys for shops and admin panel in both `es.ts` and `en.ts`:
```typescript
"cd.shopsBreadcrumb": "TALLERES",
"cd.shopsTitle": "Talleres de destino",
"cd.addShop": "Agregar taller",
"cd.shopsNote": "Un taller cerrado no se ofrece como destino. Fuera de horario, el sistema propone la playa de guarda más cercana y el traslado queda para el día siguiente.",
"cd.adminBreadcrumb": "ADMINISTRACIÓN",
"cd.adminTitle": "Administración",
"cd.usersPermissions": "Usuarios y permisos",
"cd.permissionWarning": "Aprobar pagos y despachar son permisos distintos a propósito. Quien asigna la grúa no debería poder aprobar lo que se le paga.",
"cd.inviteSomeone": "Invitar a alguien",
"cd.viewActivity": "Ver registro de actividad",
```

- [ ] **Step 4: Verify and commit**

Run: `cd web && npx tsc --noEmit`

```bash
git add web/src/pages/console/ShopsAdmin.tsx web/src/pages/console/AdminPanel.tsx web/src/styles/console-shell.css web/src/i18n/es.ts web/src/i18n/en.ts
git commit -m "feat: implement ShopsAdmin and AdminPanel pages (mockup 10c)"
```

---

### Task 5: Insurer Summary page (insurer workspace)

**Files:**
- Modify: `web/src/pages/console/Summary.tsx` (replace placeholder)
- Modify: `web/src/styles/console-shell.css` (append insurer styles)
- Modify: `web/src/i18n/es.ts` — add `ci.*` keys
- Modify: `web/src/i18n/en.ts` — add `ci.*` keys

**Interfaces:**
- Consumes: `useConsole()`, `PageHeader`, `KpiRow`, `DataTable`, `DetailPanel`, `HorizontalBarChart`, `EmptyState`
- Produces: `/console/summary` page matching mockups 7a (with data) and 11a (empty state)

- [ ] **Step 1: Implement Summary page**

Replace `web/src/pages/console/Summary.tsx`. This page renders differently based on `orgType`:
- `insurer` → insurer dashboard (SLA, services, timeline, evidence, wait by zone)
- `tow_company` → tow company dashboard (revenue, performance, expiry) — done in Task 7

For now, implement the **insurer view** and a simple placeholder for tow_company.

```tsx
import { useState } from "react";
import { useLang } from "../../i18n";
import { useConsole } from "../../contexts/ConsoleContext";
import PageHeader from "../../components/console/PageHeader";
import KpiRow from "../../components/console/KpiRow";
import DataTable from "../../components/console/DataTable";
import DetailPanel from "../../components/console/DetailPanel";
import HorizontalBarChart from "../../components/console/HorizontalBarChart";
import EmptyState from "../../components/console/EmptyState";

// Placeholder data matching mockup 7a
interface ServiceRow {
  id: string;
  poliza: string;
  insured: string;
  origin: string;
  wait: number;
  cost: number;
  slaOk: boolean;
}

const MOCK_SERVICES: ServiceRow[] = [
  { id: "88-402", poliza: "88-402", insured: "Lucía Ferrari", origin: "Ruta 2, km 47", wait: 62, cost: 82800, slaOk: false },
  { id: "71-338", poliza: "71-338", insured: "Diego Sánchez", origin: "Ruta 11, km 12", wait: 22, cost: 41200, slaOk: true },
  { id: "44-891", poliza: "44-891", insured: "Marina Rossi", origin: "Autopista km 34", wait: 28, cost: 71400, slaOk: true },
  { id: "19-887", poliza: "19-887", insured: "Ernesto Vidal", origin: "Ruta 2, km 63", wait: 19, cost: 96100, slaOk: true },
];

const MOCK_ZONES = [
  { label: "CABA", value: 18, display: "18 min", color: "green" as const },
  { label: "GBA Sur", value: 26, display: "26 min", color: "green" as const },
  { label: "Ruta 2", value: 39, display: "39 min", color: "amber" as const },
  { label: "Ruta 11", value: 52, display: "52 min", color: "red" as const },
];

export default function Summary() {
  const { t } = useLang();
  const { orgType, activeOrg } = useConsole();
  const [selectedId, setSelectedId] = useState<string | null>(null);
  const [filter, setFilter] = useState("all");
  const [showEmpty, setShowEmpty] = useState(false);

  if (orgType === "tow_company") {
    return <div className="cs-page">{t("cs.loading")}</div>;
  }

  // Insurer view
  if (showEmpty) {
    return (
      <>
        <PageHeader
          breadcrumb={activeOrg?.org.name ?? ""}
          title={t("ci.summaryTitle")}
          actions={<span className="cs-mono">AGOSTO 2026</span>}
        />
        <KpiRow items={[
          { label: t("ci.sla"), value: "—" },
          { label: t("ci.avgWait"), value: "—" },
          { label: t("ci.avgCost"), value: "—" },
          { label: t("ci.claims"), value: "—" },
        ]} />
        <EmptyState
          title={t("ci.emptyTitle")}
          description={t("ci.emptyDesc")}
          primaryLabel={t("ci.viewExample")}
          secondaryLabel={t("ci.inviteTeam")}
          onPrimary={() => setShowEmpty(false)}
        />
      </>
    );
  }

  const selected = MOCK_SERVICES.find((s) => s.id === selectedId);
  const filteredServices = filter === "sla" ? MOCK_SERVICES.filter((s) => !s.slaOk) : MOCK_SERVICES;
  const outOfSla = MOCK_SERVICES.filter((s) => !s.slaOk).length;

  return (
    <>
      <PageHeader
        breadcrumb={activeOrg?.org.name ?? ""}
        title={t("ci.summaryTitle")}
        actions={<span className="cs-mono">AGOSTO 2026</span>}
      />

      <KpiRow items={[
        { label: t("ci.sla"), value: "94,2%", sub: "+2,1 vs julio · Objetivo: 90% en 45 min", color: "green" },
        { label: t("ci.avgWait"), value: "31", sub: "min · Antes de Remo: 68 min" },
        { label: t("ci.avgCost"), value: "$25.254", sub: "118 servicios este mes" },
        { label: t("ci.openClaims"), value: "2", sub: "Daño denunciado en traslado", color: "red" },
        { label: t("ci.satisfaction"), value: "4,8 ★", sub: "91 de 118 calificaron" },
      ]} />

      <div className="cs-split">
        <div className="cs-split-main">
          <DataTable<ServiceRow>
            filters={[
              { key: "sla", label: `FUERA DE SLA ${outOfSla}` },
              { key: "all", label: `TODOS ${MOCK_SERVICES.length}` },
            ]}
            activeFilter={filter}
            onFilterChange={setFilter}
            columns={[
              { key: "poliza", header: "PÓLIZA", render: (s) => <span className="cs-mono">{s.poliza}</span> },
              { key: "insured", header: "ASEGURADO", render: (s) => <strong>{s.insured}</strong> },
              { key: "origin", header: "ORIGEN", render: (s) => s.origin },
              { key: "wait", header: "ESPERA", render: (s) => (
                <span style={{ color: s.wait > 45 ? "var(--bad)" : s.wait > 30 ? "var(--accent-hi)" : "var(--ok)", fontFamily: "var(--font-mono)" }}>
                  {s.wait} min
                </span>
              )},
              { key: "cost", header: "COSTO", render: (s) => `$ ${s.cost.toLocaleString("es-AR")}` },
            ]}
            data={filteredServices}
            rowKey={(s) => s.id}
            onRowClick={(s) => setSelectedId(s.id === selectedId ? null : s.id)}
            selectedKey={selectedId}
          />

          <HorizontalBarChart title="ESPERA POR ZONA · AGOSTO" items={MOCK_ZONES} />
          <p className="cs-footnote">Ruta 11 es la única zona fuera de objetivo. Hay 3 grúas pesadas para 180 km de traza.</p>
        </div>

        {selected && (
          <DetailPanel
            title={`Servicio ${selected.poliza}`}
            badge={selected.slaOk ? undefined : "FUERA DE SLA"}
            onClose={() => setSelectedId(null)}
          >
            {/* Timeline */}
            <div className="ci-timeline">
              <div className="ci-timeline-item ci-timeline-item--done">
                <span className="ci-timeline-dot" />
                <div>
                  <strong>Pedido recibido - cobertura verificada</strong>
                  <div className="cs-mono">14:02 · AUTOMÁTICO</div>
                </div>
              </div>
              <div className="ci-timeline-item ci-timeline-item--warn">
                <span className="ci-timeline-dot" />
                <div>
                  <strong>Ninguna grúa aceptó · 18 min</strong>
                  <div className="cs-mono" style={{ color: "var(--accent-hi)" }}>CAUSA DEL INCUMPLIMIENTO</div>
                </div>
              </div>
              <div className="ci-timeline-item ci-timeline-item--done">
                <span className="ci-timeline-dot" />
                <div>
                  <strong>Asignada a Martín Quiroga</strong>
                  <div className="cs-mono">14:20 · RADIO AMPLIADO A 60 KM</div>
                </div>
              </div>
              <div className="ci-timeline-item ci-timeline-item--done">
                <span className="ci-timeline-dot" />
                <div>
                  <strong>Entregado en Taller Sur</strong>
                  <div className="cs-mono">15:04 · CÓDIGO 4719 VALIDADO</div>
                </div>
              </div>
            </div>

            {/* Evidence */}
            <div className="cs-mono" style={{ margin: "16px 0 8px" }}>EVIDENCIA FOTOGRÁFICA · ANTES Y DESPUÉS</div>
            <div className="ci-evidence-grid">
              {[1, 2, 3, 4].map((i) => <div key={i} className="ci-evidence-thumb" />)}
            </div>
            <p className="cs-footnote">Con fecha, hora y GPS. Es lo que cierra un reclamo por daño sin peritaje.</p>

            <div style={{ display: "flex", flexDirection: "column", gap: 8, marginTop: 16 }}>
              <button className="cs-btn--primary">Descargar informe del servicio</button>
              <button className="cs-btn--secondary">Abrir un reclamo</button>
            </div>
          </DetailPanel>
        )}
      </div>
    </>
  );
}
```

- [ ] **Step 2: Add insurer-specific CSS**

Append to `web/src/styles/console-shell.css`:
```css
/* ── Insurer-specific (ci-*) ── */
.ci-timeline { display: flex; flex-direction: column; gap: 0; margin: 16px 0; }
.ci-timeline-item {
  display: flex; gap: 12px; padding: 12px 0;
  border-left: 2px solid var(--border); margin-left: 8px; padding-left: 20px;
  position: relative;
}
.ci-timeline-dot {
  position: absolute; left: -5px; top: 16px;
  width: 8px; height: 8px; border-radius: 50%; background: var(--ok);
}
.ci-timeline-item--warn .ci-timeline-dot { background: var(--accent-hi); }
.ci-timeline-item--done .ci-timeline-dot { background: var(--ok); }
.ci-timeline-item strong { display: block; font-size: 14px; margin-bottom: 2px; }
.ci-evidence-grid { display: grid; grid-template-columns: repeat(4, 1fr); gap: 4px; }
.ci-evidence-thumb { aspect-ratio: 1; background: var(--surface-2); }
```

- [ ] **Step 3: Add i18n keys**

Add to `es.ts`:
```typescript
// Console Insurer
"ci.summaryTitle": "Resumen",
"ci.sla": "CUMPLIMIENTO DE SLA",
"ci.avgWait": "ESPERA PROMEDIO",
"ci.avgCost": "COSTO PROMEDIO",
"ci.openClaims": "RECLAMOS ABIERTOS",
"ci.satisfaction": "SATISFACCIÓN",
"ci.claims": "RECLAMOS",
"ci.emptyTitle": "Todavía no hay servicios para mostrar",
"ci.emptyDesc": "El primer despacho de La Caja va a aparecer acá en cuanto uno de tus asegurados pida una grúa. Los números y el cumplimiento de SLA se calculan a partir de 20 servicios.",
"ci.viewExample": "Ver datos de ejemplo",
"ci.inviteTeam": "Invitar a mi equipo",
```

- [ ] **Step 4: Verify and commit**

Run: `cd web && npx tsc --noEmit`

```bash
git add web/src/pages/console/Summary.tsx web/src/styles/console-shell.css web/src/i18n/es.ts web/src/i18n/en.ts
git commit -m "feat: implement insurer Summary page (SLA dashboard, services table, timeline, evidence)"
```

---

### Task 6: Conciliation page (insurer workspace)

**Files:**
- Modify: `web/src/pages/console/Conciliation.tsx` (replace placeholder)
- Modify: `web/src/styles/console-shell.css` (append conciliation styles)
- Modify: `web/src/i18n/es.ts` — add `ci.conc*` keys
- Modify: `web/src/i18n/en.ts` — add same keys

**Interfaces:**
- Consumes: `useConsole()`, `PageHeader`, `KpiRow`, `DataTable`
- Produces: `/console/conciliation` page matching mockup 8a

- [ ] **Step 1: Implement Conciliation page**

Replace `web/src/pages/console/Conciliation.tsx`:

```tsx
import { useState } from "react";
import { useLang } from "../../i18n";
import { useConsole } from "../../contexts/ConsoleContext";
import PageHeader from "../../components/console/PageHeader";
import KpiRow from "../../components/console/KpiRow";
import DataTable from "../../components/console/DataTable";
import PermissionWall from "../../components/console/PermissionWall";

interface ConciliationRow {
  id: string;
  poliza: string;
  insured: string;
  dateInfo: string;
  observation: string;
  observationSub: string;
  billed: number;
  recognized: number | "retenido";
  hasAlert: boolean;
  actions: { label: string; primary?: boolean }[];
}

const MOCK_ROWS: ConciliationRow[] = [
  { id: "1", poliza: "88-402", insured: "Lucía Ferrari", dateInfo: "21/08 · RUTA 2 KM 47", observation: "Excedente de 32 km", observationSub: "Póliza cubre 50 km; el taller elegido está a 82", billed: 82800, recognized: 22000, hasAlert: false, actions: [{ label: "Aprobar $22.000", primary: true }, { label: "Discutir" }] },
  { id: "2", poliza: "19-887", insured: "Ernesto Vidal", dateInfo: "18/08 · RUTA 2 KM 63", observation: "Grúa pesada, no plancha", observationSub: "Hilux 4x4 cargada; la plancha no podía", billed: 96100, recognized: 96100, hasAlert: false, actions: [{ label: "Aprobar completo", primary: true }, { label: "Discutir" }] },
  { id: "3", poliza: "44-891", insured: "Marina Rossi", dateInfo: "14/08 · AUTOPISTA KM 34", observation: "Daño denunciado en el traslado", observationSub: "Reclamo abierto · retenido hasta resolver", billed: 71400, recognized: "retenido", hasAlert: true, actions: [{ label: "Ver el reclamo", primary: true }, { label: "Comparar fotos" }] },
  { id: "4", poliza: "62-118", insured: "Hugo Peralta", dateInfo: "09/08 · GBA SUR", observation: "Falta una foto de entrega", observationSub: "El gruero cargó 3 de 4; sí hay código validado", billed: 38900, recognized: 38900, hasAlert: false, actions: [{ label: "Aprobar igual", primary: true }, { label: "Pedir la foto" }] },
];

export default function Conciliation() {
  const { t } = useLang();
  const { role, activeOrg } = useConsole();
  const [filter, setFilter] = useState("observed");

  // Permission check
  if (role === "read_only") {
    return (
      <PermissionWall
        title={t("ci.noPermissionTitle")}
        description={t("ci.noPermissionDesc")}
        adminName="Sofía Ledesma"
        onViewReadOnly={() => {}}
        onRequestAccess={() => {}}
      />
    );
  }

  const filtered = filter === "observed" ? MOCK_ROWS : MOCK_ROWS;

  return (
    <>
      <PageHeader
        breadcrumb={t("ci.concBreadcrumb")}
        title={t("ci.concTitle")}
        actions={<span className="cs-mono">AGOSTO 2026</span>}
      />

      <KpiRow items={[
        { label: "A APROBAR · AGOSTO", value: "$ 2.980.000", sub: "118 servicios · cierre el 05/09" },
        { label: "EN ORDEN", value: "109", sub: "$ 2.714.200 · listos para aprobar", color: "green" },
        { label: "OBSERVADOS", value: "9", sub: "$ 265.800 · requieren revisión", color: "amber" },
      ]} />

      <div style={{ display: "flex", gap: 8, marginBottom: 24 }}>
        <button className="cs-btn--secondary">{t("ci.exportSap")}</button>
        <button className="cs-btn--primary">{t("ci.approveInOrder")}</button>
      </div>

      <DataTable<ConciliationRow>
        filters={[
          { key: "observed", label: "OBSERVADOS 9" },
          { key: "order", label: "EN ORDEN 109" },
          { key: "approved", label: "YA APROBADOS 0" },
        ]}
        activeFilter={filter}
        onFilterChange={setFilter}
        columns={[
          { key: "poliza", header: "PÓLIZA", render: (r) => <div><span className="cs-mono">{r.poliza}</span><div className="cs-mono">{r.dateInfo}</div></div> },
          { key: "insured", header: "ASEGURADO", render: (r) => <strong>{r.insured}</strong> },
          { key: "observation", header: "OBSERVACIÓN", render: (r) => (
            <div>
              <strong>{r.observation}</strong>
              <div style={{ fontSize: 13, color: r.hasAlert ? "var(--bad)" : "var(--ink-secondary)" }}>{r.observationSub}</div>
            </div>
          )},
          { key: "billed", header: "FACTURADO", render: (r) => `$ ${r.billed.toLocaleString("es-AR")}` },
          { key: "recognized", header: "RECONOCIDO", render: (r) => (
            <span style={{ color: r.recognized === "retenido" ? "var(--muted)" : "var(--ok)" }}>
              {r.recognized === "retenido" ? "retenido" : `$ ${r.recognized.toLocaleString("es-AR")}`}
            </span>
          )},
          { key: "actions", header: "", render: (r) => (
            <div style={{ display: "flex", gap: 8 }}>
              {r.actions.map((a, i) => (
                <button key={i} className={a.primary ? "cs-btn--primary" : "cs-btn--secondary"} style={{ padding: "6px 12px", fontSize: 12, minHeight: 32 }}>
                  {a.label}
                </button>
              ))}
            </div>
          )},
        ]}
        data={filtered}
        rowKey={(r) => r.id}
      />

      <div className="ci-conc-footer">
        <div className="ci-conc-total">
          <span className="cs-mono">RECONOCIDO HASTA AHORA</span>
          <span className="ci-conc-amount">$ 2.871.200</span>
        </div>
        <div className="ci-conc-total">
          <span className="cs-mono">RETENIDO</span>
          <span className="ci-conc-amount ci-conc-amount--red">$ 108.800</span>
        </div>
      </div>
    </>
  );
}
```

- [ ] **Step 2: Add conciliation CSS and i18n**

Append CSS:
```css
/* ── Conciliation ── */
.ci-conc-footer { display: flex; gap: 48px; margin-top: 24px; padding-top: 24px; border-top: 1px solid var(--border); }
.ci-conc-total { display: flex; flex-direction: column; gap: 4px; }
.ci-conc-amount { font-family: var(--font-display); font-size: 28px; font-weight: 700; }
.ci-conc-amount--red { color: var(--bad); }
```

Add i18n:
```typescript
"ci.concBreadcrumb": "CONCILIACIÓN",
"ci.concTitle": "Conciliación",
"ci.exportSap": "Exportar para SAP",
"ci.approveInOrder": "Aprobar los 109 en orden",
"ci.noPermissionTitle": "No tenés permiso para aprobar pagos",
"ci.noPermissionDesc": "Tu usuario es de solo lectura. Podés ver la conciliación de agosto, pero no aprobar ni discutir montos.",
```

- [ ] **Step 3: Verify and commit**

Run: `cd web && npx tsc --noEmit`

```bash
git add web/src/pages/console/Conciliation.tsx web/src/styles/console-shell.css web/src/i18n/es.ts web/src/i18n/en.ts
git commit -m "feat: implement Conciliation page (monthly payment approval, permission wall)"
```

---

### Task 7: Tow Company Summary page (tow company workspace)

**Files:**
- Modify: `web/src/pages/console/Summary.tsx` — add tow_company branch
- Modify: `web/src/styles/console-shell.css` — append tow company styles
- Modify: `web/src/i18n/es.ts` — add `ct.*` keys
- Modify: `web/src/i18n/en.ts` — add same keys

**Interfaces:**
- Consumes: `useConsole()`, `PageHeader`, `KpiRow`, `DataTable`, `HorizontalBarChart`
- Produces: tow_company view of `/console/summary` matching mockup 9b

- [ ] **Step 1: Add tow company view to Summary**

In `web/src/pages/console/Summary.tsx`, replace the tow_company placeholder with the full implementation. The early return `if (orgType === "tow_company")` should now render:

```tsx
// At the top of Summary component, after the tow_company check:
if (orgType === "tow_company") {
  return <TowCompanySummary />;
}

// ... rest of insurer view ...

// Add this as a separate function component in the same file:
function TowCompanySummary() {
  const { t } = useLang();
  const { activeOrg } = useConsole();

  const MOCK_PERF = [
    { name: "Martín Quiroga", unit: "PLANCHA · AB 421 KJ", services: 38, arrival: 22, rating: 4.9, billed: 962400 },
    { name: "Rubén Sosa", unit: "PLANCHA · AC 118 PL", services: 31, arrival: 34, rating: 4.7, billed: 788100 },
    { name: "Julieta Álvarez", unit: "PLANCHA · AD 774 MN", services: 27, arrival: 24, rating: 5.0, billed: 701900 },
    { name: "Diego Ramírez", unit: "PESADA · AA 093 TR", services: 22, arrival: 26, rating: 4.8, billed: 418800 },
  ];

  const MOCK_INSURERS = [
    { label: "La Caja", value: 2980000, display: "$ 2.980.000", color: "amber" as const },
    { label: "Sancor", value: 1560000, display: "$ 1.560.000", color: "amber" as const },
    { label: "Particulares", value: 452000, display: "$ 452.000", color: "amber" as const },
  ];

  const MOCK_EXPIRY = [
    { doc: "VTV · AC 118 PL", days: "EN 9 DÍAS", urgent: true },
    { doc: "Seguro · AA 093 TR", days: "EN 34 DÍAS", urgent: false },
    { doc: "Licencia · D. Ramírez", days: "EN 7 MESES", urgent: false },
  ];

  return (
    <>
      <PageHeader breadcrumb={activeOrg?.org.name ?? ""} title={t("ct.summaryTitle")} actions={<span className="cs-mono">AGOSTO 2026</span>} />

      <KpiRow items={[
        { label: t("ct.toCollect"), value: "$ 2.871.200", sub: "Aprobado · se paga el 15/09", color: "green" },
        { label: t("ct.inReview"), value: "$ 108.800", sub: "2 observados · 1 reclamo", color: "amber" },
        { label: t("ct.services"), value: "118", sub: "+22 vs julio" },
        { label: t("ct.acceptRate"), value: "71%", sub: "Rechazar de más baja tu prioridad" },
        { label: t("ct.avgArrival"), value: "27", sub: "min · Objetivo de La Caja: 45" },
      ]} />

      <div className="cs-split">
        <div className="cs-split-main">
          <DataTable
            columns={[
              { key: "name", header: "GRUERO", render: (r: typeof MOCK_PERF[0]) => <strong>{r.name}</strong> },
              { key: "unit", header: "UNIDAD", render: (r: typeof MOCK_PERF[0]) => <span className="cs-mono">{r.unit}</span> },
              { key: "services", header: "SERVICIOS", render: (r: typeof MOCK_PERF[0]) => r.services },
              { key: "arrival", header: "LLEGADA", render: (r: typeof MOCK_PERF[0]) => (
                <span style={{ color: r.arrival > 30 ? "var(--accent-hi)" : "var(--ok)", fontFamily: "var(--font-mono)" }}>{r.arrival} min</span>
              )},
              { key: "rating", header: "★", render: (r: typeof MOCK_PERF[0]) => r.rating.toFixed(1) },
              { key: "billed", header: "FACTURADO", render: (r: typeof MOCK_PERF[0]) => `$ ${r.billed.toLocaleString("es-AR")}` },
            ]}
            data={MOCK_PERF}
            rowKey={(r: typeof MOCK_PERF[0]) => r.name}
          />

          <HorizontalBarChart title="POR ASEGURADORA" items={MOCK_INSURERS} />
        </div>

        <aside className="ct-sidebar">
          {/* Open claim alert */}
          <div className="ct-alert ct-alert--red">
            <span className="cs-mono" style={{ color: "var(--bad)" }}>RECLAMO ABIERTO</span>
            <p>Servicio del 14/08, Fiat Cronos. Se retienen $71.400 hasta resolver.</p>
            <a href="#" className="ct-alert-link">{t("ct.viewEvidence")}</a>
          </div>

          {/* Fleet expiry */}
          <div className="ct-expiry">
            <span className="cs-mono">VENCIMIENTOS DE LA FLOTA</span>
            {MOCK_EXPIRY.map((e, i) => (
              <div key={i} className="ct-expiry-item">
                <span>{e.doc}</span>
                <span className="cs-mono" style={{ color: e.urgent ? "var(--bad)" : e.days.includes("34") ? "var(--accent-hi)" : "var(--muted)" }}>{e.days}</span>
              </div>
            ))}
            <p className="cs-footnote" style={{ marginTop: 8 }}>Una unidad con papeles vencidos no recibe ofertas.</p>
          </div>

          <button className="cs-btn--primary" style={{ width: "100%", marginTop: 16 }}>{t("ct.downloadSettlement")}</button>
          <button className="cs-btn--secondary" style={{ width: "100%", marginTop: 8 }}>{t("ct.addUnit")}</button>
        </aside>
      </div>
    </>
  );
}
```

- [ ] **Step 2: Add tow company CSS and i18n**

Append CSS:
```css
/* ── Tow company (ct-*) ── */
.ct-sidebar { width: 360px; flex-shrink: 0; padding-left: 24px; }
.ct-alert {
  padding: 16px; border: 1px solid var(--border); margin-bottom: 16px;
}
.ct-alert--red { border-color: var(--bad); }
.ct-alert p { font-size: 14px; margin: 8px 0; }
.ct-alert-link {
  font-family: var(--font-sans); font-size: 14px; font-weight: 600;
  color: var(--accent-hi); text-decoration: none;
}
.ct-expiry { margin-bottom: 16px; }
.ct-expiry-item {
  display: flex; justify-content: space-between; padding: 8px 0;
  border-bottom: 1px solid var(--border); font-size: 14px;
}
```

Add i18n:
```typescript
// Console Tow Company
"ct.summaryTitle": "Resumen",
"ct.toCollect": "A COBRAR",
"ct.inReview": "EN REVISIÓN",
"ct.services": "SERVICIOS",
"ct.acceptRate": "OFERTAS ACEPTADAS",
"ct.avgArrival": "LLEGADA PROMEDIO",
"ct.viewEvidence": "Ver la evidencia y responder",
"ct.downloadSettlement": "Descargar liquidación de agosto",
"ct.addUnit": "Agregar una unidad",
```

- [ ] **Step 3: Verify and commit**

Run: `cd web && npx tsc --noEmit`

```bash
git add web/src/pages/console/Summary.tsx web/src/styles/console-shell.css web/src/i18n/es.ts web/src/i18n/en.ts
git commit -m "feat: implement tow company Summary page (performance, revenue, fleet expiry)"
```

---

### Task 8: Claims page (insurer workspace)

**Files:**
- Modify: `web/src/pages/console/Claims.tsx` (replace placeholder)
- Modify: `web/src/styles/console-shell.css` (append claims styles)
- Modify: `web/src/i18n/es.ts` — add `ci.claim*` keys
- Modify: `web/src/i18n/en.ts` — add same keys

**Interfaces:**
- Consumes: `useConsole()`, `PageHeader`
- Produces: `/console/claims` page matching reclamo detail mockup

- [ ] **Step 1: Implement Claims page**

Replace `web/src/pages/console/Claims.tsx`:

```tsx
import { useState } from "react";
import { useLang } from "../../i18n";
import PageHeader from "../../components/console/PageHeader";

interface Claim {
  id: string;
  serviceId: string;
  clientName: string;
  clientStatement: string;
  clientTime: string;
  operatorStatement: string;
  operatorTime: string;
  amount: number;
  photoCount: number;
}

const MOCK_CLAIM: Claim = {
  id: "1",
  serviceId: "44-891",
  clientName: "Marina Rossi",
  clientStatement: "Cuando lo bajaron en el taller vi el rayón en el paragolpes. Antes no estaba, lo lavé el día anterior.",
  clientTime: "15:40",
  operatorStatement: "El auto estaba en la banquina con pasto alto. Cargué con plancha y no toqué el paragolpes.",
  operatorTime: "16:12",
  amount: 48000,
  photoCount: 5,
};

export default function Claims() {
  const { t } = useLang();

  return (
    <>
      <PageHeader breadcrumb={t("ci.claimsBreadcrumb")} title={t("ci.claimsTitle")} />

      <div className="cs-split">
        <div className="cs-split-main">
          {/* Photo evidence */}
          <div className="ci-claim-photos">
            {[1, 2, 3, 4].map((i) => <div key={i} className="ci-claim-photo" />)}
            <div className="ci-claim-photo ci-claim-photo--more">+{MOCK_CLAIM.photoCount - 4}</div>
          </div>

          {/* Client statement */}
          <div className="ci-claim-statement">
            <span className="cs-mono">LO QUE DICE LA CLIENTA · {MOCK_CLAIM.clientTime}</span>
            <blockquote className="ci-claim-quote">&ldquo;{MOCK_CLAIM.clientStatement}&rdquo;</blockquote>
          </div>

          {/* Operator statement */}
          <div className="ci-claim-statement">
            <span className="cs-mono">LO QUE DICE EL GRUERO · {MOCK_CLAIM.operatorTime}</span>
            <blockquote className="ci-claim-quote">&ldquo;{MOCK_CLAIM.operatorStatement}&rdquo;</blockquote>
          </div>
        </div>

        <aside className="ct-sidebar">
          <button className="cs-btn--primary" style={{ width: "100%" }}>
            Cubrir el arreglo · $ {MOCK_CLAIM.amount.toLocaleString("es-AR")}
          </button>
          <button className="cs-btn--secondary" style={{ width: "100%", marginTop: 8 }}>Cargar a la empresa de grúas</button>
          <button className="cs-btn--secondary" style={{ width: "100%", marginTop: 8 }}>Rechazar con la evidencia</button>
          <button className="cs-btn--secondary" style={{ width: "100%", marginTop: 8 }}>Pedir peritaje</button>
        </aside>
      </div>
    </>
  );
}
```

- [ ] **Step 2: Add claims CSS and i18n**

Append CSS:
```css
/* ── Claims ── */
.ci-claim-photos { display: flex; gap: 4px; margin-bottom: 24px; }
.ci-claim-photo { width: 120px; height: 90px; background: var(--surface-2); flex-shrink: 0; }
.ci-claim-photo--more {
  display: flex; align-items: center; justify-content: center;
  font-family: var(--font-mono); font-size: 16px; color: var(--muted);
}
.ci-claim-statement { margin-bottom: 24px; }
.ci-claim-quote {
  border-left: 2px solid var(--accent); padding: 12px 16px; margin: 8px 0 0;
  font-family: var(--font-sans); font-size: 15px; color: var(--ink);
  font-style: italic;
}
```

Add i18n:
```typescript
"ci.claimsBreadcrumb": "RECLAMOS",
"ci.claimsTitle": "Reclamos",
```

- [ ] **Step 3: Verify and commit**

Run: `cd web && npx tsc --noEmit`

```bash
git add web/src/pages/console/Claims.tsx web/src/styles/console-shell.css web/src/i18n/es.ts web/src/i18n/en.ts
git commit -m "feat: implement Claims page (evidence, statements, resolution actions)"
```

---

### Task 9: Final integration (wiring, light mode, cleanup)

**Files:**
- Modify: `web/src/App.tsx` — verify all routes work
- Modify: `web/src/styles/console-shell.css` — add light mode overrides
- Modify: `web/src/api/index.ts` — ensure all console API exports

**Interfaces:**
- Consumes: all previous tasks
- Produces: fully functional console shell with all 3 workspace types

- [ ] **Step 1: Add light mode CSS overrides**

Append to `web/src/styles/console-shell.css`:

```css
/* ── Console light mode ── */
@media (prefers-color-scheme: light) {
  .cs-shell { --accent: #B5720A; --accent-hi: #D4890A; }
  .cs-topbar { background: color-mix(in srgb, var(--void) 95%, transparent); }
  .cs-ws-dropdown { box-shadow: 0 8px 24px rgba(0,0,0,0.1); }
  .cs-kpi { background: var(--surface); }
  .cs-online-badge { border-color: var(--ok); }
}
```

- [ ] **Step 2: Final tsc verification**

Run: `cd web && npx tsc --noEmit`

Ensure zero errors across all new files.

- [ ] **Step 3: Commit final integration**

```bash
git add web/src/styles/console-shell.css web/src/api/index.ts
git commit -m "feat: console shell final integration (light mode, API exports)"
```
