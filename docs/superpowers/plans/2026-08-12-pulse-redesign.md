# Pulse Visual Redesign Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Transform Remo's visual identity from generic startup patterns to the "Pulse" system — a 3px left border that breathes when something is alive, orange only when it matters, and zero generic decorations.

**Architecture:** CSS-only changes plus minimal TSX edits (adding/removing class names, swapping markup). No new dependencies. No layout changes. All state animation is CSS `@keyframes` on `border-left` opacity.

**Tech Stack:** CSS (styles.css), React TSX, existing design tokens (--accent, --ok, --bad, --faint, --line, --ink, --paper).

## Global Constraints

- No new npm dependencies
- No layout/routing changes — visual only
- Max border-radius: 2px (except pill progress bars at 3px)
- No emoji in data displays
- No decorative gradients, parallax, blur, or glassmorphism
- Orange (`var(--accent)`) only for items requiring attention/action
- All animations respect `prefers-reduced-motion`
- Easing curve: `cubic-bezier(0.22, 1, 0.36, 1)` for all transitions

---

### Task 1: Pulse State System — CSS Foundation

**Files:**
- Modify: `web/src/styles.css` (append after line 91, before `/* == LANDING ==` section)

**Interfaces:**
- Consumes: existing CSS custom properties (--accent, --ok, --bad, --faint, --line)
- Produces: `.state-bar`, `.state-bar--active`, `.state-bar--urgent`, `.state-bar--done`, `.state-bar--expired` classes; `pulse-state` keyframe; `pulse-state-fast` keyframe; `.pulse-flash` class

- [ ] **Step 1: Add Pulse keyframes and state-bar classes to styles.css**

Add this block after the button styles section (after line 91) and before the `/* == LANDING ==` comment:

```css
/* == PULSE STATE SYSTEM ================================================= */
@keyframes pulse-state {
  0%, 100% { opacity: 0.6; }
  50% { opacity: 1; }
}

@keyframes pulse-flash {
  0% { opacity: 1; }
  100% { opacity: 0.6; }
}

.state-bar { border-left: 3px solid var(--faint); transition: border-left-color 0.3s ease; }
.state-bar--active { border-left-color: var(--accent); animation: pulse-state 2s ease-in-out infinite; }
.state-bar--urgent { border-left-color: var(--bad); animation: pulse-state 0.8s ease-in-out infinite; }
.state-bar--done { border-left-color: var(--ok); }
.state-bar--expired { border-left-color: var(--line); opacity: 0.5; }

@media (prefers-reduced-motion: reduce) {
  .state-bar--active,
  .state-bar--urgent { animation: none; opacity: 1; }
}
```

- [ ] **Step 2: Add global micro-interaction styles**

Append immediately after the Pulse state system block:

```css
/* == MICRO-INTERACTIONS ================================================= */
/* Card hover — lift + border intensify */
.state-bar:hover { transform: translateY(-1px); transition: transform 0.15s ease, border-left-color 0.15s ease; }
.state-bar:hover.state-bar--active,
.state-bar:hover.state-bar--urgent { animation: none; opacity: 1; }

/* Table row hover — background only, no lift */
.tbl tbody tr:hover { background: var(--surface-2); }

/* Primary button tactile feedback */
.btn-primary:active { transform: translateY(1px); }

/* Input focus — Pulse language */
input:focus, select:focus, textarea:focus {
  outline: none;
  border-color: var(--accent);
  border-left: 2px solid var(--accent);
  box-shadow: 0 0 0 3px color-mix(in srgb, var(--accent) 12%, transparent);
}
```

- [ ] **Step 3: Verify styles.css parses correctly**

Run: `cd "C:\Users\Caro\Downloads\Remo (1)\Remo\web" && npx vite build --mode development 2>&1 | head -5`
Expected: Build starts without CSS parse errors.

- [ ] **Step 4: Commit**

```bash
git add web/src/styles.css
git commit -m "feat(pulse): add state-bar system, micro-interactions, input focus"
```

---

### Task 2: Splash & Login Redesign

**Files:**
- Modify: `web/src/pages/SplashLogin.tsx` (lines 29-39, 72-75)
- Modify: `web/src/styles.css` (splash section, lines 1043-1120 approx)

