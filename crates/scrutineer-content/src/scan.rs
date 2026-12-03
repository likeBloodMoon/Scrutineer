use std::fs;
use std::path::{Path, PathBuf};
use std::time::Instant;

use rayon::prelude::*;
use scrutineer_paths::AcPaths;
use serde::{Deserialize, Deserializer};

use crate::json::parse_lenient;
use crate::model::{Car, CarSpecs, ScanReport, Skin, Track, TrackLayout};

/// Scan cars and tracks in parallel across all CPU cores.
pub fn scan_library(paths: &AcPaths) -> ScanReport {
    let start = Instant::now();
    let car_dirs = list_subdirs(&paths.cars_dir());
    let track_dirs = list_subdirs(&paths.tracks_dir());

    let (car_results, track_results) = rayon::join(
        || car_dirs.par_iter().map(|d| scan_car(d)).collect::<Vec<_>>(),
        || {
            track_dirs
                .par_iter()
                .map(|d| scan_track(d))
                .collect::<Vec<_>>()
        },
    );

    finish_report(car_results, track_results, start)
}

/// Single-threaded scan kept for CLI benchmarks comparing sequential vs parallel.
pub fn scan_library_sequential(paths: &AcPaths) -> ScanReport {
    let start = Instant::now();
    let car_results = list_subdirs(&paths.cars_dir())
        .iter()
        .map(|d| scan_car(d))
        .collect();
    let track_results = list_subdirs(&paths.tracks_dir())
        .iter()
        .map(|d| scan_track(d))
        .collect();

    finish_report(car_results, track_results, start)
}

fn finish_report(
    car_results: Vec<Result<Car, String>>,
    track_results: Vec<Result<Track, String>>,
    start: Instant,
) -> ScanReport {
    let mut cars = Vec::with_capacity(car_results.len());
    let mut tracks = Vec::with_capacity(track_results.len());
    let mut warnings = Vec::new();

    for res in car_results {
        match res {
            Ok(car) => cars.push(car),
            Err(warn) => warnings.push(warn),
        }
    }
    for res in track_results {
        match res {
            Ok(track) => tracks.push(track),
            Err(warn) => warnings.push(warn),
        }
    }

    cars.sort_unstable_by(|a, b| {
        cmp_ignore_ascii_case(&a.name, &b.name).then_with(|| a.id.cmp(&b.id))
    });
    tracks.sort_unstable_by(|a, b| {
        cmp_ignore_ascii_case(&a.name, &b.name).then_with(|| a.id.cmp(&b.id))
    });

    ScanReport {
        cars,
        tracks,
        warnings,
        elapsed: start.elapsed(),
    }
}

fn cmp_ignore_ascii_case(a: &str, b: &str) -> std::cmp::Ordering {
    a.bytes()
        .map(|c| c.to_ascii_lowercase())
        .cmp(b.bytes().map(|c| c.to_ascii_lowercase()))
}

fn list_subdirs(dir: &Path) -> Vec<PathBuf> {
    let Ok(entries) = fs::read_dir(dir) else {
        return Vec::new();
    };
    entries
        .filter_map(|e| e.ok())
        .filter(|e| e.file_type().map(|ft| ft.is_dir()).unwrap_or(false))
        .map(|e| e.path())
        .collect()
}

