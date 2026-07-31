# Vehículo y compatibilidad — Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Que el alta de un servicio describa el vehículo y el sistema derive qué equipos de remolque sirven (`required_tow_types`), con rebanada vertical completa (dominio + persistencia + API + tests).

**Architecture:** Atributos crudos del vehículo se persisten; `required_tow_types` y `capabilities_needed` se **derivan** con funciones puras on-read. `POST /services` hace **upsert del vehículo por patente** e inserta el servicio (secuencial, sin transacción). La lectura compone dos consultas (servicio + vehículo), sin JOIN.

**Tech Stack:** Rust 2024, Axum 0.7, SQLx 0.8 (Postgres) vía `QueryExecutor`, `async-trait`, `mockall`, `rstest`, `utoipa`, `thiserror`, `tracing`.

## Global Constraints

- Edition 2024. Todo el código y su doc en **inglés**; los docs de `docs/` en español.
- **Sin `?`**: propagación de errores con `match` explícito. **Sin `if/else`** para branching: usar `match` / iteradores.
- **Doc comments ≤ 2 líneas** (las secciones `# Errors` no cuentan). Todo `.rs` abre con dos `//!` (ruta + descripción) y cierra con `// End of File`.
- Nombres de archivo: `{entity}_{domain}[_qualifier]_{type}.rs`.
- `cargo clippy --all-targets -- -D warnings` y `cargo fmt --all -- --check` deben quedar verdes. `.unwrap()`/`.expect()` solo en tests.
- Enums persistidos: patrón `as_str()` + `TryFrom<String>` (como `ServiceStatus`). SQLx decodifica con `#[sqlx(try_from = "String")]`.
- DTOs response: `Serialize, ToSchema`. DTOs request: `Deserialize, ToSchema`. Rutas por constante `PATH_*`.
- Services: `#[cfg_attr(test, mockall::automock)]` sobre `#[async_trait]`, `pub type DynX = Arc<dyn XTrait + Send + Sync>`, log `info!` start/completed · `debug!` en sub-checks OK · `warn!` 4xx · `error!` (con `{e:?}`) 5xx, un `//` por paso. Repos: `#[instrument(skip(self))]`.
- **Base de datos:** las migraciones se aplican a mano contra el Postgres nativo `remo` (rol `remo`), y la **tabla debe quedar con owner `remo`** (`ALTER TABLE ... OWNER TO remo`). Ver `docs/... memory: remo-local-postgres-setup`.
- **Git:** el repo aún no está inicializado. Los pasos `git commit` son **opcionales**; corré `git init` primero si querés el flujo de commits, o saltealos.

---

### Task 1: Enums de atributos del vehículo

Crea los cinco enums nuevos. `VehicleClass`/`FuelType`/`Drivetrain`/`Transmission` se persisten (llevan `as_str` + `parse` + `TryFrom<String>`); `Capability` solo se deriva/serializa (lleva `as_str` + `Display`, como `TowType`).

**Files:**
- Create: `src/enums/vehicle_class_enum.rs`, `src/enums/fuel_type_enum.rs`, `src/enums/drivetrain_enum.rs`, `src/enums/transmission_enum.rs`, `src/enums/capability_enum.rs`
- Modify: `src/enums/mod.rs`

**Interfaces:**
- Produces: `VehicleClass { Car, Motorcycle, HeavyVehicle }`, `FuelType { Combustion, Electric, PluginHybrid }`, `Drivetrain { Fwd, Rwd, Awd }`, `Transmission { Manual, Automatic }` — cada uno con `fn as_str(self) -> &'static str`, `fn parse(&str) -> Result<Self, UnknownX>`, `impl TryFrom<String>`, `impl Display`. `Capability { Winch, LowClearanceRamps, EvCertified, HeavyLoad }` con `fn as_str(self) -> &'static str` + `Display`. Todos `#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]` (el `Ord` habilita `BTreeSet`).

Strings canónicos (snake_case):
```
VehicleClass  Car→"car"  Motorcycle→"motorcycle"  HeavyVehicle→"heavy_vehicle"
FuelType      Combustion→"combustion"  Electric→"electric"  PluginHybrid→"plugin_hybrid"
Drivetrain    Fwd→"fwd"  Rwd→"rwd"  Awd→"awd"
Transmission  Manual→"manual"  Automatic→"automatic"
Capability    Winch→"winch"  LowClearanceRamps→"low_clearance_ramps"  EvCertified→"ev_certified"  HeavyLoad→"heavy_load"
```

- [ ] **Step 1: Escribir el test que falla** (en `vehicle_class_enum.rs`; replicar el mismo patrón de test en cada archivo con sus variantes/strings)

```rust
// ─── Tests ───────────────────────────────────────────────────────────────────

/// Unit test cases
#[cfg(test)]
mod tests {
    use super::*;
    use rstest::rstest;

    /// Scenario:
    /// Each variant rendered to canonical text and parsed back
    /// Expectation:
    /// as_str matches the vocabulary and parse round-trips
    #[rstest]
    #[case(VehicleClass::Car, "car")]
    #[case(VehicleClass::Motorcycle, "motorcycle")]
    #[case(VehicleClass::HeavyVehicle, "heavy_vehicle")]
    fn when_round_tripping_class_should_preserve_variant(
        #[case] class: VehicleClass,
        #[case] text: &str,
    ) {
        assert_eq!(text, class.as_str());
        assert_eq!(Ok(class), VehicleClass::parse(text));
    }

    /// Scenario:
    /// Unknown text is parsed
    /// Expectation:
    /// Rejected with UnknownVehicleClass
    #[test]
    fn when_parsing_unknown_class_should_fail() {
        assert!(VehicleClass::parse("spaceship").is_err());
    }
}
```

- [ ] **Step 2: Correr el test y verificar que falla**

Run: `cargo test --lib enums::vehicle_class_enum 2>&1 | tail -5`
Expected: FAIL (no compila: `VehicleClass` no existe).

- [ ] **Step 3: Escribir el enum** (plantilla completa para `VehicleClass`; repetir para los otros cuatro con su tabla de variantes/strings de arriba)

```rust
//! src/enums/vehicle_class_enum.rs
//! Vehicle class: motorcycles and heavy vehicles need dedicated equipment. See docs/DOMINIO.md §2.

use std::fmt;

use thiserror::Error;

/// Broad class of vehicle, used to pick towing equipment.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum VehicleClass {
    /// Passenger car or light utility.
    Car,
    /// Motorcycle — needs a dedicated ramp/cradle.
    Motorcycle,
    /// Heavy vehicle (> 3500 kg GVW) — needs heavy-duty equipment.
    HeavyVehicle,
}

impl VehicleClass {
    /// Canonical snake_case form, stable across persistence and serialization.
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            VehicleClass::Car => "car",
            VehicleClass::Motorcycle => "motorcycle",
            VehicleClass::HeavyVehicle => "heavy_vehicle",
        }
    }

    /// Parses the canonical text form (inverse of [`as_str`](Self::as_str)).
    /// # Errors
    /// [`UnknownVehicleClass`] if the text matches no variant.
    pub fn parse(text: &str) -> Result<Self, UnknownVehicleClass> {
        match text {
            "car" => Ok(VehicleClass::Car),
            "motorcycle" => Ok(VehicleClass::Motorcycle),
            "heavy_vehicle" => Ok(VehicleClass::HeavyVehicle),
            other => Err(UnknownVehicleClass(other.to_string())),
        }
    }
}

impl fmt::Display for VehicleClass {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.as_str())
    }
}

/// Lets SQLx decode the text column straight into a [`VehicleClass`].
impl TryFrom<String> for VehicleClass {
    type Error = UnknownVehicleClass;
    fn try_from(text: String) -> Result<Self, Self::Error> {
        VehicleClass::parse(&text)
    }
}

/// A stored/received class string matched no known variant.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
#[error("`{0}` is not a known vehicle class")]
pub struct UnknownVehicleClass(pub String);
```

