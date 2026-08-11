# Splash + Login Redesign Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Replace the marketing landing page with a splash-to-login experience: logo animation, then seamless transition to a centered login form.

**Architecture:** Single new page component (`SplashLogin`) replaces both Landing (at `/`) and Login (at `/login`). CSS keyframe animations handle the three phases (logo, name, transition to form). Landing moves to `/about`. If user has active session, skip splash and redirect to dashboard.

**Tech Stack:** React, react-router-dom, CSS keyframes, inline SVG

## Global Constraints

- No external animation libraries — CSS keyframes only
- Must work on mobile (user tests from phone)
- Respect existing light/dark theme system (CSS custom properties)
- Maintain i18n support (ES/EN via `useLang`)
- Keep existing auth logic (`useAuth`, `register`, `roleHome` from `auth.tsx`)
- Design: minimal premium with character, NOT generic AI aesthetic
- No bounce, rotate, or glow animations — subtle, with weight

---

### Task 1: Create Remo Logo SVG Component

**Files:**
- Create: `web/src/components/RemoLogo.tsx`

**Interfaces:**
- Consumes: nothing
- Produces: `<RemoLogo size?: number className?: string />` — renders inline SVG isotipo + optional "REMO" wordmark

- [ ] **Step 1: Create the RemoLogo component**

```tsx
// web/src/components/RemoLogo.tsx
interface RemoLogoProps {
  size?: number;
  showName?: boolean;
  className?: string;
}

export default function RemoLogo({ size = 48, showName = false, className = "" }: RemoLogoProps) {
  return (
    <div className={`remo-logo ${className}`}>
      <svg
        width={size}
        height={size}
        viewBox="0 0 64 64"
        fill="none"
        xmlns="http://www.w3.org/2000/svg"
        aria-label="Remo"
      >
        {/* Stylized R built from route-like geometric lines */}
        {/* Vertical stem */}
        <path
          d="M16 8 L16 56"
          stroke="currentColor"
          strokeWidth="5"
          strokeLinecap="round"
        />
        {/* Upper arc — the bowl of the R, suggesting a curved road */}
        <path
          d="M16 8 L32 8 C44 8 44 28 32 28 L16 28"
          stroke="currentColor"
          strokeWidth="5"
          strokeLinecap="round"
          strokeLinejoin="round"
          fill="none"
        />
        {/* Diagonal leg — kicks out like a route diverging */}
        <path
          d="M30 28 L48 56"
          stroke="#F5A623"
          strokeWidth="5"
          strokeLinecap="round"
        />
        {/* Accent dot — like a destination pin on the route */}
        <circle cx="48" cy="56" r="0" fill="#F5A623" />
      </svg>
      {showName && <span className="remo-wordmark">REMO</span>}
    </div>
  );
}
```

- [ ] **Step 2: Verify component renders**

Run: `cd "C:/Users/Caro/Downloads/Remo (1)/Remo/web" && npx tsc --noEmit`
Expected: no type errors

- [ ] **Step 3: Commit**

```bash
git add web/src/components/RemoLogo.tsx
git commit -m "feat: add RemoLogo SVG component"
```

---

### Task 2: Create SplashLogin Page

**Files:**
- Create: `web/src/pages/SplashLogin.tsx`

**Interfaces:**
- Consumes: `RemoLogo` from Task 1, `useAuth`/`roleHome` from `auth.tsx`, `register` from `api.ts`, `useLang` from `i18n.tsx`
- Produces: `<SplashLogin />` — full page component with splash animation + login form

- [ ] **Step 1: Create the SplashLogin page component**

