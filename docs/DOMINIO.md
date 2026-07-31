# Remo — Modelo de dominio

> Entregable de la fase 0. Define tipos, estados, transiciones e invariantes antes
> de escribir código: si esto queda mal, todo lo demás se pudre.
>
> Complementa `ANALISIS.md` (§5 arquitectura, §6 entidades, §7.1 roles) y
> `SEGURIDAD.md`.

---

## 1. Actores

| Actor | Rol técnico | Descripción |
|---|---|---|
| Conductor | `driver` | Queda varado y pide auxilio |
| Grúero | `tow_operator` | Conduce la unidad, ejecuta el servicio |
| Operador de despacho | `dispatcher` | Supervisa, interviene, ve métricas |
| Personal de taller | `shop_staff` | Recibe el vehículo, confirma ingreso y egreso |

Alcance de datos de cada uno: `ANALISIS.md` §7.1.

---

## 2. Vehículos y equipos

### 2.1 Tipos de equipo de remolque

```rust
pub enum TowType {
    Flatbed,      // plancha / camilla — plataforma completa
    WheelLift,    // pluma — levanta un eje, el otro rueda
    HookChain,    // gancho y cadena — obsoleto, solo vehículos ya dañados
    HeavyDuty,    // camiones, utilitarios grandes, buses
    Motorcycle,   // rampa o soporte específico
}
```

### 2.2 Capacidades (ortogonales al tipo)

No todo es "tipo de grúa". Algunas cosas son **atributos de la unidad**:

```rust
pub enum Capability {
    Winch,              // malacate — sacar de zanja, barro, banquina
    LowClearanceRamps,  // rampas de ángulo bajo para autos bajos
    EvCertified,        // operador con formación para eléctricos
    HeavyLoad,          // capacidad de carga elevada
}
```

Modelar esto por separado evita la explosión combinatoria de tipos.

### 2.3 Matriz de compatibilidad

`required_tow_types` es un **conjunto**: la restricción es "cuáles sirven", no "cuál".
`Flatbed` está en casi todos los conjuntos porque es el equipo universal.

| Condición del vehículo | Equipos aceptables | Por qué |
|---|---|---|
| Eléctrico o híbrido enchufable | `{Flatbed}` | Las ruedas motrices girando pueden dañar el motor eléctrico / la regeneración |
| AWD / 4x4 | `{Flatbed}` | No se puede dejar un eje rodando |
| Caja automática | `{Flatbed, WheelLift*}` | *Solo levantando el **eje motriz**: sin motor no hay lubricación de la caja |
| Manual, tracción delantera | `{Flatbed, WheelLift}` | Levantando el tren delantero |
| Manual, tracción trasera | `{Flatbed, WheelLift}` | Levantando el tren trasero |
| Baja altura / deportivo | `{Flatbed}` + `LowClearanceRamps` | Si no, se raspa al subir |
| Moto | `{Motorcycle}` | Equipo dedicado |
| PBT > 3.500 kg | `{HeavyDuty}` | Capacidad de carga |
| Accidentado, ruedas no giran | `{Flatbed}` + `Winch` | Hay que arrastrarlo a la plataforma |

> ⚠️ **A validar con un grúero real.** Estas reglas son práctica de industria, no
> autoridad técnica. Ver §8.

### 2.4 Restricciones del lugar, no del vehículo

Un caso real que casi nadie modela: **una plancha no entra a un estacionamiento
subterráneo de 2 m de altura.** La restricción es del entorno.

```rust
pub enum AccessConstraint {
    UndergroundParking,  // límite de altura
    NarrowStreet,        // no entra un camión grande
    NoCraneAccess,       // sin espacio de maniobra
}
```

Se captura en el intake (el chat es bueno para esto) y **filtra candidatos igual que
el tipo de equipo**.

---

## 3. Incidentes y tipo de servicio

### 3.1 El descubrimiento: no todo incidente necesita grúa

```rust
pub enum ServiceType {
    Tow,      // remolque a destino
    OnSite,   // se resuelve en el lugar, el auto sigue andando
}
```

