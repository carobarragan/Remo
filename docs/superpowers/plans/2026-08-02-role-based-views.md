# Role-Based Views — Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** The frontend shows pages and navbar items based on the logged-in user's role, with a demo role selector on registration.

**Architecture:** Decode the JWT on the frontend to extract roles. An `AuthProvider` context exposes user state, login/logout, and `hasRole()`. A `RoleGuard` component protects routes. The `ViewSwitcher` (navbar) renders links per role. The backend's `register()` accepts the role from the request body instead of hardcoding `Driver`.

**Tech Stack:** React 18, TypeScript, react-router-dom v6, Vite. Backend: Rust, Axum, SQLx.

## Global Constraints

- Frontend: Vite + React 18 + TypeScript. Bilingual ES/EN (all user-visible strings via `i18n.tsx`). Dark/light theme support. Minimalist design, no emojis.
- Backend: Rust 2024, Axum 0.7, SQLx 0.8. No `?` operator (match). No `if/else` (match/iterators). Doc comments max 2 lines. `//!` headers + `// End of File`. `cargo clippy --all-targets -- -D warnings` + `cargo fmt` clean.
- Git: commits are optional; the user commits manually.

## File Structure

- `web/src/auth.tsx` (create) — `parseToken`, `AuthProvider`, `useAuth`, `RoleGuard`, `roleHome` utility
- `web/src/pages/MyServices.tsx` (create) — placeholder page for `tow_operator`
- `web/src/main.tsx` (modify) — wrap app with `AuthProvider`
- `web/src/App.tsx` (modify) — add `RoleGuard` wrappers and `/my-services` route
- `web/src/components/ViewSwitcher.tsx` (modify) — role-based nav links + logout button
- `web/src/pages/Login.tsx` (modify) — role selector on demo registration + role-based redirect
- `web/src/pages/RequestTow.tsx` (modify) — remove manual token check, use `useAuth`
- `web/src/i18n.tsx` (modify) — add translation keys
- `web/src/api.ts` (modify) — `register()` sends role field
- `src/dtos/auth_dto.rs` (modify) — add `role` field to `RegisterRequest`
- `src/services/auth_service.rs` (modify) — parse and use the role from the request

---

### Task 1: Backend — register accepts role from request

The backend currently hardcodes `Role::Driver` in `register()`. Add a `role` field to `RegisterRequest`, parse it with `Role::parse()`, and use it. Invalid role strings return `BadRequest`.

**Files:**
- Modify: `src/dtos/auth_dto.rs`
- Modify: `src/services/auth_service.rs`

**Interfaces:**
- Consumes: `Role::parse(text) -> Result<Role, UnknownRole>` (existing in `role_enum.rs`)
- Produces: `RegisterRequest { email, password, role }` where `role: String` is the canonical role text (`driver`, `tow_operator`, `dispatcher`, `shop_staff`)

- [ ] **Step 1: Add `role` field to `RegisterRequest`**

In `src/dtos/auth_dto.rs`, add `role` to the struct:

```rust
#[derive(Debug, Deserialize, ToSchema)]
pub struct RegisterRequest {
    /// Login email.
    pub email: String,
    /// Plaintext password (validated and hashed server-side; never stored).
    pub password: String,
    /// Role to grant (canonical text: `driver`, `tow_operator`, `dispatcher`, `shop_staff`).
    pub role: String,
}
```

Update the test constant to include the role field:

```rust
    const STUB_REGISTER_JSON: &str =
        r#"{"email":"a@b.com","password":"secret12","role":"driver"}"#;
```

- [ ] **Step 2: Use the role from the request in `auth_service.rs`**

In `src/services/auth_service.rs`, replace the hardcoded role (line ~78-79):

Replace:
```rust
        // public registration always creates a driver — privileged roles are admin-granted
        let role = Role::Driver;
```