**Interfaces:**
- Consumes: `pulse-state` keyframe from Task 1
- Produces: updated splash with breathing logo, smooth bg transition, skip-on-click, radar aside

- [ ] **Step 1: Update SplashLogin.tsx — adjust timings and add skip handler**

In `web/src/pages/SplashLogin.tsx`, replace the phase timer effect (lines 29-39) with:

```tsx
  // Phase state machine — logo → name at 2.5s, name → form at 3.5s
  useEffect(() => {
    if (auth.user) return;

    const t1 = setTimeout(() => setPhase("name"), 2500);
    const t2 = setTimeout(() => setPhase("form"), 3500);

    return () => {
      clearTimeout(t1);
      clearTimeout(t2);
    };
  }, [auth.user]);

  function skipToForm() {
    if (phase !== "form") setPhase("form");
  }
```

- [ ] **Step 2: Update SplashLogin.tsx — add click-to-skip on splash-brand**

Replace lines 72-75 (the splash-brand div):

```tsx
    <div className={`page-splash phase-${phase}`}>
      <div className="splash-brand" onClick={skipToForm} style={{ cursor: phase !== "form" ? "pointer" : "default" }}>
        <img src="/logo.jpg" alt="Remo" className="splash-logo-img" />
      </div>
```

- [ ] **Step 3: Rewrite splash CSS — breathing, smooth bg transition, radar aside**

In `web/src/styles.css`, replace the entire splash section (from `@keyframes splash-in` through the end of `.phase-form` styles). Find the block starting with `@keyframes splash-in` (around line 1043) and replace everything through the `.phase-form .splash-form` block with:

```css
/* == SPLASH LOGIN ======================================================= */
@keyframes splash-in {
  to { opacity: 1; transform: scale(1); }
}

@keyframes splash-breathe {
  0%, 100% { opacity: 0.85; }
  50% { opacity: 1; }
}

@keyframes radar-sweep {
  0% { transform: translateX(-100%); }
  100% { transform: translateX(200%); }
}

/* Base layout */
.page-splash {
  min-height: 100vh;
  min-height: 100dvh;
  display: flex;
  flex-direction: column;
  align-items: center;
  justify-content: center;
  background: #0D0F12;
  transition: background 0.8s cubic-bezier(0.22, 1, 0.36, 1);
  padding: 0 1rem;
  overflow: hidden;
}

/* Brand wrapper */
.splash-brand {
  display: flex;
  align-items: center;
  justify-content: center;
  transition: transform 0.6s cubic-bezier(0.22, 1, 0.36, 1), margin 0.6s ease;
}

.splash-logo-img {
  max-width: 320px;
  width: 80vw;
  height: auto;
  object-fit: contain;
  transition: transform 0.6s cubic-bezier(0.22, 1, 0.36, 1), opacity 0.6s ease;
}

/* Phase: logo — fade in + breathe */
.phase-logo .splash-logo-img {
  opacity: 0;
  transform: scale(0.93);
  animation: splash-in 0.8s cubic-bezier(0.22, 1, 0.36, 1) 0.2s forwards;
}

.phase-logo .splash-form,
.phase-name .splash-form {
  opacity: 0;
  transform: translateY(30px);
  pointer-events: none;
  position: absolute;
  visibility: hidden;
}

/* Phase: name — logo visible, breathing */
.phase-name .splash-logo-img {
  animation: splash-breathe 3s ease-in-out infinite;
}

/* Phase: form — bg transitions, brand shrinks, form slides in */
.phase-form {
  background: var(--paper);
  justify-content: flex-start;
  padding-top: clamp(28px, 5vh, 60px);
  overflow-y: auto;
}

.phase-form .splash-brand {
  transform: scale(0.35);
  flex-shrink: 0;
  margin-bottom: -20px;
}

.phase-form .splash-form {
  opacity: 1;
  transform: translateY(0);
  pointer-events: auto;
  position: static;
  visibility: visible;
  transition: opacity 0.5s ease 0.2s, transform 0.5s cubic-bezier(0.22, 1, 0.36, 1) 0.2s;
}

@media (prefers-reduced-motion: reduce) {
  .phase-logo .splash-logo-img { animation: none; opacity: 1; transform: scale(1); }
  .phase-name .splash-logo-img { animation: none; }
  .page-splash { transition: none; }
}
```

