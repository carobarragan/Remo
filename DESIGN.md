# Design System — Remo

## Product Context
- **What this is:** Sistema de despacho de gruas y asistencia vial en tiempo real
- **Who it's for:** Despachadores, gruistas, operadores de flota
- **Space/industry:** Fleet management / roadside assistance
- **Project type:** Web app (dashboard operativo + login cinematico)

## Memorable Thing
"Esto no parece software de gruas." Un centro de control nocturno donde los datos son protagonistas, con la confianza visual de una marca premium.

## Aesthetic Direction
- **Direction:** Industrial/Utilitarian + Luxury/Refined
- **Decoration level:** Intentional — sin ornamento gratuito. La textura viene de grids sutiles, bordes 1px, y la luz que emiten los datos en vivo sobre fondo negro. El 3D es la decoracion.
- **Mood:** Mission control disenado por alguien que entiende de lujo. Oscuro, preciso, vivo.
- **Reference sites:** velaarmon.com (tipografia como arquitectura, numeros gigantes, negro absoluto, movimiento cinematico)

## Typography
- **Display/Hero:** `Syne` (weight 700-800) — geometrica con caracter, no la usa nadie en el rubro. Para KPIs gigantes y titulares con presencia.
- **Body:** `DM Sans` (weight 400-600) — limpia, legible a tamanos chicos. No es Inter/Roboto.
- **UI/Labels:** `Geist Mono` o `DM Sans` segun contexto
- **Data/Tables:** `Geist Mono` (tabular-nums nativo) — metricas, IDs, timestamps. Mono sobre fondo oscuro = terminal de control.
- **Code:** `JetBrains Mono`
- **Loading:** Google Fonts (`family=Syne:wght@400;500;600;700;800&family=DM+Sans:wght@400;500;600;700&family=Geist+Mono:wght@400;500;600;700`)
- **Scale:**
  - xs: 11px (mono labels)
  - sm: 13px (secondary text, table rows)
  - base: 15px (body)
  - lg: 16px (body emphasis)
  - xl: 18px (section titles)
  - 2xl: 28px (page headings)
  - 3xl: 36px (stat values)
  - 4xl: 42px (section headings)
  - 5xl: 56px (hero display)
  - 6xl: 64px (KPI numbers — "numeros como arquitectura")

## Color
- **Approach:** Restrained — un solo accent (ambar calido) contra negros profundos. El color es escaso y por eso poderoso cuando aparece.

### Dark mode (primary)
| Token | Hex | Usage |
|-------|-----|-------|
| `--void` | `#050507` | Fondo principal, negro absoluto |
| `--surface` | `#0D0F14` | Tarjetas, paneles, sidebar |
| `--surface-2` | `#151820` | Elevacion secundaria |
| `--surface-3` | `#1C1F2A` | Elevacion terciaria |
| `--ink` | `#E8E9E4` | Texto principal |
| `--ink-secondary` | `#A0A4AD` | Texto secundario |
| `--muted` | `#6B7280` | Texto terciario, placeholders |
| `--faint` | `#3A3F4B` | Bordes sutiles, separadores |
| `--border` | `#1E2130` | Bordes de tarjetas |
| `--accent` | `#D4890A` | Ambar — el pulso de Remo |
| `--accent-hi` | `#F5A623` | Ambar brillante — estados activos, datos en vivo |
| `--accent-glow` | `rgba(245,166,35,0.12)` | Glow sutil (hover, fondo) |
| `--accent-glow-strong` | `rgba(245,166,35,0.25)` | Glow fuerte (focus, active) |
| `--ok` | `#34D399` | Exito — despacho completado, en ruta |
| `--ok-dim` | `rgba(52,211,153,0.12)` | Background de badge/alert ok |
| `--warn` | `#FBBF24` | Atencion — en progreso, esperando |
| `--warn-dim` | `rgba(251,191,36,0.12)` | Background de badge/alert warn |
| `--bad` | `#F87171` | Error — cancelado, sin asignar, urgente |
| `--bad-dim` | `rgba(248,113,113,0.12)` | Background de badge/alert bad |

### Light mode (secondary)
| Token | Hex |
|-------|-----|
| `--void` | `#F7F7F5` |
| `--surface` | `#FFFFFF` |
| `--surface-2` | `#EDEDEA` |
| `--surface-3` | `#E3E3DF` |
| `--ink` | `#111318` |
| `--ink-secondary` | `#4B4F58` |
| `--muted` | `#6B7280` |
| `--faint` | `#C8CAD0` |
| `--border` | `#DDDEE2` |
| `--accent` | `#B5720A` |
| `--accent-hi` | `#D4890A` |
| `--ok` | `#059669` |
| `--warn` | `#D97706` |
| `--bad` | `#DC2626` |

## Spacing
- **Base unit:** 8px
- **Density:** Comfortable — el dashboard es denso en datos pero cada elemento respira
- **Scale:** 4 / 8 / 12 / 16 / 24 / 32 / 48 / 64 / 96

## Layout
- **Approach:** Hybrid — dashboard operativo en grid disciplinado, splash/login en modo cinematico editorial
- **Grid:** Sidebar 220px + main area fluida. Stats en 4 columnas, 2 en mobile
- **Max content width:** 1400px
- **Border radius:** 0px everywhere. Sin bordes redondeados. Sharp, preciso, tecnico. Excepto badges de estado (full radius) y dots del mapa (circular).

