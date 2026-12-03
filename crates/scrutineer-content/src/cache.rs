use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::Path;
use std::time::{Instant, UNIX_EPOCH};

use rayon::prelude::*;
use rusqlite::{Connection, params};
use scrutineer_paths::AcPaths;

use crate::model::{Car, ScanReport, Track};
use crate::scan::{cmp_ignore_ascii_case, list_subdirs, scan_car, scan_track};

/// Fingerprint of every file the scanner reads for one car/track folder.
type Mtime = (i64, i64);

/// Bump whenever `Car`/`Track` or the fingerprint inputs change, so old rows are discarded
/// instead of being served with silently defaulted fields.
const CACHE_SCHEMA_VERSION: i64 = 2;

/// Scan Assetto Corsa content using an SQLite cache keyed by a metadata fingerprint.
/// Unchanged car/track folders load directly from SQLite without parsing `ui_*.json`.
pub fn scan_library_cached(paths: &AcPaths, db_path: &Path) -> ScanReport {
    let start = Instant::now();
    let conn = open_cache(db_path).ok();
    let cached = conn.as_ref().map(load_all_rows).unwrap_or_default();

    let car_dirs = list_subdirs(&paths.cars_dir());
    let track_dirs = list_subdirs(&paths.tracks_dir());

    let (car_outcomes, track_outcomes) = rayon::join(
        || {
            car_dirs
                .par_iter()
                .map(|dir| resolve_car(dir, &cached))
                .collect::<Vec<_>>()
        },
        || {
            track_dirs
                .par_iter()
                .map(|dir| resolve_track(dir, &cached))
                .collect::<Vec<_>>()
        },
    );

    let mut cars = Vec::with_capacity(car_outcomes.len());
    let mut tracks = Vec::with_capacity(track_outcomes.len());
    let mut warnings = Vec::new();
    let mut cache_hits = 0usize;
    let mut upserts: Vec<(&'static str, String, Mtime, String)> = Vec::new();
    let mut live_keys: HashSet<(&'static str, String)> = HashSet::new();

    for out in car_outcomes {
        match out {
            ItemOutcome::Hit(car) => {
                cache_hits += 1;
                live_keys.insert(("car", car.id.clone()));
                cars.push(car);
            }
            ItemOutcome::Scanned(car, mtime) => {
                live_keys.insert(("car", car.id.clone()));
                if let Ok(payload) = serde_json::to_string(&car) {
                    upserts.push(("car", car.id.clone(), mtime, payload));
                }
                cars.push(car);
            }
            ItemOutcome::Warn(w) => warnings.push(w),
        }
    }

    for out in track_outcomes {
        match out {
            ItemOutcome::Hit(track) => {
                cache_hits += 1;
                live_keys.insert(("track", track.id.clone()));
                tracks.push(track);
            }
            ItemOutcome::Scanned(track, mtime) => {
                live_keys.insert(("track", track.id.clone()));
                if let Ok(payload) = serde_json::to_string(&track) {
                    upserts.push(("track", track.id.clone(), mtime, payload));
                }
                tracks.push(track);
            }
            ItemOutcome::Warn(w) => warnings.push(w),
        }
    }

    if let Some(mut c) = conn {
        let stale: Vec<(String, String)> = cached
            .keys()
            .filter(|(k, id)| !live_keys.contains(&(k.as_str(), id.clone())))
            .cloned()
            .collect();
        if !upserts.is_empty() || !stale.is_empty() {
            let _ = save_updates(&mut c, &upserts, &stale);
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
        cache_hits,
    }
}

enum ItemOutcome<T> {
    Hit(T),
    Scanned(T, Mtime),
    Warn(String),
}

fn resolve_car(
    dir: &Path,
    cached: &HashMap<(String, String), (Mtime, String)>,
) -> ItemOutcome<Car> {
    let id = dir
        .file_name()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_default();
    let mtime = car_fingerprint(dir);
    if let Some((cached_mtime, payload)) = cached.get(&("car".to_string(), id))
        && *cached_mtime == mtime
        && let Ok(car) = serde_json::from_str::<Car>(payload)
        && car.dir == dir
    {
        return ItemOutcome::Hit(car);
    }
    match scan_car(dir) {
        Ok(car) => ItemOutcome::Scanned(car, mtime),
        Err(w) => ItemOutcome::Warn(w),
    }
}

fn resolve_track(
    dir: &Path,
    cached: &HashMap<(String, String), (Mtime, String)>,
) -> ItemOutcome<Track> {
    let id = dir
        .file_name()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_default();
    let mtime = track_fingerprint(dir);
    if let Some((cached_mtime, payload)) = cached.get(&("track".to_string(), id))
        && *cached_mtime == mtime
        && let Ok(track) = serde_json::from_str::<Track>(payload)
        && track.dir == dir
    {
        return ItemOutcome::Hit(track);
    }
    match scan_track(dir) {
        Ok(track) => ItemOutcome::Scanned(track, mtime),
        Err(w) => ItemOutcome::Warn(w),
    }
}

/// Order-sensitive FNV-1a fingerprint over (name, mtime, size) of each input file.
/// Unlike "newest mtime", this also changes when a file is replaced by an older copy.
struct Fingerprint(u64);

impl Fingerprint {
    fn new() -> Self {
        Self(0xcbf2_9ce4_8422_2325)
    }

    fn bytes(&mut self, data: &[u8]) {
        for &b in data {
            self.0 ^= u64::from(b);
            self.0 = self.0.wrapping_mul(0x0100_0000_01b3);
        }
    }

    fn path(&mut self, label: &str, path: &Path) {
        self.bytes(label.as_bytes());
        let (secs, nanos, len) = match fs::metadata(path) {
            Ok(meta) => {
                let (secs, nanos) = meta
                    .modified()
                    .ok()
                    .and_then(|m| m.duration_since(UNIX_EPOCH).ok())
                    .map(|d| (d.as_secs(), d.subsec_nanos()))
                    .unwrap_or((0, 0));
                (secs, nanos, meta.len())
            }
            Err(_) => (u64::MAX, 0, 0),
        };
        self.bytes(&secs.to_le_bytes());
        self.bytes(&nanos.to_le_bytes());
        self.bytes(&len.to_le_bytes());
    }

    fn finish(self) -> Mtime {
        (self.0 as i64, 0)
    }
}

fn sorted_subdirs(dir: &Path) -> Vec<std::path::PathBuf> {
    let mut dirs = list_subdirs(dir);
    dirs.sort_unstable();
    dirs
}

fn car_fingerprint(dir: &Path) -> Mtime {
    let mut fp = Fingerprint::new();
    let ui = dir.join("ui");
    for f in ["ui_car.json", "preview.jpg", "preview.png", "badge.png"] {
        fp.path(f, &ui.join(f));
    }
    for skin in sorted_subdirs(&dir.join("skins")) {
        fp.bytes(skin.file_name().unwrap_or_default().as_encoded_bytes());
        for f in ["ui_skin.json", "preview.jpg", "preview.png"] {
            fp.path(f, &skin.join(f));
        }
    }
    fp.finish()
}

fn track_fingerprint(dir: &Path) -> Mtime {
    let mut fp = Fingerprint::new();
    let ui = dir.join("ui");
    let files = [
        "ui_track.json",
        "preview.png",
        "preview.jpg",
        "outline_cropped.png",
        "outline.png",
    ];
    for f in files {
        fp.path(f, &ui.join(f));
    }
    for layout in sorted_subdirs(&ui) {
        fp.bytes(layout.file_name().unwrap_or_default().as_encoded_bytes());
        for f in files {
            fp.path(f, &layout.join(f));
        }
    }
    fp.finish()
}

fn open_cache(db_path: &Path) -> rusqlite::Result<Connection> {
    if let Some(parent) = db_path.parent() {
        let _ = fs::create_dir_all(parent);
    }
    let conn = Connection::open(db_path)?;
    conn.execute_batch(
        "PRAGMA journal_mode = WAL;
         PRAGMA synchronous = NORMAL;",
    )?;
    let version: i64 = conn.query_row("PRAGMA user_version", [], |r| r.get(0))?;
    if version != CACHE_SCHEMA_VERSION {
        conn.execute_batch("DROP TABLE IF EXISTS content_cache;")?;
        conn.pragma_update(None, "user_version", CACHE_SCHEMA_VERSION)?;
    }
    conn.execute_batch(
        "CREATE TABLE IF NOT EXISTS content_cache (
             kind TEXT NOT NULL,
             id TEXT NOT NULL,
             mtime_secs INTEGER NOT NULL,
             mtime_nanos INTEGER NOT NULL,
             payload TEXT NOT NULL,
             PRIMARY KEY (kind, id)
         );",
    )?;
    Ok(conn)
}

fn load_all_rows(conn: &Connection) -> HashMap<(String, String), (Mtime, String)> {
    let mut map = HashMap::new();
    let Ok(mut stmt) =
        conn.prepare("SELECT kind, id, mtime_secs, mtime_nanos, payload FROM content_cache")
    else {
        return map;
    };
    let Ok(rows) = stmt.query_map([], |row| {
        Ok((
            row.get::<_, String>(0)?,
            row.get::<_, String>(1)?,
            row.get::<_, i64>(2)?,
            row.get::<_, i64>(3)?,
            row.get::<_, String>(4)?,
        ))
    }) else {
        return map;
    };
    for (kind, id, secs, nanos, payload) in rows.flatten() {
        map.insert((kind, id), ((secs, nanos), payload));
    }
    map
}

fn save_updates(
    conn: &mut Connection,
    upserts: &[(&'static str, String, Mtime, String)],
    stale: &[(String, String)],
) -> rusqlite::Result<()> {
    let tx = conn.transaction()?;
    {
        let mut upsert_stmt = tx.prepare(
            "INSERT OR REPLACE INTO content_cache (kind, id, mtime_secs, mtime_nanos, payload)
             VALUES (?1, ?2, ?3, ?4, ?5)",
        )?;
        for (kind, id, (secs, nanos), payload) in upserts {
            upsert_stmt.execute(params![kind, id, secs, nanos, payload])?;
        }
        let mut del_stmt = tx.prepare("DELETE FROM content_cache WHERE kind = ?1 AND id = ?2")?;
        for (kind, id) in stale {
            del_stmt.execute(params![kind, id])?;
        }
    }
    tx.commit()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::SystemTime;

    #[test]
    fn sqlite_cache_hits_and_invalidates_on_change() {
        let unique = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let root = std::env::temp_dir().join(format!("scrutineer_cache_test_{unique}"));
        let db = root.join("cache.sqlite");
        let car_ui = root.join("content/cars/test_gt3/ui");
        let track_ui = root.join("content/tracks/spa/ui");
        fs::create_dir_all(&car_ui).unwrap();
        fs::create_dir_all(&track_ui).unwrap();

        fs::write(car_ui.join("ui_car.json"), r#"{"name":"Test GT3"}"#).unwrap();
        fs::write(track_ui.join("ui_track.json"), r#"{"name":"Spa"}"#).unwrap();

        let paths = AcPaths::from_install_dir(root.clone()).unwrap();

        // Cold scan populates SQLite cache.
        let r1 = scan_library_cached(&paths, &db);
        assert_eq!(r1.cars.len(), 1);
        assert_eq!(r1.tracks.len(), 1);
        assert_eq!(r1.cache_hits, 0);

        // Warm scan loads both items from SQLite cache.
        let r2 = scan_library_cached(&paths, &db);
        assert_eq!(r2.cars.len(), 1);
        assert_eq!(r2.tracks.len(), 1);
        assert_eq!(r2.cache_hits, 2);

        // Editing a layout's ui_track.json (not the root one) must invalidate the track.
        let layout = track_ui.join("gp");
        fs::create_dir_all(&layout).unwrap();
        fs::write(layout.join("ui_track.json"), r#"{"name":"Spa GP"}"#).unwrap();
        let r3 = scan_library_cached(&paths, &db);
        assert_eq!(r3.cache_hits, 1);
        assert_eq!(r3.tracks[0].layouts.len(), 1);

        fs::write(layout.join("ui_track.json"), r#"{"name":"Spa GP 2024"}"#).unwrap();
        let r4 = scan_library_cached(&paths, &db);
        assert_eq!(r4.cache_hits, 1);
        assert_eq!(r4.tracks[0].layouts[0].name, "Spa GP 2024");

        // Same for a skin's ui_skin.json.
        let skin = root.join("content/cars/test_gt3/skins/red");
        fs::create_dir_all(&skin).unwrap();
        fs::write(skin.join("ui_skin.json"), r#"{"skinname":"Red"}"#).unwrap();
        let r5 = scan_library_cached(&paths, &db);
        assert_eq!(r5.cars[0].skins[0].name, "Red");
        fs::write(skin.join("ui_skin.json"), r#"{"skinname":"Crimson"}"#).unwrap();
        let r6 = scan_library_cached(&paths, &db);
        assert_eq!(r6.cars[0].skins[0].name, "Crimson");

        let _ = fs::remove_dir_all(&root);
    }
}
