use std::collections::{HashMap, HashSet};
use std::fs;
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
}

impl UserState {
    pub fn load() -> Self {
        let Some(path) = state_file_path() else {
            return Self::default();
        };
        fs::read_to_string(path)
            .ok()
            .and_then(|raw| serde_json::from_str(&raw).ok())
            .unwrap_or_default()
    }

    pub fn save(&self) {
        let Some(path) = state_file_path() else {
            return;
        };
        if let Some(parent) = path.parent() {
            let _ = fs::create_dir_all(parent);
        }
        if let Ok(json) = serde_json::to_string_pretty(self) {
            let _ = fs::write(path, json);
        }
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
}

fn state_file_path() -> Option<PathBuf> {
    config_dir().map(|d| d.join("state.json"))
}

pub fn cache_db_path() -> Option<PathBuf> {
    config_dir().map(|d| d.join("library_cache.sqlite"))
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