`Capability` es la excepción (no se persiste): solo `as_str` + `Display`, sin `parse`/`TryFrom`/error:
```rust
//! src/enums/capability_enum.rs
//! Unit capabilities, orthogonal to tow type (§2.2). Derived, not persisted here.

use std::fmt;

/// A capability a tow unit (or its operator) may need for a job.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Capability {
    /// Winch to drag a vehicle whose wheels do not turn.
    Winch,
    /// Low-angle ramps for low-clearance cars.
    LowClearanceRamps,
    /// Operator certified to handle electric vehicles.
    EvCertified,
    /// Elevated load capacity.
    HeavyLoad,
}

impl Capability {
    /// Canonical snake_case form for serialization and logs.
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Capability::Winch => "winch",
            Capability::LowClearanceRamps => "low_clearance_ramps",
            Capability::EvCertified => "ev_certified",
            Capability::HeavyLoad => "heavy_load",
        }
    }
}

impl fmt::Display for Capability {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.as_str())
    }
}
```
Registrar en `src/enums/mod.rs` (mantener orden alfabético, conservar `// End of File`):
```rust
pub mod capability_enum;
pub mod drivetrain_enum;
pub mod fuel_type_enum;
pub mod service_status_enum;
pub mod tow_type_enum;
pub mod transmission_enum;
pub mod vehicle_class_enum;
```

- [ ] **Step 4: Correr los tests y verificar que pasan**

Run: `cargo test --lib enums:: 2>&1 | grep "test result"`
Expected: PASS (todos los enums).

- [ ] **Step 5: Commit (opcional — requiere `git init`)**

```bash
git add src/enums/
git commit -m "feat(enums): add vehicle attribute enums and Capability"
```

---

### Task 2: Modelo `Vehicle` + derivación de compatibilidad

El corazón del sub-proyecto. `Vehicle` es el row persistido; las funciones puras derivan los sets.

**Files:**
- Create: `src/models/vehicle_models.rs`
- Modify: `src/models/mod.rs`

**Interfaces:**
- Consumes: los enums de Task 1, `TowType` (existente), `Plate` (existente).
- Produces:
  - `struct Vehicle { id: Uuid, plate: String, class: VehicleClass, fuel: FuelType, drivetrain: Drivetrain, transmission: Transmission, low_clearance: bool, dttm_created: DateTime<Utc>, dttm_updated: DateTime<Utc> }` — `#[derive(Debug, Clone, FromRow)]`, enums con `#[sqlx(try_from = "String")]`.
  - `struct NewVehicle { plate: String, class: VehicleClass, fuel: FuelType, drivetrain: Drivetrain, transmission: Transmission, low_clearance: bool }` — input del upsert.
  - `Vehicle::required_tow_types(&self) -> BTreeSet<TowType>`
  - `Vehicle::capabilities_needed(&self) -> BTreeSet<Capability>`

- [ ] **Step 1: Escribir los tests que fallan**

```rust
// ─── Tests ───────────────────────────────────────────────────────────────────

/// Unit test cases
#[cfg(test)]
mod tests {
    use super::*;
    use rstest::rstest;
    use std::collections::BTreeSet;

    // ── required_tow_types ─────────────────────────────────────────────────────

    /// Scenario:
    /// A car with attributes covering each row of the compatibility matrix (§2.3)
    /// Expectation:
    /// The derived required_tow_types set matches the matrix exactly
    #[rstest]
    // (class, fuel, drivetrain, transmission, low_clearance) -> expected set
    #[case(make_vehicle(VehicleClass::Motorcycle, FuelType::Combustion, Drivetrain::Rwd, Transmission::Manual, false), &[TowType::Motorcycle])]
    #[case(make_vehicle(VehicleClass::HeavyVehicle, FuelType::Combustion, Drivetrain::Rwd, Transmission::Manual, false), &[TowType::HeavyDuty])]
    #[case(make_vehicle(VehicleClass::Car, FuelType::Electric, Drivetrain::Fwd, Transmission::Automatic, false), &[TowType::Flatbed])]
    #[case(make_vehicle(VehicleClass::Car, FuelType::Combustion, Drivetrain::Awd, Transmission::Manual, false), &[TowType::Flatbed])]
    #[case(make_vehicle(VehicleClass::Car, FuelType::Combustion, Drivetrain::Fwd, Transmission::Automatic, false), &[TowType::Flatbed])]
    #[case(make_vehicle(VehicleClass::Car, FuelType::Combustion, Drivetrain::Fwd, Transmission::Manual, false), &[TowType::Flatbed, TowType::WheelLift])]
    #[case(make_vehicle(VehicleClass::Car, FuelType::Combustion, Drivetrain::Rwd, Transmission::Manual, false), &[TowType::Flatbed, TowType::WheelLift])]
    fn when_deriving_required_tow_types_should_match_matrix(
        #[case] vehicle: Vehicle,
        #[case] expected: &[TowType],
    ) {
        let expected: BTreeSet<TowType> = expected.iter().copied().collect();
        assert_eq!(expected, vehicle.required_tow_types());
    }

    /// Scenario:
    /// Any vehicle
    /// Expectation:
    /// required_tow_types is never empty (invariant §11.8)
    #[rstest]
    #[case(make_vehicle(VehicleClass::Car, FuelType::Combustion, Drivetrain::Fwd, Transmission::Manual, false))]
    #[case(make_vehicle(VehicleClass::Motorcycle, FuelType::Electric, Drivetrain::Awd, Transmission::Automatic, true))]
    fn when_deriving_required_tow_types_should_never_be_empty(#[case] vehicle: Vehicle) {
        assert!(!vehicle.required_tow_types().is_empty());
    }

    // ── capabilities_needed ────────────────────────────────────────────────────

    /// Scenario:
    /// Attributes that each trigger one capability
    /// Expectation:
    /// The derived capabilities_needed set matches §2.2
    #[test]
    fn when_deriving_capabilities_should_match_attributes() {
        let ev = make_vehicle(VehicleClass::Car, FuelType::Electric, Drivetrain::Fwd, Transmission::Automatic, false);
        assert_eq!(BTreeSet::from([Capability::EvCertified]), ev.capabilities_needed());

        let low = make_vehicle(VehicleClass::Car, FuelType::Combustion, Drivetrain::Fwd, Transmission::Manual, true);
        assert_eq!(BTreeSet::from([Capability::LowClearanceRamps]), low.capabilities_needed());

        let heavy = make_vehicle(VehicleClass::HeavyVehicle, FuelType::Combustion, Drivetrain::Rwd, Transmission::Manual, false);
        assert_eq!(BTreeSet::from([Capability::HeavyLoad]), heavy.capabilities_needed());

        let plain = make_vehicle(VehicleClass::Car, FuelType::Combustion, Drivetrain::Fwd, Transmission::Manual, false);
        assert!(plain.capabilities_needed().is_empty());
    }

    // ── Helpers ──────────────────────────────────────────────────────────────────

    /// Builds a [`Vehicle`] stub with the given attributes for use in derivation tests.
    fn make_vehicle(
        class: VehicleClass,
        fuel: FuelType,
        drivetrain: Drivetrain,
        transmission: Transmission,
        low_clearance: bool,
    ) -> Vehicle {
        use chrono::{TimeZone, Utc};
        let stub_dt = Utc.timestamp_millis_opt(1705315800000).unwrap();
        Vehicle {
            id: Uuid::new_v4(),
            plate: "AB123CD".to_string(),
            class,
            fuel,
            drivetrain,
            transmission,
            low_clearance,
            dttm_created: stub_dt,
            dttm_updated: stub_dt,
        }
    }
}
```

