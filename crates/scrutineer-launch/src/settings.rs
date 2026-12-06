//! Lossless INI editor for Assetto Corsa (`cfg/video.ini`, `cfg/audio.ini`, `cfg/controls.ini`,
//! `cfg/assists.ini`) and Custom Shaders Patch (`extension/config/*.ini`).
//!
//! Every write preserves comments, blank lines, section ordering, and unknown keys so we never
//! wipe a player's existing AC or CSP configuration.

use std::collections::HashMap;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::csp_config::{CspModuleSchema, load_csp_modules};

/// Driving assists & realism settings (`Documents/Assetto Corsa/cfg/assists.ini`).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct AssistsConfig {
    /// 0 = Off, 1 = Factory, 2 = On
    pub traction_control: u8,
    /// 0 = Off, 1 = Factory, 2 = On
    pub abs: u8,
    pub auto_clutch: bool,
    pub tyre_blankets: bool,
    /// 0..=100
    pub stability: u8,
    /// 0..=100 (damage multiplier %)
    pub damage_pct: u8,
    /// 0.0..=2.0 (1.0 = realistic)
    pub fuel_rate: f32,
    /// 0.0..=2.0 (1.0 = realistic)
    pub tyre_wear_rate: f32,
    pub penalties: bool,
}

impl Default for AssistsConfig {
    fn default() -> Self {
        AssistsPreset::Stock.config()
    }
}

/// Built-in Scrutineer realism & assists presets.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum AssistsPreset {
    Casual,
    Clubsport,
    Stock,
    Simulation,
}

impl AssistsPreset {
    pub const ALL: [Self; 4] = [Self::Casual, Self::Clubsport, Self::Stock, Self::Simulation];

    pub fn label(self) -> &'static str {
        match self {
            Self::Casual => "Casual",
            Self::Clubsport => "Clubsport",
            Self::Stock => "Stock",
            Self::Simulation => "Simulation",
        }
    }

    pub fn config(self) -> AssistsConfig {
        match self {
            Self::Casual => AssistsConfig {
                traction_control: 2,
                abs: 2,
                auto_clutch: true,
                tyre_blankets: true,
                stability: 50,
                damage_pct: 0,
                fuel_rate: 0.0,
                tyre_wear_rate: 0.0,
                penalties: false,
            },
            Self::Clubsport => AssistsConfig {
                traction_control: 1,
                abs: 1,
                auto_clutch: true,
                tyre_blankets: true,
                stability: 20,
                damage_pct: 50,
                fuel_rate: 1.0,
                tyre_wear_rate: 1.0,
                penalties: true,
            },
            Self::Stock => AssistsConfig {
                traction_control: 1,
                abs: 1,
                auto_clutch: false,
                tyre_blankets: true,
                stability: 0,
                damage_pct: 100,
                fuel_rate: 1.0,
                tyre_wear_rate: 1.0,
                penalties: true,
            },
            Self::Simulation => AssistsConfig {
                traction_control: 0,
                abs: 0,
                auto_clutch: false,
                tyre_blankets: false,
                stability: 0,
                damage_pct: 100,
                fuel_rate: 1.0,
                tyre_wear_rate: 1.0,
                penalties: true,
            },
        }
    }
}

impl AssistsConfig {
    /// Returns the matching preset if all core fields match one of the 4 built-in presets.
    pub fn matching_preset(&self) -> Option<AssistsPreset> {
        AssistsPreset::ALL.into_iter().find(|&preset| {
            let p = preset.config();
            self.traction_control == p.traction_control
                && self.abs == p.abs
                && self.auto_clutch == p.auto_clutch
                && self.tyre_blankets == p.tyre_blankets
                && self.damage_pct == p.damage_pct
                && (self.fuel_rate - p.fuel_rate).abs() < 0.05
                && (self.tyre_wear_rate - p.tyre_wear_rate).abs() < 0.05
                && self.penalties == p.penalties
        })
    }
}

/// Core AC graphics & audio settings (`cfg/video.ini`, `cfg/audio.ini`).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct AcVideoAudio {
    pub width: u32,
    pub height: u32,
    pub fullscreen: bool,
    pub vsync: bool,
    pub aa_samples: u32,
    pub anisotropic: u32,
    pub pp_enabled: bool,
    pub pp_filter: String,
    /// 0.0..=1.0
    pub master_vol: f32,
    pub engine_vol: f32,
    pub tyres_vol: f32,
    pub opponents_vol: f32,
}