fn scan_car(car_dir: &Path) -> Result<Car, String> {
    let id = file_name_string(car_dir);
    let ui_json_path = car_dir.join("ui").join("ui_car.json");
    let raw = fs::read_to_string(&ui_json_path)
        .map_err(|e| format!("car '{id}': cannot read ui/ui_car.json ({e})"))?;
    let meta: RawUiCar =
        parse_lenient(&raw).map_err(|e| format!("car '{id}': invalid ui/ui_car.json ({e})"))?;

    let skins = scan_skins(&car_dir.join("skins"));
    let preview = skins
        .iter()
        .find_map(|s| s.preview.clone())
        .or_else(|| first_existing(&car_dir.join("ui"), &["preview.jpg", "preview.png"]));

    let name = non_empty(meta.name).unwrap_or_else(|| id.clone());
    let brand = meta.brand.unwrap_or_default().trim().to_string();
    let class = meta.class.unwrap_or_default().trim().to_string();
    let country = meta.country.unwrap_or_default().trim().to_string();
    let tags: Vec<String> = meta
        .tags
        .into_iter()
        .filter_map(|t| non_empty(Some(t)))
        .collect();
    let search_text = build_search_text(&[&name, &brand, &class, &country, &id], &tags);

    Ok(Car {
        id,
        name,
        brand,
        class,
        country,
        year: non_empty(meta.year),
        tags,
        description: meta.description.unwrap_or_default(),
        specs: meta.specs.unwrap_or_default().into(),
        skins,
        preview,
        search_text,
    })
}

fn scan_skins(skins_dir: &Path) -> Vec<Skin> {
    let mut dirs = list_subdirs(skins_dir);
    dirs.sort_unstable();

    dirs.into_iter()
        .map(|dir| {
            let id = file_name_string(&dir);
            let name = fs::read_to_string(dir.join("ui_skin.json"))
                .ok()
                .and_then(|raw| parse_lenient::<RawUiSkin>(&raw).ok())
                .and_then(|s| non_empty(s.skinname))
                .unwrap_or_else(|| id.clone());
            let preview = first_existing(&dir, &["preview.jpg", "preview.png"]);
            Skin { id, name, preview }
        })
        .collect()
}

fn scan_track(track_dir: &Path) -> Result<Track, String> {
    let id = file_name_string(track_dir);
    let ui_dir = track_dir.join("ui");
    let root_json = ui_dir.join("ui_track.json");

    let mut layout_dirs = list_subdirs(&ui_dir);
    layout_dirs.sort_unstable();

    let mut layouts = Vec::new();
    let mut first_layout_meta: Option<RawUiTrack> = None;

    for ldir in layout_dirs {
        let ljson = ldir.join("ui_track.json");
        if !ljson.is_file() {
            continue;
        }
        let lid = file_name_string(&ldir);
        if let Ok(raw) = fs::read_to_string(&ljson)
            && let Ok(meta) = parse_lenient::<RawUiTrack>(&raw)
        {
            let lname = non_empty(meta.name.clone()).unwrap_or_else(|| lid.clone());
            let preview = first_existing(&ldir, &["preview.png", "preview.jpg"]);
            layouts.push(TrackLayout {
                id: lid,
                name: lname,
                length: meta.length.clone().unwrap_or_default(),
                pitboxes: meta.pitboxes.clone().unwrap_or_default(),
                preview,
            });
            if first_layout_meta.is_none() {
                first_layout_meta = Some(meta);
            }
        }
    }

    let root_meta = if root_json.is_file() {
        let raw = fs::read_to_string(&root_json)
            .map_err(|e| format!("track '{id}': cannot read ui/ui_track.json ({e})"))?;
        Some(
            parse_lenient::<RawUiTrack>(&raw)
                .map_err(|e| format!("track '{id}': invalid ui/ui_track.json ({e})"))?,
        )
    } else {
        None
    };

    let meta = root_meta
        .or(first_layout_meta)
        .ok_or_else(|| format!("track '{id}': no valid ui_track.json found"))?;

    let preview = first_existing(&ui_dir, &["preview.png", "preview.jpg"])
        .or_else(|| layouts.iter().find_map(|l| l.preview.clone()));

    let name = non_empty(meta.name).unwrap_or_else(|| id.clone());
    let country = meta.country.unwrap_or_default().trim().to_string();
    let city = meta.city.unwrap_or_default().trim().to_string();
    let tags: Vec<String> = meta
        .tags
        .into_iter()
        .filter_map(|t| non_empty(Some(t)))
        .collect();
    let search_text = build_search_text(&[&name, &country, &city, &id], &tags);

    Ok(Track {
        id,
        name,
        country,
        city,
        length: meta.length.unwrap_or_default(),
        pitboxes: meta.pitboxes.unwrap_or_default(),
        tags,
        description: meta.description.unwrap_or_default(),
        layouts,
        preview,
        search_text,
    })
}

