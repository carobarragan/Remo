# Fase 5 — Intake Conversacional con LLM

> Sistema de despacho de grúas Remo.
> Fase 5 del roadmap definido en `docs/ANALISIS.md` sección 10.

---

## 1. Objetivo

Reemplazar la página de formulario `RequestTow` con un intake conversacional
por voz/texto. El usuario describe su situación, Claude extrae los datos
estructurados via tool calling, y una tarjeta de confirmación se llena en
tiempo real via streaming SSE. Si el LLM falla en cualquier punto, la UI
degrada al formulario manual existente.

El resultado visible: un flujo de "contame qué te pasó" → tarjeta llenándose
en vivo → un tap para confirmar → despacho.

---

## 2. Restricciones

- **Costo mínimo.** Claude API con el modelo más barato que soporte tool
  calling (claude-haiku-4-5-20251001). La transcripción de voz es gratis via Web Speech API
  del navegador.
- **`ANTHROPIC_API_KEY` opcional.** Si no está configurada, el endpoint
  devuelve 503 y el frontend muestra el formulario directo. El proyecto
  sigue funcionando sin API key.
- **El LLM nunca está en el camino del despacho** (regla 8.3 del análisis).
  Produce un `ServiceRequest` validado y nada más. El despacho lo ejecuta
  el `POST /api/v1/dispatches` existente, solo si el usuario confirma.
- **Crate único.** No se agrega SDK de Anthropic — se usa la HTTP API
  directo con `reqwest` + streaming.
- **Máximo 2 repreguntas.** Después degrada a formulario pre-llenado con lo
  que ya se extrajo.

---

## 3. Arquitectura

```
Browser                         Backend                          Claude API
──────                         ───────                          ──────────
1. Mic → Web Speech API
2. Texto transcrito ──POST /api/v1/intake──→ IntakeService
                                              │
                                              ├─ Arma prompt + tool definition
                                              ├─ Llama Claude API (streaming) ──→ Claude
                                              │                                    │
                                              │  ←── SSE tokens ──────────────────┘
                                              │
3. ←── SSE stream ────────────────────────────┘
   (tarjeta llenándose)
                                              │
                                  Tool call → extract_service_request
                                              │
4. ←── SSE final: ServiceRequest completo ────┘

5. Usuario confirma ──POST /api/v1/dispatches──→ (flujo existente)
```

### 3.1 Componentes nuevos

- **`IntakeService`** — orquesta la llamada a Claude, parsea el stream,
  reenvía eventos SSE al cliente, geocodifica si hace falta.
- **`IntakeController`** — endpoint SSE `POST /api/v1/intake`.
- **`VoiceInput`** — componente React con botón de micrófono + Web Speech API.
- **`IntakeCard`** — tarjeta de confirmación que se llena campo por campo.

### 3.2 Endpoint

`POST /api/v1/intake`

Request body:
```json
{
  "message": "Se me pinchó una rueda en Panamericana, soy AB123CD, auto nafta",
  "location": { "lat": -34.6037, "lon": -58.3816 },
  "conversation_id": null
}
```

- `message`: texto libre del usuario (transcripción de voz o texto escrito).
- `location`: coordenadas GPS del navegador, `null` si el usuario las denegó.
- `conversation_id`: `null` en el primer mensaje, UUID en repreguntas.

Response: SSE stream (`text/event-stream`).

### 3.3 Eventos SSE

| Evento | Data | Cuándo |
|--------|------|--------|
| `thinking` | `{ "text": "Procesando..." }` | Al iniciar la llamada a Claude |
| `field` | `{ "key": "plate", "value": "AB123CD" }` | Cada campo extraído del tool call |
| `question` | `{ "text": "¿Cuál es la patente?", "conversation_id": "uuid" }` | Si falta dato crítico |
| `complete` | `{ ...ServiceRequest completo }` | Request listo para confirmar |
| `error` | `{ "fallback": true, "partial": { ... } }` | Fallo → degradar a formulario |

### 3.4 Claude tool definition

Se define un tool `extract_service_request`:

```json
{
  "name": "extract_service_request",
  "description": "Extracts structured vehicle service request data from the user's natural language description of their roadside situation.",
  "input_schema": {
    "type": "object",
    "properties": {
      "plate": {
        "type": "string",
        "description": "Argentine vehicle plate (e.g. AB123CD or AB 123 CD)"
      },
      "class": {
        "type": "string",
        "enum": ["car", "motorcycle", "heavy_vehicle"],
        "description": "Vehicle class"
      },
      "fuel": {
        "type": "string",
        "enum": ["combustion", "electric", "plugin_hybrid"],
        "description": "Fuel type"
      },
      "drivetrain": {
        "type": "string",
        "enum": ["fwd", "rwd", "awd"],
        "description": "Drivetrain type"
      },
      "transmission": {
        "type": "string",
        "enum": ["manual", "automatic"],
        "description": "Transmission type"
      },
      "low_clearance": {
        "type": "boolean",
        "description": "Whether the vehicle has low/sport clearance"
      },
      "address": {
        "type": "string",
        "description": "Street address mentioned by user, for geocoding. Only if no GPS coordinates were provided."
      },
      "summary": {
        "type": "string",
        "description": "Brief summary of the situation for the dispatcher"
      }
    },
    "required": ["plate", "class"]
  }
}
```

