# ESTADO — sesión 2026-07-31

> Snapshot de dónde quedamos. Para el contexto completo del proyecto ver `HANDOFF.md`.

## Qué se hizo hoy

1. **Setup en esta máquina:**
   - PostgreSQL 17 en **puerto 5434** (no 5432). Base `remo`, rol `remo` creados.
   - `lc_messages = 'C'` configurado. Migraciones `0001`–`0008` aplicadas.
   - `.env` apunta a `localhost:5434`. `cargo test` verde (171 tests).
   - `git init` ya hecho; branch `feat/matching-candidatos`.

2. **Matching implementado (backend):** endpoint `GET /api/v1/dispatches/{id}/candidates`
   - Rebanada vertical completa: `CandidateResponse` DTO, `MatchingService` (filtro por
     tipo + capacidades, ranking por ETA haversine), controller, wiring, test de integración.
   - **171 tests**, clippy limpio, fmt limpio.
   - Probado end-to-end contra Postgres real con 4 grúas: filtra correctamente y rankea
     por ETA (la más cercana primero).

3. **Frontend — candidatos cableados:**
   - `fetchCandidates(id)` agregado a `web/src/api.ts`.
   - Después de crear un despacho en `/request`, se llama automáticamente al endpoint de
     candidatos y se muestra la tabla de grúas disponibles con su ETA.
   - La grúa más rápida aparece primero, con ETA en ámbar.

4. **Frontend — mapa de ubicación:**
   - Reemplazados los inputs manuales de lat/lon por **botón "Usar mi ubicación"** (GPS del
     navegador) + **mapa interactivo clickeable** (Leaflet/OpenStreetMap).
   - El usuario toca el mapa o usa GPS; las coordenadas se actualizan automáticamente.
   - Dependencia nueva: `leaflet` + `react-leaflet@4`.

## Estado actual

| Parte | Estado |
|---|---|
| Backend Rust (`src/`, `migrations/`) | verde (171 tests + clippy) |
| Matching endpoint | **implementado y probado** |
| Front `web/` | Login + Pedir grúa + candidatos + mapa GPS, todo conectado al backend |
| Repo git | branch `feat/matching-candidatos` |
| Postgres local | puerto **5434**, base `remo`, migraciones al día |

## Cómo levantar todo

```bash
# terminal 1 — backend
cargo run                      # queda en http://127.0.0.1:8080

# terminal 2 — front
cd web && npm install && npm run dev    # http://localhost:5173 (o 5174)
```

Postgres ya debería estar corriendo como servicio (`postgresql-x64-17`, puerto 5434).
Si no arranca: abrir Servicios (Win+R → services.msc) e iniciar `postgresql-x64-17`.

## Cómo probar end-to-end

1. Ir a `/login` → **"Crear cuenta demo"**
2. Te redirige a `/request` → usá **"Usar mi ubicación"** o tocá el mapa
3. Hacé click en **"Pedir grúa"**
4. Abajo del despacho aparecen las grúas compatibles rankeadas por ETA
5. Si no hay grúas registradas, registrá una desde terminal:
   ```bash
   TOKEN=$(curl -s -X POST http://127.0.0.1:8080/api/v1/auth/login \
     -H "Content-Type: application/json" \
     -d '{"email":"admin@remo.test","password":"admin1234"}' | grep -o '"token":"[^"]*"' | cut -d'"' -f4)
   curl -X POST http://127.0.0.1:8080/api/v1/tow-units \
     -H "Content-Type: application/json" \
     -H "Authorization: Bearer $TOKEN" \
     -d '{"plate":"GRU001","tow_type":"flatbed","capabilities":["ev_certified"],"lat":-34.61,"lon":-58.38}'
   ```

## Qué sigue

1. **Vistas por rol:** el front muestra las pantallas según el rol del usuario logueado.
   - `driver` (usuario varado) → Pedir grúa + tracking
   - `tow_operator` (grúero) → Sus despachos asignados, navegar al incidente
   - `dispatcher` (operador central) → Consola de operaciones, asignar grúas, ver todo
   - `workshop` (taller, futuro) → Recepciones, estado del vehículo
   - El backend ya tiene roles en `user_role`; falta que el front lea el rol del JWT
     y filtre rutas/navbar según quién sos.
2. **Cablear la Consola** — falta endpoint `GET /dispatches` (listar despachos).
3. **Tracking en vivo** (SSE) es Fase 3.

## Datos de esta máquina

- PostgreSQL 17 en **puerto 5434** (no 5432)
- `.env`: `DATABASE_URL=postgres://remo:2060@localhost:5434/remo`
- `JWT_SECRET=dev-secret-cambialo-en-produccion-1234567890`
- psql: `"C:\Program Files\PostgreSQL\17\bin\psql.exe" -U remo -h localhost -p 5434 -d remo`

## Decisiones cerradas (no re-litigar)

- Acento ámbar, casi monocromo, temas claro/oscuro. Sin look "de IA".
- Front en React + TS en `web/`.
- Matching: filtro duro tipo+capacidades, ranking por ETA haversine (placeholder para OSRM).
- Ubicación: botón GPS + mapa clickeable (Leaflet/OSM), no inputs manuales de lat/lon.

<!-- End of File -->
