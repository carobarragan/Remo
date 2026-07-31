# Remo — Análisis y diseño inicial

> Sistema de despacho de grúas / asistencia vial.
> Proyecto personal de portfolio. Mercado de referencia: Argentina (AMBA).
> Documento inicial: 22-jul-2026.

---

## 1. Por qué existe este proyecto

**Objetivo declarado: portfolio y aprendizaje.** No es un intento de negocio. Esa
decisión es deliberada y está justificada en la sección 3.

El proyecto está diseñado alrededor de un hueco concreto del perfil:

| | Estado |
|---|---|
| Backend (Rust, APIs, dominio, tests) | Ya cubierto por el trabajo diario |
| **Infra cloud (Terraform, IaC, redes, IAM, observabilidad)** | **Hueco a cerrar** |
| AI engineering (extracción estructurada, tool calling) | Parcial, vale reforzar |
| Inglés hablado | Fuera del alcance de este proyecto |

**Consecuencia de diseño:** el dominio de grúas es la excusa; la infra es el
aprendizaje. Por eso el plan de fases (sección 10) arranca por Terraform y no por
el código, aunque no haya todavía nada que deployar.

### 1.1 Restricción de costo: $0 garantizado, sin tarjeta

Es un proyecto personal. **No se paga nada**, y no alcanza con "es barato": no debe
existir la posibilidad de un cargo, ni hoy ni dentro de dos años.

> **La regla que da la garantía:** si nunca se carga un medio de pago, no existe
> forma de que haya un cobro. La certeza no viene de elegir el free tier más
> generoso — viene de no tener tarjeta asociada a ninguna cuenta.

**Decisión: nada de nube para el backend.**

| Pieza | Dónde | Costo | ¿Tarjeta? |
|---|---|---|---|
| Backend + PostGIS + Redis + OSRM | Local, `docker compose up` | $0 | No |
| Terraform | Provider de Docker, local | $0 | No |
| Front | Render static site (no expira, no duerme, no pide tarjeta) | $0 | No |
| Demo | Video del simulador | $0 | No |

**Qué se pierde:** un backend vivo con URL pública. Es un costo aceptable — quien
mira un proyecto de portfolio clona el repo, lee el README y mira el video; rara vez
clickea un link, y un link con un minuto de cold start juega en contra.

**Qué NO se pierde:** OSRM completo (sin límite de RAM), PostGIS, el ruteo real, el
simulador, y el código de Terraform como artefacto revisable en el repo.

El front deployado corre en **modo demo con datos mock**; corriendo local habla con
el backend real.

#### Sobre aprender Terraform

Terraform se aprende igual sin nube: tiene **provider de Docker**, así que el ciclo
completo (recursos, variables, módulos, outputs, state, `plan`/`apply`/`destroy`) se
practica administrando los contenedores locales del propio proyecto. No es un
ejercicio de juguete: es el entorno de desarrollo de Remo.

Cuando y si haya presupuesto (por ejemplo, si el proyecto fuera para un cliente),
migrar a una nube es **cambiar el provider**, no rediseñar.

#### Por qué el backend no va a Render aunque sea gratis

Render free **no puede correr este proyecto**, más allá del costo:

| Límite | Consecuencia |
|---|---|
| 512 MB de RAM | OSRM no entra: el grafo vial va en memoria |
| Postgres free expira (~30 días) | Se pierde la base y PostGIS cada mes |
| Duerme a los 15 min | Cold start de ~1 min en un demo de emergencia |
| Se configura con `render.yaml` | Cero IaC, que es el objetivo del proyecto |

Para el **front estático**, en cambio, Render es una buena opción: no expira, no
duerme y no pide tarjeta.

---

## 2. Qué es Remo

Una persona queda varada con su auto. Abre Remo, cuenta qué le pasó, y el sistema
le asigna la grúa correcta con ETA real, en dos taps.

Por debajo no es "una app de grúas". Es un **motor de despacho**: matching
geoespacial multi-restricción, ciclo de ofertas con timeouts, máquina de estados
del servicio y tracking en vivo.

### El nombre

De **remo**lque. Además "remo" es lo que te impulsa cuando te quedaste sin motor.
Corto, cálido, pronunciable en español y en inglés — importante porque el
portfolio apunta al mercado remoto en USD.