```tsx
// web/src/pages/SplashLogin.tsx
import { useState, useEffect } from "react";
import { Link, useNavigate } from "react-router-dom";
import RemoLogo from "../components/RemoLogo";
import { useLang } from "../i18n";
import { register } from "../api";
import { useAuth, roleHome } from "../auth";

type Phase = "logo" | "name" | "form";

export default function SplashLogin() {
  const { t } = useLang();
  const nav = useNavigate();
  const auth = useAuth();
  const [phase, setPhase] = useState<Phase>(() =>
    auth.user ? "form" : "logo"
  );
  const [email, setEmail] = useState("admin@remo.test");
  const [password, setPassword] = useState("secret12");
  const [demoRole, setDemoRole] = useState("driver");
  const [busy, setBusy] = useState(false);
  const [msg, setMsg] = useState<{ kind: "error" | "ok"; text: string } | null>(null);

  // If already logged in, redirect immediately
  useEffect(() => {
    if (auth.user) {
      nav(roleHome(auth.user), { replace: true });
    }
  }, [auth.user, nav]);

  // Splash phase timers
  useEffect(() => {
    if (auth.user) return;
    const t1 = setTimeout(() => setPhase("name"), 2000);
    const t2 = setTimeout(() => setPhase("form"), 3000);
    return () => { clearTimeout(t1); clearTimeout(t2); };
  }, [auth.user]);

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
    <div className={`page-splash phase-${phase}`}>
      <div className="splash-brand">
        <RemoLogo size={64} className="splash-logo" />
        <span className="splash-name">REMO</span>
      </div>

      <div className="splash-form">
        <p className="lbl">{t("lg.kicker")}</p>
        <h1>{t("lg.title")}</h1>
        <p className="splash-sub">{t("lg.subtitle")}</p>

        <form onSubmit={(e) => { e.preventDefault(); doLogin(); }}>
          <div className="field">
            <label className="lbl" htmlFor="sp-email">{t("lg.email")}</label>
            <input id="sp-email" type="email" autoComplete="username" value={email} onChange={(e) => setEmail(e.target.value)} placeholder="nombre@organizacion.com" />
          </div>
          <div className="field">
            <div className="frow">
              <label className="lbl" htmlFor="sp-pass">{t("lg.pass")}</label>
              <a className="small" href="#">{t("lg.forgot")}</a>
            </div>
            <input id="sp-pass" type="password" autoComplete="current-password" value={password} onChange={(e) => setPassword(e.target.value)} placeholder="••••••••••" />
          </div>
          <button type="submit" className="btn btn-primary" disabled={busy}>{busy ? "…" : t("lg.signin")}</button>
        </form>

        <div className="sep">{t("lg.sep")}</div>

        <div className="field">
          <label className="lbl" htmlFor="sp-role">{t("lg.roleLabel")}</label>
          <select id="sp-role" value={demoRole} onChange={(e) => setDemoRole(e.target.value)}>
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
    </div>
  );
}
```

- [ ] **Step 2: Verify component compiles**

Run: `cd "C:/Users/Caro/Downloads/Remo (1)/Remo/web" && npx tsc --noEmit`
Expected: no type errors

- [ ] **Step 3: Commit**

```bash
git add web/src/pages/SplashLogin.tsx
git commit -m "feat: add SplashLogin page with phased animation states"
```

---

### Task 3: Add Splash CSS Animations

**Files:**
- Modify: `web/src/styles.css` (append splash styles at the end, before any closing comments)

**Interfaces:**
- Consumes: CSS class names from Task 2 (`page-splash`, `phase-logo`, `phase-name`, `phase-form`, `splash-brand`, `splash-logo`, `splash-name`, `splash-form`, `splash-sub`)
- Produces: visual splash-to-login animation

- [ ] **Step 1: Add splash page styles to styles.css**

Append the following block to `web/src/styles.css`:

```css
/* ── Splash + Login ─────────────────────────────────────────────── */
.page-splash {
  min-height: 100vh;
  display: flex;
  flex-direction: column;
  align-items: center;
  justify-content: center;
  background: #0D0F12;
  transition: background 0.6s ease;
  overflow: hidden;
}
.page-splash.phase-form {
  background: var(--paper);
  justify-content: flex-start;
  padding-top: clamp(48px, 10vh, 100px);
}

/* Brand block: logo + name */
.splash-brand {
  display: flex;
  flex-direction: column;
  align-items: center;
  gap: 16px;
  transition: transform 0.5s cubic-bezier(0.22, 1, 0.36, 1);
}
.phase-form .splash-brand {
  transform: scale(0.7);
  margin-bottom: 32px;
}

/* Logo */
.splash-logo {
  opacity: 0;
  transform: scale(0.95);
  animation: splash-in 0.7s cubic-bezier(0.22, 1, 0.36, 1) 0.15s forwards;
  color: #ECEDE9;
}
.phase-form .splash-logo {
  color: var(--ink);
}
@keyframes splash-in {
  to { opacity: 1; transform: scale(1); }
}

/* Wordmark */
.splash-name {
  font-family: var(--font-mono);
  font-size: 1.4rem;
  font-weight: 600;
  letter-spacing: 0.32em;
  color: #ECEDE9;
  opacity: 0;
  transition: color 0.6s ease;
}
.phase-name .splash-name,
.phase-form .splash-name {
  animation: splash-in 0.5s cubic-bezier(0.22, 1, 0.36, 1) forwards;
}
.phase-form .splash-name {
  color: var(--ink);
  opacity: 1;
}

/* Form area */
.splash-form {
  width: 100%;
  max-width: 380px;
  padding-inline: clamp(20px, 4vw, 40px);
  opacity: 0;
  transform: translateY(20px);
  pointer-events: none;
  transition: opacity 0.5s ease 0.1s, transform 0.5s cubic-bezier(0.22, 1, 0.36, 1) 0.1s;
}
.phase-form .splash-form {
  opacity: 1;
  transform: translateY(0);
  pointer-events: auto;
}
.splash-form h1 {
  font-size: clamp(1.7rem, 3vw, 2.1rem);
  letter-spacing: -0.03em;
  margin-top: 12px;
}
.splash-form .splash-sub {
  color: var(--muted);
  margin-top: 8px;
  font-size: 0.95rem;
}
.splash-form form {
  margin-top: 30px;
  display: flex;
  flex-direction: column;
  gap: 16px;
}
.splash-form .field {
  display: flex;
  flex-direction: column;
  gap: 7px;
}
.splash-form .frow {
  display: flex;
  justify-content: space-between;
  align-items: baseline;
}
.splash-form .field a.small {
  font-size: 0.76rem;
  color: var(--accent-txt);
}
.splash-form .field a.small:hover {
  text-decoration: underline;
}
.splash-form input {
  font: inherit;
  font-size: 0.95rem;
  color: var(--ink);
  background: var(--surface);
  border: 1px solid var(--line-2);
  padding: 11px 13px;
  border-radius: 2px;
  transition: border-color 0.15s, box-shadow 0.15s;
}
.splash-form input::placeholder { color: var(--faint); }
.splash-form input:focus {
  outline: none;
  border-color: var(--accent);
  box-shadow: 0 0 0 3px color-mix(in srgb, var(--accent) 18%, transparent);
}
.splash-form select {
  font: inherit;
  font-size: 0.95rem;
  color: var(--ink);
  background: var(--surface);
  border: 1px solid var(--line-2);
  padding: 11px 13px;
  border-radius: 2px;
}
.splash-form .btn-ghost { width: 100%; }
.splash-form .sep {
  display: flex;
  align-items: center;
  gap: 14px;
  margin: 22px 0 18px;
  color: var(--faint);
  font-family: var(--font-mono);
  font-size: 0.7rem;
  letter-spacing: 0.1em;
  text-transform: uppercase;
}
.splash-form .sep::before,
.splash-form .sep::after {
  content: "";
  height: 1px;
  background: var(--line);
  flex: 1;
}
.splash-form .driver-note {
  margin-top: 26px;
  padding-top: 18px;
  border-top: 1px solid var(--line);
  font-size: 0.86rem;
  color: var(--muted);
}
.splash-form .driver-note a {
  color: var(--accent-txt);
  font-weight: 500;
}
.splash-form .driver-note a:hover { text-decoration: underline; }
.splash-form .demo {
  margin-top: 22px;
  font-family: var(--font-mono);
  font-size: 0.68rem;
  color: var(--faint);
  letter-spacing: 0.04em;
  padding-bottom: 40px;
}
.splash-form .msg {
  margin-top: 12px;
  font-size: 0.88rem;
  padding: 10px 14px;
  border-radius: 2px;
}
.splash-form .msg.ok { color: var(--ok); background: color-mix(in srgb, var(--ok) 10%, transparent); }
.splash-form .msg.error { color: var(--bad); background: color-mix(in srgb, var(--bad) 10%, transparent); }

/* Remo logo component base */
.remo-logo {
  display: flex;
  flex-direction: column;
  align-items: center;
  gap: 10px;
}
.remo-wordmark {
  font-family: var(--font-mono);
  font-size: 1rem;
  font-weight: 600;
  letter-spacing: 0.32em;
}
```

