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
        cache_hits: 0,
    }
}

pub(crate) fn cmp_ignore_ascii_case(a: &str, b: &str) -> std::cmp::Ordering {
    a.bytes()
        .map(|c| c.to_ascii_lowercase())
        .cmp(b.bytes().map(|c| c.to_ascii_lowercase()))
}

pub(crate) fn list_subdirs(dir: &Path) -> Vec<PathBuf> {
    let Ok(entries) = fs::read_dir(dir) else {
        return Vec::new();
    };
    entries
        .filter_map(|e| e.ok())
        .filter(|e| e.file_type().map(|ft| ft.is_dir()).unwrap_or(false))
        .map(|e| e.path())
        .collect()
}

pub(crate) fn scan_car(car_dir: &Path) -> Result<Car, String> {
    let id = file_name_string(car_dir);
    let ui_dir = car_dir.join("ui");
    let ui_json_path = ui_dir.join("ui_car.json");
    let raw = read_text(&ui_json_path)
        .map_err(|e| format!("car '{id}': cannot read ui/ui_car.json ({e})"))?;
    let meta: RawUiCar =
        parse_lenient(&raw).map_err(|e| format!("car '{id}': invalid ui/ui_car.json ({e})"))?;

    let skins = scan_skins(&car_dir.join("skins"));
    let preview = skins
        .iter()
        .find_map(|s| s.preview.clone())
        .or_else(|| first_existing(&ui_dir, &["preview.jpg", "preview.png"]));
    let badge = first_existing(&ui_dir, &["badge.png"]);

    let name = non_empty(meta.name).unwrap_or_else(|| id.clone());
    let brand = meta.brand.unwrap_or_default().trim().to_string();
    let class = meta.class.unwrap_or_default().trim().to_string();
    let country = meta.country.unwrap_or_default().trim().to_string();
    let author = meta.author.unwrap_or_default().trim().to_string();
    let year = non_empty(meta.year);
    let year_num = year
        .as_deref()
        .and_then(parse_first_number)
        .map(|n| n as u32);
    let tags: Vec<String> = meta
        .tags
        .into_iter()
        .filter_map(|t| non_empty(Some(t)))
        .collect();
    let search_text = build_search_text(&[&name, &brand, &class, &country, &author, &id], &tags);

    Ok(Car {
        id,
        dir: car_dir.to_path_buf(),
        name,
        brand,
        class,
        country,
        author,
        year,
        year_num,
        tags,
        description: meta.description.unwrap_or_default(),
        specs: meta.specs.unwrap_or_default().into(),
        power_curve: meta.power_curve,
        torque_curve: meta.torque_curve,
        skins,
        preview,
        badge,
        search_text,
    })
}

fn scan_skins(skins_dir: &Path) -> Vec<Skin> {
    let mut dirs = list_subdirs(skins_dir);
    dirs.sort_unstable();

    dirs.into_iter()
        .map(|dir| {
            let id = file_name_string(&dir);
            let name = read_text(&dir.join("ui_skin.json"))
                .ok()
                .and_then(|raw| parse_lenient::<RawUiSkin>(&raw).ok())
                .and_then(|s| format_skin_label(s.skinname, s.number))
                .unwrap_or_else(|| id.clone());
            let preview = first_existing(&dir, &["preview.jpg", "preview.png"]);
            Skin { id, name, preview }
        })
        .collect()
}

