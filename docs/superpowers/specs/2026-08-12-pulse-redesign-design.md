# Remo "Pulse" Visual Redesign

> Fondo limpio, naranja solo cuando importa, todo tiene un pulso que indica su estado. La app respira.

**Date:** 2026-08-12
**Scope:** Visual transformation only. All layouts stay the same. No structural/routing changes.
**Approach:** "Pulse" — professional control-room aesthetic with a living heartbeat system that communicates state through motion and color restraint.

---

## 1. Pulse State System — Core Visual Identity

Every card, table row, or section with a state gets a **3px left border** that communicates status through color and animation.

| State | Color | Animation |
|-------|-------|-----------|
| Pending | `var(--faint)` #A7ABA6 | Static |
| Active / In progress | `var(--accent)` #C56A05 / #F5A623 | Opacity pulse 0.6-1, 2s loop, ease-in-out |
| Urgent | `var(--bad)` #B24A32 / #E0795C | Opacity pulse 0.6-1, 0.8s loop |
| Completed | `var(--ok)` #3F7A57 / #6FB98C | Static, opacity 0.8 |
| Expired / Cancelled | `var(--line)` #E0E1DC / #21242A | Static, entire card opacity 0.5 |

### CSS implementation

```css
@keyframes pulse-state {
  0%, 100% { opacity: 0.6; }
  50% { opacity: 1; }
}

.state-bar { border-left: 3px solid var(--faint); }
.state-bar--active { border-left-color: var(--accent); animation: pulse-state 2s ease-in-out infinite; }
.state-bar--urgent { border-left-color: var(--bad); animation: pulse-state 0.8s ease-in-out infinite; }
.state-bar--done { border-left-color: var(--ok); opacity: 0.8; }
.state-bar--expired { border-left-color: var(--line); opacity: 0.5; }
```

### Orange Rule

`var(--accent)` orange ONLY appears when something **requires attention or action**:
- Active state bars
- Primary CTA buttons (on hover)
- ETA values
- Real-time changing data
- Focus indicators

Everything else is grayscale (ink, muted, faint, line). This restraint gives orange visual weight whenever it appears.

---

## 2. Tracking: Horizontal Timeline

Replaces the vertical 4-dot Uber pattern with a horizontal progress bar.

### Structure
```
[=============================..............................]
 Confirmado    En camino                          ETA 4 min
```

- Full-width horizontal bar, height 6px, border-radius 3px (pill)
- Background: `var(--line)` (track)
- Fill: state color (orange with pulse animation when active)
- Milestones: small 2px vertical marks within the bar, not separate dots
- Below the bar: current step name (left-aligned) + ETA (right-aligned), monospace
- Below that: simple list of all steps with timestamps, no node/line decoration

### CSS sketch
```css
.timeline-bar { height: 6px; border-radius: 3px; background: var(--line); overflow: hidden; }
.timeline-fill { height: 100%; border-radius: 3px; background: var(--accent); transition: width 0.6s ease; }
.timeline-fill--active { animation: pulse-state 2s ease-in-out infinite; }
.timeline-mark { position: absolute; width: 2px; height: 10px; background: var(--line-2); top: -2px; }
```

---

## 3. Splash and Login

### Phase: Logo (0-2.5s)

- Background: `#0D0F12` (current dark)
- Logo (logo.jpg with black background) fades in: opacity 0-1, scale 0.93-1, duration 0.8s, delay 0.2s
- Easing: `cubic-bezier(0.22, 1, 0.36, 1)` throughout
- Breathing: after logo appears, subtle opacity pulse 0.85-1, 3s loop. Opacity only, no scale
- Tap/click anywhere during splash skips to form immediately

### Phase: Form transition (2.5s+)

- Background fades `#0D0F12` to `var(--paper)` over 0.8s (no hard cut)
- Logo scales to 0.35 and moves up simultaneously
- Form enters from below: translateY(30px-0) + opacity(0-1), 0.2s delay after background starts
- All transitions on same easing curve — feels like one fluid motion

### Form styling

- Layout unchanged (max-width 380px, centered)
- Inputs: current style + 2px left border in orange on focus (Pulse language)
- Submit button: background `var(--ink)`, hover transitions to `var(--accent)`
- Aside (desktop): SVG route decoration replaced with radar sweep lines:
  - 3-4 horizontal lines, opacity 8%, color `var(--faint)`
  - Moving left-to-right, 8s per sweep, infinite loop, staggered delays
  - Subtle scanner/radar feel — alive but not distracting

### Skip behavior

- Click/tap during logo or name phase sets phase to "form" immediately
- `cursor: pointer` on splash-brand during non-form phases

---

## 4. Header

### Logo

- Use logo.svg (transparent background, light version) in header — NOT the JPG
- Height: 30px
- No "Remo" text next to it (logo already contains it)
- Tag (.co) remains: monospace, uppercase (CONSOLE, TRACKING, etc.)

### Urgency indicator

- When there's an active dispatch or pending offer, the header's `border-bottom` transitions from `var(--line)` to `var(--accent)` with the Pulse animation
- Acts as passive notification — the header "breathes" when something needs attention

### Active tab indicator

- Replace `border-bottom` underline with subtle background: `var(--accent)` at 8% opacity + text color `var(--accent-txt)`
- More visible and modern than an underline

### Badge