- [ ] **Step 4: Replace aside SVG with radar sweep**

Find the `.aside` styles in the splash-form section of styles.css. Find the SVG-related styles (`.aside svg` or similar) and add the radar sweep. In SplashLogin.tsx, the aside section (if it exists as a left panel on desktop) should have its SVG content removed and replaced with a CSS-only effect. If the aside is in the markup, replace its SVG children with an empty div:

In styles.css, find the `.page-splash .aside` block (around line 1200+) and add:

```css
.page-splash .aside {
  position: relative;
  overflow: hidden;
}

.page-splash .aside::before,
.page-splash .aside::after {
  content: "";
  position: absolute;
  left: 0;
  width: 100%;
  height: 1px;
  background: var(--faint);
  opacity: 0.08;
}

.page-splash .aside::before {
  top: 30%;
  animation: radar-sweep 8s linear infinite;
}

.page-splash .aside::after {
  top: 60%;
  animation: radar-sweep 8s linear infinite 2.5s;
}

@media (prefers-reduced-motion: reduce) {
  .page-splash .aside::before,
  .page-splash .aside::after { animation: none; }
}
```

- [ ] **Step 5: Verify splash renders correctly**

Run: Open `http://localhost:5173/` in browser.
Expected: Logo fades in on dark bg, breathes, clicking skips to form, background smoothly transitions to paper color.

- [ ] **Step 6: Commit**

```bash
git add web/src/pages/SplashLogin.tsx web/src/styles.css
git commit -m "feat(pulse): redesign splash with breathing logo, smooth transition, radar aside"
```

---

### Task 3: Header — Logo, Active Tab, Badge Pulse, Urgency Border

**Files:**
- Modify: `web/src/components/Header.tsx` (lines 23-26)
- Modify: `web/src/styles.css` (header section, lines 54-72)

**Interfaces:**
- Consumes: `pulse-state` keyframe from Task 1; `badgeCount` prop already exists
- Produces: updated header with SVG logo, pulsing badge, active-tab bg, urgency border

- [ ] **Step 1: Update Header.tsx — badge visibility and urgency class**

Replace lines 20-36 in `web/src/components/Header.tsx`:

```tsx
  const isUrgent = (badgeCount ?? 0) > 0;
  return (
    <header className={isUrgent ? "header--urgent" : ""}>
      <div className="wrap bar">
        <Link className="brand" to="/">
          <img src="/logo.svg" alt="Remo" className="brand-logo" />
          <span className="co">{tag}</span>
          {isUrgent && <span className="header-badge">{badgeCount}</span>}
        </Link>
        {leftExtra}
        <div className="head-right">
          <ViewSwitcher />
          {rightExtra}
          <LangToggle />
          <ThemeToggle />
        </div>
      </div>
    </header>
  );
```

- [ ] **Step 2: Update header CSS — urgency border, active tab, badge pulse, brand-logo**

In `web/src/styles.css`, replace the header section (lines 54-72) with:

```css
/* -- header / chrome (global) ------------------------------------------- */
header { position: sticky; top: 0; z-index: 30; background: var(--paper); border-bottom: 1px solid var(--line); transition: border-bottom-color 0.3s ease; }
header.header--urgent { border-bottom-color: var(--accent); animation: pulse-state 2s ease-in-out infinite; }
@media (prefers-reduced-motion: reduce) { header.header--urgent { animation: none; } }
.bar { display: flex; align-items: center; gap: 16px; height: 58px; }
.brand { display: flex; align-items: center; gap: 9px; font-weight: 700; font-size: 1.1rem; letter-spacing: -0.02em; }
.brand-logo { height: 30px; width: auto; object-fit: contain; }
.brand .co { font-family: var(--font-mono); font-size: 0.62rem; letter-spacing: 0.14em; color: var(--faint); font-weight: 500; }
.header-badge { background: #ef4444; color: white; font-size: .65rem; font-weight: 700; border-radius: 50%; min-width: 18px; height: 18px; display: inline-flex; align-items: center; justify-content: center; position: relative; top: -8px; margin-left: 4px; animation: pulse-state 2s ease-in-out infinite; }
@media (prefers-reduced-motion: reduce) { .header-badge { animation: none; } }
.head-right { margin-left: auto; display: flex; align-items: center; gap: 14px; }
.head-left { display: flex; align-items: center; gap: 7px; font-family: var(--font-mono); font-size: 0.74rem; color: var(--muted); padding-left: 14px; border-left: 1px solid var(--line-2); }
.head-left .who { color: var(--ink); }
@media (max-width: 680px) { .head-left { display: none; } }
.head-extra { font-family: var(--font-mono); font-size: 0.72rem; color: var(--muted); }
@media (max-width: 560px) { .head-extra { display: none; } }
```