## Motion
- **Approach:** Expressive (estrategico) — el movimiento esta donde importa, no en todos lados
- **Stack:** `framer-motion` para animaciones React + `@react-three/fiber` + `@react-three/drei` para escenas 3D
- **Easing:** `cubic-bezier(0.16, 1, 0.3, 1)` (snappy con desaceleracion suave) para todo
- **Duration:**
  - micro: 100ms (hover, active)
  - short: 200-250ms (fade, badge changes)
  - medium: 300-500ms (view transitions, scroll reveal)
  - long: 800-1500ms (counter animations, page enter)
  - cinematic: 2000-3000ms (intro, login 3D scene)

### Donde SI va movimiento
| Zona | Que se anima | Como |
|------|-------------|------|
| Splash/Login | Escena 3D de particulas (red de gruas), logo emerge del vacio | Three.js + react-three/fiber, 200 particulas ambar/verde, responde al mouse |
| Dashboard hero | Stat card activa pulsa con glow ambar | framer-motion, box-shadow animate 3s infinite |
| Mapa | Vehiculos se mueven por rutas, glow zones respiran, anillo de "nuevo despacho" | CSS animations + framer-motion |
| Numeros/KPIs | Counters animan de 0 al valor con easing cubico | framer-motion useMotionValue + animate |
| Scroll | Secciones aparecen con fade+translateY(40px) al entrar al viewport | framer-motion whileInView |
| Hover tarjetas | Glow ambar sigue el cursor, translateY(-2px), border-color accent | framer-motion + CSS custom properties |
| Transiciones | Zoom suave entre vistas (mapa -> detalle -> mapa) | framer-motion AnimatePresence + layout |
| Alertas | Entran con translateX(-10px) -> 0 escalonadas | framer-motion staggerChildren |
| Botones | scale(0.96) al presionar, glow en hover | framer-motion whileTap + whileHover |

### Donde NO va movimiento
- Formularios de carga de datos
- Listas y tablas operativas (salvo hover row sutil)
- Cualquier flujo que el usuario necesite completar rapido
- Nunca bloquear la interaccion con una animacion

## Components

### Buttons
- **Primary:** background accent, color negro. Hover: accent-hi + box-shadow glow. Active: scale 0.96.
- **Secondary:** transparent, border faint. Hover: border accent, color accent-hi, glow sutil.
- **Ghost:** transparent, color muted. Hover: color ink.
- **Danger:** background bad-dim, color bad. Hover: border bad.
- Sin border-radius. Sharp edges.

### Badges (status)
- Dot circular 6px + texto mono 11px. Background semantico dim.
- OK (verde): en ruta, completado
- Warn (amarillo): esperando, en progreso. Dot pulsa (animation pulse 2s).
- Bad (rojo): cancelado, sin asignar, error. Dot pulsa (1.5s).

### Alerts
- Border-left 2px semantico. Background semantico dim. Texto color semantico.
- Entran escalonadas con delay 0/0.15s/0.3s.

### Inputs
- Background void, border border. Focus: border accent + glow.
- Label: mono 11px uppercase, color muted.
- Sin border-radius.

### Cards (stat/dispatch)
- Background surface, border 1px border.
- Hover: border accent, box-shadow glow.
- Highlight (active): glow animation 3s infinite.

## Anti-patterns (nunca usar)
- Gradientes violeta/purpura
- Glassmorphism / frosted glass
- Grid de 3 columnas con iconos en circulos de colores
- Todo centrado con spacing uniforme
- Border-radius redondeado bubbly en todos los elementos
- Botones con gradiente
- Blobs decorativos
- Stock photos genericas
- system-ui como font principal
- Inter, Roboto, Poppins, Montserrat, Space Grotesk

## Decisions Log
| Date | Decision | Rationale |
|------|----------|-----------|
| 2026-08-19 | Dark-first con negro absoluto (#050507) | Diferenciacion: cada app de gruas usa gris claro o azul corporativo. El negro dice "centro de comando, no CRM generico". OLED-friendly. |
| 2026-08-19 | Ambar como unico accent | Continuidad con el naranja existente de Remo, refinado a ambar para el tono premium. Escaso = poderoso. |
| 2026-08-19 | 3D estrategico solo en login y mapa | El movimiento impresiona en el primer contacto y en la herramienta central (mapa), pero no interfiere con la operacion diaria. |
| 2026-08-19 | Syne como display font | Ya estaba en el proyecto, es distintiva y geometrica. Ningun competidor la usa. Los numeros en Syne 800 a 64px son un statement visual. |
| 2026-08-19 | Border-radius 0px | Sharp = tecnico, preciso, serio. Contrasta con la tendencia AI de redondear todo. |
| 2026-08-19 | framer-motion + react-three/fiber | framer-motion es el estandar React para animaciones declarativas. react-three/fiber integra Three.js en el arbol de componentes React. |
| 2026-08-19 | Numeros como arquitectura visual | Inspirado en Vela Armon: KPIs en 64px ocupando espacio real, no escondidos en tarjetas chicas. El dato importante se ve desde 2 metros. |
