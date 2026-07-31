# Vehículo y compatibilidad — diseño (sub-proyecto 1)

Fecha: 2026-07-29 · Estado: aprobado, listo para plan de implementación.

## Contexto

Primer sub-proyecto por construir del roadmap de Remo, después del núcleo de dominio ya hecho
(`Plate`, `ServiceStatus`, `TowType`, rebanada vertical de `Service`). Introduce el vehículo y la
**lógica de compatibilidad** (`required_tow_types`), que después consume el motor de matching.

## Objetivo

Que un alta de servicio describa el vehículo, y que el sistema **derive** qué equipos de remolque
sirven para ese auto. Rebanada vertical completa: dominio + persistencia + API + tests.

## Alcance

**Dentro:** entidad `Vehicle` (atributos crudos), enums de atributos, derivación pura de
`required_tow_types` y `capabilities_needed`, upsert de vehículo por patente, `Service` referenciando
`Vehicle`, endpoints existentes actualizados, tests.

**Fuera:** `AccessConstraint` (es del incidente/lugar, no del vehículo — §2.4); `Winch` y demás
capacidades disparadas por la **condición del incidente**; endpoints propios de vehículo; matching;
transacciones.

## Decisiones tomadas

1. **Rebanada vertical** (no solo dominio): vehículo persistido, `Service` lo referencia, endpoint.
2. **Upsert inline por patente**: `POST /services` crea/actualiza el `Vehicle` (buscándolo por
   patente) y crea el `Service` en una sola llamada. El vehículo igual tiene su tabla e `id`.
3. **Derivación pura on-read**: se guardan solo atributos crudos; los sets se derivan con funciones
   puras cada vez. Única fuente de verdad, sin desincronización.
4. **`service.plate` se elimina**: la patente vive solo en `vehicle`; la lectura hace JOIN.
5. **MVP secuencial** (sin transacción): upsert vehículo, luego insert servicio. Un vehículo
   huérfano ante fallo del insert es inocuo (el vehículo es reutilizable).

## Sección 1 — Dominio

Enums nuevos en `enums/` (patrón `*_enum.rs`, con `as_str`/`TryFrom<String>` como `ServiceStatus`):

```
VehicleClass  → Car · Motorcycle · HeavyVehicle        (PBT > 3500 kg)
FuelType      → Combustion · Electric · PluginHybrid
Drivetrain    → Fwd · Rwd · Awd                         (Awd cubre 4x4)
Transmission  → Manual · Automatic
```

`Vehicle` (value object en `models/vehicle_models.rs`): `plate: Plate`, `class`, `fuel`,
`drivetrain`, `transmission`, `low_clearance: bool`. Métodos puros que devuelven `BTreeSet`
(determinista):

`required_tow_types()` — evaluado por prioridad (§2.3):

| Condición | Resultado |
|---|---|
| `class == Motorcycle` | `{Motorcycle}` |
| `class == HeavyVehicle` | `{HeavyDuty}` |
| `fuel ∈ {Electric, PluginHybrid}` | `{Flatbed}` |
| `drivetrain == Awd` | `{Flatbed}` |
| `transmission == Automatic` | `{Flatbed}` ⚠️ |
| resto (manual, Fwd/Rwd, combustión, `Car`) | `{Flatbed, WheelLift}` |

`capabilities_needed()` (ortogonal, §2.2): `Electric/PluginHybrid → EvCertified` ·
`low_clearance → LowClearanceRamps` · `HeavyVehicle → HeavyLoad`.

**Invariante (§11.8):** `required_tow_types` nunca vacío — garantizado por construcción.

**A validar con un grúero real (§2.3 ya lo marca):** el `Automatic → {Flatbed}` es la elección
conservadora; el §2.3 permitiría `WheelLift` levantando *solo el eje motriz*, dato que hoy no se
modela.

## Sección 2 — Persistencia

Tabla `vehicle`:

