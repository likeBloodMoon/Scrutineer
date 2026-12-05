use std::path::PathBuf;
use std::time::Duration;

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct CarSpecs {
    pub bhp: String,
    pub torque: String,
    pub weight: String,
    pub topspeed: String,
    pub acceleration: String,
    pub pwratio: String,
    /// Parsed numeric values for fast sorting without string parsing per frame.
    pub bhp_num: Option<f32>,
    pub weight_num: Option<f32>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Skin {
    pub id: String,
    pub name: String,
    pub preview: Option<PathBuf>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Car {
    pub id: String,
    pub dir: PathBuf,
    pub name: String,
    pub brand: String,
    pub class: String,
    pub country: String,
    pub author: String,
    pub year: Option<String>,
    pub year_num: Option<u32>,
    pub tags: Vec<String>,
    pub description: String,
    pub specs: CarSpecs,
    pub power_curve: Vec<(f32, f32)>,
    pub torque_curve: Vec<(f32, f32)>,
    pub skins: Vec<Skin>,
    pub preview: Option<PathBuf>,
    #[serde(default)]
    pub badge: Option<PathBuf>,
    /// Precomputed haystack for zero-allocation fuzzy matching.
    pub search_text: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TrackLayout {
    pub id: String,
    pub name: String,
    pub length: String,
    pub length_m: Option<f32>,
    pub pitboxes: String,
    pub pitboxes_num: Option<u32>,
    pub preview: Option<PathBuf>,
    pub outline: Option<PathBuf>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Track {
    pub id: String,
    pub dir: PathBuf,
    pub name: String,
    pub country: String,
    pub city: String,
    pub length: String,
    pub length_m: Option<f32>,
    pub pitboxes: String,
    pub pitboxes_num: Option<u32>,
    pub tags: Vec<String>,
    pub description: String,
    pub layouts: Vec<TrackLayout>,
    pub preview: Option<PathBuf>,
    pub outline: Option<PathBuf>,
    /// Precomputed haystack for zero-allocation fuzzy matching.
    pub search_text: String,
}

#[derive(Debug, Clone)]
pub struct ScanReport {
    pub cars: Vec<Car>,
    pub tracks: Vec<Track>,
    pub warnings: Vec<String>,
    pub elapsed: Duration,
    pub cache_hits: usize,
}