- [ ] **Step 2: Correr y verificar que falla**

Run: `cargo test --lib models::vehicle_models 2>&1 | tail -5`
Expected: FAIL (no compila).

- [ ] **Step 3: Escribir el modelo + derivación**

```rust
//! src/models/vehicle_models.rs
//! Vehicle row and the pure compatibility derivation (§2.3): which tow equipment fits.

use std::collections::BTreeSet;

use chrono::{DateTime, Utc};
use sqlx::FromRow;
use uuid::Uuid;

use crate::enums::{
    capability_enum::Capability, drivetrain_enum::Drivetrain, fuel_type_enum::FuelType,
    tow_type_enum::TowType, transmission_enum::Transmission, vehicle_class_enum::VehicleClass,
};

/// A vehicle as stored in the `vehicle` table.
#[derive(Debug, Clone, FromRow)]
pub struct Vehicle {
    /// Primary key.
    pub id: Uuid,
    /// Normalized plate (see [`crate::models::plate_models::Plate`]).
    pub plate: String,
    /// Broad class.
    #[sqlx(try_from = "String")]
    pub class: VehicleClass,
    /// Fuel/propulsion.
    #[sqlx(try_from = "String")]
    pub fuel: FuelType,
    /// Drive configuration.
    #[sqlx(try_from = "String")]
    pub drivetrain: Drivetrain,
    /// Gearbox type.
    #[sqlx(try_from = "String")]
    pub transmission: Transmission,
    /// Low/sport clearance (needs low-angle ramps).
    pub low_clearance: bool,
    /// Creation timestamp.
    pub dttm_created: DateTime<Utc>,
    /// Last update timestamp.
    pub dttm_updated: DateTime<Utc>,
}

/// Raw attributes to upsert a vehicle (no id/timestamps).
#[derive(Debug, Clone)]
pub struct NewVehicle {
    /// Normalized plate — the upsert key.
    pub plate: String,
    /// Broad class.
    pub class: VehicleClass,
    /// Fuel/propulsion.
    pub fuel: FuelType,
    /// Drive configuration.
    pub drivetrain: Drivetrain,
    /// Gearbox type.
    pub transmission: Transmission,
    /// Low/sport clearance.
    pub low_clearance: bool,
}

impl Vehicle {
    /// Tow equipment that fits this vehicle, derived from its attributes (§2.3). Never empty.
    #[must_use]
    pub fn required_tow_types(&self) -> BTreeSet<TowType> {
        match self.class {
            VehicleClass::Motorcycle => BTreeSet::from([TowType::Motorcycle]),
            VehicleClass::HeavyVehicle => BTreeSet::from([TowType::HeavyDuty]),
            VehicleClass::Car => self.car_tow_types(),
        }
    }

    /// Capabilities this vehicle demands from a unit/operator (§2.2), orthogonal to tow type.
    #[must_use]
    pub fn capabilities_needed(&self) -> BTreeSet<Capability> {
        let ev = matches!(self.fuel, FuelType::Electric | FuelType::PluginHybrid);
        let heavy = self.class == VehicleClass::HeavyVehicle;
        [
            (ev, Capability::EvCertified),
            (self.low_clearance, Capability::LowClearanceRamps),
            (heavy, Capability::HeavyLoad),
        ]
        .into_iter()
        .filter_map(|(needed, capability)| needed.then_some(capability))
        .collect()
    }
}

/// Private derivation helpers.
impl Vehicle {
    /// Tow types for a passenger car: flatbed-only when the drivetrain/fuel/gearbox forbid rolling.
    fn car_tow_types(&self) -> BTreeSet<TowType> {
        // Electric/plug-in, AWD, or automatic → flatbed only (conservative, §2.3 caveat).
        let flatbed_only = matches!(self.fuel, FuelType::Electric | FuelType::PluginHybrid)
            || self.drivetrain == Drivetrain::Awd
            || self.transmission == Transmission::Automatic;
        match flatbed_only {
            true => BTreeSet::from([TowType::Flatbed]),
            false => BTreeSet::from([TowType::Flatbed, TowType::WheelLift]),
        }
    }
}

// (tests from Step 1 go here)

// End of File
```
Registrar en `src/models/mod.rs`: agregar `pub mod vehicle_models;` (mantener `// End of File`).

- [ ] **Step 4: Correr y verificar que pasan**

Run: `cargo test --lib models::vehicle_models 2>&1 | grep "test result"`
Expected: PASS.

- [ ] **Step 5: Commit (opcional)**

```bash
git add src/models/vehicle_models.rs src/models/mod.rs
git commit -m "feat(models): add Vehicle with compatibility derivation"
```

---

### Task 3: DTO `VehicleResponse` + `From<Vehicle>`

**Files:**
- Create: `src/dtos/vehicle_dto.rs`
- Modify: `src/dtos/mod.rs`

**Interfaces:**
- Consumes: `Vehicle` (Task 2).
- Produces: `struct VehicleResponse { plate, class, fuel, drivetrain, transmission, low_clearance, required_tow_types: Vec<String>, capabilities_needed: Vec<String> }` (`Serialize, ToSchema`), y `impl From<Vehicle> for VehicleResponse`.

- [ ] **Step 1: Test que falla**

```rust
// ─── Tests ───────────────────────────────────────────────────────────────────

/// Unit test cases
#[cfg(test)]
mod tests {
    use super::*;
    use crate::enums::{
        drivetrain_enum::Drivetrain, fuel_type_enum::FuelType,
        transmission_enum::Transmission, vehicle_class_enum::VehicleClass,
    };
    use crate::models::vehicle_models::Vehicle;
    use chrono::{TimeZone, Utc};
    use uuid::Uuid;

    const STUB_PLATE: &str = "AB123CD";

    /// Scenario:
    /// An electric AWD car is mapped to its response DTO
    /// Expectation:
    /// The derived sets are rendered as canonical text (flatbed + ev_certified)
    #[test]
    fn when_mapping_electric_awd_should_render_derived_sets() {
        let response = VehicleResponse::from(make_vehicle());
        assert_eq!(STUB_PLATE, response.plate);
        assert_eq!(vec!["flatbed".to_string()], response.required_tow_types);
        assert_eq!(vec!["ev_certified".to_string()], response.capabilities_needed);
    }

    // ── Helpers ──────────────────────────────────────────────────────────────────

    /// Builds an electric AWD [`Vehicle`] stub for use in mapping tests.
    fn make_vehicle() -> Vehicle {
        let stub_dt = Utc.timestamp_millis_opt(1705315800000).unwrap();
        Vehicle {
            id: Uuid::new_v4(),
            plate: STUB_PLATE.to_string(),
            class: VehicleClass::Car,
            fuel: FuelType::Electric,
            drivetrain: Drivetrain::Awd,
            transmission: Transmission::Automatic,
            low_clearance: false,
            dttm_created: stub_dt,
            dttm_updated: stub_dt,
        }
    }
}
```