impl Default for AcVideoAudio {
    fn default() -> Self {
        Self {
            width: 1920,
            height: 1080,
            fullscreen: true,
            vsync: false,
            aa_samples: 4,
            anisotropic: 8,
            pp_enabled: true,
            pp_filter: "default".into(),
            master_vol: 0.8,
            engine_vol: 0.8,
            tyres_vol: 0.8,
            opponents_vol: 0.8,
        }
    }
}

/// Core FFB settings (`cfg/controls.ini` `[FF]`).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct AcFfbSettings {
    /// 0.1..=2.0 (1.0 = 100%)
    pub gain: f32,
    /// 0.0..=1.0
    pub filter: f32,
    pub kerb_gain: f32,
    pub road_gain: f32,
    pub slip_gain: f32,
    pub abs_gain: f32,
}

impl Default for AcFfbSettings {
    fn default() -> Self {
        Self {
            gain: 1.0,
            filter: 0.0,
            kerb_gain: 0.2,
            road_gain: 0.15,
            slip_gain: 0.1,
            abs_gain: 0.15,
        }
    }
}

/// Complete snapshot of readable/editable AC + CSP settings.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct AcGameSettings {
    pub video_audio: AcVideoAudio,
    pub ffb: AcFfbSettings,
    pub assists: AssistsConfig,
    pub pp_filters: Vec<String>,
    pub csp_version: Option<String>,
    pub csp_modules: Vec<CspModuleSchema>,
}

/// Read all AC + CSP settings from `install_dir` and `docs_dir`.
pub fn load_game_settings(install_dir: &Path, docs_dir: Option<&Path>) -> AcGameSettings {
    let mut out = AcGameSettings {
        pp_filters: list_pp_filters(install_dir),
        csp_version: detect_csp_version(install_dir),
        csp_modules: load_csp_modules(install_dir, docs_dir),
        ..Default::default()
    };

    if let Some(docs) = docs_dir {
        let cfg = docs.join("cfg");
        if let Ok(raw) = fs::read_to_string(cfg.join("video.ini")) {
            let v = &mut out.video_audio;
            if let Some(n) = ini_get(&raw, "VIDEO", "WIDTH").and_then(|s| s.parse().ok()) {
                v.width = n;
            }
            if let Some(n) = ini_get(&raw, "VIDEO", "HEIGHT").and_then(|s| s.parse().ok()) {
                v.height = n;
            }
            if let Some(b) = ini_get(&raw, "VIDEO", "FULLSCREEN") {
                v.fullscreen = b == "1";
            }
            if let Some(b) = ini_get(&raw, "VIDEO", "VSYNC") {
                v.vsync = b == "1";
            }
            if let Some(n) = ini_get(&raw, "VIDEO", "AASAMPLES").and_then(|s| s.parse().ok()) {
                v.aa_samples = n;
            }
            if let Some(n) = ini_get(&raw, "VIDEO", "ANISOTROPIC").and_then(|s| s.parse().ok()) {
                v.anisotropic = n;
            }
            if let Some(b) = ini_get(&raw, "POST_PROCESS", "ENABLED") {
                v.pp_enabled = b == "1";
            }
            if let Some(f) = ini_get(&raw, "POST_PROCESS", "FILTER")
                && !f.is_empty()
            {
                v.pp_filter = f.to_string();
            }
        }
        if let Ok(raw) = fs::read_to_string(cfg.join("audio.ini")) {
            let v = &mut out.video_audio;
            if let Some(f) = ini_get(&raw, "LEVELS", "MASTER").and_then(|s| s.parse().ok()) {
                v.master_vol = f;
            }
            if let Some(f) = ini_get(&raw, "LEVELS", "ENGINE_EXT").and_then(|s| s.parse().ok()) {
                v.engine_vol = f;
            }
            if let Some(f) = ini_get(&raw, "LEVELS", "TYRES").and_then(|s| s.parse().ok()) {
                v.tyres_vol = f;
            }
            if let Some(f) = ini_get(&raw, "LEVELS", "OPPONENTS").and_then(|s| s.parse().ok()) {
                v.opponents_vol = f;
            }
        }
        if let Ok(raw) = fs::read_to_string(cfg.join("controls.ini")) {
            let f = &mut out.ffb;
            if let Some(n) = ini_get(&raw, "FF", "GAIN").and_then(|s| s.parse().ok()) {
                f.gain = n;
            }
            if let Some(n) = ini_get(&raw, "FF", "FILTER").and_then(|s| s.parse().ok()) {
                f.filter = n;
            }
            if let Some(n) = ini_get(&raw, "FF", "KERB_GAIN").and_then(|s| s.parse().ok()) {
                f.kerb_gain = n;
            }
            if let Some(n) = ini_get(&raw, "FF", "ROAD_GAIN").and_then(|s| s.parse().ok()) {
                f.road_gain = n;
            }
            if let Some(n) = ini_get(&raw, "FF", "SLIP_GAIN").and_then(|s| s.parse().ok()) {
                f.slip_gain = n;
            }
            if let Some(n) = ini_get(&raw, "FF", "ABS_GAIN").and_then(|s| s.parse().ok()) {
                f.abs_gain = n;
            }
        }
        if let Ok(raw) = fs::read_to_string(cfg.join("assists.ini")) {
            let a = &mut out.assists;
            if let Some(n) =
                ini_get(&raw, "ASSISTS", "TRACTION_CONTROL").and_then(|s| s.parse().ok())
            {
                a.traction_control = n;
            }
            if let Some(n) = ini_get(&raw, "ASSISTS", "ABS").and_then(|s| s.parse().ok()) {
                a.abs = n;
            }
            if let Some(b) = ini_get(&raw, "ASSISTS", "AUTO_CLUTCH") {
                a.auto_clutch = b == "1";
            }
            if let Some(b) = ini_get(&raw, "ASSISTS", "TYRE_BLANKETS") {
                a.tyre_blankets = b == "1";
            }
            if let Some(n) =
                ini_get(&raw, "ASSISTS", "STABILITY_CONTROL").and_then(|s| s.parse::<f32>().ok())
            {
                a.stability = (n * 100.0).round().clamp(0.0, 100.0) as u8;
            }
            if let Some(n) = ini_get(&raw, "ASSISTS", "DAMAGE").and_then(|s| s.parse::<f32>().ok())
            {
                a.damage_pct = n.round().clamp(0.0, 100.0) as u8;
            }
            if let Some(n) = ini_get(&raw, "ASSISTS", "FUEL_RATE").and_then(|s| s.parse().ok()) {
                a.fuel_rate = n;
            }
            if let Some(n) = ini_get(&raw, "ASSISTS", "TYRE_WEAR").and_then(|s| s.parse().ok()) {
                a.tyre_wear_rate = n;
            }
        }
    }

    out
}