---

## 3. Análisis de mercado (por qué NO es un negocio)

Esta sección existe para que la decisión quede registrada, no para revisitarla.

### Los tres negocios pegados

Lo que parece "una app" son en realidad tres cosas:

1. Un marketplace de dos lados (conductor varado ↔ grúa)
2. Una integración B2B con aseguradoras
3. Un motor de despacho geoespacial

Solo el punto 3 depende de escribir código. Los otros dos son contratos.

### Por qué no cierra como negocio

- **Cold start con la peor variante.** Un conductor varado no espera a que crezca
  la red. Sin grúa en 20 minutos, se va y no vuelve. Hace falta densidad de oferta
  *antes* del primer usuario.
- **Frecuencia de uso: 1–2 veces por año y por persona.** Cero hábito, cero
  retención orgánica, CAC altísimo. Es lo opuesto a Uber, que se sostiene por
  frecuencia.
- **Nadie quiere pagar.** El conductor ya pagó la asistencia en su póliza. El
  cliente real sería la aseguradora o la empresa de asistencia.
- **El incumbente ya existe y tiene la distribución.** Connect Assistance, IKE,
  Europ Assistance, Ayuda Automotor y similares ya tienen red de grúas + call
  center + despacho, con contratos firmados. No se compite contra un vacío.
- **Sin acceso al sector.** Sin contactos en aseguradoras, brokers ni flotas, la
  validación comercial arranca desde cero absoluto.

### Dónde estaría el hueco real (si alguna vez se retomara como negocio)

No en el consumidor, sino en el **software de despacho para quien ya tiene la red**:
la capa operativa de esas empresas suele ser call center + WhatsApp, sin tracking,
con ETA inventada y sin métricas de SLA. Dos variantes: vender a la empresa de
asistencia, o vender a la flota de grúas.

Mismo motor técnico, cero problema de cold start. **Anotado, no perseguido.**

### Riesgos legales (no aplican al portfolio, aplicarían al negocio)

- Responsabilidad civil si la grúa daña el vehículo: ¿intermediario o prestador?
- Habilitación de remolque, regulada a nivel municipal/provincial.
- Datos de ubicación cruzados con datos de póliza: dato personal sensible.

---

## 4. Alcance

### Dentro

- Motor de matching geoespacial con restricciones reales
- Ciclo de ofertas con timeout y reasignación
- Máquina de estados del servicio con outbox de eventos
- Tracking en vivo (SSE)
- **Simulador de flota** — sin esto el proyecto no es demostrable
- Intake conversacional por voz/texto con LLM
- Infra como código, deploy real, observabilidad, load testing

### Fuera (recortado a propósito)

| Recorte | Motivo |
|---|---|
| Pagos | No aporta nada al portfolio |
| Apps nativas | PWA alcanza |
| ~~Auth elaborada~~ | **Recorte roto a propósito.** Ver 7.1: 4 roles con scoping por filas. Es de lo que más pesa en un portfolio backend |
| Gestión de taller (reparaciones, repuestos, presupuestos) | Remo rastrea custodia del vehículo, no el arreglo. `egresado_taller` es terminal |
| Multi-tenancy real | Las aseguradoras se modelan como datos, no como tenants |
| Panel de admin lindo | Funcional y feo está bien |

---

## 5. Arquitectura

### 5.1 Motor de matching

No es "la grúa más cercana". Es una asignación multi-restricción:

- **ETA por red vial real**, no distancia euclidiana
- **Compatibilidad de grúa**: plancha / gancho / pesados / eléctricos. Un EV no se
  remolca de cualquier forma; un auto con caja automática tampoco.
- **Zona de cobertura contractual** y SLA distinto por aseguradora
- **Estado de flota**: disponible / en servicio / fin de turno

### 5.2 Ciclo de oferta

Es donde vive la miga técnica.

```
mejor candidato → oferta (TTL 45s) → ¿acepta?
                                      ├─ sí  → asignado
                                      ├─ no  → siguiente candidato
                                      └─ timeout → siguiente candidato
```