With:
```rust
        // parse the requested role from canonical text
        let role = match Role::parse(&request.role) {
            Ok(role) => role,
            Err(_) => {
                warn!("register - bad request: unknown role `{}`", request.role);
                return Err(AppError::BadRequest(format!(
                    "unknown role `{}`",
                    request.role
                )));
            }
        };
```

- [ ] **Step 3: Run backend tests**

Run: `cargo test 2>&1 | grep "test result"`
Expected: All tests PASS. Existing tests that call `register` with JSON must now include the `"role"` field — if any integration test sends a `RegisterRequest` without `role`, it will fail at deserialization. Check and fix any such tests by adding `"role":"driver"` to their JSON payloads.

- [ ] **Step 4: Run clippy**

Run: `cargo clippy --all-targets -- -D warnings 2>&1 | tail -3`
Expected: Clean.

---

### Task 2: Frontend — AuthContext, parseToken, RoleGuard

Create `auth.tsx` with all auth primitives: JWT decoding, React context, and route guard. This is the core of the role-based views — everything else depends on it.

**Files:**
- Create: `web/src/auth.tsx`
- Modify: `web/src/api.ts` (add `role` param to `register`)
- Modify: `web/src/i18n.tsx` (add translation keys)

**Interfaces:**
- Consumes: `login(email, password)` and `register(email, password, role)` from `api.ts`; `getToken`, `setToken`, `clearToken` from `api.ts`.
- Produces:
  - `parseToken(token: string): ParsedToken | null` — decodes JWT payload base64, returns `{ userId: string, roles: string[], exp: number }` or null on failure
  - `AuthProvider` — React context provider, wraps the app
  - `useAuth(): { user: ParsedToken | null, login(email, password): Promise<void>, logout(): void, hasRole(role: string): boolean }`
  - `RoleGuard({ roles, children }): JSX.Element` — redirects to `/login` if unauthenticated, to `roleHome(user)` if wrong role
  - `roleHome(user: ParsedToken): string` — returns the default route for the user's primary role

- [ ] **Step 1: Add `role` param to `register` in `api.ts`**

The frontend's `register` function already accepts a `role` param and sends it. However, the backend `RegisterRequest` previously did not have a `role` field, so the backend ignored it. After Task 1, the backend now requires it. Verify `api.ts` sends it correctly.

Current `api.ts` line 69-75 already sends `{ email, password, role }` — no change needed. Confirm by reading the file.

- [ ] **Step 2: Add i18n keys**

In `web/src/i18n.tsx`, add these keys to the `es` dict (after the `rq.candSec` line, before the `// Console` comment):

```typescript
    "rq.candError": "No se pudieron cargar las grúas disponibles.",
    "nav.request": "Pedir grúa", "nav.myServices": "Mis servicios", "nav.logout": "Salir",
    "ms.title": "Mis servicios", "ms.subtitle": "Próximamente: tus despachos asignados.",
    "lg.roleLabel": "Rol de demo", "lg.roleDriver": "Conductor", "lg.roleTowOp": "Grúero", "lg.roleDispatcher": "Despachante",
```

And the equivalent in the `en` dict (after the `rq.candSec` line):

```typescript
    "rq.candError": "Could not load available tow units.",
    "nav.request": "Request tow", "nav.myServices": "My services", "nav.logout": "Sign out",
    "ms.title": "My services", "ms.subtitle": "Coming soon: your assigned dispatches.",
    "lg.roleLabel": "Demo role", "lg.roleDriver": "Driver", "lg.roleTowOp": "Tow operator", "lg.roleDispatcher": "Dispatcher",
```

Note: `rq.candError` may already exist from a previous fix — if so, skip it.

- [ ] **Step 3: Create `web/src/auth.tsx`**