```
id            uuid PK
plate         text NOT NULL UNIQUE          ← clave del upsert (ON CONFLICT)
class         text NOT NULL                 ← enums como texto canónico
fuel          text NOT NULL
drivetrain    text NOT NULL
transmission  text NOT NULL
low_clearance boolean NOT NULL
dttm_created  timestamptz NOT NULL DEFAULT now()
dttm_updated  timestamptz NOT NULL DEFAULT now()
```

`required_tow_types`/`capabilities_needed` **no** son columnas (derivadas).

Cambio en `service`: `+ vehicle_id uuid NOT NULL REFERENCES vehicle(id)` con índice; se **elimina**
`service.plate`.

Migración `0002_create_vehicle.sql`: crea `vehicle`, `TRUNCATE service` (dato de prueba descartable
de dev), agrega la FK `NOT NULL` y borra `service.plate`.

## Sección 3 — API / DTO + flujo

Sin endpoints nuevos; cambian los dos existentes.

- `POST /api/v1/services` — `CreateServiceRequest { plate, class, fuel, drivetrain, transmission,
  low_clearance }`.
- `GET /api/v1/services/:id` — respuesta con vehículo + sets derivados.

DTOs de respuesta:

```
VehicleResponse { plate, class, fuel, drivetrain, transmission, low_clearance,
                  required_tow_types: [...], capabilities_needed: [...] }   ← derivados en From<Vehicle>
ServiceResponse { id, status, dttm_created, dttm_updated, vehicle: VehicleResponse }
```

Flujo de `create_service`: (1) `Plate::parse` guard; (2) parseo de enums de atributos (inválido →
`BadRequest`); (3) `vehicle_repo.upsert(new_vehicle)`; (4) `service_repo.create(vehicle.id)`; (5)
mapeo → `ServiceResponse`.

Repositorios: `VehicleRepository` nuevo (trait + `PgVehicleRepository` + `DynVehicleRepository`) con
`upsert(&NewVehicle) → Vehicle` (`INSERT … ON CONFLICT (plate) DO UPDATE`). `ServiceRepository`:
`create(vehicle_id)`; `find_by_id` hace JOIN a `vehicle` y devuelve un read model `ServiceWithVehicle`.

## Sección 4 — Testing (CONVENCIONES §4.2)

- **Dominio (lo más importante):** `#[rstest]` table-driven sobre `required_tow_types()` — una
  `#[case]` por fila de la matriz §2.3, assert del set exacto. Idem `capabilities_needed()`.
  Invariante “nunca vacío” con un caso que barre variantes. Enums: roundtrip `as_str`/`parse`.
- **DTO/mapeo:** `From<Vehicle>` produce los sets correctos; `ServiceResponse` anida el vehículo.
- **Services (`mockall`):** alta válida (upsert + create llamados, respuesta con sets); patente
  inválida → `BadRequest` sin repos; enum inválido → `BadRequest` sin repos.
- **Controller:** handlers con mock service → 201 / 400 / 404.
- **Integración (`tower::oneshot` + repos fake):** POST con vehículo eléctrico AWD → 201 y
  `required_tow_types == ["flatbed"]`; GET por id → igual; patente inválida → 400.

El SQL real (`ON CONFLICT`, JOIN) se prueba contra Postgres al correrlo, como con `Service`.

## Archivos afectados

Nuevos: `enums/vehicle_class_enum.rs`, `fuel_type_enum.rs`, `drivetrain_enum.rs`,
`transmission_enum.rs`; `models/vehicle_models.rs`; `dtos/vehicle_dto.rs`;
`repositories/vehicle_repository.rs`; `migrations/0002_create_vehicle.sql`.
Modificados: `dtos/service_dto.rs` (request + response anidando vehículo), `models/service_models.rs`
(`plate` → `vehicle_id`), `repositories/service_repository.rs` (create + join), `services/service_service.rs`
(flujo), `core/wiring.rs` (inyectar `VehicleRepository`), `tests/service_it.rs`, más los `mod.rs`.

## Decisiones abiertas

- `Automatic → {Flatbed}` vs `{Flatbed, WheelLift}` — a validar con un grúero.
- Caracteres ambiguos de patente (heredado de §13, no de este sub-proyecto).

<!-- End of File -->
