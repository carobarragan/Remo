# Splash + Login Redesign

**Date:** 2026-08-11
**Status:** Approved

## Summary

Replace the current marketing landing page at `/` with a splash-to-login experience. The splash shows the Remo logo, then the name, then transitions seamlessly into the login form — all on one page, no route change. Style: minimal premium with character (not generic, not corporate).

## Logo

- Custom SVG isotipo: a stylized **R** built with geometric lines suggesting a route/path
- Abstract, not literal (no tow truck icon, no map pin)
- Works in white-on-dark (splash) and dark-on-light (login state)
- Accent color `#F5A623` for the isotipo, white for text during splash
- Inline SVG for animation support

## Splash-to-Login Flow (single page at `/`)

### Phase 1 — Logo (0s to 2s)
- Background: `#0D0F12`
- Isotipo fades in centered, subtle scale 0.95 -> 1.0
- Nothing else on screen

### Phase 2 — Name (2s to 3s)
- "REMO" appears below isotipo with letter-spacing, weight 600, fade-in
- Centered: isotipo + name

### Phase 3 — Transition to login (3s onward)
- Logo+name block slides up to top third (~300ms ease-out)
- Login form fades in below
- Background transitions from dark to app theme color (light/dark per user preference)
- Single page, no navigation event

### Skip condition
- If user already has an active session, skip splash entirely and redirect to role-appropriate dashboard

## Login Form (final state)

- Logo small + "REMO" at top, centered
- Form centered, max-width ~380px
- Fields: email, password
- Primary button: "Ingresar" / "Sign in"
- Link: forgot password
- Separator "o" / "or"
- Ghost button: magic link
- Demo role selector (kept for now)
- Ghost button: create demo account
- Link to tracking for drivers
- Status message area for errors/success
- No side panel — clean centered layout
- Respects existing i18n (ES/EN)

## Routing Changes

| Route | Before | After |
|-------|--------|-------|
| `/` | Landing (marketing) | Splash + Login |
| `/about` | (none) | Landing marketing (moved here) |
| `/login` | Login page | Redirect to `/` |
| All others | No change | No change |

## Design Constraints

- Minimal premium with character — not generic AI aesthetic
- Animations: subtle, intentional, with weight. No bounce, no rotate, no glow.
- Must work on mobile (the user is testing from phone)
- Respect existing dark/light theme system
- Keep existing auth logic (useAuth, register, roleHome)
- i18n support maintained (ES/EN)

## Files Affected

- `web/src/App.tsx` — route changes
- `web/src/pages/Landing.tsx` — rename/move to About, create new splash+login page
- `web/src/pages/Login.tsx` — logic reused in new splash page, old file becomes redirect
- `web/src/styles.css` — new splash/login styles, remove old landing-specific styles if unused
- New: SVG logo component or inline