| Incidente | Servicio | Recurso |
|---|---|---|
| `WontStartBattery` | `OnSite` | Arranque asistido |
| `FlatTire` (con auxilio) | `OnSite` | Cambio de rueda |
| `OutOfFuel` | `OnSite` | Entrega de combustible |
| `Lockout` (llaves adentro) | `OnSite` | Apertura |
| `Stuck` (barro, zanja, banquina) | `OnSite` | `Winch` |
| `FlatTire` (sin auxilio) | `Tow` | Grúa |
| `MechanicalFailure` | `Tow` | Grúa |
| `Overheating` | `Tow` | Grúa |
| `Accident` | `Tow` | Grúa, posible `Winch` |

**Consecuencia:** el despacho tiene dos tipos de recurso, no uno. Y es exactamente lo
que el chat del intake tiene que discriminar (`ANALISIS.md` §8).

### 3.2 Escalamiento a remolque

El arranque asistido falla → hay que remolcar. **Y la unidad de auxilio puede no ser
una grúa**, así que el escalamiento es un **despacho nuevo**, no un cambio de tipo:

```
service A (OnSite) → estado `escalated` (terminal)
                       └─→ service B (Tow), parent_service_id = A
```

Mantiene la trazabilidad y no fuerza a que una unidad de auxilio sepa remolcar.

### 3.3 Banderas de seguridad

Elevan la prioridad del despacho. Se capturan en el intake:

```rust
pub enum SafetyFlag {
    OnHighway,          // autopista o ruta
    BlockingTraffic,
    CannotExitVehicle,
    MinorsPresent,
    Night,
    AdverseWeather,
    Injuries,           // ver abajo
}
```

> **`Injuries` no es competencia de Remo.** Si hay heridos, la UI muestra de forma
> prominente el número de emergencias médicas **antes** de continuar, y el servicio
> se despacha igual con prioridad máxima. El sistema no intenta gestionar una
> emergencia médica.

`OnHighway` + `CannotExitVehicle` es la combinación de máxima prioridad: la persona
está expuesta y no puede ponerse a resguardo.

### 3.4 Diagnóstico: tres observaciones, tres actores

El "diagnóstico" no es un dato, son **tres observaciones distintas en tres momentos**,
de actores con distinta autoridad.

| Etapa | Actor | Qué es | Para qué sirve |
|---|---|---|---|
| `Intake` | `driver` | **Síntoma reportado**, subjetivo | Input del despacho |
| `FieldPickup` | `tow_operator` | **Evaluación de campo**, primera mirada experta | Confirma o corrige el despacho; registra estado del vehículo |
| `ShopIntake` | `shop_staff` | **Confirmación de recepción y estado** | Cierra la cadena de custodia |

```rust
pub enum AssessmentStage { Intake, FieldPickup, ShopIntake }

pub struct VehicleAssessment {
    pub id: Uuid,
    pub service_id: Uuid,
    pub stage: AssessmentStage,
    pub actor_id: Uuid,
    pub actor_role: Role,
    pub reported_symptom: Option<IncidentType>,   // lo que se creía
    pub observed_condition: Option<IncidentType>, // lo que se encontró
    pub damage_notes: String,
    pub photos: Vec<PhotoRef>,
    pub occurred_at: DateTime<Utc>,
}
```

#### Fuera de alcance: el diagnóstico mecánico

El diagnóstico real post-inspección del taller **no va en Remo**. Ahí empieza la
gestión de taller, excluida en `ANALISIS.md` §4. El `ShopIntake` registra estado de
recepción (conforme / con observaciones / rechazado) y una nota corta. Nada de
órdenes de reparación, repuestos ni presupuestos.

**La línea:** Remo guarda lo necesario para despachar bien, verificar que despachó
bien y proteger la custodia. No para arreglar el auto.

#### El loop de feedback: así se mide el chat con IA

Comparar `Intake.reported_symptom` contra `FieldPickup.observed_condition` produce,
como subproducto de la operación, un **set de evaluación con ground truth experto**:

- El conductor reportó `WontStartBattery`, el grúero encontró `MechanicalFailure`
  → el intake del LLM clasificó mal
- Porcentaje alto de `OnSite` que termina en `escalated` → el clasificador de
  `ServiceType` está mal calibrado