/// Losslessly update `cfg/video.ini` and `cfg/audio.ini`.
pub fn save_video_audio(docs_dir: &Path, cfg: &AcVideoAudio) -> io::Result<()> {
    let dir = docs_dir.join("cfg");
    patch_ini_file(
        &dir.join("video.ini"),
        &[
            ("VIDEO", "WIDTH", cfg.width.to_string()),
            ("VIDEO", "HEIGHT", cfg.height.to_string()),
            ("VIDEO", "FULLSCREEN", b01(cfg.fullscreen)),
            ("VIDEO", "VSYNC", b01(cfg.vsync)),
            ("VIDEO", "AASAMPLES", cfg.aa_samples.to_string()),
            ("VIDEO", "ANISOTROPIC", cfg.anisotropic.to_string()),
            ("POST_PROCESS", "ENABLED", b01(cfg.pp_enabled)),
            ("POST_PROCESS", "FILTER", cfg.pp_filter.clone()),
        ],
    )?;
    patch_ini_file(
        &dir.join("audio.ini"),
        &[
            ("LEVELS", "MASTER", format!("{:.2}", cfg.master_vol)),
            ("LEVELS", "ENGINE_EXT", format!("{:.2}", cfg.engine_vol)),
            ("LEVELS", "ENGINE_INT", format!("{:.2}", cfg.engine_vol)),
            ("LEVELS", "TYRES", format!("{:.2}", cfg.tyres_vol)),
            ("LEVELS", "OPPONENTS", format!("{:.2}", cfg.opponents_vol)),
        ],
    )
}