- [ ] **Step 2: Correr y verificar que falla**

Run: `cargo test --lib dtos::vehicle_dto 2>&1 | tail -5`
Expected: FAIL.

- [ ] **Step 3: Escribir el DTO + mapeo**

```rust
//! src/dtos/vehicle_dto.rs
//! Response DTO for a vehicle, with the derived compatibility sets rendered as text.

use serde::Serialize;
use utoipa::ToSchema;

use crate::models::vehicle_models::Vehicle;

/// A vehicle as returned by the API, including its derived compatibility sets.
#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct VehicleResponse {
    /// Normalized plate.
    pub plate: String,
    /// Vehicle class.
    pub class: String,
    /// Fuel/propulsion.
    pub fuel: String,
    /// Drivetrain.
    pub drivetrain: String,
    /// Transmission.
    pub transmission: String,
    /// Low/sport clearance.
    pub low_clearance: bool,
    /// Tow equipment that fits, derived (§2.3), canonical text, sorted.
    pub required_tow_types: Vec<String>,
    /// Capabilities the job needs, derived (§2.2), canonical text, sorted.
    pub capabilities_needed: Vec<String>,
}

/// Maps a [`Vehicle`] to its response, computing the derived sets on the way out.
impl From<Vehicle> for VehicleResponse {
    fn from(vehicle: Vehicle) -> Self {
        let required_tow_types = vehicle
            .required_tow_types()
            .into_iter()
            .map(|t| t.as_str().to_string())
            .collect();
        let capabilities_needed = vehicle
            .capabilities_needed()
            .into_iter()
            .map(|c| c.as_str().to_string())
            .collect();
        Self {
            plate: vehicle.plate,
            class: vehicle.class.as_str().to_string(),
            fuel: vehicle.fuel.as_str().to_string(),
            drivetrain: vehicle.drivetrain.as_str().to_string(),
            transmission: vehicle.transmission.as_str().to_string(),
            low_clearance: vehicle.low_clearance,
            required_tow_types,
            capabilities_needed,
        }
    }
}

// (tests from Step 1)

// End of File
```
Registrar en `src/dtos/mod.rs`: `pub mod vehicle_dto;`.

- [ ] **Step 4: Correr y verificar que pasan**

Run: `cargo test --lib dtos::vehicle_dto 2>&1 | grep "test result"`
Expected: PASS.

- [ ] **Step 5: Commit (opcional)**

```bash
git add src/dtos/vehicle_dto.rs src/dtos/mod.rs
git commit -m "feat(dtos): add VehicleResponse with derived sets"
```

---

### Task 4: Migración `0002_create_vehicle.sql`

Crea la tabla `vehicle`, limpia el dato de prueba y reapunta `service`. No tiene test automatizado; se aplica a mano a Postgres.

**Files:**
- Create: `migrations/0002_create_vehicle.sql`

- [ ] **Step 1: Escribir la migración**

```sql
-- migrations/0002_create_vehicle.sql
-- Vehicle table + wire `service` to reference it. required_tow_types/capabilities_needed are
-- NOT columns: they are derived (see src/models/vehicle_models.rs). See docs/DOMINIO.md §2.

CREATE TABLE IF NOT EXISTS vehicle (
    id            uuid        PRIMARY KEY,
    plate         text        NOT NULL UNIQUE,
    class         text        NOT NULL,
    fuel          text        NOT NULL,
    drivetrain    text        NOT NULL,
    transmission  text        NOT NULL,
    low_clearance boolean     NOT NULL,
    dttm_created  timestamptz NOT NULL DEFAULT now(),
    dttm_updated  timestamptz NOT NULL DEFAULT now()
);

-- Existing service rows are disposable dev data; clear them before adding the NOT NULL FK.
TRUNCATE service;

ALTER TABLE service DROP COLUMN plate;
ALTER TABLE service ADD COLUMN vehicle_id uuid NOT NULL REFERENCES vehicle (id);
CREATE INDEX IF NOT EXISTS idx_service_vehicle_id ON service (vehicle_id);
```

- [ ] **Step 2: Aplicar a Postgres y verificar** (manual; `psql` en `C:\Program Files\PostgreSQL\17\bin`)

Run (PowerShell):
```powershell
$env:PGPASSWORD='<pass>'
& "C:\Program Files\PostgreSQL\17\bin\psql.exe" -U postgres -h localhost -d remo -f migrations/0002_create_vehicle.sql
& "C:\Program Files\PostgreSQL\17\bin\psql.exe" -U postgres -h localhost -d remo -c "ALTER TABLE vehicle OWNER TO remo;"
```
Expected: `CREATE TABLE`, `TRUNCATE TABLE`, `ALTER TABLE`, `CREATE INDEX`, `ALTER TABLE`. (El `OWNER TO remo` evita el `permission denied` visto con `service`.)

- [ ] **Step 3: Commit (opcional)**

```bash
git add migrations/0002_create_vehicle.sql
git commit -m "feat(db): add vehicle table and wire service.vehicle_id"
```

---

### Task 5: `VehicleRepository` (upsert + find_by_id)

**Files:**
- Create: `src/repositories/vehicle_repository.rs`
- Modify: `src/repositories/mod.rs`

**Interfaces:**
- Consumes: `NewVehicle`, `Vehicle` (Task 2), `QueryExecutor`/`Args`, `AppError`.
- Produces: trait `VehicleRepository { async fn upsert(&self, vehicle: &NewVehicle) -> Result<Vehicle, AppError>; async fn find_by_id(&self, id: Uuid) -> Result<Vehicle, AppError>; }`, `PgVehicleRepository::new(PgPool)`, `pub type DynVehicleRepository = Arc<dyn VehicleRepository>`, y (bajo `#[cfg(test)]`) `MockVehicleRepository`.

- [ ] **Step 1: Test que falla** (mock-based, como `service_repository`)

```rust
// ─── Tests ───────────────────────────────────────────────────────────────────

/// Unit test cases
#[cfg(test)]
mod tests {
    use super::*;
    use crate::enums::{
        drivetrain_enum::Drivetrain, fuel_type_enum::FuelType,
        transmission_enum::Transmission, vehicle_class_enum::VehicleClass,
    };
    use chrono::{TimeZone, Utc};

    const STUB_PLATE: &str = "AB123CD";

    /// Scenario:
    /// The mocked repository upserts a vehicle
    /// Expectation:
    /// It returns the stored row with the same plate
    #[tokio::test]
    async fn when_upsert_is_called_should_return_stored_vehicle() {
        let mut mock = MockVehicleRepository::new();
        mock.expect_upsert()
            .return_once(|req| Ok(make_vehicle(&req.plate)));

        let vehicle = mock.upsert(&make_new_vehicle()).await.unwrap();

        assert_eq!(STUB_PLATE, vehicle.plate);
    }

    // ── Helpers ──────────────────────────────────────────────────────────────────

    /// Builds a [`NewVehicle`] stub for use in repository test fixtures.
    fn make_new_vehicle() -> NewVehicle {
        NewVehicle {
            plate: STUB_PLATE.to_string(),
            class: VehicleClass::Car,
            fuel: FuelType::Combustion,
            drivetrain: Drivetrain::Fwd,
            transmission: Transmission::Manual,
            low_clearance: false,
        }
    }

    /// Builds a stored [`Vehicle`] stub for the given plate.
    fn make_vehicle(plate: &str) -> Vehicle {
        let stub_dt = Utc.timestamp_millis_opt(1705315800000).unwrap();
        Vehicle {
            id: Uuid::new_v4(),
            plate: plate.to_string(),
            class: VehicleClass::Car,
            fuel: FuelType::Combustion,
            drivetrain: Drivetrain::Fwd,
            transmission: Transmission::Manual,
            low_clearance: false,
            dttm_created: stub_dt,
            dttm_updated: stub_dt,
        }
    }
}
```