No hay que fabricar casos de prueba para el chat: el sistema los genera solo. Es lo
que separa "le puse un chatbot" de un sistema con feedback medible
(`ANALISIS.md` §8).

#### Cuando la evaluación de campo invalida la asignación

El grúero llega esperando un trabajo de pluma y se encuentra con un eléctrico: ese
vehículo requiere `{Flatbed}` y él no la tiene.

**No es escalamiento** (el `service_type` sigue siendo `Tow`) sino **reasignación**:
el `FieldPickup` corrige `required_tow_types` del vehículo y el servicio vuelve a
`requested` para un nuevo ciclo de ofertas, conservando su historial.

Efecto secundario valioso: la corrección se persiste en `Vehicle`, así que el error
no se repite en el próximo servicio de ese auto.

#### Fotos

La protección práctica de la cadena de custodia son **fotos con timestamp en
`FieldPickup` y en `ShopIntake`**. Es lo que resuelve "el auto llegó rayado".

Pero una foto de un auto en la calle contiene ubicación, patente y a veces personas.
Entra en el modelo de amenazas de `SEGURIDAD.md` §1.1: requiere retención definida,
alcance por rol y URLs firmadas de vida corta. Nunca un bucket público.

---

## 4. Entidades

```
Organization    id · name · kind{Insurer, TowFleet, Shop}

User            id · phone · name
Vehicle         id · vin (unique) · plate_normalized · plate_display · plate_format
                · make · model · year · drivetrain · fuel_type · gvw_kg
                · required_tow_types (derivado) · capabilities_needed
                · registered_at · deregistered_at
VehicleOwner    user_id · vehicle_id · valid_from · valid_to
Policy          id · insurer_id · vehicle_id · coverage · valid_from · valid_to
                · services_used_this_period

TowUnit         id · fleet_org_id · tow_type · capabilities · plate
TowOperatorProfile  user_id · fleet_org_id · current_unit_id · shift_end
Shop            id · org_id · location · access_constraints · hours

Service         id · parent_service_id? · vehicle_id · requester_user_id
                · policy_id? · service_type · incident_type · safety_flags
                · access_constraints · origin (geography) · destination_shop_id?
                · state · assigned_unit_id? · promised_eta · actual_arrival
                · created_at · closed_at
Offer           id · service_id · unit_id · offered_at · expires_at · outcome
ServiceEvent    id · service_id · event_type · actor_id · actor_role
                · payload · occurred_at            ← outbox
AuditLog        id · actor_id · scope · action · target · ip · occurred_at
```

Sobre `Vehicle`: `required_tow_types` se **deriva** de `drivetrain`, `fuel_type`,
`gvw_kg` y altura, no se carga a mano. La función de derivación es código puro y por
lo tanto testeable con fixtures (`CONVENCIONES.md` §4.2).

---

## 5. Máquina de estados

### 5.1 Diagrama

```
                       requested
                           │  [motor de despacho]
                           ▼
                  ┌──► offered ──── expira / rechaza ──┐
                  │        │                            │
                  └────────┼──── siguiente candidato ◄──┘
                           │  [tow_operator acepta]
                           ▼
                       assigned
                           │  [tow_operator]
                           ▼
                       en_route
                           │  [tow_operator + proximidad verificada]
                           ▼
                        on_site
                  ┌────────┴────────┐
       [OnSite]   │                 │   [Tow]
                  ▼                 ▼
    resolved ◄────┤              towing
    (terminal)    │                 │  [tow_operator]
                  │                 ▼
              escalated          delivered
              (terminal,            │  [shop_staff]
               genera hijo)         ▼
                              shop_checked_in
                                    │  [shop_staff]
                                    ▼
                            shop_checked_out (terminal)

  cancelled (terminal) — alcanzable desde requested … towing
```

### 5.2 Transiciones y actor autorizado

Esto engancha directo con el `AccessScope` (`ANALISIS.md` §7.1): la autorización de
la transición se verifica en el service, con el mismo alcance que la lectura.