Problemas a resolver de verdad: timeouts distribuidos, idempotencia, condiciones
de carrera (dos operadores tocando el mismo pedido), y reasignación cuando el
grúero cancela a mitad de camino.

### 5.3 Máquina de estados del servicio

```
solicitado → asignado → en_camino → en_sitio → remolcando → entregado
                                                              ↓
                                            ingresado_taller → egresado_taller
```

Cancelable en casi todos los nodos. Eventos por **outbox pattern**. Esto es lo que
separa un CRUD de un sistema.

**Cadena de custodia (importante):** `entregado` lo declara el **grúero**;
`ingresado_taller` lo confirma el **taller**. Son dos eventos separados de actores
distintos a propósito. El hueco entre ambos es donde viven las disputas de
responsabilidad (¿el auto llegó rayado o se rayó ahí?). Si no coinciden en un tiempo
razonable → discrepancia → alerta al operador.

`egresado_taller` es un **evento terminal**, no la puerta a un módulo de taller.
Remo rastrea la custodia del vehículo, no la reparación. Ver sección 4.

### 5.4 Simulador de flota

**No es opcional.** Binario aparte que levanta ~50 grúas virtuales moviéndose
sobre calles reales de AMBA, aceptando y rechazando ofertas con probabilidades
configurables, y cancelando a veces.

Sin simulador hay una API que nadie puede ver funcionando. Con simulador hay un
video de 90 segundos del sistema despachando en tiempo real — y una herramienta de
load testing gratis.

**Versión geo del simulador:** las grúas no se mueven con random walk — quedan
atravesando manzanas y la demo se ve falsa. Se le pide una ruta a OSRM entre dos
puntos y se **interpola la posición sobre la polyline** según el tiempo transcurrido.
Las grúas circulan por calles reales. Es más trabajo y es la diferencia entre un
video que impresiona y uno que no.

### 5.5 Capa geoespacial

Es el corazón técnico del sistema.

#### El error a evitar

Modelar esto como "la grúa más cercana" con distancia euclidiana o haversine. En
AMBA es catastrófico:

- Una grúa a **800 m en línea recta** puede estar del otro lado de la Panamericana
  sin cruce cercano → 12 minutos de diferencia
- El Riachuelo, las vías del tren y los accesos hacen que la línea recta mienta
  sistemáticamente

**Distancia ≠ tiempo.** Y lo que le importa a alguien varado es el tiempo.

#### Dos problemas geo distintos

| | Selección de candidatos | Cálculo de ETA |
|---|---|---|
| Pregunta | ¿Quién está *cerca*? | ¿Cuánto *tarda* cada uno? |
| Precisión | Aproximada | Exacta |
| Costo | Barato | Caro |
| Se corre sobre | Toda la flota | 15–20 candidatos |
| Herramienta | Índice espacial (Redis) | Motor de ruteo (OSRM) |

**Filtro barato primero, cálculo caro después.** Nunca calcular rutas para toda la
flota.

#### Pipeline completo

```
1. Incidente (lat,lon del GPS)
2. Snap a la red vial            → OSRM /nearest
3. Filtro de cobertura           → PostGIS ST_Covers (zonas de la aseguradora)
4. Candidatos cercanos           → Redis GEOSEARCH, anillos 5 / 10 / 20 km
5. Filtro duro de compatibilidad → tipo de grúa (plancha, gancho, pesados, EV)
6. ETA real de los N candidatos  → OSRM /table  ← UNA sola llamada
7. Scoring                       → ETA + SLA + carga + fairness
8. Ciclo de ofertas              → sección 5.2
9. Polyline para el mapa         → OSRM /route (solo el ganador)
```

El paso 6 es el punto clave: `/table` devuelve la matriz de tiempos de N orígenes a
1 destino en **una sola llamada**. Hacer N llamadas a `/route` sería el error de
novato. Mantener N chico (~20) acota el costo.

#### Dónde vive cada dato (decisión por volatilidad)

**Redis** — posiciones de flota en movimiento. Cambian cada 5–10 s por grúa.
Mandarlas a Postgres sería write amplification brutal: 50 grúas × 1 update cada 5 s
≈ 864k writes/día por un dato que se descarta al siguiente tick. Redis tiene
comandos geo nativos (`GEOADD` / `GEOSEARCH`, geohash por debajo).