/// Losslessly update `cfg/controls.ini` `[FF]`.
pub fn save_ffb(docs_dir: &Path, ffb: &AcFfbSettings) -> io::Result<()> {
    patch_ini_file(
        &docs_dir.join("cfg").join("controls.ini"),
        &[
            ("FF", "GAIN", format!("{:.2}", ffb.gain)),
            ("FF", "FILTER", format!("{:.2}", ffb.filter)),
            ("FF", "KERB_GAIN", format!("{:.2}", ffb.kerb_gain)),
            ("FF", "ROAD_GAIN", format!("{:.2}", ffb.road_gain)),
            ("FF", "SLIP_GAIN", format!("{:.2}", ffb.slip_gain)),
            ("FF", "ABS_GAIN", format!("{:.2}", ffb.abs_gain)),
        ],
    )
}

/// Losslessly update `cfg/assists.ini`.
pub fn save_assists(docs_dir: &Path, a: &AssistsConfig) -> io::Result<()> {
    patch_ini_file(
        &docs_dir.join("cfg").join("assists.ini"),
        &[
            (
                "ASSISTS",
                "TRACTION_CONTROL",
                a.traction_control.to_string(),
            ),
            ("ASSISTS", "ABS", a.abs.to_string()),
            ("ASSISTS", "AUTO_CLUTCH", b01(a.auto_clutch)),
            ("ASSISTS", "TYRE_BLANKETS", b01(a.tyre_blankets)),
            (
                "ASSISTS",
                "STABILITY_CONTROL",
                format!("{:.2}", f32::from(a.stability) / 100.0),
            ),
            ("ASSISTS", "DAMAGE", a.damage_pct.to_string()),
            ("ASSISTS", "FUEL_RATE", format!("{:.2}", a.fuel_rate)),
            ("ASSISTS", "TYRE_WEAR", format!("{:.2}", a.tyre_wear_rate)),
        ],
    )
}

/// Toggle a CSP module in `Documents/Assetto Corsa/cfg/extension/<file>`.
pub fn save_csp_module(docs_dir: &Path, file: &str, enabled: bool) -> io::Result<()> {
    let path = docs_dir.join("cfg").join("extension").join(file);
    patch_ini_file(&path, &[("BASIC", "ENABLED", b01(enabled))])
}

fn b01(v: bool) -> String {
    if v { "1".into() } else { "0".into() }
}

fn list_pp_filters(install_dir: &Path) -> Vec<String> {
    let mut out = Vec::new();
    let dir = install_dir.join("system").join("cfg").join("ppfilters");
    if let Ok(entries) = fs::read_dir(dir) {
        for entry in entries.flatten() {
            let p = entry.path();
            if p.extension().is_some_and(|e| e.eq_ignore_ascii_case("ini"))
                && let Some(stem) = p.file_stem().and_then(|s| s.to_str())
            {
                out.push(stem.to_string());
            }
        }
    }
    out.sort_unstable_by_key(|s| s.to_ascii_lowercase());
    out
}

fn detect_csp_version(install_dir: &Path) -> Option<String> {
    let raw = fs::read_to_string(
        install_dir
            .join("extension")
            .join("config")
            .join("data_manifest.ini"),
    )
    .ok()?;
    let ver = ini_get(&raw, "VERSION", "SHADERS_PATCH")
        .or_else(|| ini_get(&raw, "VERSION", "SHADERS_PATCH_BUILD"))?;
    Some(ver.to_string())
}

pub(crate) fn parse_ini(raw: &str) -> HashMap<String, HashMap<String, String>> {
    let mut out: HashMap<String, HashMap<String, String>> = HashMap::new();
    let mut cur = String::new();
    for line in raw.lines() {
        let t = line.trim().trim_start_matches('\u{feff}');
        if t.is_empty() || t.starts_with(';') || t.starts_with('#') {
            continue;
        }
        if let Some(s) = t.strip_prefix('[').and_then(|s| s.strip_suffix(']')) {
            cur = s.trim().to_ascii_uppercase();
        } else if !cur.is_empty()
            && let Some((k, v)) = t.split_once('=')
        {
            let val = v.split(';').next().unwrap_or(v).trim().to_string();
            out.entry(cur.clone())
                .or_default()
                .insert(k.trim().to_ascii_uppercase(), val);
        }
    }
    out
}

fn ini_get<'a>(raw: &'a str, section: &str, key: &str) -> Option<&'a str> {
    let mut cur = "";
    for line in raw.lines() {
        let t = line.trim();
        if let Some(s) = t.strip_prefix('[').and_then(|s| s.strip_suffix(']')) {
            cur = s.trim();
        } else if cur.eq_ignore_ascii_case(section)
            && let Some((k, v)) = t.split_once('=')
            && k.trim().eq_ignore_ascii_case(key)
        {
            return Some(v.trim());
        }
    }
    None
}

