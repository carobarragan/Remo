//! src/services/route_engine.rs
//! Port for travel-time estimation. Ships with a haversine PLACEHOLDER; the OSRM adapter
//! (real road ETA) lands with the geo infra session. See docs/ANALISIS.md 5.5-5.6.

use std::f64::consts::PI;
use std::sync::Arc;

use async_trait::async_trait;

use crate::{core::errors::AppError, models::geo_models::Coord};

/// A source of travel-time estimates (a port). The OSRM `/table` adapter replaces the placeholder.
#[cfg_attr(test, mockall::automock)]
#[async_trait]
pub trait RouteEngine: Send + Sync {
    /// ETA in seconds from each origin to the destination (batch — OSRM `/table` shape, one call).
    /// # Errors
    /// [`AppError`] if the routing backend fails.
    async fn etas(&self, origins: &[Coord], destination: Coord) -> Result<Vec<f64>, AppError>;

    /// Returns a route (polyline) from origin to destination as a list of coordinates.
    /// # Errors
    /// [`AppError`] if the routing backend fails.
    async fn route(&self, origin: Coord, destination: Coord) -> Result<Vec<Coord>, AppError>;
}

/// DI alias for the matching layer.
pub type DynRouteEngine = Arc<dyn RouteEngine>;

/// PLACEHOLDER engine: great-circle distance at a fixed average speed. 5.5 warns this "lies" in
/// AMBA (straight line ≠ road time); it exists only until OSRM is wired in.
pub struct HaversineRouteEngine {
    avg_kmh: f64,
}

impl HaversineRouteEngine {
    /// Creates a placeholder engine assuming the given average speed (km/h).
    #[must_use]
    pub fn new(avg_kmh: f64) -> Self {
        Self { avg_kmh }
    }
}

impl Default for HaversineRouteEngine {
    fn default() -> Self {
        Self::new(30.0)
    }
}

#[async_trait]
impl RouteEngine for HaversineRouteEngine {
    async fn etas(&self, origins: &[Coord], destination: Coord) -> Result<Vec<f64>, AppError> {
        let etas = origins
            .iter()
            .map(|origin| haversine_km(*origin, destination) / self.avg_kmh * 3600.0)
            .collect();
        Ok(etas)
    }

    async fn route(&self, origin: Coord, destination: Coord) -> Result<Vec<Coord>, AppError> {
        Ok(vec![origin, destination])
    }
}

/// OSRM-backed route engine: real road ETAs and routes via a self-hosted OSRM instance.
pub struct OsrmRouteEngine {
    base_url: String,
    client: reqwest::Client,
}

impl OsrmRouteEngine {
    /// Creates a new engine pointing at the given OSRM base URL (e.g. `http://localhost:5000`).
    #[must_use]
    pub fn new(base_url: String) -> Self {
        Self {
            base_url: base_url.trim_end_matches('/').to_string(),
            client: reqwest::Client::new(),
        }
    }
}

#[async_trait]
impl RouteEngine for OsrmRouteEngine {
    async fn etas(&self, origins: &[Coord], destination: Coord) -> Result<Vec<f64>, AppError> {
        // Build coords string: each origin, then destination (last index)
        let coords: Vec<String> = origins
            .iter()
            .chain(std::iter::once(&destination))
            .map(|c| format!("{},{}", c.lon, c.lat))
            .collect();
        let coords_str = coords.join(";");
        let dest_idx = origins.len();
        let url = format!(
            "{}/table/v1/driving/{}?destinations={dest_idx}",
            self.base_url, coords_str
        );
        let resp: serde_json::Value = match self.client.get(&url).send().await {
            Ok(r) => match r.json().await {
                Ok(j) => j,
                Err(e) => return Err(AppError::Internal(format!("OSRM table parse error: {e}"))),
            },
            Err(e) => return Err(AppError::Internal(format!("OSRM table request error: {e}"))),
        };
        let durations = match resp["durations"].as_array() {
            Some(arr) => arr,
            None => return Err(AppError::Internal("OSRM table: missing durations".to_string())),
        };
        let mut etas = Vec::with_capacity(origins.len());
        for row in durations.iter().take(origins.len()) {
            let eta = match row.as_array().and_then(|r| r.first()).and_then(|v| v.as_f64()) {
                Some(val) => val,
                None => {
                    return Err(AppError::Internal(
                        "OSRM table: invalid duration value".to_string(),
                    ));
                }
            };
            etas.push(eta);
        }
        Ok(etas)
    }