- [ ] **Step 2: Verify styles don't break build**

Run: `cd "C:/Users/Caro/Downloads/Remo (1)/Remo/web" && npx vite build --mode development 2>&1 | head -5`
Expected: build starts without CSS parse errors

- [ ] **Step 3: Commit**

```bash
git add web/src/styles.css
git commit -m "feat: add splash-to-login CSS animations"
```

---

### Task 4: Update Routing (App.tsx) and Move Landing to /about

**Files:**
- Modify: `web/src/App.tsx`
- Modify: `web/src/pages/Landing.tsx` (no code changes, just used at new route)

**Interfaces:**
- Consumes: `SplashLogin` from Task 2, `Landing` (existing)
- Produces: updated route table: `/` → SplashLogin, `/about` → Landing, `/login` → redirect to `/`

- [ ] **Step 1: Update App.tsx**

Replace the entire contents of `web/src/App.tsx` with:

```tsx
import { Routes, Route, Navigate } from "react-router-dom";
import { RoleGuard } from "./auth";
import SplashLogin from "./pages/SplashLogin";
import Landing from "./pages/Landing";
import Console from "./pages/Console";
import Tracking from "./pages/Tracking";
import RequestTow from "./pages/RequestTow";
import MyServices from "./pages/MyServices";
import Feedback from "./pages/Feedback";

export default function App() {
  return (
    <Routes>
      <Route path="/" element={<SplashLogin />} />
      <Route path="/login" element={<Navigate to="/" replace />} />
      <Route path="/about" element={<Landing />} />
      <Route path="/console" element={<RoleGuard roles={["dispatcher"]}><Console /></RoleGuard>} />
      <Route path="/tracking" element={<RoleGuard roles={["driver", "dispatcher"]}><Tracking /></RoleGuard>} />
      <Route path="/request" element={<RoleGuard roles={["driver", "dispatcher"]}><RequestTow /></RoleGuard>} />
      <Route path="/my-services" element={<RoleGuard roles={["tow_operator"]}><MyServices /></RoleGuard>} />
      <Route path="/feedback" element={<RoleGuard roles={["driver", "tow_operator", "dispatcher"]}><Feedback /></RoleGuard>} />
    </Routes>
  );
}
```

- [ ] **Step 2: Update RoleGuard redirect target**

In `web/src/auth.tsx`, the `RoleGuard` redirects unauthenticated users to `/login`. Since `/login` now redirects to `/`, this still works. No change needed — verify by reading the RoleGuard code (line 78: `<Navigate to="/login" replace />`). The redirect chain is `/login` → `/` → SplashLogin. This is fine.

- [ ] **Step 3: Verify build compiles**

Run: `cd "C:/Users/Caro/Downloads/Remo (1)/Remo/web" && npx tsc --noEmit`
Expected: no type errors

- [ ] **Step 4: Commit**

```bash
git add web/src/App.tsx
git commit -m "feat: route / to SplashLogin, move Landing to /about, redirect /login to /"
```

---

### Task 5: Visual QA and Polish

**Files:**
- May modify: `web/src/components/RemoLogo.tsx`, `web/src/styles.css`, `web/src/pages/SplashLogin.tsx`

**Interfaces:**
- Consumes: all previous tasks
- Produces: visually polished, mobile-tested splash-to-login flow

- [ ] **Step 1: Start dev server and test**

Run: `cd "C:/Users/Caro/Downloads/Remo (1)/Remo/web" && npx vite --host`

Test in browser:
1. Open `/` — splash should show: dark bg, logo fades in, name appears at 2s, form slides in at 3s
2. Background transitions from dark to theme color
3. Logo + name shrink and move up
4. Form is functional: login with demo credentials works
5. After login, redirect to correct dashboard
6. Open `/login` — should redirect to `/`
7. Open `/about` — should show old marketing landing
8. Test on mobile viewport (375px width)
9. Test dark/light theme toggle after form appears

- [ ] **Step 2: Fix any visual issues found**

Adjust timing, spacing, colors, or animations as needed based on QA.

- [ ] **Step 3: Commit final polish**

```bash
git add -A
git commit -m "fix: splash-login visual polish after QA"
```