/// Patch `(section, key, value)` entries in an INI file in place, preserving all comments,
/// blank lines, section ordering, and untouched keys. Writes atomically via `.tmp` + rename.
pub fn patch_ini_file(path: &Path, updates: &[(&str, &str, String)]) -> io::Result<()> {
    let existing = fs::read_to_string(path).unwrap_or_default();
    let patched = patch_ini_str(&existing, updates);
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    let tmp = PathBuf::from(format!("{}.scrutineer-tmp", path.display()));
    fs::write(&tmp, patched)?;
    fs::rename(&tmp, path)
}

pub fn patch_ini_str(raw: &str, updates: &[(&str, &str, String)]) -> String {
    let mut lines: Vec<String> = raw.lines().map(String::from).collect();
    let mut applied = vec![false; updates.len()];

    // Pass 1: update existing keys in-place.
    let mut cur_section = String::new();
    for line in &mut lines {
        let t = line.trim();
        if let Some(s) = t.strip_prefix('[').and_then(|s| s.strip_suffix(']')) {
            cur_section = s.trim().to_string();
            continue;
        }
        if t.starts_with(';') || t.starts_with('#') {
            continue;
        }
        let replacement = if let Some((k, _)) = t.split_once('=') {
            let k_trim = k.trim();
            let mut found = None;
            for (idx, (sec, key, val)) in updates.iter().enumerate() {
                if cur_section.eq_ignore_ascii_case(sec) && k_trim.eq_ignore_ascii_case(key) {
                    found = Some((idx, format!("{key}={val}")));
                    break;
                }
            }
            found
        } else {
            None
        };
        if let Some((idx, new_line)) = replacement {
            *line = new_line;
            applied[idx] = true;
        }
    }

    // Pass 2: insert missing keys under their existing section, or append a new section.
    for (idx, (sec, key, val)) in updates.iter().enumerate() {
        if applied[idx] {
            continue;
        }
        let mut insert_at: Option<usize> = None;
        let mut in_sec = false;
        for (i, line) in lines.iter().enumerate() {
            let t = line.trim();
            if let Some(s) = t.strip_prefix('[').and_then(|s| s.strip_suffix(']')) {
                if in_sec {
                    insert_at = Some(i);
                    break;
                }
                if s.trim().eq_ignore_ascii_case(sec) {
                    in_sec = true;
                }
            }
        }
        if in_sec {
            let pos = insert_at.unwrap_or(lines.len());
            lines.insert(pos, format!("{key}={val}"));
        } else {
            if !lines.is_empty() && !lines.last().is_some_and(|l| l.is_empty()) {
                lines.push(String::new());
            }
            lines.push(format!("[{sec}]"));
            lines.push(format!("{key}={val}"));
        }
    }

    let mut out = lines.join("\n");
    out.push('\n');
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lossless_ini_patch_preserves_comments_and_unknown_keys() {
        let orig = "; user comment\n[VIDEO]\nWIDTH=1280\nCUSTOM_CSP_KEY=42\n\n[AUDIO]\nEXTRA=1\n";
        let patched = patch_ini_str(
            orig,
            &[
                ("VIDEO", "WIDTH", "2560".into()),
                ("VIDEO", "VSYNC", "1".into()),
                ("POST_PROCESS", "FILTER", "pure".into()),
            ],
        );
        assert!(patched.contains("; user comment"));
        assert!(patched.contains("CUSTOM_CSP_KEY=42"));
        assert!(patched.contains("EXTRA=1"));
        assert_eq!(ini_get(&patched, "VIDEO", "WIDTH"), Some("2560"));
        assert_eq!(ini_get(&patched, "VIDEO", "VSYNC"), Some("1"));
        assert_eq!(ini_get(&patched, "POST_PROCESS", "FILTER"), Some("pure"));
    }

    #[test]
    fn assists_presets_roundtrip_and_detect_custom() {
        for preset in AssistsPreset::ALL {
            let cfg = preset.config();
            assert_eq!(cfg.matching_preset(), Some(preset));
        }
        let mut custom = AssistsPreset::Simulation.config();
        custom.damage_pct = 37;
        assert_eq!(custom.matching_preset(), None);
    }
}
