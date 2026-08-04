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
}

/// Great-circle distance in kilometers between two coordinates.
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
}

// End of File
