use std::path::PathBuf;
use std::time::Duration;

#[derive(Debug, Clone, Default)]
pub struct CarSpecs {
    pub bhp: String,
    pub torque: String,
    pub weight: String,
    pub topspeed: String,
    pub acceleration: String,
    pub pwratio: String,
}

#[derive(Debug, Clone)]
pub struct Skin {
    pub id: String,
    pub name: String,
    pub preview: Option<PathBuf>,
}

#[derive(Debug, Clone)]
pub struct Car {
    pub id: String,
    pub name: String,
    pub brand: String,
    pub class: String,
    pub country: String,
    pub year: Option<String>,
    pub tags: Vec<String>,
    pub description: String,
    pub specs: CarSpecs,
    pub skins: Vec<Skin>,
    pub preview: Option<PathBuf>,
    /// Precomputed haystack for zero-allocation fuzzy matching.
    pub search_text: String,
}

#[derive(Debug, Clone)]
pub struct TrackLayout {
    pub id: String,
    pub name: String,
    pub length: String,
    pub pitboxes: String,
    pub preview: Option<PathBuf>,
}

#[derive(Debug, Clone)]
pub struct Track {
    pub id: String,
    pub name: String,
    pub country: String,
    pub city: String,
    pub length: String,
    pub pitboxes: String,
    pub tags: Vec<String>,
    pub description: String,
    pub layouts: Vec<TrackLayout>,
    pub preview: Option<PathBuf>,
    /// Precomputed haystack for zero-allocation fuzzy matching.
    pub search_text: String,
}

#[derive(Debug, Clone)]
pub struct ScanReport {
    pub cars: Vec<Car>,
    pub tracks: Vec<Track>,
    pub warnings: Vec<String>,
    pub elapsed: Duration,
}