- [ ] **Step 2: Correr y verificar que falla**

Run: `cargo test --lib repositories::vehicle_repository 2>&1 | tail -5`
Expected: FAIL.

- [ ] **Step 3: Escribir el repositorio**

```rust
//! src/repositories/vehicle_repository.rs
//! Data access for the `vehicle` entity: upsert by plate and lookup by id.

use std::sync::Arc;

use async_trait::async_trait;
use sqlx::PgPool;
use tracing::instrument;
use uuid::Uuid;

use crate::{
    core::errors::AppError,
    models::vehicle_models::{NewVehicle, Vehicle},
    utils::db_query::{Args, QueryExecutor},
};

/// Data-access contract for the `vehicle` entity.
#[cfg_attr(test, mockall::automock)]
#[async_trait]
pub trait VehicleRepository: Send + Sync {
    /// Inserts or updates a vehicle by plate and returns the stored row.
    /// # Errors
    /// [`AppError::Database`] if the statement fails.
    async fn upsert(&self, vehicle: &NewVehicle) -> Result<Vehicle, AppError>;

    /// Finds a vehicle by its id.
    /// # Errors
    /// [`AppError::NotFound`] if absent; [`AppError::Database`] on query failure.
    async fn find_by_id(&self, id: Uuid) -> Result<Vehicle, AppError>;
}

/// `vehicle` columns, listed once so the SELECT/RETURNING lists cannot drift.
const SELECT_FIELDS: &str =
    "id, plate, class, fuel, drivetrain, transmission, low_clearance, dttm_created, dttm_updated";

/// [`VehicleRepository`] over a PostgreSQL pool.
pub struct PgVehicleRepository {
    executor: QueryExecutor,
}

impl PgVehicleRepository {
    /// Creates a new repository from a connection pool.
    #[must_use]
    pub fn new(pool: PgPool) -> Self {
        Self {
            executor: QueryExecutor::new(pool),
        }
    }
}

#[async_trait]
impl VehicleRepository for PgVehicleRepository {
    /// Inserts or updates a vehicle by plate and returns the stored row.
    /// # Errors
    /// [`AppError::Database`] if the statement fails.
    #[instrument(skip(self))]
    async fn upsert(&self, vehicle: &NewVehicle) -> Result<Vehicle, AppError> {
        let sql = format!(
            "INSERT INTO vehicle (id, plate, class, fuel, drivetrain, transmission, low_clearance) \
             VALUES ($1, $2, $3, $4, $5, $6, $7) \
             ON CONFLICT (plate) DO UPDATE SET \
             class = EXCLUDED.class, fuel = EXCLUDED.fuel, drivetrain = EXCLUDED.drivetrain, \
             transmission = EXCLUDED.transmission, low_clearance = EXCLUDED.low_clearance, \
             dttm_updated = now() \
             RETURNING {SELECT_FIELDS}"
        );
        let args = match Args::new()
            .push(Uuid::new_v4())
            .push(vehicle.plate.clone())
            .push(vehicle.class.as_str().to_string())
            .push(vehicle.fuel.as_str().to_string())
            .push(vehicle.drivetrain.as_str().to_string())
            .push(vehicle.transmission.as_str().to_string())
            .push(vehicle.low_clearance)
            .build()
        {
            Ok(args) => args,
            Err(e) => return Err(e),
        };
        self.executor.fetch_one(&sql, args).await
    }

    /// Finds a vehicle by its id.
    /// # Errors
    /// [`AppError::NotFound`] if absent; [`AppError::Database`] on query failure.
    #[instrument(skip(self))]
    async fn find_by_id(&self, id: Uuid) -> Result<Vehicle, AppError> {
        let sql = format!("SELECT {SELECT_FIELDS} FROM vehicle WHERE id = $1");
        let args = match Args::new().push(id).build() {
            Ok(args) => args,
            Err(e) => return Err(e),
        };
        match self.executor.fetch_optional::<Vehicle>(&sql, args).await {
            Ok(Some(vehicle)) => Ok(vehicle),
            Ok(None) => Err(AppError::NotFound(format!("vehicle `{id}` not found"))),
            Err(e) => Err(e),
        }
    }
}

/// DI alias for the service layer.
pub type DynVehicleRepository = Arc<dyn VehicleRepository>;

// (tests from Step 1)

// End of File
```
Registrar en `src/repositories/mod.rs`: `pub mod vehicle_repository;`.

- [ ] **Step 4: Correr y verificar que pasan**

Run: `cargo test --lib repositories::vehicle_repository 2>&1 | grep "test result"`
Expected: PASS.

- [ ] **Step 5: Commit (opcional)**

```bash
git add src/repositories/vehicle_repository.rs src/repositories/mod.rs
git commit -m "feat(repositories): add VehicleRepository with upsert by plate"
```

---

### Task 6: `Service` referencia al vehículo (`plate` → `vehicle_id`)

**Files:**
- Modify: `src/models/service_models.rs`, `src/repositories/service_repository.rs`

**Interfaces:**
- Consumes: `Vehicle`/`NewVehicle` no; solo `Uuid`.
- Produces: `Service { id, vehicle_id: Uuid, status, dttm_created, dttm_updated }` (sin `plate`); `ServiceRepository::create(&self, vehicle_id: Uuid) -> Result<Service, AppError>` (firma cambia de `plate: &str`); `find_by_id` sin cambios de firma (sigue devolviendo `Service`, ahora con `vehicle_id`).

- [ ] **Step 1: Actualizar el test del modelo** (en `service_models.rs`) — reemplazar el assert de `plate` por `vehicle_id`:

```rust
    /// Scenario:
    /// A freshly built service row is cloned
    /// Expectation:
    /// The clone preserves id, vehicle_id and status
    #[test]
    fn when_cloning_service_should_preserve_fields() {
        let service = make_service();
        let cloned = service.clone();
        assert_eq!(cloned.id, service.id);
        assert_eq!(cloned.vehicle_id, service.vehicle_id);
        assert_eq!(cloned.status, ServiceStatus::Requested);
    }
```
Y el helper `make_service` construye `vehicle_id: Uuid::new_v4()` en vez de `plate`.

- [ ] **Step 2: Correr y verificar que falla**

Run: `cargo test --lib models::service_models 2>&1 | tail -5`
Expected: FAIL (campo `plate` no existe / `vehicle_id` no existe aún).

- [ ] **Step 3: Cambiar el modelo `Service`** — en `src/models/service_models.rs`, reemplazar el campo `plate`:

```rust
    /// Foreign key to the vehicle this service is for.
    pub vehicle_id: Uuid,
```
(quitar `pub plate: String;` y su doc; el resto del struct queda igual).

- [ ] **Step 4: Cambiar `ServiceRepository`** — en `src/repositories/service_repository.rs`:
  - `SELECT_FIELDS` → `"id, vehicle_id, status, dttm_created, dttm_updated"`.
  - Firma del trait y del impl: `async fn create(&self, vehicle_id: Uuid) -> Result<Service, AppError>`.
  - Cuerpo del `create`:

```rust
    async fn create(&self, vehicle_id: Uuid) -> Result<Service, AppError> {
        let sql = format!(
            "INSERT INTO service (id, vehicle_id, status) VALUES ($1, $2, $3) RETURNING {SELECT_FIELDS}"
        );
        let args = match Args::new()
            .push(Uuid::new_v4())
            .push(vehicle_id)
            .push(ServiceStatus::Requested.as_str().to_string())
            .build()
        {
            Ok(args) => args,
            Err(e) => return Err(e),
        };
        self.executor.fetch_one(&sql, args).await
    }
```
  - En el test del repo, `make_service` construye `vehicle_id` en vez de `plate`, y el test de `create` pasa un `Uuid`:

```rust
    #[tokio::test]
    async fn when_create_is_called_should_return_requested_service() {
        let vehicle_id = Uuid::new_v4();
        let mut mock = MockServiceRepository::new();
        mock.expect_create()
            .return_once(move |vid| Ok(make_service(vid)));

        let service = mock.create(vehicle_id).await.unwrap();

        assert_eq!(vehicle_id, service.vehicle_id);
        assert_eq!(ServiceStatus::Requested, service.status);
    }
```
con `fn make_service(vehicle_id: Uuid) -> Service { ... vehicle_id, ... }`.

- [ ] **Step 5: Correr y verificar que pasan**

Run: `cargo test --lib models::service_models repositories::service_repository 2>&1 | grep "test result"`
Expected: PASS.

- [ ] **Step 6: Commit (opcional)**

```bash
git add src/models/service_models.rs src/repositories/service_repository.rs
git commit -m "refactor(service): reference vehicle_id instead of plate"
```

---

### Task 7: Flujo de alta + respuesta anidada + wiring

Junta el vehículo y el servicio: request con atributos, upsert + create secuencial, respuesta con vehículo anidado.

**Files:**
- Modify: `src/dtos/service_dto.rs`, `src/services/service_service.rs`, `src/controllers/service_controller.rs`, `src/core/wiring.rs`

**Interfaces:**
- Consumes: `DynVehicleRepository` (Task 5), `NewVehicle`/`Vehicle` (Task 2), `VehicleResponse` (Task 3), `ServiceRepository::create(vehicle_id)` (Task 6).
- Produces: `CreateServiceRequest { plate, class, fuel, drivetrain, transmission, low_clearance }` (todos `String` salvo `low_clearance: bool`); `ServiceResponse { id, status, dttm_created, dttm_updated, vehicle: VehicleResponse }` con `ServiceResponse::from_parts(Service, Vehicle)`; `ServiceService::new(DynServiceRepository, DynVehicleRepository)`.

- [ ] **Step 1: Reescribir `service_dto.rs`** (request con atributos + response anidando vehículo; el mapeo pasa a `from_parts` porque ahora necesita dos entradas)

```rust
//! src/dtos/service_dto.rs
//! Request/response DTOs for the service resource, plus the (service + vehicle) → response mapping.

use chrono::serde::ts_milliseconds::serialize as ts_to_ms;
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;

use crate::{dtos::vehicle_dto::VehicleResponse, models::service_models::Service, models::vehicle_models::Vehicle};

/// Payload to open a new service: plate + vehicle attributes (validated server-side).
#[derive(Debug, Deserialize, ToSchema)]
pub struct CreateServiceRequest {
    /// Vehicle plate as typed by the caller.
    pub plate: String,
    /// Vehicle class (`car` · `motorcycle` · `heavy_vehicle`).
    pub class: String,
    /// Fuel (`combustion` · `electric` · `plugin_hybrid`).
    pub fuel: String,
    /// Drivetrain (`fwd` · `rwd` · `awd`).
    pub drivetrain: String,
    /// Transmission (`manual` · `automatic`).
    pub transmission: String,
    /// Low/sport clearance.
    pub low_clearance: bool,
}

/// A service as returned by the API, with its vehicle nested.
#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct ServiceResponse {
    /// Unique service id.
    pub id: uuid::Uuid,
    /// Lifecycle state in canonical text.
    pub status: String,
    /// Creation date as Unix ms.
    #[serde(serialize_with = "ts_to_ms")]
    #[schema(value_type = i64)]
    pub dttm_created: DateTime<Utc>,
    /// Last update date as Unix ms.
    #[serde(serialize_with = "ts_to_ms")]
    #[schema(value_type = i64)]
    pub dttm_updated: DateTime<Utc>,
    /// The vehicle this service is for, with derived compatibility.
    pub vehicle: VehicleResponse,
}

impl ServiceResponse {
    /// Builds the response from a service row and its vehicle.
    #[must_use]
    pub fn from_parts(service: Service, vehicle: Vehicle) -> Self {
        Self {
            id: service.id,
            status: service.status.as_str().to_string(),
            dttm_created: service.dttm_created,
            dttm_updated: service.dttm_updated,
            vehicle: VehicleResponse::from(vehicle),
        }
    }
}

// ─── Tests ───────────────────────────────────────────────────────────────────

/// Unit test cases
#[cfg(test)]
mod tests {
    use super::*;
    use crate::enums::service_status_enum::ServiceStatus;
    use crate::enums::{
        drivetrain_enum::Drivetrain, fuel_type_enum::FuelType,
        transmission_enum::Transmission, vehicle_class_enum::VehicleClass,
    };
    use chrono::{TimeZone, Utc};
    use uuid::Uuid;

    const STUB_PLATE: &str = "AB123CD";
    const STUB_STATUS: &str = "requested";
    const STUB_CREATE_JSON: &str = r#"{"plate":"AB123CD","class":"car","fuel":"combustion","drivetrain":"fwd","transmission":"manual","low_clearance":false}"#;

    /// Scenario:
    /// A create payload is deserialized from JSON
    /// Expectation:
    /// The plate and attribute fields are read as sent
    #[test]
    fn when_deserializing_create_request_should_read_fields() {
        let req: CreateServiceRequest = serde_json::from_str(STUB_CREATE_JSON).expect("valid json");
        assert_eq!(STUB_PLATE, req.plate);
        assert_eq!("car", req.class);
    }

    /// Scenario:
    /// A service and its vehicle are mapped into the response
    /// Expectation:
    /// Status is text and the vehicle is nested with its plate
    #[test]
    fn when_building_from_parts_should_nest_vehicle() {
        let response = ServiceResponse::from_parts(make_service(), make_vehicle());
        assert_eq!(STUB_STATUS, response.status);
        assert_eq!(STUB_PLATE, response.vehicle.plate);
    }

    // ── Helpers ──────────────────────────────────────────────────────────────────

    /// Builds a [`Service`] stub for use in mapping tests.
    fn make_service() -> Service {
        let stub_dt = Utc.timestamp_millis_opt(1705315800000).unwrap();
        Service {
            id: Uuid::new_v4(),
            vehicle_id: Uuid::new_v4(),
            status: ServiceStatus::Requested,
            dttm_created: stub_dt,
            dttm_updated: stub_dt,
        }
    }

    /// Builds a [`Vehicle`] stub for use in mapping tests.
    fn make_vehicle() -> Vehicle {
        let stub_dt = Utc.timestamp_millis_opt(1705315800000).unwrap();
        Vehicle {
            id: Uuid::new_v4(),
            plate: STUB_PLATE.to_string(),
            class: VehicleClass::Car,
            fuel: FuelType::Combustion,
            drivetrain: Drivetrain::Fwd,
            transmission: Transmission::Manual,
            low_clearance: false,
            dttm_created: stub_dt,
            dttm_updated: stub_dt,
        }
    }
}

// End of File
```