- [ ] **Step 3: Update active tab styles in ViewSwitcher**

Find the `.views a.active` rule in styles.css (around line 70) and replace:

```css
.views a.active { color: var(--accent-txt); background: color-mix(in srgb, var(--accent) 8%, transparent); border-bottom-color: transparent; border-radius: 2px; padding: 4px 8px; }
```

- [ ] **Step 4: Verify header renders**

Run: Navigate to `/console` in browser.
Expected: SVG logo in header, tag text next to it, badge pulses if count > 0, active tab has subtle background instead of underline.

- [ ] **Step 5: Commit**

```bash
git add web/src/components/Header.tsx web/src/styles.css
git commit -m "feat(pulse): header with urgency border, badge pulse, active tab bg"
```

---

### Task 4: Console — Replace Status Dots with Pulse Bars

**Files:**
- Modify: `web/src/pages/Console.tsx` (line 337)
- Modify: `web/src/styles.css` (lines 189-194)

**Interfaces:**
- Consumes: `.state-bar` classes from Task 1
- Produces: console table rows with Pulse left borders instead of colored dots

- [ ] **Step 1: Update Console.tsx — replace dot span with state-bar class on tr**

In `web/src/pages/Console.tsx`, find the `STATUS_CLASS` mapping (around line 310) and the status rendering (line 337).

Replace the status cell rendering. Find:
```tsx
<span className={`st ${cls}`}><span className="dot"></span>{d.status}</span>
```

Replace with:
```tsx
<span className="st">{d.status}</span>
```

Then find the `<tr>` that wraps each dispatch row. It should look like:
```tsx
<tr key={...} onClick={...}>
```

Add a state-bar class:
```tsx
<tr key={...} onClick={...} className={`state-bar state-bar--${stateClass}`}>
```

Where `stateClass` is computed from the existing `STATUS_CLASS` map. Add this mapping near the top of the DispatchRow component:

```tsx
const PULSE_CLASS: Record<string, string> = {
  live: "active",
  ok: "done",
  bad: "urgent",
  off: "expired",
};
const stateClass = PULSE_CLASS[STATUS_CLASS[d.status] ?? "off"] ?? "expired";
```

- [ ] **Step 2: Update CSS — remove dot styles, ensure tr state-bar works**

In `web/src/styles.css`, replace lines 189-194:

```css
.page-console .st { font-size: 0.78rem; white-space: nowrap; }
```

Remove the `.st .dot`, `.st.live .dot`, `.st.ok .dot`, `.st.bad .dot`, `.st.off .dot` rules entirely.

Add to ensure `<tr>` state-bar works with tables:

```css
.page-console .tbl tbody tr.state-bar { border-left: 3px solid var(--faint); }
.page-console .tbl tbody tr.state-bar:hover { transform: none; }
```

- [ ] **Step 3: Add empty state text for Console**

In `web/src/pages/Console.tsx`, find where the table renders when `dispatches` is empty. If there's no empty state, add one after the table:

```tsx
{sorted.length === 0 && (
  <div style={{ padding: "20px 16px", fontFamily: "var(--font-mono)", fontSize: "0.82rem", color: "var(--faint)" }}>
    Sin despachos activos
  </div>
)}
```

- [ ] **Step 4: Verify Console renders**

Run: Navigate to `/console` in browser.
Expected: Table rows have colored left borders instead of dots. Active rows pulse. Hover gives subtle background.

- [ ] **Step 5: Commit**

