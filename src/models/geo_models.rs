//! src/models/geo_models.rs
//! Geospatial value types shared across the domain.

/// A WGS84 coordinate (latitude/longitude, in degrees).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Coord {
    /// Latitude in degrees.
    pub lat: f64,
    /// Longitude in degrees.
    pub lon: f64,
}

impl Coord {
    /// Creates a coordinate from latitude and longitude.
    #[must_use]
    pub fn new(lat: f64, lon: f64) -> Self {
        Self { lat, lon }
    }
}

// End of File