```tsx
import { createContext, useContext, useState, useCallback, type ReactNode } from "react";
import { Navigate, useNavigate } from "react-router-dom";
import { login as apiLogin, getToken, setToken, clearToken } from "./api";

export interface ParsedToken {
  userId: string;
  roles: string[];
  exp: number;
}

export function parseToken(token: string): ParsedToken | null {
  try {
    const parts = token.split(".");
    if (parts.length !== 3) return null;
    const payload = JSON.parse(atob(parts[1]));
    return {
      userId: payload.sub ?? "",
      roles: Array.isArray(payload.roles) ? payload.roles : [],
      exp: payload.exp ?? 0,
    };
  } catch {
    return null;
  }
}

export function roleHome(user: ParsedToken): string {
  const r = user.roles;
  if (r.includes("dispatcher")) return "/console";
  if (r.includes("tow_operator")) return "/my-services";
  if (r.includes("driver")) return "/request";
  return "/";
}

interface AuthCtx {
  user: ParsedToken | null;
  login: (email: string, password: string) => Promise<ParsedToken>;
  logout: () => void;
  hasRole: (role: string) => boolean;
}

const Ctx = createContext<AuthCtx | null>(null);

export function AuthProvider({ children }: { children: ReactNode }) {
  const [user, setUser] = useState<ParsedToken | null>(() => {
    const t = getToken();
    return t ? parseToken(t) : null;
  });

  const login = useCallback(async (email: string, password: string) => {
    const res = await apiLogin(email, password);
    const parsed = parseToken(res.token);
    setUser(parsed);
    if (!parsed) throw new Error("Invalid token received");
    return parsed;
  }, []);

  const logout = useCallback(() => {
    clearToken();
    setUser(null);
  }, []);

  const hasRole = useCallback(
    (role: string) => user?.roles.includes(role) ?? false,
    [user]
  );

  return <Ctx.Provider value={{ user, login, logout, hasRole }}>{children}</Ctx.Provider>;
}

export function useAuth(): AuthCtx {
  const ctx = useContext(Ctx);
  if (!ctx) throw new Error("useAuth must be used within AuthProvider");
  return ctx;
}

export function RoleGuard({ roles, children }: { roles: string[]; children: ReactNode }) {
  const { user } = useAuth();
  if (!user) return <Navigate to="/login" replace />;
  const allowed = roles.some((r) => user.roles.includes(r));
  if (!allowed) return <Navigate to={roleHome(user)} replace />;
  return <>{children}</>;
}
```

- [ ] **Step 4: Verify TypeScript compiles**

Run: `cd web && npx tsc --noEmit 2>&1 | tail -5`
Expected: Clean (no errors). The new file is not imported yet, but TS should parse it without issues.

---

### Task 3: Frontend — Wire AuthProvider, RoleGuard, routes, navbar, login

Connect everything: mount `AuthProvider` in `main.tsx`, wrap routes with `RoleGuard` in `App.tsx`, make the navbar role-aware, add role selector to login, create the `MyServices` placeholder, and clean up `RequestTow`'s manual token check.

**Files:**
- Create: `web/src/pages/MyServices.tsx`
- Modify: `web/src/main.tsx`
- Modify: `web/src/App.tsx`
- Modify: `web/src/components/ViewSwitcher.tsx`
- Modify: `web/src/pages/Login.tsx`
- Modify: `web/src/pages/RequestTow.tsx`

**Interfaces:**
- Consumes: `AuthProvider`, `useAuth`, `RoleGuard`, `roleHome`, `ParsedToken` from `auth.tsx` (Task 2); `register(email, password, role)` from `api.ts`; `useLang` from `i18n.tsx`; translation keys from Task 2.
- Produces: Fully role-gated app with dynamic navbar.

- [ ] **Step 1: Create `web/src/pages/MyServices.tsx`**

```tsx
import Header from "../components/Header";
import { useLang } from "../i18n";

export default function MyServices() {
  const { t } = useLang();
  return (
    <div className="page-myservices">
      <Header tag="SERVICES" />
      <main>
        <div className="wrap" style={{ paddingTop: "4rem", textAlign: "center" }}>
          <h1>{t("ms.title")}</h1>
          <p className="sub">{t("ms.subtitle")}</p>
        </div>
      </main>
    </div>
  );
}
```

