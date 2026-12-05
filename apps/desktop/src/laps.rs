use std::collections::HashMap;
use std::fs;
use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};

use rusqlite::{Connection, params};

/// `(car_id, track_id, layout_id)` → best valid lap time in milliseconds.
pub type BestLapMap = HashMap<(String, String, String), u32>;

/// SQLite store for personal-best valid lap times recorded from `out/race_out.json`.
pub struct LapStore {
    conn: Connection,
}

impl LapStore {
    pub fn open(path: &Path) -> rusqlite::Result<Self> {
        if let Some(parent) = path.parent() {
            let _ = fs::create_dir_all(parent);
        }
        let conn = Connection::open(path)?;
        conn.execute_batch(
            "PRAGMA journal_mode = WAL;
             CREATE TABLE IF NOT EXISTS best_laps (
                 car_id TEXT NOT NULL,
                 track_id TEXT NOT NULL,
                 layout_id TEXT NOT NULL,
                 best_ms INTEGER NOT NULL,
                 laps_total INTEGER NOT NULL DEFAULT 1,
                 updated_at INTEGER NOT NULL,
                 PRIMARY KEY (car_id, track_id, layout_id)
             );",
        )?;
        Ok(Self { conn })
    }

    pub fn load_all(&self) -> BestLapMap {
        let mut out = HashMap::new();
        let Ok(mut stmt) = self
            .conn
            .prepare("SELECT car_id, track_id, layout_id, best_ms FROM best_laps")
        else {
            return out;
        };
        let Ok(rows) = stmt.query_map([], |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, String>(2)?,
                r.get::<_, u32>(3)?,
            ))
        }) else {
            return out;
        };
        for row in rows.flatten() {
            out.insert((row.0, row.1, row.2), row.3);
        }
        out
    }

    /// Record a session's best valid lap if it beats the existing PB for `(car, track, layout)`.
    /// Returns `true` if a new PB was set.
    pub fn record(
        &self,
        car_id: &str,
        track_id: &str,
        layout_id: &str,
        best_ms: u32,
        laps_completed: u32,
    ) -> bool {
        if best_ms == 0 || car_id.is_empty() || track_id.is_empty() {
            return false;
        }
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_secs() as i64)
            .unwrap_or(0);
        let prev: Option<u32> = self
            .conn
            .query_row(
                "SELECT best_ms FROM best_laps WHERE car_id = ?1 AND track_id = ?2 AND layout_id = ?3",
                params![car_id, track_id, layout_id],
                |r| r.get(0),
            )
            .ok();
        let is_pb = prev.is_none_or(|p| best_ms < p);
        let new_best = prev.map_or(best_ms, |p| p.min(best_ms));
        let _ = self.conn.execute(
            "INSERT INTO best_laps (car_id, track_id, layout_id, best_ms, laps_total, updated_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6)
             ON CONFLICT(car_id, track_id, layout_id) DO UPDATE SET
                 best_ms = MIN(best_ms, excluded.best_ms),
                 laps_total = laps_total + excluded.laps_total,
                 updated_at = excluded.updated_at",
            params![
                car_id,
                track_id,
                layout_id,
                new_best,
                laps_completed.max(1),
                now
            ],
        );
        is_pb
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn records_and_keeps_fastest_pb_per_combo() {
        let unique = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let path = std::env::temp_dir().join(format!("scrutineer_laps_{unique}.sqlite"));
        let store = LapStore::open(&path).unwrap();

        assert!(store.record("gt3", "spa", "", 138_500, 3));
        assert!(!store.record("gt3", "spa", "", 140_000, 2));
        assert!(store.record("gt3", "spa", "", 136_250, 4));

        let map = store.load_all();
        assert_eq!(
            map.get(&("gt3".into(), "spa".into(), String::new())),
            Some(&136_250)
        );
        drop(store);
        let _ = fs::remove_file(&path);
    }
}
