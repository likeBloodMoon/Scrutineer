use std::collections::{HashMap, HashSet};
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::Command;

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SavedSmartList {
    pub name: String,
    pub query: String,
}

#[derive(Debug, Default, Serialize, Deserialize)]
pub struct UserState {
    #[serde(default)]
    pub first_run_complete: bool,
    #[serde(default)]
    pub favorite_cars: HashSet<String>,
    #[serde(default)]
    pub favorite_tracks: HashSet<String>,
    #[serde(default)]
    pub custom_ac_path: Option<String>,
    #[serde(default)]
    pub detail_panel_width: Option<f32>,
    #[serde(default)]
    pub brand_aliases: HashMap<String, String>,
    #[serde(default)]
    pub smart_lists: Vec<SavedSmartList>,
    /// `ThemeMode::code()`; `None` means the default.
    #[serde(default)]
    pub theme: Option<String>,
    #[serde(default)]
    pub ui_scale: Option<f32>,
    /// Reduce UI animations.
    #[serde(default)]
    pub reduce_motion: bool,
    /// Native `gilrs` gamepad polling (disable if using Steam Input desktop bindings).
    #[serde(default = "default_true")]
    pub gamepad_enabled: bool,
    /// Last Quick Drive session, for "Drive again".
    #[serde(default)]
    pub last_drive: Option<scrutineer_launch::DriveRequest>,
    /// Car IDs used in Quick Drive, most recent first.
    #[serde(default)]
    pub recent_cars: Vec<String>,
    /// Track IDs used in Quick Drive, most recent first.
    #[serde(default)]
    pub recent_tracks: Vec<String>,
    /// Starred online server keys (`ip:port`).
    #[serde(default)]
    pub favorite_servers: HashSet<String>,
}

fn default_true() -> bool {
    true
}

impl UserState {
    pub fn load() -> Self {
        state_file_path()
            .map(|p| Self::load_from(&p))
            .unwrap_or_default()
    }

    /// Load state; an unreadable/corrupt file is moved aside (never silently overwritten)
    /// so favourites and smart lists can still be recovered by hand.
    fn load_from(path: &Path) -> Self {
        let Ok(raw) = fs::read_to_string(path) else {
            return Self::default();
        };
        match serde_json::from_str(&raw) {
            Ok(state) => state,
            Err(_) => {
                let _ = fs::rename(path, path.with_extension("json.corrupt"));
                Self::default()
            }
        }
    }

    pub fn save(&self) {
        if let Some(path) = state_file_path() {
            let _ = self.save_to(&path);
        }
    }

    /// Write atomically: a crash mid-write leaves the previous file intact.
    fn save_to(&self, path: &Path) -> std::io::Result<()> {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)?;
        }
        let json = serde_json::to_string_pretty(self).map_err(std::io::Error::other)?;
        let tmp = path.with_extension("json.tmp");
        {
            let mut file = fs::File::create(&tmp)?;
            file.write_all(json.as_bytes())?;
            file.sync_all()?;
        }
        fs::rename(&tmp, path)
    }

    pub fn toggle_car_favorite(&mut self, id: &str) {
        if !self.favorite_cars.remove(id) {
            self.favorite_cars.insert(id.to_string());
        }
        self.save();
    }

    pub fn toggle_track_favorite(&mut self, id: &str) {
        if !self.favorite_tracks.remove(id) {
            self.favorite_tracks.insert(id.to_string());
        }
        self.save();
    }

    pub fn toggle_server_favorite(&mut self, key: &str) {
        if !self.favorite_servers.remove(key) {
            self.favorite_servers.insert(key.to_string());
        }
        self.save();
    }
}

fn state_file_path() -> Option<PathBuf> {
    config_dir().map(|d| d.join("state.json"))
}

pub fn cache_db_path() -> Option<PathBuf> {
    config_dir().map(|d| d.join("library_cache.sqlite"))
}

pub fn online_cache_path() -> Option<PathBuf> {
    config_dir().map(|d| d.join("online_servers_cache.json"))
}

pub fn thumb_cache_dir() -> Option<PathBuf> {
    config_dir().map(|d| d.join("thumbs"))
}

pub fn laps_db_path() -> Option<PathBuf> {
    config_dir().map(|d| d.join("laps.sqlite"))
}

fn config_dir() -> Option<PathBuf> {
    #[cfg(windows)]
    {
        let base = std::env::var_os("APPDATA")?;
        Some(PathBuf::from(base).join("Scrutineer"))
    }
    #[cfg(not(windows))]
    {
        if let Some(xdg) = std::env::var_os("XDG_CONFIG_HOME") {
            return Some(PathBuf::from(xdg).join("scrutineer"));
        }
        let home = std::env::var_os("HOME")?;
        Some(PathBuf::from(home).join(".config").join("scrutineer"))
    }
}

pub fn open_in_file_manager(path: &Path) {
    #[cfg(windows)]
    {
        let _ = Command::new("explorer.exe").arg(path).spawn();
    }
    #[cfg(target_os = "macos")]
    {
        let _ = Command::new("open").arg(path).spawn();
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        let _ = Command::new("xdg-open").arg(path).spawn();
    }
}

/// Open an external `http://` or `https://` URL in the default browser without shell expansion.
pub fn open_external_url(url: &str) {
    let trimmed = url.trim();
    if !(trimmed.starts_with("https://") || trimmed.starts_with("http://"))
        || trimmed.chars().any(|c| c.is_control() || c.is_whitespace())
    {
        return;
    }
    #[cfg(windows)]
    {
        let _ = Command::new("rundll32.exe")
            .args(["url.dll,FileProtocolHandler", trimmed])
            .spawn();
    }
    #[cfg(target_os = "macos")]
    {
        let _ = Command::new("open").arg(trimmed).spawn();
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        let _ = Command::new("xdg-open").arg(trimmed).spawn();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn temp_dir(tag: &str) -> PathBuf {
        let unique = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let dir = std::env::temp_dir().join(format!("scrutineer_state_{tag}_{unique}"));
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn saves_atomically_and_roundtrips() {
        let dir = temp_dir("roundtrip");
        let path = dir.join("state.json");
        let mut state = UserState::default();
        state.favorite_cars.insert("ks_ferrari_488_gt3".into());
        state.ui_scale = Some(1.25);
        state.save_to(&path).unwrap();
        assert!(!path.with_extension("json.tmp").exists());

        let loaded = UserState::load_from(&path);
        assert!(loaded.favorite_cars.contains("ks_ferrari_488_gt3"));
        assert_eq!(loaded.ui_scale, Some(1.25));
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn state_from_older_versions_still_loads() {
        // Files written while Scrutineer had a language setting.
        let dir = temp_dir("legacy");
        let path = dir.join("state.json");
        fs::write(
            &path,
            r#"{"favorite_cars":["a"],"locale":"hu","ui_scale":1.5}"#,
        )
        .unwrap();
        let loaded = UserState::load_from(&path);
        assert!(loaded.favorite_cars.contains("a"));
        assert_eq!(loaded.ui_scale, Some(1.5));
        assert!(path.exists(), "a valid legacy file must not be moved aside");
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn corrupt_state_is_moved_aside_not_lost() {
        let dir = temp_dir("corrupt");
        let path = dir.join("state.json");
        fs::write(&path, "{\"favorite_cars\": [\"abarth").unwrap();
        let loaded = UserState::load_from(&path);
        assert!(loaded.favorite_cars.is_empty());
        assert!(!path.exists());
        assert!(path.with_extension("json.corrupt").exists());
        let _ = fs::remove_dir_all(&dir);
    }
}