| Desde | Hasta | Quién puede | Condición |
|---|---|---|---|
| — | `requested` | `driver`, `dispatcher` | Póliza vigente, sin otro servicio activo para ese vehículo |
| `requested` | `offered` | sistema | Hay candidato compatible |
| `offered` | `assigned` | `tow_operator` | Es el destinatario de la oferta y no expiró |
| `offered` | `offered` | sistema | Rechazo o timeout → siguiente candidato |
| `assigned` | `en_route` | `tow_operator` | Es el asignado |
| `en_route` | `on_site` | `tow_operator` | **Proximidad verificada** (`SEGURIDAD.md` §7.1) |
| `on_site` | `resolved` | `tow_operator` | `service_type == OnSite` |
| `on_site` | `escalated` | `tow_operator` | `OnSite` que no se resolvió → genera hijo `Tow` |
| `on_site` | `towing` | `tow_operator` | `service_type == Tow`, destino definido |
| `towing` | `delivered` | `tow_operator` | Declaración de entrega |
| `delivered` | `shop_checked_in` | `shop_staff` | Solo del taller destino |
| `shop_checked_in` | `shop_checked_out` | `shop_staff` | Solo del taller destino |
| casi cualquiera | `cancelled` | `driver`, `dispatcher`, `tow_operator` | No desde estados terminales |

**`delivered` y `shop_checked_in` son deliberadamente dos transiciones de dos actores
distintos.** El hueco entre ambas es la cadena de custodia (`ANALISIS.md` §5.3).

---

## 6. Eventos (outbox)

Todo cambio de estado emite un evento. El outbox garantiza que el evento se publique
exactamente una vez, aunque el proceso se caiga entre el commit y el envío.

```
service.requested        service.on_site
service.offered          service.resolved
offer.accepted           service.escalated
offer.rejected           service.towing
offer.expired            service.delivered
service.assigned         service.checked_in
service.en_route         service.checked_out
service.cancelled        custody.discrepancy
```

Consumidores: tracking en vivo (SSE), notificaciones, métricas de SLA, audit log.

`custody.discrepancy` no viene de una transición: lo emite un job cuando
`delivered` lleva demasiado tiempo sin su `shop_checked_in`.

---

## 7. Invariantes

Cada una es un test.

1. Un vehículo tiene **como máximo un servicio activo** a la vez
2. Un servicio tiene **como máximo una oferta viva** a la vez
3. Una `TowUnit` tiene **como máximo un servicio activo** a la vez
4. `assigned` implica que existe una `Offer` aceptada y no expirada
5. `on_site` implica proximidad verificada al momento de la transición
6. `shop_checked_in` implica un `delivered` previo del mismo servicio
7. Un servicio `escalated` tiene exactamente un hijo, y el hijo apunta a él
8. `required_tow_types` nunca es vacío — si lo fuera, el vehículo no es despachable
9. La unidad asignada satisface `required_tow_types` **y** las `capabilities` y
   `access_constraints` del incidente
10. No se persiste ubicación de un servicio en estado terminal (`SEGURIDAD.md` §4.2)
11. Toda consulta de servicios lleva `AccessScope` (`CONVENCIONES.md` §3.5)
12. Los estados terminales no tienen transición de salida

---

## 8. Preguntas abiertas — validar con un grúero

El modelo descansa en supuestos de industria. Vale la pena una charla de 30 minutos
con alguien que maneje una grúa:

- **Automáticos:** ¿se usa *dolly* en la práctica local, o van siempre a plancha?
- **Tiempo de aceptación:** ¿45 segundos es realista para que un grúero acepte, o es
  poco cuando está manejando?
- **Taller:** ¿existe hoy una confirmación formal de ingreso, o es informal? ¿Quién
  firma?
- **Escalamiento:** ¿qué porcentaje de auxilios in-situ termina en remolque?
- **Estacionamientos subterráneos:** ¿cómo se resuelve hoy? ¿Se empuja a la rampa?
- **Fin de turno:** ¿cómo se maneja un servicio que empieza cerca del cierre?

Las respuestas ajustan §2.3, §3.2 y los tiempos del ciclo de ofertas
(`ANALISIS.md` §5.2). Ninguna bloquea empezar a construir.
