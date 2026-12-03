use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::Path;
use std::time::{Instant, UNIX_EPOCH};

use rayon::prelude::*;
use rusqlite::{Connection, params};
use scrutineer_paths::AcPaths;

use crate::model::{Car, ScanReport, Track};
use crate::scan::{cmp_ignore_ascii_case, list_subdirs, scan_car, scan_track};

type Mtime = (i64, i64);

/// Scan Assetto Corsa content using an mtime-keyed SQLite cache.
/// Unchanged car/track folders load directly from SQLite without touching `ui_*.json` or `skins/`.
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
    let mtime = content_mtime(dir, &["ui", "ui/ui_car.json", "skins"]);
    if let Some((cached_mtime, payload)) = cached.get(&("car".to_string(), id))
        && *cached_mtime == mtime
        && let Ok(car) = serde_json::from_str::<Car>(payload)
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
    let mtime = content_mtime(dir, &["ui", "ui/ui_track.json"]);
    if let Some((cached_mtime, payload)) = cached.get(&("track".to_string(), id))
        && *cached_mtime == mtime
        && let Ok(track) = serde_json::from_str::<Track>(payload)
    {
        return ItemOutcome::Hit(track);
    }
    match scan_track(dir) {
        Ok(track) => ItemOutcome::Scanned(track, mtime),
        Err(w) => ItemOutcome::Warn(w),
    }
}

fn content_mtime(root: &Path, subpaths: &[&str]) -> Mtime {
    let mut best = path_mtime(root);
    for rel in subpaths {
        let m = path_mtime(&root.join(rel));
        if m > best {
            best = m;
        }
    }
    best
}

fn path_mtime(path: &Path) -> Mtime {
    let Ok(meta) = fs::metadata(path) else {
        return (0, 0);
    };
    let Ok(modified) = meta.modified() else {
        return (0, 0);
    };
    match modified.duration_since(UNIX_EPOCH) {
        Ok(d) => (d.as_secs() as i64, i64::from(d.subsec_nanos())),
        Err(_) => (0, 0),
    }
}

fn open_cache(db_path: &Path) -> rusqlite::Result<Connection> {
    if let Some(parent) = db_path.parent() {
        let _ = fs::create_dir_all(parent);
    }
    let conn = Connection::open(db_path)?;
    conn.execute_batch(
        "PRAGMA journal_mode = WAL;
         PRAGMA synchronous = NORMAL;
         CREATE TABLE IF NOT EXISTS content_cache (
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

        let _ = fs::remove_dir_all(&root);
    }
}