```bash
git add web/src/pages/Console.tsx web/src/styles.css
git commit -m "feat(pulse): console table with state-bar borders, remove status dots"
```

---

### Task 5: Tracking — Horizontal Timeline

**Files:**
- Modify: `web/src/pages/Tracking.tsx` (lines 41-47, 55)
- Modify: `web/src/styles.css` (lines 230-240)

**Interfaces:**
- Consumes: `pulse-state` keyframe from Task 1
- Produces: horizontal progress bar replacing vertical step nodes; rating without emoji

- [ ] **Step 1: Replace step nodes with horizontal timeline in Tracking.tsx**

In `web/src/pages/Tracking.tsx`, replace lines 41-47 (the `.steps` div) with:

```tsx
                <div className="timeline">
                  <div className="timeline-bar">
                    <div className="timeline-fill timeline-fill--active" style={{ width: "55%" }} />
                    <span className="timeline-mark" style={{ left: "0%" }} />
                    <span className="timeline-mark" style={{ left: "25%" }} />
                    <span className="timeline-mark" style={{ left: "50%" }} />
                    <span className="timeline-mark" style={{ left: "75%" }} />
                    <span className="timeline-mark" style={{ left: "100%" }} />
                  </div>
                  <div className="timeline-labels">
                    <span className="m">{t("tr.st3t")}</span>
                    <span className="m" style={{ color: "var(--accent-txt)" }}>ETA {eta} {t("tr.min")}</span>
                  </div>
                  <div className="timeline-steps">
                    <div className="timeline-step timeline-step--done"><span className="m">14:02</span> {t("tr.st1t")}</div>
                    <div className="timeline-step timeline-step--done"><span className="m">14:05</span> {t("tr.st2t")}</div>
                    <div className="timeline-step timeline-step--active"><span className="m">—</span> {t("tr.st3t")}</div>
                    <div className="timeline-step"><span className="m">—</span> {t("tr.st4t")}</div>
                    <div className="timeline-step"><span className="m">—</span> {t("tr.st5t")}</div>
                  </div>
                </div>
```

- [ ] **Step 2: Replace rating emoji**

In `web/src/pages/Tracking.tsx`, find line 55:
```tsx
<div className="rating">4.9 ★<small>{t("tr.trips")}</small></div>
```

Replace with:
```tsx
<div className="rating">4.9 / 5<small>{t("tr.trips")}</small></div>
```

- [ ] **Step 3: Replace step CSS with timeline CSS**

In `web/src/styles.css`, replace the tracking step styles (lines 230-240, everything from `.page-tracking .steps` through `.page-tracking .step .line`) with:

```css
/* Timeline bar */
.page-tracking .timeline { padding: 16px; }
.page-tracking .timeline-bar { position: relative; height: 6px; border-radius: 3px; background: var(--line); overflow: visible; }
.page-tracking .timeline-fill { height: 100%; border-radius: 3px; background: var(--accent); transition: width 0.6s ease; }
.page-tracking .timeline-fill--active { animation: pulse-state 2s ease-in-out infinite; }
@media (prefers-reduced-motion: reduce) { .page-tracking .timeline-fill--active { animation: none; } }
.page-tracking .timeline-mark { position: absolute; width: 2px; height: 12px; background: var(--line-2); top: -3px; border-radius: 1px; }
.page-tracking .timeline-labels { display: flex; justify-content: space-between; margin-top: 10px; font-size: 0.82rem; }
.page-tracking .timeline-steps { margin-top: 16px; display: flex; flex-direction: column; gap: 6px; }
.page-tracking .timeline-step { font-size: 0.84rem; color: var(--muted); display: flex; gap: 10px; }
.page-tracking .timeline-step .m { min-width: 40px; color: var(--faint); }
.page-tracking .timeline-step--done { color: var(--ink); }
.page-tracking .timeline-step--done .m { color: var(--muted); }
.page-tracking .timeline-step--active { color: var(--accent-txt); font-weight: 600; }
.page-tracking .timeline-step--active .m { color: var(--accent-txt); }
```

- [ ] **Step 4: Verify Tracking page renders**