System prompt (in Spanish, matching the user's context):
```
Sos el asistente de intake de Remo, un sistema de grúas. El usuario está
varado y te describe su situación. Extraé los datos del vehículo usando la
tool extract_service_request.

Reglas:
- Si el usuario te da la patente y el tipo de vehículo, llamá al tool.
- Para campos que el usuario no mencionó, usá defaults razonables:
  fuel=combustion, drivetrain=fwd, transmission=manual, low_clearance=false.
- Si no podés deducir la patente o el tipo de vehículo, pedí ESO y nada más.
  No hagas más de una pregunta por mensaje.
- Si el usuario mencionó una dirección, extraela en el campo address.
- El campo summary es un resumen breve para el despachante.
- Respondé siempre en español.
```

### 3.5 Geocoding (Georef)

Si Claude devuelve `address` y no hay GPS:

```
GET https://apis.datos.gob.ar/georef/api/direcciones?direccion={address}&max=1
```

Response → `lat`, `lon` del primer resultado. Si falla o no hay resultado,
se emite un `question` pidiendo la ubicación.

### 3.6 Manejo de conversación (repreguntas)

- Primer mensaje: `conversation_id = null`, se genera un UUID.
- Si Claude responde con texto (no tool call), se emite `question` con el
  `conversation_id`.
- El frontend manda la respuesta del usuario como un nuevo
  `POST /api/v1/intake` con el mismo `conversation_id`.
- El backend mantiene un historial en memoria (HashMap con TTL de 5 minutos)
  indexado por `conversation_id`.
- Máximo 2 repreguntas. Al tercero, se emite `error` con `partial` (lo que
  se haya podido extraer) y el frontend degrada a formulario pre-llenado.

---

## 4. Frontend

### 4.1 RequestTow.tsx refactorizado

Tres estados internos:

**Estado `chat` (default):**
- Botón grande de micrófono: "Contame qué te pasó"
- Input de texto debajo: "o escribí acá"
- Pide permiso de geolocalización al cargar
- Al hablar, Web Speech API transcribe y muestra el texto en vivo
- Al enviar → `POST /api/v1/intake` → pasa a estado `streaming`

**Estado `streaming`:**
- Bubble del usuario con su mensaje
- `IntakeCard` aparece y se llena campo por campo con los eventos `field`
- Si llega `question`: bubble del asistente con la pregunta, input para responder
- Si llega `complete`: tarjeta completa con botón "Confirmar despacho"
- Si llega `error`: pasa a estado `form`

**Estado `form` (fallback):**
- Formulario manual (el que existe hoy)
- Pre-llenado con `partial` si se extrajo algo
- Link "prefiero completar yo" visible desde el estado `chat` también

### 4.2 VoiceInput.tsx

- Detecta soporte de `webkitSpeechRecognition` / `SpeechRecognition`
- Si no soporta: oculta el micrófono, muestra solo input de texto
- Configura: `lang="es-AR"`, `continuous=false`, `interimResults=true`
- Muestra transcripción parcial mientras habla
- Al terminar (`onresult` final): emite el texto al padre

### 4.3 IntakeCard.tsx

- Recibe un objeto `fields: Record<string, string | null>`
- Cada campo se muestra con un ícono de check cuando llega
- Campos: Patente, Tipo, Combustible, Tracción, Transmisión, Ubicación, Problema
- Animación sutil al llenarse cada campo (fade-in)
- Botón "Confirmar despacho" aparece solo cuando `complete` llega

---

## 5. Archivos

### 5.1 Archivos nuevos

```
src/services/intake_service.rs    — orquesta Claude API + Georef + SSE
src/controllers/intake_controller.rs — endpoint POST /api/v1/intake
src/dtos/intake_dto.rs            — IntakeRequest, IntakeEvent
web/src/components/VoiceInput.tsx  — botón mic + Web Speech API
web/src/components/IntakeCard.tsx  — tarjeta de confirmación streaming
```

### 5.2 Archivos modificados

```
src/controllers/mod.rs   — pub mod intake_controller
src/services/mod.rs      — pub mod intake_service
src/dtos/mod.rs          — pub mod intake_dto
src/core/config.rs       — anthropic_api_key: Option<String>
src/main.rs              — montar ruta /api/v1/intake
web/src/pages/RequestTow.tsx — refactorizar con chat + tarjeta + fallback
web/src/api.ts           — función intakeRequest() con SSE
```

### 5.3 Dependencias

No se agregan dependencias nuevas a Cargo.toml. Se usa `reqwest` (ya existe)
para llamar a Claude API y Georef. El streaming SSE al cliente usa
`tokio-stream` (ya existe).

---

## 6. Cadena de degradación

| Fallo | Comportamiento |
|-------|---------------|
| `ANTHROPIC_API_KEY` no configurada | Endpoint devuelve 503, frontend muestra formulario directo |
| Claude API timeout/error | SSE emite `error`, frontend degrada a formulario |
| Claude no llama al tool (responde texto) | Se trata como repregunta si quedan intentos, si no → formulario |
| Claude devuelve schema inválido | Validación server-side rechaza, SSE emite `error` |
| Web Speech API no disponible | Botón mic se oculta, queda solo input de texto |
| GPS denegado + sin dirección en texto | `question` pide la dirección |
| GPS denegado + sin dirección + sin respuesta | Degrada a formulario |
| Georef API caída | Si había GPS, se usa. Si no → `question` pide coords o degrada |
| Más de 2 repreguntas | Degrada a formulario pre-llenado con lo extraído |

Principio: cada fallo termina en formulario manual, nunca en "no hay servicio".

---

## 7. Fuera de alcance

| Item | Motivo |
|------|--------|
| Whisper / transcripción server-side | Restricción $0, Web Speech API alcanza |
| Historial persistente de conversaciones | No necesario, TTL de 5 min en memoria |
| Múltiples idiomas | Solo español argentino |
| Streaming de audio al backend | La transcripción es client-side |
| El LLM elige la grúa o decide cobertura | Regla 8.3 del análisis |