- Maintains red circle `#ef4444`
- Gains Pulse animation when count > 0
- Hidden completely when count is 0 (no "0" badge)

---

## 5. Generic Pattern Elimination

### 5.1 Grid background (RequestTow hero) — DELETE

Remove the `repeating-linear-gradient` grid overlay and its `::before` pseudo-element entirely. Hero becomes clean: title + subtitle + alert banner. Empty space is the design.

### 5.2 Scan-line animation (RequestTow h1) — REFINE

- Runs once on page load, not on loop
- Max opacity reduced from 12% to 8%
- Uses `animation-fill-mode: forwards` with `animation-iteration-count: 1`

### 5.3 Feedback CTA gradient — REPLACE

Delete `linear-gradient(135deg, var(--accent), #6366f1)`. Replace with:
- Background: `var(--accent)` solid
- Text: `var(--on-accent)`
- Left border: 4px `var(--accent)` (thicker Pulse bar for emphasis)

### 5.4 Status dots in Console table — REPLACE WITH PULSE BARS

- Remove 7px circle dots from table rows
- Add 3px left border to each `<tr>` with Pulse state color/animation
- Status text remains as plain text ("En curso", "Completado")

### 5.5 Login aside SVG decoration — REPLACE WITH RADAR

- Remove route path SVG (lines + dots + grid)
- Replace with CSS-only radar sweep: horizontal lines moving left-to-right
- Implementation: `::before` pseudo-elements on the aside with translateX animation

### 5.6 Rating emoji — CLEAN TEXT

Replace `4.9` with `4.9 / 5` in monospace. No emoji.

### 5.7 Empty states — INFORMATIVE TEXT

Replace blank space with monospace text in `var(--faint)`:
- Console: "Sin despachos activos"
- MyServices: "Sin ofertas pendientes"
- No illustrations, no large icons — just text. Control room aesthetic.

---

## 6. Micro-interactions

### Cards and rows

- **Card hover:** `translateY(-1px)`, Pulse border intensifies to opacity 1. Transition 0.15s
- **Table row hover:** `background: var(--surface-2)`. No vertical movement (tables need stability)
- **Primary button active:** `translateY(1px)` — tactile click feedback, 0.1s

### Input focus (global)

Consistent across all pages:
- Left border 2px `var(--accent)` appears
- `border-color: var(--accent)` on all 4 sides
- `box-shadow: 0 0 0 3px` with accent at 12% opacity
- Input "activates" visually

### State transitions (real-time)

When a dispatch changes state:
- Pulse bar does a flash (opacity jumps to 1 for 0.3s, then resumes normal pulse)
- Status text cross-fades (old fades out 0.15s, new fades in 0.15s)
- No shaking, bouncing, or confetti

### Offer countdown (MyServices)

- Timer: 2rem, bold, tabular-nums
- Progress bar fills orange, switches to red at 10s remaining with fast Pulse
- Number blinks in last 5s (existing `ms-countdown-blink` stays)

### Real-time numbers

- `font-variant-numeric: tabular-nums` on all numbers (already present)
- Brief orange flash on significant value changes (ETA drops, KPI updates)
- No counting animations — number changes directly. Control room, not gamification.

### Submit button (RequestTow)

- Default: background `var(--ink)`, text `var(--paper)`
- Hover: background transitions to `var(--accent)`, text to `var(--on-accent)`, subtle orange box-shadow
- Loading: text changes to "Despachando..." + 14px spinner beside text. Left border pulses orange
- Success: background flashes `var(--ok)` for 1s, then redirects

---

## 7. What We Do NOT Do

- No parallax
- No scroll-triggered animations
- No decorative gradients
- No blur/glassmorphism
- No large border-radius (max 2px, except pill-shaped progress bars)
- No exaggerated shadows
- No dark patterns
- No emoji in data displays
- No decorative SVGs or illustrations

---

## 8. Files Affected

All changes are CSS + minimal TSX updates. No new dependencies.

### CSS (web/src/styles.css)
- Add Pulse state system (keyframes + utility classes)
- Modify header styles (active tab, urgency border, badge pulse)
- Modify splash styles (breathing, transition, radar aside)
- Remove grid background from RequestTow hero
- Refine scan-line animation
- Replace feedback CTA gradient
- Replace console status dots with Pulse bars
- Replace tracking steps with horizontal timeline
- Add micro-interaction hover/focus styles
- Add input focus left-border accent

### TSX components (minimal changes)
- `Header.tsx` — logo.svg src, remove "Remo" text, badge visibility logic
- `SplashLogin.tsx` — logo.jpg image, skip-on-click handler, remove RemoLogo import
- `Console.tsx` — remove dot spans, add state-bar classes to rows
- `Tracking.tsx` — replace step nodes with timeline bar component
- `Feedback.tsx` — remove gradient class from CTA
- `RequestTow.tsx` — remove grid background markup, refine submit states
- `MyServices.tsx` — add state-bar classes to offer cards

### Assets
- `web/public/logo.jpg` — splash logo (black background, already present)
- `web/public/logo.svg` — header logo (transparent background, already present)

---

## 9. Summary

Pulse is a visual language, not a theme. It's one rule applied everywhere: **a 3px left border that breathes when something is alive**. Combined with orange restraint (only when it matters), clean typography, and the removal of every generic AI pattern, Remo stops looking like "a startup app" and starts looking like "the app that runs your fleet."
