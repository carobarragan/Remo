# ESTADO — sesión 2026-07-30 (para retomar mañana)

> Snapshot de dónde quedamos y qué sigue. Para el contexto completo del proyecto ver
> `HANDOFF.md`. Mañana esto se pasa a la otra máquina.

## Qué se hizo hoy

1. **Backend — ubicación de incidente en dispatch:** se completó `incident_lat`/`incident_lon`
   (DTO, modelo, repositorio, fakes de tests) y se agregó **validación de rango WGS84** en
   `create_dispatch` (con test). Todo verde: `cargo test` + clippy limpio.
2. **Backend — matching:** se escribió el **spec** y el **plan de implementación** del primer
   slice (read-only `GET /dispatches/{id}/candidates`). Plan **listo, sin ejecutar todavía**.
   → `docs/superpowers/plans/2026-07-30-matching-candidatos.md`
3. **Frontend nuevo en `web/`** (Vite + React + TypeScript), su propia carpeta como `migrations/`:
   - 5 pantallas: Landing, Login, Consola (operaciones + balance), Tracking (mapa en vivo), y
     **Pedir grúa** (formulario).
   - Diseño minimalista "consola operativa suiza": casi monocromo + acento **ámbar** (decisión
     cerrada), temas claro/oscuro con toggle, bilingüe ES/EN con contexto.
   - **Login y Pedir grúa CABLEADOS al backend real** (vía proxy de Vite `/api` → `:8080`).
   - Compila y buildea limpio (`npm run build` OK).
   - Mockups HTML de referencia en `web/mockups/` (enlazados entre sí).
   - Artifacts (previews online): landing / login / console / tracking.

## Estado actual

| Parte | Estado |
|---|---|
| Backend Rust (`src/`, `migrations/`) | verde (tests + clippy) |
| Migración `0008` (incident lat/lon) | escrita; **falta aplicarla al Postgres local** |
| Plan matching | listo para ejecutar (subagent-driven; requiere `git init`) |
| Front `web/` | compila/buildea; Login + Pedir grúa conectados al back |
| Repo git | **todavía NO inicializado** |

## Cómo probar el front CONECTADO al backend (lo primero a hacer mañana)

Necesitás Postgres corriendo, `.env` (DATABASE_URL + JWT_SECRET) y migraciones `0001`–`0008`
aplicadas (incluida la `0008`, que hoy quedó pendiente).

```bash
# terminal 1 — backend
cargo run                      # queda en http://127.0.0.1:8080

# terminal 2 — front
cd web && npm install && npm run dev    # http://localhost:5173
```

Flujo end-to-end en el navegador:
1. Ir a `/login` → botón **"Crear cuenta demo"** (registra `admin@remo.test` como `dispatcher`
   y loguea). Deja el token en `localStorage`.
2. Te redirige a `/request` (**Pedir una grúa**). Con el vehículo por defecto (EV AWD) apretá
   **"Pedir grúa"** → el backend responde y la pantalla muestra la **compatibilidad derivada**
   (`required_tow_types: [flatbed]`, `capabilities_needed: [ev_certified]`). Eso es dominio real.
3. Probá otras combinaciones (nafta/fwd/manual → flatbed + wheel_lift; heavy_vehicle → heavy_duty).

El proxy de Vite evita CORS; no hay que tocar el backend. Config en `web/vite.config.ts`.

## Qué sigue — prioridad para mañana

1. **Aplicar la migración `0008`** al Postgres local (idempotente):
   `psql -U remo -h localhost -d remo -f migrations/0008_dispatch_incident_location.sql`
2. **Probar el front conectado** (flujo de arriba) y confirmar que anda end-to-end.
3. **Ejecutar el plan del matching** (backend): `git init` + branch `feat/matching-candidatos`,
   luego correr `superpowers:subagent-driven-development` sobre
   `docs/superpowers/plans/2026-07-30-matching-candidatos.md` (5 tasks).
4. **(Opcional) Seguir cableando el front** cuando existan más endpoints:
   - No hay **listar despachos** todavía → la Consola sigue en mock hasta agregar ese endpoint.
   - `GET /dispatches/{id}/candidates` (matching) → una vez implementado, cablear una vista que
     muestre los candidatos rankeados.
   - Tracking en vivo (SSE) es Fase 3.

## Decisiones cerradas hoy (no re-litigar)

- **Acento ámbar** definitivo (baliza/grúa); casi monocromo; dos temas claro/oscuro. Nada de
  look "de IA" (sin gradientes violeta, glassmorphism, emojis decorativos, cards flotando).
- **Front en React + TS** en `web/` (no HTML; el HTML fue solo para los mockups/artifacts).
- Costo/contable de la consola se modela como **dato** (el análisis §4 dejó "Pagos" fuera).

## Gotchas a recordar

- El repo aún no es git → el flujo subagent-driven del matching necesita `git init` primero.
- `.env` NO viaja (gitignored): recrearlo en la otra máquina.
- `web/node_modules` y `web/dist` no viajan: `npm install` en la otra máquina.
- Migraciones como rol `remo` (o `ALTER TABLE ... OWNER TO remo`).

<!-- End of File -->