Run: Navigate to `/tracking` in browser.
Expected: Horizontal bar with orange pulsing fill at 55%, milestone marks, step list below with times. Rating shows "4.9 / 5" without emoji.

- [ ] **Step 5: Commit**

```bash
git add web/src/pages/Tracking.tsx web/src/styles.css
git commit -m "feat(pulse): tracking horizontal timeline, remove step dots and rating emoji"
```

---

### Task 6: RequestTow — Remove Grid Background, Refine Scan-line, Submit Button

**Files:**
- Modify: `web/src/styles.css` (lines 323-332 hero::before, lines 341-356 scan-line, submit button styles)

**Interfaces:**
- Consumes: Pulse CSS from Task 1
- Produces: clean hero without grid, refined scan-line, submit button with hover/loading states

- [ ] **Step 1: Delete grid background**

In `web/src/styles.css`, find the `.page-request .rq-hero::before` block (lines 323-332) and delete it entirely:

```css
/* DELETE THIS ENTIRE BLOCK: */
.page-request .rq-hero::before {
  content: "";
  position: absolute;
  inset: 0;
  background: repeating-linear-gradient(90deg, var(--line) 0 1px, transparent 1px 80px),
    repeating-linear-gradient(0deg, var(--line) 0 1px, transparent 1px 80px);
  opacity: 0.3;
  pointer-events: none;
  mask-image: linear-gradient(to bottom, transparent 0%, black 40%, black 60%, transparent 100%);
}
```

- [ ] **Step 2: Refine scan-line animation**

Find the `@keyframes rq-scan` and the `.page-request .rq-hero h1::after` rule. Update the h1::after to run once and reduce opacity:

```css
.page-request .rq-hero h1::after {
  content: "";
  position: absolute;
  inset: -10% 0;
  background: linear-gradient(90deg, transparent, color-mix(in srgb, var(--accent) 8%, transparent), transparent);
  animation: rq-scan 1.6s cubic-bezier(0.22, 1, 0.36, 1) 0.3s 1 forwards;
  pointer-events: none;
}
```

Key changes: `animation-iteration-count: 1` (via the `1` in shorthand), opacity reduced from 12% to 8% via `color-mix`.

- [ ] **Step 3: Update submit button styles**

Find the `.rq-submit` styles and update hover state:

```css
.rq-submit:hover {
  background: var(--accent);
  color: var(--on-accent);
  box-shadow: 0 4px 20px -4px color-mix(in srgb, var(--accent) 40%, transparent);
}
```

Ensure the existing `::after` gradient overlay on hover is removed if present. The hover should be a clean solid color transition.

- [ ] **Step 4: Verify RequestTow renders**

Run: Navigate to `/request` in browser.
Expected: Hero is clean without grid background. Title scan-line runs once. Submit button hovers to orange.

- [ ] **Step 5: Commit**

```bash
git add web/src/styles.css
git commit -m "feat(pulse): remove grid background, refine scan-line, clean submit hover"
```

---

### Task 7: Feedback CTA — Replace Gradient, MyServices Cards — Add State Bars

**Files:**
- Modify: `web/src/styles.css` (lines 987-997 feedback CTA)
- Modify: `web/src/pages/MyServices.tsx` (line 279)
- Modify: `web/src/styles.css` (lines 825-831 MyServices cards)

**Interfaces:**
- Consumes: `.state-bar` classes from Task 1
- Produces: solid-color CTA, offer cards with Pulse left borders

- [ ] **Step 1: Replace feedback CTA gradient**

In `web/src/styles.css`, replace the `.fb-cta-bubble` styles (lines 987-997):

```css
.fb-cta-bubble {
  display: flex;
  align-items: center;
  gap: 1rem;
  margin-top: 2rem;
  padding: 1.25rem 1.5rem;
  background: var(--accent);
  border-left: 4px solid var(--accent);
  border-radius: 2px;
  color: var(--on-accent);
}
```

Also update `.fb-cta-icon` to remove the white circle:

```css
.fb-cta-icon {
  flex-shrink: 0;
  width: 48px; height: 48px;
  display: flex;
  align-items: center;
  justify-content: center;
  opacity: 0.85;
}
```

Remove `box-shadow` from `.fb-cta-bubble` if present.