fn first_existing(dir: &Path, candidates: &[&str]) -> Option<PathBuf> {
    candidates.iter().map(|c| dir.join(c)).find(|p| p.is_file())
}

fn file_name_string(path: &Path) -> String {
    path.file_name()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_default()
}

fn non_empty(opt: Option<String>) -> Option<String> {
    opt.map(|s| s.trim().to_string()).filter(|s| !s.is_empty())
}

fn build_search_text(fields: &[&str], tags: &[String]) -> String {
    let cap: usize = fields.iter().map(|f| f.len() + 1).sum::<usize>()
        + tags.iter().map(|t| t.len() + 1).sum::<usize>();
    let mut s = String::with_capacity(cap);
    for f in fields {
        if !f.is_empty() {
            if !s.is_empty() {
                s.push(' ');
            }
            s.push_str(f);
        }
    }
    for t in tags {
        if !s.is_empty() {
            s.push(' ');
        }
        s.push_str(t);
    }
    s
}

/// Deserialize a field that may be a string, number, bool, or null in modder JSON.
fn opt_string_or_scalar<'de, D>(deserializer: D) -> Result<Option<String>, D::Error>
where
    D: Deserializer<'de>,
{
    let val: Option<serde_json::Value> = Option::deserialize(deserializer)?;
    Ok(match val {
        Some(serde_json::Value::String(s)) => Some(s),
        Some(serde_json::Value::Number(n)) => Some(n.to_string()),
        Some(serde_json::Value::Bool(b)) => Some(b.to_string()),
        _ => None,
    })
}

fn vec_string_lenient<'de, D>(deserializer: D) -> Result<Vec<String>, D::Error>
where
    D: Deserializer<'de>,
{
    let val: Option<serde_json::Value> = Option::deserialize(deserializer)?;
    let Some(serde_json::Value::Array(items)) = val else {
        return Ok(Vec::new());
    };
    Ok(items
        .into_iter()
        .filter_map(|v| match v {
            serde_json::Value::String(s) => Some(s),
            serde_json::Value::Number(n) => Some(n.to_string()),
            _ => None,
        })
        .collect())
}

#[derive(Deserialize)]
struct RawUiCar {
    #[serde(default, deserialize_with = "opt_string_or_scalar")]
    name: Option<String>,
    #[serde(default, deserialize_with = "opt_string_or_scalar")]
    brand: Option<String>,
    #[serde(default, deserialize_with = "opt_string_or_scalar")]
    class: Option<String>,
    #[serde(default, deserialize_with = "opt_string_or_scalar")]
    country: Option<String>,
    #[serde(default, deserialize_with = "opt_string_or_scalar")]
    year: Option<String>,
    #[serde(default, deserialize_with = "opt_string_or_scalar")]
    description: Option<String>,
    #[serde(default, deserialize_with = "vec_string_lenient")]
    tags: Vec<String>,
    #[serde(default)]
    specs: Option<RawCarSpecs>,
}

#[derive(Default, Deserialize)]
struct RawCarSpecs {
    #[serde(default, deserialize_with = "opt_string_or_scalar")]
    bhp: Option<String>,
    #[serde(default, deserialize_with = "opt_string_or_scalar")]
    torque: Option<String>,
    #[serde(default, deserialize_with = "opt_string_or_scalar")]
    weight: Option<String>,
    #[serde(default, deserialize_with = "opt_string_or_scalar")]
    topspeed: Option<String>,
    #[serde(default, deserialize_with = "opt_string_or_scalar")]
    acceleration: Option<String>,
    #[serde(default, deserialize_with = "opt_string_or_scalar")]
    pwratio: Option<String>,
}