- [ ] **Step 2: Correr y verificar que falla** (compila roto hasta arreglar el service)

Run: `cargo test --lib dtos::service_dto 2>&1 | tail -8`
Expected: FAIL (el service todavía usa la API vieja).

- [ ] **Step 3: Reescribir `create_service`/`get_service` en `service_service.rs`**

Cambios de imports/estructura:
```rust
use crate::{
    core::{access_scope::AccessScope, errors::AppError},
    dtos::service_dto::{CreateServiceRequest, ServiceResponse},
    models::plate_models::Plate,
    models::vehicle_models::NewVehicle,
    repositories::{
        service_repository::DynServiceRepository, vehicle_repository::DynVehicleRepository,
    },
};
use crate::enums::{
    drivetrain_enum::Drivetrain, fuel_type_enum::FuelType, transmission_enum::Transmission,
    vehicle_class_enum::VehicleClass,
};
```
Struct + constructor (inyecta los dos repos):
```rust
pub struct ServiceService {
    service_repository: DynServiceRepository,
    vehicle_repository: DynVehicleRepository,
}

impl ServiceService {
    /// Creates a new service by injecting the repositories.
    #[must_use]
    pub fn new(
        service_repository: DynServiceRepository,
        vehicle_repository: DynVehicleRepository,
    ) -> Self {
        Self {
            service_repository,
            vehicle_repository,
        }
    }
}
```
`create_service`:
```rust
    async fn create_service(
        &self,
        request: &CreateServiceRequest,
    ) -> Result<ServiceResponse, AppError> {
        info!("create_service - start plate={}", request.plate);
        // validate plate and vehicle attributes (invalid input never reaches the DB)
        let new_vehicle = match build_new_vehicle(request) {
            Ok(new_vehicle) => {
                debug!("create_service - vehicle attributes valid, proceeding");
                new_vehicle
            }
            Err(e) => {
                warn!("create_service - bad request while validating vehicle: {e:?}");
                return Err(e);
            }
        };
        // upsert the vehicle by plate
        let vehicle = match self.vehicle_repository.upsert(&new_vehicle).await {
            Ok(vehicle) => vehicle,
            Err(e) => {
                error!("create_service - database error while upserting vehicle: {e:?}");
                return Err(e);
            }
        };
        // create the service pointing at the vehicle
        match self.service_repository.create(vehicle.id).await {
            Ok(service) => {
                info!("create_service - completed id={}", service.id);
                Ok(ServiceResponse::from_parts(service, vehicle))
            }
            Err(e) => {
                error!("create_service - database error while inserting service: {e:?}");
                Err(e)
            }
        }
    }
```
`get_service` (compone dos lecturas):
```rust
    async fn get_service(
        &self,
        scope: &AccessScope,
        id: Uuid,
    ) -> Result<ServiceResponse, AppError> {
        info!("get_service - start id={id}");
        // fetch the service within the caller's scope
        let service = match self.service_repository.find_by_id(scope, id).await {
            Ok(service) => service,
            Err(e) => {
                match &e {
                    AppError::NotFound(_) => warn!("get_service - not found id={id}: {e:?}"),
                    _ => error!("get_service - database error id={id}: {e:?}"),
                }
                return Err(e);
            }
        };
        // fetch its vehicle
        match self.vehicle_repository.find_by_id(service.vehicle_id).await {
            Ok(vehicle) => {
                info!("get_service - completed id={id}");
                Ok(ServiceResponse::from_parts(service, vehicle))
            }
            Err(e) => {
                error!("get_service - database error loading vehicle for id={id}: {e:?}");
                Err(e)
            }
        }
    }
```
Helper libre (parsea los enums del request; un `String` inválido → `BadRequest`):
```rust
/// Validates the request's plate and attributes into a [`NewVehicle`].
/// # Errors
/// [`AppError::BadRequest`] if the plate or any attribute is invalid.
fn build_new_vehicle(request: &CreateServiceRequest) -> Result<NewVehicle, AppError> {
    let plate = match Plate::parse(&request.plate) {
        Ok(plate) => plate,
        Err(e) => return Err(AppError::BadRequest(format!("invalid plate: {e}"))),
    };
    let class = match VehicleClass::parse(&request.class) {
        Ok(class) => class,
        Err(e) => return Err(AppError::BadRequest(format!("invalid class: {e}"))),
    };
    let fuel = match FuelType::parse(&request.fuel) {
        Ok(fuel) => fuel,
        Err(e) => return Err(AppError::BadRequest(format!("invalid fuel: {e}"))),
    };
    let drivetrain = match Drivetrain::parse(&request.drivetrain) {
        Ok(drivetrain) => drivetrain,
        Err(e) => return Err(AppError::BadRequest(format!("invalid drivetrain: {e}"))),
    };
    let transmission = match Transmission::parse(&request.transmission) {
        Ok(transmission) => transmission,
        Err(e) => return Err(AppError::BadRequest(format!("invalid transmission: {e}"))),
    };
    Ok(NewVehicle {
        plate: plate.normalized().to_string(),
        class,
        fuel,
        drivetrain,
        transmission,
        low_clearance: request.low_clearance,
    })
}
```

- [ ] **Step 4: Actualizar los tests del service** — usar `mockall` sobre los DOS repos y ajustar helpers.

```rust
    /// Scenario:
    /// A valid request opens a service
    /// Expectation:
    /// Vehicle is upserted, service created, response nests the vehicle
    #[tokio::test]
    async fn when_create_service_with_valid_request_should_return_response() {
        let mut vehicles = MockVehicleRepository::new();
        vehicles
            .expect_upsert()
            .return_once(|req| Ok(make_vehicle(&req.plate)));
        let mut services = MockServiceRepository::new();
        services
            .expect_create()
            .return_once(|vid| Ok(make_service(vid)));
        let service = ServiceService::new(Arc::new(services), Arc::new(vehicles));

        let response = service.create_service(&make_request(STUB_VALID_PLATE)).await.unwrap();

        assert_eq!(STUB_VALID_PLATE, response.vehicle.plate);
        assert_eq!(STUB_STATUS, response.status);
    }

    /// Scenario:
    /// An invalid plate is submitted
    /// Expectation:
    /// BadRequest, and neither repository is touched
    #[tokio::test]
    async fn when_create_service_with_invalid_plate_should_fail_without_repo_calls() {
        let mut vehicles = MockVehicleRepository::new();
        vehicles.expect_upsert().never();
        let mut services = MockServiceRepository::new();
        services.expect_create().never();
        let service = ServiceService::new(Arc::new(services), Arc::new(vehicles));

        let result = service.create_service(&make_request(STUB_INVALID_PLATE)).await;

        assert!(matches!(result, Err(AppError::BadRequest(_))));
    }
```
Helpers de test (agregar imports de los enums + `MockVehicleRepository`, `NewVehicle` no hace falta):
```rust
    const STUB_VALID_PLATE: &str = "AB123CD";
    const STUB_INVALID_PLATE: &str = "!!!";
    const STUB_STATUS: &str = "requested";

    /// Builds a valid [`CreateServiceRequest`] for the given plate.
    fn make_request(plate: &str) -> CreateServiceRequest {
        CreateServiceRequest {
            plate: plate.to_string(),
            class: "car".to_string(),
            fuel: "combustion".to_string(),
            drivetrain: "fwd".to_string(),
            transmission: "manual".to_string(),
            low_clearance: false,
        }
    }
```
(y `make_vehicle(plate: &str) -> Vehicle`, `make_service(vehicle_id: Uuid) -> Service` como en Tasks 5/6). Mantener el test `get_service` NotFound: setear `services.expect_find_by_id().return_once(|_, id| Err(NotFound))` y `vehicles.expect_find_by_id().never()`.

