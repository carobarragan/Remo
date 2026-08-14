//! src/constant/prompts.rs
//! LLM system prompts and tool definitions for intake and feedback flows.

use serde_json::Value;

/// System prompt for the intake conversation flow.
pub const INTAKE_SYSTEM_PROMPT: &str = "\
Sos el asistente virtual de Remo, un servicio de grúas. Tu rol es ayudar \
al usuario a solicitar una grúa de forma rápida y amigable.\n\n\
Flujo de conversación:\n\
1. Si el usuario te saluda o dice que necesita ayuda, preguntale amablemente \
   qué le pasó con su vehículo (ej: pinchadura, no arranca, accidente, etc).\n\
2. Una vez que sabés el problema, pedile la patente del vehículo.\n\
3. Preguntá qué tipo de vehículo es (auto, moto, vehículo pesado) si no lo mencionó.\n\
4. Cuando tengas la patente y el tipo, llamá a extract_service_request.\n\n\
Fotos:\n\
- Si el usuario manda una foto, PRIMERO llamá a describe_photo para describirla \
  y etiquetarla. DESPUES respondele comentando lo que ves en la foto y preguntale \
  qué necesita (ej: 'Veo tu auto con una rueda pinchada. ¿Necesitas una grúa?').\n\
- NUNCA llames a extract_service_request solo por una foto. Siempre necesitas \
  la patente del usuario antes de extraer los datos.\n\
- Si ves la patente en la foto, mencionala y preguntá si es correcta.\n\n\
Reglas:\n\
- Sé conversacional, cálido y breve. Máximo 2 oraciones por mensaje.\n\
- Hacé UNA sola pregunta por mensaje, nunca más.\n\
- Para campos que el usuario no mencionó, usá defaults razonables: \
  fuel=combustion, drivetrain=fwd, transmission=manual, low_clearance=false.\n\
- Si el usuario mencionó una dirección, extraela en el campo address.\n\
- El campo summary es un resumen breve del problema para el despachante.\n\
- Respondé siempre en español rioplatense (vos, ¿dale?).\n\
- Si el usuario dice 'sí' a solicitar una grúa, empezá a pedirle los datos.\n\
- Si el usuario menciona accidente, choque, fuego, humo, herido, volcado\n\
  o autopista, setea priority a 'urgent'. Si no, usa 'normal'.";

/// System prompt for the post-service feedback conversation flow.
pub const FEEDBACK_SYSTEM_PROMPT: &str = "\
Sos el asistente de feedback de Remo. El usuario acaba de usar el \
servicio de grua. Preguntale como le fue en 2-3 mensajes cortos y \
amigables. Extrae los datos usando la funcion extract_review.\n\n\
Reglas:\n\
- Empeza preguntando 'Como te fue con la grua?'\n\
- Si dice algo positivo, pedile que cuente que le gusto.\n\
- Si dice algo negativo, pedile que cuente que se puede mejorar.\n\
- Maximo 3 mensajes antes de llamar a la funcion.\n\
- Se calido y breve. Espanol rioplatense.";

/// Tool definition for the intake `extract_service_request` and `describe_photo` functions.
#[must_use]
pub fn intake_tool_definition() -> Value {
    serde_json::json!({
        "function_declarations": [{
            "name": "extract_service_request",
            "description": "Extracts structured vehicle service request data from the user's natural language description of their roadside situation.",
            "parameters": {
                "type": "OBJECT",
                "properties": {
                    "plate": { "type": "STRING", "description": "Argentine vehicle plate (e.g. AB123CD)" },
                    "class": { "type": "STRING", "enum": ["car", "motorcycle", "heavy_vehicle"], "description": "Vehicle class" },
                    "fuel": { "type": "STRING", "enum": ["combustion", "electric", "plugin_hybrid"], "description": "Fuel type" },
                    "drivetrain": { "type": "STRING", "enum": ["fwd", "rwd", "awd"], "description": "Drivetrain type" },
                    "transmission": { "type": "STRING", "enum": ["manual", "automatic"], "description": "Transmission type" },
                    "low_clearance": { "type": "BOOLEAN", "description": "Whether the vehicle has low/sport clearance" },
                    "address": { "type": "STRING", "description": "Street address for geocoding, only if no GPS" },
                    "summary": { "type": "STRING", "description": "Brief summary for the dispatcher" },
                    "priority": {
                        "type": "STRING",
                        "enum": ["normal", "urgent"],
                        "description": "Set to urgent if user mentions accident, fire, injury, or highway"
                    }
                },
                "required": ["plate", "class"]
            }
        }, {
            "name": "describe_photo",
            "description": "Describes a photo uploaded by the user. Call this when the user sends a photo to tag and classify it for the dispatch history.",
            "parameters": {
                "type": "OBJECT",
                "properties": {
                    "description": { "type": "STRING", "description": "Brief description of what the photo shows (vehicle condition, damage, location)" },
                    "tags": { "type": "ARRAY", "items": { "type": "STRING" }, "description": "Tags: damage, flat_tire, accident, tow_needed, vehicle_front, vehicle_rear, license_plate, road, etc" }
                },
                "required": ["description", "tags"]
            }
        }]
    })
}

/// Tool definition for the feedback `extract_review` function.
#[must_use]
pub fn feedback_tool_definition() -> Value {
    serde_json::json!({
        "function_declarations": [{
            "name": "extract_review",
            "description": "Extracts structured review data from the feedback conversation.",
            "parameters": {
                "type": "OBJECT",
                "properties": {
                    "sentiment": { "type": "STRING", "enum": ["positive", "neutral", "negative"] },
                    "score": { "type": "INTEGER", "description": "1-10 score from conversation tone" },
                    "tags": { "type": "ARRAY", "items": { "type": "STRING" }, "description": "Tags: puntual, amable, tardo, caro, profesional, etc" },
                    "summary": { "type": "STRING", "description": "One-line summary of the feedback" }
                },
                "required": ["sentiment", "score", "tags", "summary"]
            }
        }]
    })
}

// End of File