- [ ] **Step 2: Wrap app with `AuthProvider` in `main.tsx`**

Replace `web/src/main.tsx`:

```tsx
import React from "react";
import ReactDOM from "react-dom/client";
import { BrowserRouter } from "react-router-dom";
import App from "./App";
import { LangProvider } from "./i18n";
import { AuthProvider } from "./auth";
import "./styles.css";

ReactDOM.createRoot(document.getElementById("root")!).render(
  <React.StrictMode>
    <BrowserRouter>
      <LangProvider>
        <AuthProvider>
          <App />
        </AuthProvider>
      </LangProvider>
    </BrowserRouter>
  </React.StrictMode>
);
```

- [ ] **Step 3: Add routes with `RoleGuard` in `App.tsx`**

Replace `web/src/App.tsx`:

```tsx
import { Routes, Route } from "react-router-dom";
import { RoleGuard } from "./auth";
import Landing from "./pages/Landing";
import Login from "./pages/Login";
import Console from "./pages/Console";
import Tracking from "./pages/Tracking";
import RequestTow from "./pages/RequestTow";
import MyServices from "./pages/MyServices";

export default function App() {
  return (
    <Routes>
      <Route path="/" element={<Landing />} />
      <Route path="/login" element={<Login />} />
      <Route path="/console" element={<RoleGuard roles={["dispatcher"]}><Console /></RoleGuard>} />
      <Route path="/tracking" element={<RoleGuard roles={["driver", "dispatcher"]}><Tracking /></RoleGuard>} />
      <Route path="/request" element={<RoleGuard roles={["driver", "dispatcher"]}><RequestTow /></RoleGuard>} />
      <Route path="/my-services" element={<RoleGuard roles={["tow_operator"]}><MyServices /></RoleGuard>} />
    </Routes>
  );
}
```

- [ ] **Step 4: Make `ViewSwitcher` role-aware**

Replace `web/src/components/ViewSwitcher.tsx`:

```tsx
import { NavLink, useNavigate } from "react-router-dom";
import { useLang } from "../i18n";
import { useAuth } from "../auth";

export default function ViewSwitcher() {
  const { t } = useLang();
  const { user, hasRole, logout } = useAuth();
  const nav = useNavigate();
  const cls = ({ isActive }: { isActive: boolean }) => (isActive ? "active" : undefined);

  function doLogout() {
    logout();
    nav("/login");
  }

  if (!user) {
    return (
      <nav className="views" aria-label="views">
        <NavLink to="/" end className={cls}>{t("nav.home")}</NavLink>
        <NavLink to="/login" className={cls}>{t("nav.login")}</NavLink>
      </nav>
    );
  }

  return (
    <nav className="views" aria-label="views">
      <NavLink to="/" end className={cls}>{t("nav.home")}</NavLink>
      {hasRole("dispatcher") && <NavLink to="/console" className={cls}>{t("nav.console")}</NavLink>}
      {(hasRole("driver") || hasRole("dispatcher")) && <NavLink to="/request" className={cls}>{t("nav.request")}</NavLink>}
      {(hasRole("driver") || hasRole("dispatcher")) && <NavLink to="/tracking" className={cls}>{t("nav.track")}</NavLink>}
      {hasRole("tow_operator") && <NavLink to="/my-services" className={cls}>{t("nav.myServices")}</NavLink>}
      <button type="button" className="nav-logout" onClick={doLogout}>{t("nav.logout")}</button>
    </nav>
  );
}
```

- [ ] **Step 5: Update `Login.tsx` — role selector + role-based redirect**

Replace `web/src/pages/Login.tsx`. Key changes:
- Add `demoRole` state with a `<select>` for Driver / Gruero / Dispatcher
- `doRegister` sends the selected role
- `doLogin` and `doRegister` redirect to `roleHome(user)` instead of hardcoded `/request`
- Use `useAuth().login()` instead of importing `login` from `api.ts` directly