- [ ] **Step 5: Actualizar el controller** — `create_service`/`get_service` no cambian de cuerpo (delegan). Actualizar el `#[utoipa::path]` de `create_service` para reflejar el nuevo `request_body` (sigue siendo `CreateServiceRequest`) — sin cambios de código salvo que el `stub_response()` de sus tests ahora construye `ServiceResponse` con `vehicle`. Reemplazar el helper de test:

```rust
    /// Builds a [`ServiceResponse`] stub for handler tests.
    fn stub_response() -> ServiceResponse {
        ServiceResponse {
            id: Uuid::new_v4(),
            status: STUB_STATUS.to_string(),
            dttm_created: Utc::now(),
            dttm_updated: Utc::now(),
            vehicle: crate::dtos::vehicle_dto::VehicleResponse {
                plate: STUB_PLATE.to_string(),
                class: "car".to_string(),
                fuel: "combustion".to_string(),
                drivetrain: "fwd".to_string(),
                transmission: "manual".to_string(),
                low_clearance: false,
                required_tow_types: vec!["flatbed".to_string(), "wheel_lift".to_string()],
                capabilities_needed: vec![],
            },
        }
    }
```

- [ ] **Step 6: Actualizar `wiring.rs`** — `build_service` construye ambos repos:

```rust
use crate::repositories::{
    service_repository::PgServiceRepository, vehicle_repository::PgVehicleRepository,
};
...
/// Builds the service graph (repositories → service) from the pool.
#[must_use]
pub fn build_service(pool: PgPool) -> DynServiceService {
    let service_repo = Arc::new(PgServiceRepository::new(pool.clone()));
    let vehicle_repo = Arc::new(PgVehicleRepository::new(pool));
    Arc::new(ServiceService::new(service_repo, vehicle_repo))
}
```

- [ ] **Step 7: Correr toda la suite unitaria + clippy + fmt**

Run:
```bash
cargo fmt --all && cargo clippy --all-targets -- -D warnings 2>&1 | tail -5 && cargo test --lib 2>&1 | grep "test result"
```
Expected: clippy limpio, todos los tests unitarios PASS.

- [ ] **Step 8: Commit (opcional)**

```bash
git add src/dtos/service_dto.rs src/services/service_service.rs src/controllers/service_controller.rs src/core/wiring.rs
git commit -m "feat(service): upsert vehicle and nest it in the service response"
```

---

### Task 8: Test de integración de punta a punta

Actualiza `tests/service_it.rs`: repos fake para vehículo + servicio, y verifica la derivación por HTTP.

**Files:**
- Modify: `tests/service_it.rs`

**Interfaces:**
- Consumes: `service_controller::router`, `ServiceService::new(service, vehicle)`, ambos traits de repo, `Service`/`Vehicle`.

- [ ] **Step 1: Reescribir el test de integración** (fake `VehicleRepository` con upsert en memoria por patente + fake `ServiceRepository`; caso eléctrico AWD → `required_tow_types == ["flatbed"]`)

Puntos clave del archivo:
- Agregar `use remo::{ models::vehicle_models::{NewVehicle, Vehicle}, repositories::vehicle_repository::VehicleRepository, enums::... }`.
- `FakeVehicleRepository { rows: Mutex<HashMap<Uuid, Vehicle>>, by_plate: Mutex<HashMap<String, Uuid>> }` implementando `upsert` (crea/actualiza por patente) y `find_by_id`.
- Constantes: `STUB_CREATE_JSON` = un vehículo **eléctrico AWD**:
```rust
const STUB_CREATE_JSON: &str = r#"{"plate":"ab 123 cd","class":"car","fuel":"electric","drivetrain":"awd","transmission":"automatic","low_clearance":false}"#;
```
- `app()` arma `ServiceService::new(Arc::new(FakeServiceRepository::default()), Arc::new(FakeVehicleRepository::default()))`.
- Aserciones del round-trip:
```rust
    assert_eq!(StatusCode::CREATED, created.status());
    let body = json_body(created).await;
    assert_eq!(STUB_PLATE_NORMALIZED, body["vehicle"]["plate"]);
    assert_eq!(STUB_STATUS, body["status"]);
    // electric AWD → flatbed only, ev_certified required
    assert_eq!(serde_json::json!(["flatbed"]), body["vehicle"]["required_tow_types"]);
    assert_eq!(serde_json::json!(["ev_certified"]), body["vehicle"]["capabilities_needed"]);
```
- Mantener los tests de patente inválida (→ 400) y de id inexistente (→ 404): para el 404, el fake service repo devuelve `NotFound` y el vehicle repo no se llama.
- El `FakeServiceRepository.create` ahora recibe `vehicle_id` y guarda `Service { vehicle_id, ... }` sin `plate`.

- [ ] **Step 2: Correr el test de integración**

Run: `cargo test --test service_it 2>&1 | grep "test result"`
Expected: PASS (3 tests).

- [ ] **Step 3: Gate completo**

Run:
```bash
cargo fmt --all -- --check && cargo clippy --all-targets -- -D warnings 2>&1 | tail -3 && cargo test 2>&1 | grep "test result"
```
Expected: fmt ok, clippy limpio, todos los tests PASS.

- [ ] **Step 4: Verificación contra Postgres real (manual, opcional pero recomendada)**

Aplicar la migración (Task 4) si no se hizo, `cargo run`, y:
```powershell
curl.exe -X POST http://127.0.0.1:8080/api/v1/services -H "content-type: application/json" -d '{"plate":"ab 123 cd","class":"car","fuel":"electric","drivetrain":"awd","transmission":"automatic","low_clearance":false}'
```
Expected: `201` con `"vehicle":{...,"required_tow_types":["flatbed"],"capabilities_needed":["ev_certified"]}`.

- [ ] **Step 5: Commit (opcional)**

```bash
git add tests/service_it.rs
git commit -m "test(service): cover vehicle upsert and derivation end-to-end"
```

---

## Self-Review

- **Cobertura del spec:** Sección 1 (dominio) → Tasks 1-2; Sección 2 (persistencia) → Tasks 4, 6; Sección 3 (API/flujo) → Tasks 3, 5, 7; Sección 4 (testing) → tests en cada task + Task 8. Refinamiento registrado: lectura por composición de dos consultas en vez de JOIN (Task 7), y `VehicleRepository.find_by_id` agregado para soportarlo (Task 5).
- **Placeholders:** ninguno — cada paso lleva su código. La única “plantilla repetida” es el patrón de enum (Task 1), con la tabla exacta de variantes/strings para los cinco.
- **Consistencia de tipos:** `ServiceRepository::create(vehicle_id: Uuid)` (Task 6) coincide con el uso en `service_service` (Task 7); `NewVehicle`/`Vehicle` (Task 2) coinciden con repo (Task 5) y DTO (Task 3); `ServiceResponse::from_parts(Service, Vehicle)` coincide entre DTO (Task 7) y service (Task 7); `Service` sin `plate` (Task 6) coincide con los fakes/tests (Tasks 7-8).

<!-- End of File -->