**PostGIS** — todo lo estático y lo auditable: zonas de cobertura contractual,
incidentes, puntos de retiro y entrega, historial de servicios, trazas de rutas
completadas.

#### PostGIS: lo específico

```sql
-- geography, no geometry: distancias reales en metros sobre el globo
location  geography(Point, 4326)
area      geography(MultiPolygon, 4326)

CREATE INDEX idx_zone_area ON coverage_zones USING GIST (area);
```

- **`ST_DWithin`, nunca `ST_Distance(...) < x`.** `ST_DWithin` usa el índice GiST;
  `ST_Distance` en el WHERE fuerza seq scan sobre toda la tabla. Es la diferencia
  entre 2 ms y 2 segundos.
- **`geography` vs `geometry`**: `geography` es más lento pero da metros reales sin
  proyectar. Si hiciera falta optimizar, se proyecta a CRS local (UTM 21S,
  EPSG:32721) y se pasa a `geometry`. No vale la pena todavía.

#### Detalles de dominio que casi nadie modela

- **Snap a la calle correcta.** El GPS cae 30 m afuera. En Panamericana eso
  significa no saber si el auto está en la **autopista o en la colectora** — para
  una grúa la diferencia es enorme, se entra por lugares distintos. `/nearest`
  devuelve el segmento vial real.