```tsx
import { useState } from "react";
import { Link, useNavigate } from "react-router-dom";
import Header from "../components/Header";
import { useLang } from "../i18n";
import { register } from "../api";
import { useAuth, roleHome } from "../auth";

export default function Login() {
  const { t } = useLang();
  const nav = useNavigate();
  const auth = useAuth();
  const [email, setEmail] = useState("admin@remo.test");
  const [password, setPassword] = useState("secret12");
  const [demoRole, setDemoRole] = useState("driver");
  const [busy, setBusy] = useState(false);
  const [msg, setMsg] = useState<{ kind: "error" | "ok"; text: string } | null>(null);

  async function doLogin() {
    setBusy(true);
    setMsg(null);
    try {
      const user = await auth.login(email, password);
      setMsg({ kind: "ok", text: t("lg.msgOk") });
      nav(roleHome(user));
    } catch (e) {
      setMsg({ kind: "error", text: e instanceof Error ? e.message : String(e) });
    } finally {
      setBusy(false);
    }
  }

  async function doRegister() {
    setBusy(true);
    setMsg(null);
    try {
      await register(email, password, demoRole);
      const user = await auth.login(email, password);
      setMsg({ kind: "ok", text: t("lg.msgOk") });
      nav(roleHome(user));
    } catch (e) {
      setMsg({ kind: "error", text: e instanceof Error ? e.message : String(e) });
    } finally {
      setBusy(false);
    }
  }

  return (
    <div className="page-login">
      <Header tag="SIGN IN" />
      <main className="auth">
        <aside className="aside">
          <svg viewBox="0 0 400 300" preserveAspectRatio="xMidYMid slice" aria-hidden="true">
            <line className="rg" x1="0" y1="75" x2="400" y2="75" />
            <line className="rg" x1="0" y1="150" x2="400" y2="150" />
            <line className="rg" x1="0" y1="225" x2="400" y2="225" />
            <line className="rg" x1="100" y1="0" x2="100" y2="300" />
            <line className="rg" x1="200" y1="0" x2="200" y2="300" />
            <line className="rg" x1="300" y1="0" x2="300" y2="300" />
            <path className="rt" d="M40 240 L120 240 L120 150 L230 150 L230 80 L340 80" />
            <circle cx="40" cy="240" r="4" fill="#6A7079" />
            <circle cx="340" cy="80" r="6" fill="#F5A623" />
          </svg>
          <div className="amark">Remo · Dispatch Engine</div>
          <h2 className="stmt">{t("lg.asideA")}<b>{t("lg.asideB")}</b></h2>
          <div className="afoot">{t("lg.asideFoot")}</div>
        </aside>

        <section className="form-side">
          <div className="form-wrap">
            <p className="lbl">{t("lg.kicker")}</p>
            <h1>{t("lg.title")}</h1>
            <p className="sub">{t("lg.subtitle")}</p>

            <form onSubmit={(e) => { e.preventDefault(); doLogin(); }}>
              <div className="field">
                <label className="lbl" htmlFor="email">{t("lg.email")}</label>
                <input id="email" type="email" autoComplete="username" value={email} onChange={(e) => setEmail(e.target.value)} placeholder="nombre@organizacion.com" />
              </div>
              <div className="field">
                <div className="frow">
                  <label className="lbl" htmlFor="pass">{t("lg.pass")}</label>
                  <a className="small" href="#">{t("lg.forgot")}</a>
                </div>
                <input id="pass" type="password" autoComplete="current-password" value={password} onChange={(e) => setPassword(e.target.value)} placeholder="••••••••••" />
              </div>
              <button type="submit" className="btn btn-primary" disabled={busy}>{busy ? "…" : t("lg.signin")}</button>
            </form>

            <div className="sep">{t("lg.sep")}</div>

            <div className="field">
              <label className="lbl" htmlFor="demo-role">{t("lg.roleLabel")}</label>
              <select id="demo-role" value={demoRole} onChange={(e) => setDemoRole(e.target.value)}>
                <option value="driver">{t("lg.roleDriver")}</option>
                <option value="tow_operator">{t("lg.roleTowOp")}</option>
                <option value="dispatcher">{t("lg.roleDispatcher")}</option>
              </select>
            </div>
            <button type="button" className="btn btn-ghost" onClick={doRegister} disabled={busy}>{t("lg.createDemo")}</button>

            {msg && <p className={`msg ${msg.kind}`}>{msg.text}</p>}

            <p className="driver-note">{t("lg.driverA")}<Link to="/tracking">{t("lg.driverLink")}</Link></p>
            <p className="demo">{t("lg.demo")}</p>
          </div>
        </section>
      </main>
    </div>
  );
}
```