    async fn route(&self, origin: Coord, destination: Coord) -> Result<Vec<Coord>, AppError> {
        let url = format!(
            "{}/route/v1/driving/{},{};{},{}?geometries=geojson&overview=full",
            self.base_url, origin.lon, origin.lat, destination.lon, destination.lat
        );
        let resp: serde_json::Value = match self.client.get(&url).send().await {
            Ok(r) => match r.json().await {
                Ok(j) => j,
                Err(e) => return Err(AppError::Internal(format!("OSRM route parse error: {e}"))),
            },
            Err(e) => return Err(AppError::Internal(format!("OSRM route request error: {e}"))),
        };
        let coords = match resp["routes"][0]["geometry"]["coordinates"].as_array() {
            Some(arr) => arr,
            None => {
                return Err(AppError::Internal(
                    "OSRM route: missing coordinates".to_string(),
                ));
            }
        };
        let polyline: Vec<Coord> = coords
            .iter()
            .filter_map(|pair| {
                let arr = pair.as_array()?;
                let lon = arr.first()?.as_f64()?;
                let lat = arr.get(1)?.as_f64()?;
                Some(Coord::new(lat, lon))
            })
            .collect();
        match polyline.is_empty() {
            true => Err(AppError::Internal("OSRM route: empty polyline".to_string())),
            false => Ok(polyline),
        }
    }
}

/// Great-circle distance in kilometers between two coordinates.
#[must_use]
pub fn haversine_km(a: Coord, b: Coord) -> f64 {
    const EARTH_KM: f64 = 6371.0;
    let to_rad = |degrees: f64| degrees * PI / 180.0;
    let dlat = to_rad(b.lat - a.lat);
    let dlon = to_rad(b.lon - a.lon);
    let lat1 = to_rad(a.lat);
    let lat2 = to_rad(b.lat);
    let h = (dlat / 2.0).sin().powi(2) + lat1.cos() * lat2.cos() * (dlon / 2.0).sin().powi(2);
    2.0 * EARTH_KM * h.sqrt().asin()
}

// ─── Tests ───────────────────────────────────────────────────────────────────

/// Unit test cases
#[cfg(test)]
mod tests {
    use super::*;

    /// Scenario:
    /// Two AMBA points about 3 km apart, and the same point
    /// Expectation:
    /// The distance is roughly right and identical points measure zero
    #[test]
    fn when_measuring_haversine_should_be_roughly_right() {
        let obelisco = Coord::new(-34.6037, -58.3816);
        let same = haversine_km(obelisco, obelisco);
        assert!(same < 0.001);

        // ~3.3 km north
        let north = Coord::new(-34.5740, -58.3816);
        let km = haversine_km(obelisco, north);
        assert!((3.0..3.6).contains(&km), "expected ~3.3 km, got {km}");
    }

    /// Scenario:
    /// The placeholder engine estimates ETAs for two origins
    /// Expectation:
    /// The closer origin has the smaller ETA, and both are positive
    #[tokio::test]
    async fn when_estimating_etas_should_rank_by_distance() {
        let engine = HaversineRouteEngine::new(30.0);
        let destination = Coord::new(-34.6037, -58.3816);
        let near = Coord::new(-34.6100, -58.3816);
        let far = Coord::new(-34.7000, -58.3816);

        let etas = engine.etas(&[near, far], destination).await.unwrap();

        assert_eq!(2, etas.len());
        assert!(etas[0] > 0.0);
        assert!(etas[0] < etas[1]);
    }

    /// Scenario:
    /// OSRM returns a valid table response with two duration rows
    /// Expectation:
    /// The parsed ETAs match the values in the JSON response
    #[tokio::test]
    async fn when_osrm_returns_valid_table_should_parse_etas() {
        let mut server = mockito::Server::new_async().await;
        let mock = server
            .mock(
                "GET",
                mockito::Matcher::Regex(r"^/table/v1/driving/.*".to_string()),
            )
            .with_status(200)
            .with_body(r#"{"durations":[[120.5],[240.1]],"code":"Ok"}"#)
            .create_async()
            .await;

        let engine = OsrmRouteEngine::new(server.url());
        let origin_near = Coord::new(-34.6100, -58.3816);
        let origin_far = Coord::new(-34.7000, -58.3816);
        let dest = Coord::new(-34.6037, -58.3816);

        let etas = engine.etas(&[origin_near, origin_far], dest).await.unwrap();

        assert_eq!(2, etas.len());
        assert!((120.5 - etas[0]).abs() < 0.01);
        assert!((240.1 - etas[1]).abs() < 0.01);
        mock.assert_async().await;
    }

    /// Scenario:
    /// OSRM returns a valid route response with three coordinate pairs
    /// Expectation:
    /// The parsed polyline has 3 points with the correct first coordinate
    #[tokio::test]
    async fn when_osrm_returns_valid_route_should_parse_polyline() {
        let mut server = mockito::Server::new_async().await;
        let mock = server
            .mock(
                "GET",
                mockito::Matcher::Regex(r"^/route/v1/driving/.*".to_string()),
            )
            .with_status(200)
            .with_body(
                r#"{"routes":[{"geometry":{"coordinates":[[-58.38,-34.60],[-58.39,-34.61],[-58.40,-34.62]],"type":"LineString"}}],"code":"Ok"}"#,
            )
            .create_async()
            .await;

        let engine = OsrmRouteEngine::new(server.url());
        let origin = Coord::new(-34.60, -58.38);
        let dest = Coord::new(-34.62, -58.40);

        let polyline = engine.route(origin, dest).await.unwrap();

        assert_eq!(3, polyline.len());
        assert!((polyline[0].lat - (-34.60)).abs() < 0.01);
        mock.assert_async().await;
    }
}

// End of File
