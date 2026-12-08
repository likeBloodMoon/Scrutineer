pub mod cache;
pub mod json;
pub mod model;
pub mod query;
pub mod scan;
pub mod search;

pub use cache::scan_library_cached;
pub use model::{Car, CarSpecs, ScanReport, Skin, Track, TrackLayout};
pub use query::{
    BrandFacet, FacetCounts, FacetOption, ParsedQuery, SourceKind, autocomplete_query,
    build_auto_brand_map, build_car_brands, evaluate_car_query, is_official_car, is_official_track,
    normalize_brand_key, resolve_brand_name,
};
pub use scan::{parse_length_meters, sanitize_display_text, scan_library, scan_library_sequential};
pub use search::{CarSort, SearchEngine, TrackFilter, TrackSort, score_query_match};