pub(crate) fn scan_track(track_dir: &Path) -> Result<Track, String> {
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
        if let Ok(raw) = read_text(&ljson)
            && let Ok(meta) = parse_lenient::<RawUiTrack>(&raw)
        {
            let lname = non_empty(meta.name.clone()).unwrap_or_else(|| lid.clone());
            let length = meta.length.clone().unwrap_or_default();
            let pitboxes = meta.pitboxes.clone().unwrap_or_default();
            let preview = first_existing(&ldir, &["preview.png", "preview.jpg"]);
            let outline = first_existing(&ldir, &["outline_cropped.png", "outline.png"]);
            layouts.push(TrackLayout {
                id: lid,
                name: lname,
                length_m: parse_length_meters(&length),
                length,
                pitboxes_num: parse_first_number(&pitboxes).map(|n| n as u32),
                pitboxes,
                preview,
                outline,
            });
            if first_layout_meta.is_none() {
                first_layout_meta = Some(meta);
            }
        }
    }

    // A broken root `ui_track.json` is not fatal when at least one layout parsed.
    let root_meta = if root_json.is_file() {
        let parsed = read_text(&root_json)
            .map_err(|e| format!("track '{id}': cannot read ui/ui_track.json ({e})"))
            .and_then(|raw| {
                parse_lenient::<RawUiTrack>(&raw)
                    .map_err(|e| format!("track '{id}': invalid ui/ui_track.json ({e})"))
            });
        match parsed {
            Ok(meta) => Some(meta),
            Err(e) if first_layout_meta.is_none() => return Err(e),
            Err(_) => None,
        }
    } else {
        None
    };

    let meta = root_meta
        .or(first_layout_meta)
        .ok_or_else(|| format!("track '{id}': no valid ui_track.json found"))?;

    let preview = first_existing(&ui_dir, &["preview.png", "preview.jpg"])
        .or_else(|| layouts.iter().find_map(|l| l.preview.clone()));
    let outline = first_existing(&ui_dir, &["outline_cropped.png", "outline.png"])
        .or_else(|| layouts.iter().find_map(|l| l.outline.clone()));

    let name = non_empty(meta.name).unwrap_or_else(|| id.clone());
    let country = meta.country.unwrap_or_default().trim().to_string();
    let city = meta.city.unwrap_or_default().trim().to_string();
    let length = meta.length.unwrap_or_default();
    let pitboxes = meta.pitboxes.unwrap_or_default();
    let tags: Vec<String> = meta
        .tags
        .into_iter()
        .filter_map(|t| non_empty(Some(t)))
        .collect();
    let search_text = build_search_text(&[&name, &country, &city, &id], &tags);

    Ok(Track {
        id,
        dir: track_dir.to_path_buf(),
        name,
        country,
        city,
        length_m: parse_length_meters(&length),
        length,
        pitboxes_num: parse_first_number(&pitboxes).map(|n| n as u32),
        pitboxes,
        tags,
        description: meta.description.unwrap_or_default(),
        layouts,
        preview,
        outline,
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

/// Extract the first decimal number from strings like `"520 bhp"`, `"1,240kg"`, `"5.891 km"`.
///
/// A `,` or space followed by exactly three digits is a thousands separator
/// (`"1,250"`, `"5 891"`); any other comma is a decimal comma (`"5,8 km"`).
fn parse_first_number(s: &str) -> Option<f32> {
    let chars: Vec<char> = s.chars().collect();
    let mut buf = String::new();
    let mut seen_dot = false;
    for (i, &c) in chars.iter().enumerate() {
        let started = !buf.is_empty();
        if c.is_ascii_digit() {
            buf.push(c);
        } else if c == '.' && started && !seen_dot {
            seen_dot = true;
            buf.push('.');
        } else if (c == ',' || c == ' ') && started {
            let digits = chars[i + 1..]
                .iter()
                .take_while(|d| d.is_ascii_digit())
                .count();
            if digits == 3 && !seen_dot {
                // Thousands separator: skip it.
            } else if c == ',' && digits > 0 && !seen_dot {
                seen_dot = true;
                buf.push('.');
            } else {
                break;
            }
        } else if started {
            break;
        }
    }
    buf.parse::<f32>().ok()
}

/// Read a text file, decoding it as Windows-1252 when it is not valid UTF-8
/// (common in older hand-edited mod files).
pub(crate) fn read_text(path: &Path) -> std::io::Result<String> {
    let bytes = fs::read(path)?;
    Ok(match String::from_utf8(bytes) {
        Ok(s) => s,
        Err(e) => decode_cp1252(e.as_bytes()),
    })
}

fn decode_cp1252(bytes: &[u8]) -> String {
    const HIGH: [char; 32] = [
        '€', '\u{81}', '‚', 'ƒ', '„', '…', '†', '‡', 'ˆ', '‰', 'Š', '‹', 'Œ', '\u{8d}', 'Ž',
        '\u{8f}', '\u{90}', '‘', '’', '“', '”', '•', '–', '—', '˜', '™', 'š', '›', 'œ', '\u{9d}',
        'ž', 'Ÿ',
    ];
    bytes
        .iter()
        .map(|&b| match b {
            0x80..=0x9F => HIGH[usize::from(b - 0x80)],
            _ => char::from(b),
        })
        .collect()
}

fn parse_length_meters(s: &str) -> Option<f32> {
    let num = parse_first_number(s)?;
    let lower = s.to_ascii_lowercase();
    if lower.contains("km") && num < 200.0 {
        Some(num * 1000.0)
    } else if lower.contains("mi") && num < 200.0 {
        Some(num * 1609.34)
    } else {
        Some(num)
    }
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

/// Deserialize AC's `[["0", "0"], ["500", "130"], ...]` or `[[0, 0], [500, 130]]` dyno curves.
fn curve_lenient<'de, D>(deserializer: D) -> Result<Vec<(f32, f32)>, D::Error>
where
    D: Deserializer<'de>,
{
    let val: Option<serde_json::Value> = Option::deserialize(deserializer)?;
    let Some(serde_json::Value::Array(pairs)) = val else {
        return Ok(Vec::new());
    };
    let mut points = Vec::with_capacity(pairs.len());
    for pair in pairs {
        if let serde_json::Value::Array(arr) = pair
            && arr.len() >= 2
            && let (Some(x), Some(y)) = (val_to_f32(&arr[0]), val_to_f32(&arr[1]))
            && x.is_finite()
            && y.is_finite()
        {
            points.push((x, y));
        }
    }
    Ok(points)
}

fn val_to_f32(v: &serde_json::Value) -> Option<f32> {
    match v {
        serde_json::Value::Number(n) => n.as_f64().map(|f| f as f32),
        serde_json::Value::String(s) => s.trim().parse::<f32>().ok(),
        _ => None,
    }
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
    author: Option<String>,
    #[serde(default, deserialize_with = "opt_string_or_scalar")]
    year: Option<String>,
    #[serde(default, deserialize_with = "opt_string_or_scalar")]
    description: Option<String>,
    #[serde(default, deserialize_with = "vec_string_lenient")]
    tags: Vec<String>,
    #[serde(default)]
    specs: Option<RawCarSpecs>,
    #[serde(default, rename = "powerCurve", deserialize_with = "curve_lenient")]
    power_curve: Vec<(f32, f32)>,
    #[serde(default, rename = "torqueCurve", deserialize_with = "curve_lenient")]
    torque_curve: Vec<(f32, f32)>,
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
        let bhp = r.bhp.unwrap_or_default();
        let weight = r.weight.unwrap_or_default();
        Self {
            bhp_num: parse_first_number(&bhp),
            weight_num: parse_first_number(&weight),
            bhp,
            torque: r.torque.unwrap_or_default(),
            weight,
            topspeed: r.topspeed.unwrap_or_default(),
            acceleration: r.acceleration.unwrap_or_default(),
            pwratio: r.pwratio.unwrap_or_default(),
        }
    }
}

fn format_skin_label(skinname: Option<String>, number: Option<String>) -> Option<String> {
    let name = non_empty(skinname);
    let num = non_empty(number);
    match (name, num) {
        (Some(n), Some(no)) if !n.contains(&no) => Some(format!("#{no} {n}")),
        (Some(n), _) => Some(n),
        (None, Some(no)) => Some(format!("#{no}")),
        (None, None) => None,
    }
}

#[derive(Deserialize)]
struct RawUiSkin {
    #[serde(default, deserialize_with = "opt_string_or_scalar")]
    skinname: Option<String>,
    #[serde(default, deserialize_with = "opt_string_or_scalar")]
    number: Option<String>,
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
            r#"{"name":"Test GT3","brand":"Porsche","class":"race","year":2024,"specs":{"bhp":"520bhp","weight":"1240kg"},"powerCurve":[["1000","80"],["7000","520"]],"torqueCurve":[[1000,300],[5000,480]],"description":"line1
line2","tags":["gt3",],}"#,
        )
        .unwrap();
        fs::write(skin_dir.join("ui_skin.json"), "{\"skinname\":\"Red #1\"}").unwrap();
        fs::write(skin_dir.join("preview.jpg"), b"fake").unwrap();
        fs::write(broken_ui.join("ui_car.json"), "{ broken").unwrap();
        fs::write(
            track_layout.join("ui_track.json"),
            "{\"name\":\"Spa GP\",\"country\":\"Belgium\",\"length\":\"7.004 km\",\"pitboxes\":32}",
        )
        .unwrap();
        fs::write(track_layout.join("outline.png"), b"fake").unwrap();

        let paths = AcPaths::from_install_dir(root.clone()).unwrap();
        let report = scan_library(&paths);

        assert_eq!(report.cars.len(), 1);
        assert_eq!(report.cars[0].name, "Test GT3");
        assert_eq!(report.cars[0].year_num, Some(2024));
        assert_eq!(report.cars[0].specs.bhp_num, Some(520.0));
        assert_eq!(report.cars[0].specs.weight_num, Some(1240.0));
        assert_eq!(
            report.cars[0].power_curve,
            vec![(1000.0, 80.0), (7000.0, 520.0)]
        );
        assert_eq!(
            report.cars[0].torque_curve,
            vec![(1000.0, 300.0), (5000.0, 480.0)]
        );

        assert_eq!(report.tracks.len(), 1);
        assert_eq!(report.tracks[0].length_m, Some(7004.0));
        assert_eq!(report.tracks[0].pitboxes_num, Some(32));
        assert!(report.tracks[0].outline.is_some());

        assert_eq!(report.warnings.len(), 1);
        assert!(report.warnings[0].contains("broken_car"));

        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn parses_numbers_with_separators_and_decimal_commas() {
        assert_eq!(parse_first_number("520 bhp"), Some(520.0));
        assert_eq!(parse_first_number("1,240kg"), Some(1240.0));
        assert_eq!(parse_first_number("5 891 m"), Some(5891.0));
        assert_eq!(parse_first_number("5.891 km"), Some(5.891));
        assert_eq!(parse_first_number("5,8 km"), Some(5.8));
        assert_eq!(parse_first_number("approx. 300hp"), Some(300.0));
        assert_eq!(parse_first_number("n/a"), None);
        assert_eq!(parse_length_meters("5,8 km"), Some(5800.0));
        assert_eq!(parse_length_meters("7.004 km"), Some(7004.0));
    }

    #[test]
    fn decodes_windows_1252_files() {
        assert_eq!(decode_cp1252(b"Citro\xebn \x80"), "Citroën €");
    }

    #[test]
    fn broken_root_track_json_falls_back_to_layouts() {
        let unique = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let root = std::env::temp_dir().join(format!("scrutineer_track_test_{unique}"));
        let ui = root.join("content/tracks/nords/ui");
        fs::create_dir_all(ui.join("gp")).unwrap();
        fs::create_dir_all(root.join("content/cars")).unwrap();
        fs::write(ui.join("ui_track.json"), "{ broken").unwrap();
        // Windows-1252 encoded "ü" (0xFC).
        fs::write(
            ui.join("gp/ui_track.json"),
            b"{\"name\":\"N\xfcrburgring GP\"}",
        )
        .unwrap();

        let paths = AcPaths::from_install_dir(root.clone()).unwrap();
        let report = scan_library(&paths);
        assert!(report.warnings.is_empty(), "{:?}", report.warnings);
        assert_eq!(report.tracks.len(), 1);
        assert_eq!(report.tracks[0].name, "Nürburgring GP");

        let _ = fs::remove_dir_all(&root);
    }
}