- **Sentido de circulación.** En autopista la grúa debe llegar **por la mano
  correcta**. No alcanza el punto: hace falta el bearing. Se infiere de las
  posiciones GPS previas del celular, o se pregunta en el chat ("¿ibas para Capital
  o para Zona Norte?"). Es exactamente el tipo de dato que el chat captura y un
  formulario no (ver 8.4).
- **Anillos expansivos.** 5 km → 10 → 20 si no hay candidatos compatibles
  suficientes. Evita traer toda la flota y degrada con gracia en zonas de baja
  densidad.
- **El scoring no es solo ETA.** ETA + SLA contractual + carga actual del grúero +
  componente de fairness. Sin fairness, la misma grúa se lleva todo el trabajo.

#### Testing

Fixtures con **coordenadas reales de AMBA**, no puntos random: los dos lados del
Riachuelo, un punto sobre Panamericana y su colectora, el microcentro. Golden tests
de ETA que fallen si el ruteo cambia de comportamiento.

#### OSRM: build

Extract de Argentina desde Geofabrik → `osrm-extract` → `osrm-partition` +
`osrm-customize` (algoritmo MLD, permite actualizar tráfico) o `osrm-contract` (CH,
más rápido pero estático). Empezar con MLD.

**Costo real:** el grafo preparado de Argentina entera pide bastante RAM. Recortar
con `osmium` al bounding box de AMBA baja mucho el consumo y entra en una instancia
chica — para la demo alcanza y sobra.

### 5.6 Por qué NO Google Maps para el ruteo

**Decisión tomada: OSRM self-hosted en el camino caliente. Google queda fuera.**

Tres razones, en orden de importancia:

**1. Los ToS bloquean el diseño.** Google Maps Platform prohíbe almacenar y cachear
resultados de rutas (salvo excepciones acotadas) y prohíbe mostrar datos derivados
de Google sobre un mapa que no sea de Google. El diseño quiere guardar trazas de
ruta en PostGIS (5.5) y dibujar sobre MapLibre (§9). Las dos cosas chocan de frente.
No es un detalle legal abstracto: obliga a rediseñar el sistema alrededor de las
restricciones de un proveedor.

**2. El costo escala justo donde más se usa.** La Distance Matrix cobra por
*elemento* (par origen-destino). Un despacho con 20 candidatos = 20 elementos.
El load test de la fase 4: `200 pedidos × 20 candidatos = 4.000 elementos por
corrida`, y la gracia del simulador es correrlo muchas veces. *(Verificar pricing
actual — Google reestructuró su free tier recientemente.)*

**3. Rompe los tests.** La ETA de Google incorpora tráfico en vivo: cambia en cada
llamada. Los golden tests de ETA de 5.5 se vuelven imposibles. OSRM es determinista.

**El argumento que decide:** con OSRM, `git clone && docker compose up` funciona.
Con Google, quien clone el repo necesita cuenta de GCP, API key y tarjeta de
crédito. Un portfolio que no corre no es un portfolio.

**Y el punto de fondo (§1):** levantar OSRM implica bajar el extract, construir el
grafo, containerizarlo, dimensionar memoria, deployarlo y monitorearlo. Eso *es*
infra — el hueco que este proyecto existe para cerrar. Llamar a la API de Google
demuestra que se sabe leer documentación.

#### Dónde sí conviene un proveedor externo

| Necesidad | Herramienta | Por qué |
|---|---|---|
| ETA / matriz / ruteo | **OSRM self-hosted** | Volumen alto, determinista, gratis, sin ToS |
| Tiles del mapa | MapLibre + tiles OSM | Gratis, sin restricción de display |
| **Geocoding de direcciones** | **Georef (apis.datos.gob.ar)**, Google como fallback | OSM tiene cobertura despareja de numeración en AMBA |

El geocoding es el caso legítimo para un servicio externo: es **una llamada por
incidente**, no veinte, así que el costo es irrelevante. Georef es la API del
gobierno argentino para normalizar direcciones y localidades — gratis, local, y usar
datos públicos argentinos en un proyecto argentino se cuenta bien en el README.

#### Lo honesto en contra

Google gana claramente en **tráfico en tiempo real**. OSRM da tiempos libres de
congestión, así que las ETAs van a ser optimistas en hora pico. Para portfolio es
aceptable — y MLD permite inyectar perfiles de tráfico después, lo que en sí mismo
es un feature interesante para mostrar.

---

## 6. Modelo de dominio

### 6.1 La patente: identidad, no credencial

La idea original era usar la patente como ID de sesión. Es correcta como **punto
de entrada de la UI** y equivocada como **mecanismo de autenticación**.

La patente es un identificador **público**: está pintada en el paragolpes.

Si la patente sola da acceso:

- Cualquiera anota una patente en un estacionamiento y ve **dónde está ese auto ahora**
- Ve nombre, teléfono, póliza e historial de servicios
- Puede cancelar la grúa de alguien que está varado
- Puede consumirle el servicio del año

Y el crítico, porque es masivo: **el espacio de patentes es enumerable**. `AB123CD`
son ~45 millones de combinaciones, de las cuales existe una fracción. Un script
recorre el espacio y arma un mapa en vivo de dónde está cada auto. Rate limiting no
alcanza: cada request es legítima, el problema es que la patente sola autoriza.

> **La patente es un username, nunca una password.**

### 6.2 Además es mala primary key

Cuatro razones de modelado, independientes de la seguridad:

1. **El auto cambia de dueño.** El comprador heredaría el historial del vendedor.
2. **Una persona tiene varios autos.** Sesión = patente implicaría cuenta por vehículo.
3. **Las patentes se corrigen y se transfieren.** Cambiar la PK arrastra todas las FKs.
4. **Cambian de formato.** Convive `AAA123` (viejo) con `AB123CD` (Mercosur), más los
   patrones de motos.

### 6.3 Esquema

Patente como **clave natural del vehículo** con surrogate key UUID. La sesión
pertenece a la persona, no al auto.

```
users            id (uuid) · phone · name

vehicles         id (uuid) · plate_normalized (unique) · plate_display
                 · plate_format · make · model · year · tow_type_required

vehicle_owners   user_id · vehicle_id · valid_from · valid_to

policies         insurer_id · vehicle_id · coverage · valid_from · valid_to
                 · services_used_this_period
```

`vehicle_owners` con vigencia resuelve gratis la venta del auto: el dueño anterior
deja de ver los servicios nuevos, el nuevo no ve los viejos.

### 6.4 Normalización de patente

Mayúsculas, sin espacios ni guiones, y una decisión explícita sobre los caracteres
ambiguos (`O`/`0`, `I`/`1`). Se guarda `plate_normalized` para el índice único y
`plate_display` para mostrar formateada.

Buen lugar para un newtype en Rust que garantice la invariante por tipo:

```rust
pub struct Plate(String);

impl Plate {
    pub fn parse(raw: &str) -> Result<Self, PlateError> { /* … */ }
    pub fn normalized(&self) -> &str { &self.0 }
}
```

Si `Plate` solo se construye vía `parse`, nunca circula una patente inválida por el
sistema.

---

## 7. Autenticación

La tensión: cualquier segundo factor agrega fricción, y la premisa del producto es
la velocidad. **La resolución es mover la fricción fuera del momento de emergencia.**

**Onboarding (una vez, en momento tranquilo):** patente + OTP al teléfono de la
póliza. Se emite un token de larga duración ligado al dispositivo.

**Emergencia (todas las veces siguientes):** la app ya sabe quién es y qué auto
tiene. Muestra "¿Ford Ka AB123CD?" → un tap → tipo de falla → listo. El GPS ya dio
la ubicación. **Dos taps.**

**Dispositivo nuevo estando varado (el caso borde que importa):** un flujo de
emergencia no puede fallar duro por auth. Se pide OTP — 20 segundos más, solo la
primera vez en ese dispositivo. Si el SMS no llega, el fallback es el teléfono del
operador.

> Nunca se deja a alguien tirado en la ruta por un problema de autenticación.

La patente sigue siendo el campo visible en toda la UI: es el dato que la persona
tiene a mano y el que usa la aseguradora. Por debajo es una **búsqueda**, no una
autorización.

### 7.1 Autorización: roles y alcance

Cada rol ve una cosa distinta. Pero el problema real no es *qué puede hacer* cada
rol — es **qué filas puede ver**. Cada rol es un predicado, no un booleano.

| Rol | Ve | Alcance (el WHERE) |
|---|---|---|
| `driver` | Chat, sus servicios, tracking en vivo | Solo sus vehículos, vía `vehicle_owners` **vigente** |
| `tow_operator` (grúero) | Ofertas, navegación, cambios de estado | Solo los servicios asignados a él |
| `shop_staff` (taller) | Vehículos entrantes, confirmar ingreso/egreso | Solo servicios cuyo destino es **su** taller |
| `dispatcher` (admin) | Panel operativo, SLA, historial | Solo servicios de **su** organización |

> **Un admin sin alcance es una fuga de datos esperando a pasar.** "Ve todo el
> historial de las personas" nunca es la especificación correcta: el alcance es
> siempre la organización.

#### El patrón: que lo imponga el compilador

Mismo criterio que el newtype `Plate` (6.4). No disciplina — tipos.

```rust
pub enum AccessScope {
    Driver      { user_id: Uuid },
    TowOperator { operator_id: Uuid },
    Shop        { shop_id: Uuid },
    Org         { org_id: Uuid },
}
```

El repositorio **solo** expone:

```rust
fn find_services(scope: &AccessScope, filters: &Filters) -> Vec<Service>
```

No existe `find_all_services()`. Si la función insegura no existe, no se puede
llamar por accidente.

**El filtro va en la capa de repositorio, no en el controller.** Autorización en el
controller significa que el próximo endpoint la olvida. Ocultar un botón en el front
no es autorización.

*(Decisión abierta: PostgreSQL RLS como alternativa. Más fuerte, pero se complica
con el pool de conexiones — requiere `SET LOCAL` por transacción.)*

#### Roles: no es una columna en `users`

Un grúero también es conductor con su propio auto asegurado. Un dueño de taller
también maneja.

```
user_roles   user_id · role · scope_id · valid_from · valid_to
```

El mismo `user_id` puede ser `driver` y `shop_staff` del taller X. La sesión elige el
contexto activo.

#### Dos flujos de autenticación distintos

- **Conductores** → patente + OTP, token ligado al dispositivo (sección 7).
  Prioridad: velocidad en emergencia.
- **Grúeros, taller, admin** → usuarios B2B. Invitación desde la organización,
  email + contraseña o magic link. **Sin patente de por medio**, no hay urgencia y
  se puede ser más estricto.

El flujo de patente es **solo para conductores**.

#### Minimización de PII

El panel de admin es para operación y SLA: id de servicio, patente, tiempos,
estados, ETA prometida vs real, grúero asignado. **Para eso no hace falta el nombre
ni el teléfono de la persona.**

Los datos de contacto van detrás de una acción explícita ("ver datos de contacto")
que queda registrada en el `audit_log`, junto con todo cambio de estado. Barato de
implementar, y de lo más contable en una entrevista.

#### Tensión con el alcance

La sección 4 dice "auth elaborada — fuera, JWT simple, tres roles". Esto la
contradice, y **se rompe el recorte a propósito**: la autorización con scoping por
filas es de lo que más pesa en un portfolio backend, y la cadena de custodia es
dominio real, no adorno.

**Límite firme: cuatro roles y ni uno más**, con scoping por predicado desde el día
uno. Si aparece "y el supervisor de la aseguradora", ahí se corta.

---

## 8. Intake conversacional con IA

El ingreso principal es un chat: la persona entra a la página, va al chat y pide la
grúa ahí.

### 8.1 La trampa

Alguien varado, estresado, con lluvia, sosteniendo el celular con una mano.
Escribir una conversación es **peor** que dos taps. Y un chat que hace ocho
preguntas es un call center con pasos extra.

### 8.2 La versión que funciona

- **Voz primero, no texto.** Botón grande: "contame qué te pasó". Transcripción →
  LLM. Escribir es el fallback, no al revés.
- **Extracción one-shot, no interrogatorio.** Un mensaje → pedido estructurado
  completo → tarjeta de confirmación. Máximo dos repreguntas, y solo por lo que
  bloquea el despacho (ubicación imprecisa, vehículo desconocido).
- **El chat propone, el usuario confirma con un tap, el motor despacha.**
- **Streaming con la tarjeta llenándose en vivo** mientras habla. Es además el
  mejor plano del video de demo.

### 8.3 Regla dura de arquitectura

> **El LLM nunca está en el camino del despacho.** Produce un `ServiceRequest`
> validado contra schema y nada más. No elige la grúa, no decide cobertura, no
> cancela servicios, no confirma nada por su cuenta.

De ahí sale el failure mode correcto: **si el LLM se cae o alucina, se degrada a
formulario, no a "no hay servicio"**. En un sistema de emergencia eso no es
opcional.

### 8.4 Qué gana el chat que un formulario no captura

> *"estoy en el carril de la izquierda de Panamericana y no puedo salir del auto"*

Eso cambia la prioridad, el tipo de operativo y hasta si hay que avisar a tránsito.
Ese es el argumento real a favor del chat — no la comodidad.

---

## 9. Stack

| Capa | Elección | Por qué |
|---|---|---|
| API | Rust + Axum | Ya hay velocidad en esto; el ciclo de ofertas con tokio queda elegante |
| Datos | PostgreSQL + PostGIS | Índices geoespaciales de verdad |
| Ruteo / ETA | OSRM self-hosted, extract recortado a AMBA | Un contenedor Docker. ETA sobre calles reales. Ver 5.6: Google queda fuera |
| Geocoding | Georef (apis.datos.gob.ar) | Una llamada por incidente. Gratis y local |
| Colas / geo-index caliente | Redis | Ofertas con TTL, posiciones de flota |
| Front | PWA mínima + MapLibre | Solo lo necesario para la demo |
| LLM | API de Claude con tool calling, desde el propio servicio Rust | Sin microservicio Python aparte |
| **Infra** | **Terraform (provider de Docker) + GitHub Actions** | **El objetivo real del proyecto.** Sin nube: ver §1.1 |
| Front deployado | Render static site, modo demo con mock | Gratis, no expira, no pide tarjeta |

### 9.1 Estructura del repositorio

**Decisión tomada: un solo repositorio.** No tres (back / base de datos / UI).

Tres repos para un proyecto de una persona es costo sin beneficio: PRs cruzadas,
versiones desincronizadas, tres pipelines de CI, y quien mire el proyecto tiene que
clonar tres cosas para entender una.

La base de datos como repo aparte es el caso más claramente equivocado: las
migraciones son código que **pertenece al servicio dueño del schema**. Separarlas
garantiza que en algún momento código y schema queden desincronizados.

**Layout completo y convenciones de código: ver `CONVENCIONES.md`.** Resumen:

```
remo/
├── src/                     # crate único, módulos por capa
│   ├── bin/simulator.rs
│   ├── config/ constant/ controllers/ core/ dtos/ enums/
│   ├── mappers/ models/ repositories/ services/ stub/ utils/
├── migrations/
├── data/                    # fixtures geo reales de AMBA
├── web/                     # PWA (Vite + React + TS + MapLibre)
├── infra/                   # Terraform: modules/ + envs/{dev,prod}
├── docs/
├── .github/workflows/
└── docker-compose.yml       # Postgres+PostGIS, Redis, OSRM para desarrollo local
```

> **Corrección respecto de la versión inicial de este documento:** se había propuesto
> un *workspace* con crates separados (`domain`, `dispatch`, `storage`, `api`) para
> que el compilador impusiera el límite dominio↔storage. Se descarta: para un
> proyecto de una persona el costo de coordinación supera al beneficio, y la
> separación por capas se sostiene igual con módulos. El simulador se resuelve con
> `src/bin/`.

**Estructura de repo ≠ topología de deploy.** Un solo repo sigue produciendo
artefactos separados: contenedor de la API, contenedor del simulador, y el front
estático a S3/CloudFront.

**Bonus:** `docker compose up` levanta todo el stack local (Postgres+PostGIS, Redis,
OSRM). Quien clone el repo lo tiene andando en un comando — con tres repos eso es
imposible, y es lo primero que hace alguien que mira el proyecto.

Tres repos tendrían sentido con equipos distintos y cadencias de release distintas.
No es el caso.

**Costo asumido:** el CI necesita filtrado por paths para no recompilar todo en cada
push (cambios en `infra/` no deberían disparar el build de Rust).

---

## 10. Fases

| Fase | Duración | Contenido |
|---|---|---|
| **0** | 1 fin de semana | Esqueleto de infra en Terraform (deploy de un "hola mundo") + modelo de dominio en papel: tipos de grúa, estados, transiciones válidas, eventos |
| **1** | ~2 semanas | Dominio + PostGIS + matching sincrónico. Un endpoint que recibe pedido y devuelve la mejor grúa. Tests con fixtures geográficos reales |
| **2** | ~2 semanas | Ciclo de ofertas, timeouts, reasignación, outbox |
| **3** | ~1 semana | Simulador de flota + tracking SSE. El proyecto se vuelve visible |
| **4** | ~2 semanas | Observabilidad, load test con el simulador a 200 pedidos concurrentes, CI/CD completo |
| **5** | opcional | Intake con LLM (sección 8) |

**Decisión tomada:** la infra va en fase 0, no al final. Si la infra queda para el
final, no se hace, y el proyecto pierde su razón de ser (sección 1).

---

## 11. Riesgos del proyecto

| Riesgo | Mitigación |
|---|---|
| **Llegar a fase 3, que se vea lindo, y nunca hacer la infra** | Infra en fase 0. Es el riesgo principal |
| Scope creep hacia features de producto (pagos, ratings, chat de soporte) | Sección 4 "Fuera" es vinculante |
| El simulador se posterga y el proyecto queda no-demostrable | Fase 3 no se salta |
| Costos inesperados de nube | **Eliminado por diseño** (§1.1): no hay cuenta de nube ni tarjeta asociada |
| Terraform es nuevo para mí | La fase 0 no es un fin de semana sino ~1 semana de ratos. Se aprende con el provider de Docker, sobre el propio entorno de desarrollo |
| El chat con LLM se vuelve el proyecto entero | Fase 5, opcional, y con la regla dura de 8.3 |

---

## 12. Para el README público

Vale documentar como decisión de diseño el recorrido de la patente: se empezó
usándola como ID de sesión y se cambió al detectar que es enumerable. Explicar el
ataque.

Eso distingue a alguien que piensa en amenazas de alguien que conecta librerías —
y es mejor historia que "usé JWT porque sí".

---

## 13. Decisiones abiertas

- [ ] AWS ECS vs EKS (EKS enseña más, cuesta más y tarda más)
- [ ] Caracteres ambiguos en la normalización de patente: ¿colapsar `O`→`0` o rechazar?
- [ ] Proveedor de transcripción de voz para el intake
- [ ] ¿El tracking en vivo va por SSE o WebSocket? (SSE alcanza si es unidireccional)
- [ ] Fuente de datos de flota simulada: ¿posiciones random sobre red vial o rutas realistas?