- [ ] **Step 6: Clean up `RequestTow.tsx` — remove manual token check**

In `web/src/pages/RequestTow.tsx`, find and remove the manual token check. Replace:

```tsx
import { getToken, ... } from "../api";
```

Remove `getToken` from the import. Remove:

```tsx
  const hasToken = !!getToken();
```

And the banner that checks `hasToken`:

```tsx
          {!hasToken && (
            <p className="...">
              {t("rq.needLogin")} <Link to="/login">{t("rq.needLoginLink")}</Link>
            </p>
          )}
```

This is no longer needed because `RoleGuard` already redirects unauthenticated users to `/login`.

- [ ] **Step 7: Add minimal styles for the logout button and role selector**

In `web/src/styles.css`, add (near the existing `.views` styles):

```css
.nav-logout {
  background: none;
  border: none;
  color: var(--fg2);
  font: inherit;
  cursor: pointer;
  padding: 0.25rem 0.5rem;
  opacity: 0.7;
}
.nav-logout:hover { opacity: 1; }
```

- [ ] **Step 8: Verify TypeScript compiles**

Run: `cd web && npx tsc --noEmit 2>&1 | tail -5`
Expected: Clean.

- [ ] **Step 9: Manual end-to-end verification**

Start the backend (`cargo run`) and frontend (`cd web && npm run dev`). Test:

1. Go to `/login` — the role selector should appear below the separator
2. Create a demo account as **Driver** — should redirect to `/request`. Navbar shows: Inicio, Pedir grua, Tracking, Salir
3. Click "Salir" — should redirect to `/login`. Navbar shows: Inicio, Ingresar
4. Create a demo account as **Dispatcher** (different email) — should redirect to `/console`. Navbar shows: Inicio, Consola, Pedir grua, Tracking, Salir
5. Create a demo account as **Gruero** (different email) — should redirect to `/my-services`. Navbar shows: Inicio, Mis servicios, Salir
6. As a driver, navigate to `/console` manually — should redirect to `/request`
7. As a tow_operator, navigate to `/request` manually — should redirect to `/my-services`

---

## Self-Review

- **Spec coverage:** Section 1 (parseToken) → Task 2 Step 3. Section 2 (AuthContext) → Task 2 Step 3. Section 3 (routes by role) → Task 3 Step 3. Section 4 (dynamic navbar) → Task 3 Step 4. Section 5 (login role selector) → Task 3 Step 5. Section 6 (backend register) → Task 1. Section 7 (MyServices placeholder) → Task 3 Step 1. All sections covered.
- **Placeholder scan:** No TBD/TODO. All code blocks are complete.
- **Type consistency:** `parseToken` returns `ParsedToken` in Task 2, consumed as `ParsedToken` in Task 3. `roleHome(user: ParsedToken): string` defined in Task 2, used in Task 3 Steps 5. `useAuth()` returns `{ user, login, logout, hasRole }` — used consistently. `register(email, password, role)` signature matches existing `api.ts`. `RegisterRequest.role: String` in Task 1 matches frontend's `register(..., demoRole)` in Task 3. `Role::parse(&request.role)` in Task 1 uses existing method from `role_enum.rs`.

<!-- End of File -->
