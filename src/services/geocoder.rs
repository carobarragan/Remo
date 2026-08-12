//! Geocodes street addresses using Argentina's Georef API.

use serde_json::Value;

use crate::core::errors::AppError;

const GEOREF_API_URL: &str = "https://apis.datos.gob.ar/georef/api/direcciones";

/// Geocodes an Argentine street address into (lat, lon).
/// # Errors
/// [`AppError::Internal`] on network failure or if no results are returned.
pub async fn geocode(client: &reqwest::Client, address: &str) -> Result<(f64, f64), AppError> {
    let resp = client
        .get(GEOREF_API_URL)
        .query(&[("direccion", address), ("max", "1")])
        .send()
        .await
        .map_err(|e| AppError::Internal(format!("Georef request error: {e}")))?;

    let json: Value = resp
        .json()
        .await
        .map_err(|e| AppError::Internal(format!("Georef parse error: {e}")))?;

    let first = json["direcciones"]
        .as_array()
        .and_then(|arr| arr.first())
        .ok_or_else(|| AppError::Internal("Georef: no results".to_string()))?;

    let lat = first["ubicacion"]["lat"]
        .as_f64()
        .ok_or_else(|| AppError::Internal("Georef: missing lat".to_string()))?;
    let lon = first["ubicacion"]["lon"]
        .as_f64()
        .ok_or_else(|| AppError::Internal("Georef: missing lon".to_string()))?;

    Ok((lat, lon))
}

// End of File