impl From<RawCarSpecs> for CarSpecs {
    fn from(r: RawCarSpecs) -> Self {
        Self {
            bhp: r.bhp.unwrap_or_default(),
            torque: r.torque.unwrap_or_default(),
            weight: r.weight.unwrap_or_default(),
            topspeed: r.topspeed.unwrap_or_default(),
            acceleration: r.acceleration.unwrap_or_default(),
            pwratio: r.pwratio.unwrap_or_default(),
        }
    }
}

#[derive(Deserialize)]
struct RawUiSkin {
    #[serde(default, deserialize_with = "opt_string_or_scalar")]
    skinname: Option<String>,
}

#[derive(Deserialize)]
struct RawUiTrack {
    #[serde(default, deserialize_with = "opt_string_or_scalar")]
    name: Option<String>,
    #[serde(default, deserialize_with = "opt_string_or_scalar")]
    country: Option<String>,
    #[serde(default, deserialize_with = "opt_string_or_scalar")]
    city: Option<String>,
    #[serde(default, deserialize_with = "opt_string_or_scalar")]
    length: Option<String>,
    #[serde(default, deserialize_with = "opt_string_or_scalar")]
    pitboxes: Option<String>,
    #[serde(default, deserialize_with = "opt_string_or_scalar")]
    description: Option<String>,
    #[serde(default, deserialize_with = "vec_string_lenient")]
    tags: Vec<String>,
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    #[test]
    fn scans_synthetic_ac_folder() {
        let unique = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let root = std::env::temp_dir().join(format!("scrutineer_test_{unique}"));
        let car_ui = root.join("content/cars/test_gt3/ui");
        let skin_dir = root.join("content/cars/test_gt3/skins/01_red");
        let broken_ui = root.join("content/cars/broken_car/ui");
        let track_layout = root.join("content/tracks/spa/ui/gp");

        fs::create_dir_all(&car_ui).unwrap();
        fs::create_dir_all(&skin_dir).unwrap();
        fs::create_dir_all(&broken_ui).unwrap();
        fs::create_dir_all(&track_layout).unwrap();

        fs::write(
            car_ui.join("ui_car.json"),
            "{\"name\":\"Test GT3\",\"brand\":\"Porsche\",\"class\":\"race\",\"year\":2024,\"description\":\"line1\nline2\",\"tags\":[\"gt3\",],}",
        )
        .unwrap();
        fs::write(skin_dir.join("ui_skin.json"), "{\"skinname\":\"Red #1\"}").unwrap();
        fs::write(skin_dir.join("preview.jpg"), b"fake").unwrap();
        fs::write(broken_ui.join("ui_car.json"), "{ broken").unwrap();
        fs::write(
            track_layout.join("ui_track.json"),
            "{\"name\":\"Spa GP\",\"country\":\"Belgium\",\"pitboxes\":32}",
        )
        .unwrap();

        let paths = AcPaths::from_install_dir(root.clone()).unwrap();
        let report = scan_library(&paths);

        assert_eq!(report.cars.len(), 1);
        assert_eq!(report.cars[0].name, "Test GT3");
        assert_eq!(report.cars[0].year.as_deref(), Some("2024"));
        assert_eq!(report.cars[0].skins.len(), 1);
        assert_eq!(report.cars[0].skins[0].name, "Red #1");
        assert!(report.cars[0].preview.is_some());

        assert_eq!(report.tracks.len(), 1);
        assert_eq!(report.tracks[0].name, "Spa GP");
        assert_eq!(report.tracks[0].layouts.len(), 1);
        assert_eq!(report.tracks[0].pitboxes, "32");

        assert_eq!(report.warnings.len(), 1);
        assert!(report.warnings[0].contains("broken_car"));

        let _ = fs::remove_dir_all(&root);
    }
}