- [ ] **Step 2: Add state-bar to MyServices offer cards**

In `web/src/pages/MyServices.tsx`, find the OfferCard render (line 279):

```tsx
<div className={`ms-card${expired ? " ms-card--expired" : ""}${urgent ? " ms-card--urgent" : ""}`}>
```

Replace with:

```tsx
<div className={`ms-card state-bar${expired ? " state-bar--expired ms-card--expired" : urgent ? " state-bar--urgent" : " state-bar--active"}`}>
```

- [ ] **Step 3: Update MyServices card CSS — remove box-shadow pulse, use state-bar**

In `web/src/styles.css`, update the `.ms-card` styles (lines 825-831):

```css
.ms-card {
  background: var(--surface, #1e1e2e); border: 1px solid var(--border, #333); border-radius: 2px;
  padding: 1.25rem 1.5rem; display: flex; flex-direction: column; gap: 0.75rem;
}
.ms-card--expired { opacity: 0.5; }
```

Delete the `@keyframes ms-pulse` and `.ms-card--urgent` animation rule — urgency is now handled by `state-bar--urgent`.

- [ ] **Step 4: Add empty state for MyServices**

In `web/src/pages/MyServices.tsx`, find the empty state message (`.ms-empty` class or equivalent). Ensure it shows:

```tsx
{offers.length === 0 && !activeDispatchId && (
  <p style={{ fontFamily: "var(--font-mono)", fontSize: "0.82rem", color: "var(--faint)", textAlign: "center", marginTop: "2rem" }}>
    Sin ofertas pendientes
  </p>
)}
```

- [ ] **Step 5: Verify Feedback and MyServices render**

Run: Navigate to `/feedback` and `/my-services` in browser.
Expected: CTA is solid orange with no gradient or purple. Offer cards have pulsing left border.

- [ ] **Step 6: Commit**

```bash
git add web/src/styles.css web/src/pages/MyServices.tsx web/src/pages/Feedback.tsx
git commit -m "feat(pulse): solid CTA, offer cards with state-bars, remove generic patterns"
```

---

### Task 8: Final Polish — Logo SVG for Header, Cleanup Old Styles

**Files:**
- Modify: `web/src/styles.css` (remove orphaned styles)
- Verify: `web/public/logo.svg` exists and is transparent
- Verify: `web/public/logo.jpg` exists with black background

**Interfaces:**
- Consumes: all prior tasks
- Produces: clean CSS without dead rules, verified assets

- [ ] **Step 1: Verify logo assets exist**

Run: `ls -la "C:\Users\Caro\Downloads\Remo (1)\Remo\web\public\logo.svg" "C:\Users\Caro\Downloads\Remo (1)\Remo\web\public\logo.jpg"`
Expected: Both files exist.

- [ ] **Step 2: Remove orphaned CSS**

In `web/src/styles.css`, search for and remove any remaining references to:
- `.remo-logo` (old SVG logo component)
- `.splash-letters`, `.splash-letter`, `.sl-r`, `.sl-e`, `.sl-m`, `.sl-o` (old letter animations)
- `.splash-chain` (old chain connector)
- `@keyframes tow-in` (old tow animation)
- `.st .dot` (old status dots — should be gone from Task 4)

- [ ] **Step 3: Remove RemoLogo component if unused**

Check if `web/src/components/RemoLogo.tsx` is imported anywhere. If not, delete it:

Run: `grep -r "RemoLogo" "C:\Users\Caro\Downloads\Remo (1)\Remo\web\src\"`
If only the file itself appears, delete it.

- [ ] **Step 4: Full visual verification**

Open each page in browser and mobile (`http://192.168.100.164:5173/`):
1. `/` — splash: logo breathes, skips on click, smooth bg transition to form
2. `/console` — state-bar left borders on table rows, no dots
3. `/tracking` — horizontal timeline bar, no step dots, "4.9 / 5" rating
4. `/request` — no grid background, scan-line runs once, submit hovers orange
5. `/feedback` — solid orange CTA, no gradient
6. `/my-services` — offer cards with pulse left borders

- [ ] **Step 5: Commit**

```bash
git add -A
git commit -m "chore(pulse): cleanup orphaned styles and unused components"
```
