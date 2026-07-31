# HANDOFF — Remo

> Contexto para retomar el proyecto en otra máquina (la memoria de Claude NO viaja con el repo,
> por eso todo lo esencial está acá). Última actualización: 2026-07-30.

Remo es un backend **Rust/Axum** de despacho de grúas / asistencia vial (proyecto de portfolio;
mercado de referencia AMBA, Argentina). El objetivo real del proyecto es la **infra** (Terraform,
OSRM, observabilidad); el dominio de grúas es la excusa.

## Leer primero
- `docs/ANALISIS.md` — diseño, decisiones y fases del sistema.
- `docs/CONVENCIONES.md` — arquitectura y estilo de código (seguir al pie de la letra).
- `docs/superpowers/specs/2026-07-30-matching-candidatos-design.md` — spec aprobado del matching.
- `docs/superpowers/plans/2026-07-30-matching-candidatos.md` — plan de implementación **listo**.

## Convenciones NO negociables (además de CONVENCIONES.md)
- Capas `controllers → services → repositories`, DI por trait
  (`#[cfg_attr(test, mockall::automock)]` + `pub type DynX = Arc<dyn ...>`). `AppError` central.
  SQLx encapsulado en `utils/db_query.rs` (`QueryExecutor` + `Args`).
- Código y sus doc comments **en inglés**; los docs de `docs/` en español.
- Doc comments (`///` y `//!`) a **máximo 2 líneas** (las secciones `# Errors` no cuentan).
- **Sin operador `?`**: propagar con `match` explícito. **Sin `if/else`** para branching: `match` / iteradores.
- Cada `.rs` abre con dos `//!` (ruta + descripción) y cierra con `// End of File`.
- Archivos: `{entity}_{domain}[_qualifier]_{type}.rs`.
- Tests `when_..._should_...`, con doc Scenario/Expectation, constantes `STUB_*`, helpers `make_*`.
- `cargo clippy --all-targets -- -D warnings` y `cargo fmt --all -- --check` verdes.
  `.unwrap()`/`.expect()` solo en tests. **No** hay `clippy::pedantic`.

## Base de datos (local)
- **PostgreSQL 17 nativo en Windows** (servicio `postgresql-x64-17`, `localhost:5432`), NO Docker.
  `psql` en `C:\Program Files\PostgreSQL\17\bin`. `DATABASE_URL` va en `.env` (gitignored):
  base `remo`, rol `remo`, superusuario `postgres`. **`.env` no viaja — recrearlo** (incluye `JWT_SECRET`).
- Correr migraciones como rol `remo` (o `ALTER TABLE <t> OWNER TO remo` si las corrió `postgres`,
  si no da `permission denied` 42501). `lc_messages` se fija a nivel base (no per-conexión).
- **PENDIENTE:** aplicar `migrations/0008_dispatch_incident_location.sql` al Postgres local
  (agrega `incident_lat`/`incident_lon` a `dispatch`; idempotente, columnas nullable). Los tests
  usan fakes, no tocan la base.

## Estado por parte

| Parte | Dónde | Estado |
|---|---|---|
| Backend Rust | `src/`, `migrations/` | verde (`cargo test`: ~150 lib + IT; clippy limpio) |
| Ubicación de incidente | dispatch (DTO/modelo/repo/validación de rango) | completo y verde |
| Plan matching | `docs/superpowers/plans/2026-07-30-matching-candidatos.md` | **listo para ejecutar** |
| Front React | `web/` | compila y buildea; `npm run dev` para verlo |
| Mockups HTML | `web/mockups/` | referencia visual (4 vistas enlazadas) |

## Próximo paso: ejecutar el plan del matching
Slice read-only: `GET /api/v1/dispatches/{id}/candidates` — filtra tow units por compatibilidad
(tow_type + capabilities) y las ordena por ETA (`RouteEngine` haversine placeholder, ya existe).
5 tasks (DTO `CandidateResponse` → `MatchingService` → controller/rutas → wiring/main → test de
integración). Ejecutar con la skill `superpowers:subagent-driven-development`.

**IMPORTANTE:** el repo **todavía NO es git**. El flujo subagent-driven necesita git para los
review packages (`git diff`) y aislamiento. Primer paso: `git init`, commit del estado actual
(que está verde) y una branch `feat/matching-candidatos`; recién ahí ejecutar el plan.

## Frontend (`web/`) — su propia carpeta, como `migrations/`
Vite + React + TypeScript. Componentes + hooks/estado, contexto i18n (ES/EN), toggle de tema
(claro/oscuro), datos mock tipados al dominio, y el mapa de tracking como componente canvas.

```bash
cd web
npm install
npm run dev        # http://localhost:5173
```

Rutas: `/` Landing · `/login` Ingresar · `/request` **Pedir una grúa** · `/console` Consola de
operaciones + balance · `/tracking` Seguimiento en vivo (conductor).
`node_modules/` y `dist/` están gitignoreados (se regeneran con `npm install`).

**Conectado al backend:** `/login` y `/request` ya pegan a la API real (`src/api.ts`), vía el
**proxy de Vite** (`/api` → `http://127.0.0.1:8080`, en `vite.config.ts`) para evitar CORS. Ver
`ESTADO.md` para el flujo de prueba end-to-end. La Consola y el Tracking siguen con datos mock
(faltan endpoints de listado / matching / streaming). Correr backend (`cargo run`) + front
(`npm run dev`) en paralelo.

**Diseño (preferencia del usuario):** minimalista, muy profesional, **lejos del look "de IA"**
(nada de gradientes violeta/índigo, glassmorphism, emojis decorativos, sombras exageradas, bordes
muy redondeados, cards flotando). Estilo actual = tipográfico suizo / consola operativa:
casi monocromo + un solo acento **ámbar** (baliza) usado con mucha moderación, hairlines finos,
grilla firme. Ambos temas claro/oscuro. Cargar la skill `artifact-design` antes de tocar estética.

**Sobre el front en el roadmap:** no tiene fase propia; el front "real" cobra sentido en Fase 3
(simulador + tracking SSE, cuando hay algo en vivo que mirar). Lo de ahora es un adelanto visual.
El costo/contable de la consola se modela como **dato** (el análisis §4 dejó "Pagos" fuera de alcance).

## Al llegar a la otra máquina
1. `cargo test` (confirmar que el backend sigue verde).
2. Recrear `.env` (DATABASE_URL con base/rol `remo`, `JWT_SECRET`).
3. Aplicar `migrations/0008_...` al Postgres local.
4. `cd web && npm install && npm run dev` para ver el front.
5. Para el matching: `git init` + branch, luego ejecutar el plan con subagent-driven-development.

<!-- End of File -->
