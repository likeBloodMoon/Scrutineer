//! Quick Drive: turn a [`DriveRequest`] into Assetto Corsa's `cfg/race.ini`, start `acs.exe`,
//! and read the session result back from `out/race_out.json` when the game exits.
//!
//! This is the same mechanism the official launcher and Content Manager use: the game reads
//! everything about the session from `Documents/Assetto Corsa/cfg/race.ini` on startup.

use std::fmt::Write as _;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::process::{Child, Command};
use std::time::SystemTime;

use serde::{Deserialize, Serialize};

pub mod conditions;
pub mod csp_config;
pub mod settings;
pub use conditions::{
    GameFeatures, WEATHER_KINDS, WeatherGroup, WeatherKind, WeatherPreset, detect_features,
    list_weather_presets, preset_for_type, road_temperature, weather_kind,
};
pub use csp_config::{
    CspControl, CspItem, CspModuleSchema, CspSection, load_csp_modules, save_csp_setting,
};
pub use settings::{
    AcFfbSettings, AcGameSettings, AcVideoAudio, AssistsConfig, AssistsPreset, load_game_settings,
    save_assists, save_csp_module, save_ffb, save_video_audio,
};

/// Assetto Corsa's Steam app ID, passed to `acs.exe` so the Steam API initialises
/// the same way as when Steam starts the game itself.
pub const AC_STEAM_APP_ID: &str = "244210";

#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum SessionMode {
    /// Free practice from the pits, no time limit.
    #[default]
    Practice,
    /// Flying laps on an empty track.
    Hotlap,
    /// Open pit-lane session with AI traffic on track.
    TrackDay,
    /// Race against AI opponents from a standing start.
    Race,
    /// Drift points session from the pits.
    Drift,
    /// Time Attack checkpoint session from the pits.
    TimeAttack,
}

impl SessionMode {
    pub const ALL: [Self; 4] = [Self::Practice, Self::Hotlap, Self::TrackDay, Self::Race];

    fn session(self) -> (&'static str, u8, &'static str) {
        // (display name, AC session TYPE, SPAWN_SET)
        match self {
            Self::Practice => ("Practice", 1, "PIT"),
            Self::Hotlap => ("Hotlap", 4, "HOTLAP_START"),
            Self::TrackDay => ("Track Day", 1, "PIT"),
            Self::Race => ("Quick Race", 3, "START"),
            Self::Drift => ("Drift", 6, "PIT"),
            Self::TimeAttack => ("Time Attack", 5, "PIT"),
        }
    }

    pub fn has_opponents(self) -> bool {
        matches!(self, Self::TrackDay | Self::Race)
    }
}

/// Starting track surface, from AC's `cfg/templates/tracks.ini`.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum TrackGrip {
    Dusty,
    Old,
    Slow,
    Green,
    Fast,
    /// Full rubber, no randomness: the usual choice for hotlapping.
    #[default]
    Optimum,
}

impl TrackGrip {
    pub const ALL: [Self; 6] = [
        Self::Optimum,
        Self::Fast,
        Self::Green,
        Self::Slow,
        Self::Old,
        Self::Dusty,
    ];

    /// `(SESSION_START, RANDOMNESS, LAP_GAIN, SESSION_TRANSFER)`.
    pub fn dynamic_track(self) -> (u32, u32, u32, u32) {
        match self {
            Self::Dusty => (86, 1, 30, 50),
            Self::Old => (89, 3, 50, 80),
            Self::Slow => (96, 1, 300, 80),
            Self::Green => (95, 2, 132, 90),
            Self::Fast => (98, 2, 700, 80),
            Self::Optimum => (100, 0, 1, 100),
        }
    }

    /// Grip at the start of the session, in percent.
    pub fn start_grip(self) -> u32 {
        self.dynamic_track().0
    }
}

/// Weather controller ID for Peter Boese's Pure (`extension/weather-controllers/pureCtrl`).
pub const PURE_CONTROLLER: &str = "pureCtrl";

/// Everything needed to start one offline session.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct DriveRequest {
    pub car_id: String,
    pub skin_id: String,
    pub track_id: String,
    /// Layout folder name (e.g. `layout_drift`); `None` for single-layout tracks.
    pub layout_id: Option<String>,
    pub mode: SessionMode,
    /// Race distance in laps (Race mode only).
    pub laps: u32,
    /// Number of AI cars (Race mode only). They use the player's car with other skins.
    pub opponents: u32,
    /// AI strength, 70–100.
    pub ai_level: u32,
    /// Minutes after midnight. Vanilla AC renders 08:00–18:00; with CSP's
    /// `CONDITIONS_24H` any time works.
    pub time_of_day_min: u32,
    /// Folder name under `content/weather`.
    pub weather: String,
    /// CSP WeatherFX weather type (`__CM_WEATHER_TYPE`); `None` uses the preset as is.
    #[serde(default)]
    pub weather_type: Option<i32>,
    /// CSP weather controller (`__CM_WEATHER_CONTROLLER`), e.g. [`PURE_CONTROLLER`].
    #[serde(default)]
    pub weather_controller: Option<String>,
    pub ambient_c: i32,
    /// Road temperature; `None` derives it from time, air temperature and weather.
    #[serde(default)]
    pub road_c: Option<i32>,
    #[serde(default)]
    pub grip: TrackGrip,
    pub driver_name: String,
    pub nationality: String,
    /// Opponent skins, chosen by the caller from the car's installed skins.
    #[serde(default)]
    pub opponent_skins: Vec<String>,
    /// Optional mixed-class AI opponent car IDs (`(car_id, skin_id)`). When empty, AI drive the player's car.
    #[serde(default)]
    pub opponent_cars: Vec<(String, String)>,
    /// Enable cut-track penalties in `[RACE] PENALTIES`.
    #[serde(default = "default_penalties")]
    pub penalties: bool,
    /// Added car ballast in kilograms (`[CAR_0] BALLAST`, 0..=200).
    #[serde(default)]
    pub ballast_kg: u32,
    /// Engine power restrictor in percent (`[CAR_0] RESTRICTOR`, 0..=100).
    #[serde(default)]
    pub restrictor_pct: u32,
    /// Enable CSP extended physics (`[RACE] __CM_EXTENDED_PHYSICS=1`).
    #[serde(default)]
    pub extended_physics: bool,
    /// Enable ghost car in Hotlap (`[GHOST_CAR]`).
    #[serde(default)]
    pub ghost_car: bool,
    /// Record new best-lap ghost in Hotlap (`[GHOST_CAR] RECORDING`).
    #[serde(default = "default_penalties")]
    pub ghost_record: bool,
    /// Ghost car lead/lag in seconds (`[GHOST_CAR] SECONDS_ADVANTAGE`).
    #[serde(default)]
    pub ghost_advantage_s: f32,
    /// Session date as Unix seconds at midnight; [`launch`] fills in today. Written as
    /// `__CM_DATE`: without it, CSP's Weather FX starts at the wall-clock time and
    /// ignores the chosen time of day.
    #[serde(skip)]
    pub session_day: Option<i64>,
}

impl Default for DriveRequest {
    fn default() -> Self {
        Self {
            car_id: String::new(),
            skin_id: String::new(),
            track_id: String::new(),
            layout_id: None,
            mode: SessionMode::Practice,
            laps: 5,
            opponents: 7,
            ai_level: 95,
            time_of_day_min: 13 * 60,
            weather: "3_clear".into(),
            weather_type: None,
            weather_controller: None,
            ambient_c: 24,
            road_c: None,
            grip: TrackGrip::default(),
            driver_name: "Player".into(),
            nationality: String::new(),
            opponent_skins: Vec::new(),
            opponent_cars: Vec::new(),
            penalties: true,
            ballast_kg: 0,
            restrictor_pct: 0,
            extended_physics: false,
            ghost_car: false,
            ghost_record: true,
            ghost_advantage_s: 0.0,
            session_day: None,
        }
    }
}

fn default_penalties() -> bool {
    true
}

/// AC daylight range enforced by the official launcher: 08:00–18:00.
pub const TIME_MIN: u32 = 8 * 60;
pub const TIME_MAX: u32 = 18 * 60;

/// AC's `SUN_ANGLE`: 0° at 13:00, 16° per hour (−80° at 08:00, +80° at 18:00).
pub fn sun_angle(time_of_day_min: u32) -> f32 {
    unclamped_sun_angle(time_of_day_min.clamp(TIME_MIN, TIME_MAX))
}

/// The same angle for any time of day (`__CM_UNCLAMPED_SUN_ANGLE`, read by CSP for
/// night sessions; vanilla AC ignores it and uses the clamped `SUN_ANGLE`).
pub fn unclamped_sun_angle(time_of_day_min: u32) -> f32 {
    ((time_of_day_min % (24 * 60)) as f32 / 60.0 - 13.0) * 16.0
}

/// Render the full `race.ini` for a request.
pub fn race_ini(req: &DriveRequest) -> String {
    let (session_name, session_type, spawn) = req.mode.session();
    let is_race = req.mode == SessionMode::Race;
    let opponents = if req.mode.has_opponents() {
        req.opponents
    } else {
        0
    };
    let laps = if is_race { req.laps.max(1) } else { 0 };
    let ai_level = req.ai_level.clamp(70, 100);
    let layout = req.layout_id.as_deref().unwrap_or("");

    let mut s = String::with_capacity(2048);
    let mut section = |name: &str, kv: &[(&str, String)]| {
        let _ = writeln!(s, "[{name}]");
        for (k, v) in kv {
            let _ = writeln!(s, "{k}={v}");
        }
        s.push('\n');
    };

    section("HEADER", &[("VERSION", "2".into())]);
    // These must be inactive or AC would start a replay / benchmark / online session instead.
    section("BENCHMARK", &[("ACTIVE", "0".into())]);
    section("REPLAY", &[("ACTIVE", "0".into())]);
    section("REMOTE", &[("ACTIVE", "0".into())]);
    section("RESTART", &[("ACTIVE", "0".into())]);
    let mut race_kv = vec![
        ("MODEL", req.car_id.clone()),
        ("MODEL_CONFIG", String::new()),
        ("SKIN", req.skin_id.clone()),
        ("TRACK", req.track_id.clone()),
        ("CONFIG_TRACK", layout.to_string()),
        ("AI_LEVEL", ai_level.to_string()),
        ("CARS", (1 + opponents).to_string()),
        (
            "DRIFT_MODE",
            if req.mode == SessionMode::Drift {
                "1"
            } else {
                "0"
            }
            .into(),
        ),
        ("FIXED_SETUP", "0".into()),
        ("PENALTIES", if req.penalties { "1" } else { "0" }.into()),
        ("JUMP_START_PENALTY", "0".into()),
        ("RACE_LAPS", laps.to_string()),
    ];
    if req.extended_physics {
        race_kv.push(("__CM_EXTENDED_PHYSICS", "1".into()));
    }
    section("RACE", &race_kv);
    if req.ghost_car && req.mode == SessionMode::Hotlap {
        section(
            "GHOST_CAR",
            &[
                ("RECORDING", if req.ghost_record { "1" } else { "0" }.into()),
                ("PLAYING", "1".into()),
                ("SECONDS_ADVANTAGE", format!("{:.2}", req.ghost_advantage_s)),
                ("LOAD", "1".into()),
                ("FILE", String::new()),
                ("ENABLED", "1".into()),
            ],
        );
    }
    section("OPTIONS", &[("USE_MPH", "0".into())]);
    section("LAP_INVALIDATOR", &[("ALLOWED_TYRES_OUT", "-1".into())]);
    section(
        "CAR_0",
        &[
            ("SETUP", String::new()),
            ("SKIN", req.skin_id.clone()),
            // "-" means "the player car from [RACE] MODEL".
            ("MODEL", "-".into()),
            ("MODEL_CONFIG", String::new()),
            ("BALLAST", req.ballast_kg.min(200).to_string()),
            ("RESTRICTOR", req.restrictor_pct.min(100).to_string()),
            ("DRIVER_NAME", req.driver_name.clone()),
            ("NATIONALITY", req.nationality.clone()),
            ("NATION_CODE", req.nationality.clone()),
        ],
    );
    for i in 1..=opponents {
        let (model, skin) = if !req.opponent_cars.is_empty() {
            let (m, sk) = &req.opponent_cars[(i as usize - 1) % req.opponent_cars.len()];
            (m.clone(), sk.clone())
        } else {
            let sk = if req.opponent_skins.is_empty() {
                req.skin_id.clone()
            } else {
                req.opponent_skins[(i as usize - 1) % req.opponent_skins.len()].clone()
            };
            (req.car_id.clone(), sk)
        };
        section(
            &format!("CAR_{i}"),
            &[
                ("SETUP", String::new()),
                ("SKIN", skin),
                ("MODEL", model),
                ("MODEL_CONFIG", String::new()),
                ("BALLAST", "0".into()),
                ("RESTRICTOR", "0".into()),
                ("AI_LEVEL", ai_level.to_string()),
                ("DRIVER_NAME", format!("AI {i}")),
                ("NATIONALITY", String::new()),
                ("NATION_CODE", String::new()),
            ],
        );
    }

    let mut session_kv = vec![
        ("NAME", session_name.to_string()),
        ("TYPE", session_type.to_string()),
        ("DURATION_MINUTES", "0".into()),
        ("SPAWN_SET", spawn.to_string()),
    ];
    if is_race {
        session_kv.push(("LAPS", laps.to_string()));
    }
    section("SESSION_0", &session_kv);

    // CSP reads its extra keys from [LIGHTING], where Content Manager writes them too.
    let mut lighting = vec![
        (
            "SUN_ANGLE",
            format!("{:.2}", sun_angle(req.time_of_day_min)),
        ),
        ("TIME_MULT", "1.0".into()),
        ("CLOUD_SPEED", "0.200".into()),
        (
            "__CM_UNCLAMPED_SUN_ANGLE",
            format!("{:.2}", unclamped_sun_angle(req.time_of_day_min)),
        ),
    ];
    if let Some(t) = req.weather_type {
        lighting.push(("__CM_WEATHER_TYPE", t.to_string()));
    }
    if let Some(c) = req.weather_controller.as_deref().filter(|c| !c.is_empty()) {
        lighting.push(("__CM_WEATHER_CONTROLLER", c.to_string()));
    }
    // Date plus the chosen time of day, and tell CSP to take the time from it. Without
    // these, Weather FX starts at the wall-clock time (seen in a real CSP log), whatever
    // the weather controller. Vanilla AC ignores both keys.
    if let Some(day) = req.session_day {
        let minutes = i64::from(req.time_of_day_min % (24 * 60));
        lighting.push(("__CM_DATE", (day + minutes * 60).to_string()));
        lighting.push(("__CM_DATE_USE_TIME", "1".into()));
    }
    section("LIGHTING", &lighting);
    section("WEATHER", &[("NAME", req.weather.clone())]);
    let road = req.road_c.unwrap_or_else(|| {
        road_temperature(req.time_of_day_min, req.ambient_c as f32, 1.0).round() as i32
    });
    section(
        "TEMPERATURE",
        &[
            ("AMBIENT", req.ambient_c.to_string()),
            ("ROAD", road.to_string()),
        ],
    );
    section(
        "WIND",
        &[
            ("SPEED_KMH_MIN", "0".into()),
            ("SPEED_KMH_MAX", "0".into()),
            ("DIRECTION_DEG", "0".into()),
        ],
    );
    let (start, randomness, lap_gain, transfer) = req.grip.dynamic_track();
    section(
        "DYNAMIC_TRACK",
        &[
            ("SESSION_START", start.to_string()),
            ("RANDOMNESS", randomness.to_string()),
            ("LAP_GAIN", lap_gain.to_string()),
            ("SESSION_TRANSFER", transfer.to_string()),
        ],
    );
    section(
        "GROOVE",
        &[
            ("VIRTUAL_LAPS", "10".into()),
            ("MAX_LAPS", "30".into()),
            ("STARTING_LAPS", "0".into()),
        ],
    );
    section(
        "GHOST_CAR",
        &[
            ("RECORDING", "1".into()),
            ("PLAYING", "1".into()),
            ("SECONDS_ADVANTAGE", "0".into()),
            ("LOAD", "1".into()),
            ("FILE", String::new()),
            ("ENABLED", "0".into()),
        ],
    );
    s
}

/// `cfg/race.ini` inside the AC Documents folder.
pub fn race_ini_path(docs_dir: &Path) -> PathBuf {
    docs_dir.join("cfg").join("race.ini")
}

/// `out/race_out.json` inside the AC Documents folder.
pub fn race_out_path(docs_dir: &Path) -> PathBuf {
    docs_dir.join("out").join("race_out.json")
}

/// Write `race.ini` atomically (temp file + rename).
pub fn write_race_ini(docs_dir: &Path, req: &DriveRequest) -> io::Result<()> {
    write_ini_str(docs_dir, &race_ini(req))
}

fn write_ini_str(docs_dir: &Path, content: &str) -> io::Result<()> {
    let path = race_ini_path(docs_dir);
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    let tmp = path.with_extension("ini.scrutineer-tmp");
    fs::write(&tmp, content)?;
    fs::rename(&tmp, &path)
}

/// Everything needed to join a multiplayer server via `[REMOTE]` in `race.ini`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct OnlineJoinRequest {
    pub server_ip: String,
    pub server_port: u16,
    pub http_port: u16,
    pub server_name: String,
    pub track_id: String,
    pub layout_id: String,
    pub car_id: String,
    pub skin_id: String,
    pub password: String,
    pub guid: String,
    pub driver_name: String,
    pub nationality: String,
    /// Set `__CM_EXTENDED=1` for CSP / AssettoServer extended physics servers.
    #[serde(default)]
    pub extended_physics: bool,
    /// Optional `__FEATURES` string from `/api/details`.
    #[serde(default)]
    pub csp_features: Option<String>,
}

/// Render `race.ini` for joining an online Assetto Corsa server.
pub fn online_race_ini(req: &OnlineJoinRequest) -> String {
    let mut s = String::with_capacity(2048);
    let mut section = |name: &str, kv: &[(&str, String)]| {
        let _ = writeln!(s, "[{name}]");
        for (k, v) in kv {
            let _ = writeln!(s, "{k}={v}");
        }
        s.push('\n');
    };

    section("HEADER", &[("VERSION", "2".into())]);
    section("BENCHMARK", &[("ACTIVE", "0".into())]);
    section("REPLAY", &[("ACTIVE", "0".into())]);
    section("RESTART", &[("ACTIVE", "0".into())]);
    section(
        "RACE",
        &[
            ("MODEL", req.car_id.clone()),
            ("MODEL_CONFIG", String::new()),
            ("SKIN", req.skin_id.clone()),
            ("TRACK", req.track_id.clone()),
            ("CONFIG_TRACK", req.layout_id.clone()),
            ("AI_LEVEL", "100".into()),
            ("CARS", "1".into()),
            ("DRIFT_MODE", "0".into()),
            ("FIXED_SETUP", "0".into()),
            ("PENALTIES", "0".into()),
            ("JUMP_START_PENALTY", "0".into()),
            ("RACE_LAPS", "0".into()),
        ],
    );
    section("OPTIONS", &[("USE_MPH", "0".into())]);
    section("LAP_INVALIDATOR", &[("ALLOWED_TYRES_OUT", "-1".into())]);
    let mut remote_kv = vec![
        ("ACTIVE", "1".into()),
        ("SERVER_IP", req.server_ip.clone()),
        ("SERVER_PORT", req.server_port.to_string()),
        ("SERVER_HTTP_PORT", req.http_port.to_string()),
        ("SERVER_NAME", req.server_name.clone()),
        ("REQUESTED_CAR", req.car_id.clone()),
        ("GUID", req.guid.clone()),
        ("PASSWORD", req.password.clone()),
        ("NAME", req.driver_name.clone()),
        ("TEAM", String::new()),
    ];
    if req.extended_physics {
        remote_kv.push(("__CM_EXTENDED", "1".into()));
    }
    if let Some(feat) = req.csp_features.as_deref().filter(|f| !f.is_empty()) {
        remote_kv.push(("__FEATURES", feat.to_string()));
    }
    section("REMOTE", &remote_kv);
    section(
        "CAR_0",
        &[
            ("SETUP", String::new()),
            ("SKIN", req.skin_id.clone()),
            ("MODEL", "-".into()),
            ("MODEL_CONFIG", String::new()),
            ("BALLAST", "0".into()),
            ("RESTRICTOR", "0".into()),
            ("DRIVER_NAME", req.driver_name.clone()),
            ("NATIONALITY", req.nationality.clone()),
            ("NATION_CODE", req.nationality.clone()),
        ],
    );
    section(
        "SESSION_0",
        &[
            ("NAME", "Practice".into()),
            ("TYPE", "1".into()),
            ("DURATION_MINUTES", "0".into()),
            ("SPAWN_SET", "PIT".into()),
        ],
    );
    section(
        "LIGHTING",
        &[
            ("SUN_ANGLE", "0.00".into()),
            ("TIME_MULT", "1.0".into()),
            ("CLOUD_SPEED", "0.200".into()),
        ],
    );
    section("WEATHER", &[("NAME", "3_clear".into())]);
    section(
        "TEMPERATURE",
        &[("AMBIENT", "24".into()), ("ROAD", "30".into())],
    );
    section(
        "DYNAMIC_TRACK",
        &[
            ("SESSION_START", "100".into()),
            ("RANDOMNESS", "0".into()),
            ("LAP_GAIN", "1".into()),
            ("SESSION_TRANSFER", "100".into()),
        ],
    );
    section(
        "GHOST_CAR",
        &[
            ("RECORDING", "0".into()),
            ("PLAYING", "0".into()),
            ("SECONDS_ADVANTAGE", "0".into()),
            ("LOAD", "0".into()),
            ("FILE", String::new()),
            ("ENABLED", "0".into()),
        ],
    );
    s
}

/// Write an online `[REMOTE]` `race.ini` atomically.
pub fn write_online_race_ini(docs_dir: &Path, req: &OnlineJoinRequest) -> io::Result<()> {
    write_ini_str(docs_dir, &online_race_ini(req))
}

/// Driver name and nationality from the existing `race.ini` (written by any launcher),
/// so Quick Drive keeps the identity the player already uses.
pub fn read_driver_identity(docs_dir: &Path) -> Option<(String, String)> {
    let raw = fs::read(race_ini_path(docs_dir)).ok()?;
    let text = String::from_utf8_lossy(&raw);
    let mut in_car0 = false;
    let (mut name, mut nat) = (None, String::new());
    for line in text.lines() {
        let line = line.trim();
        if line.starts_with('[') {
            in_car0 = line.eq_ignore_ascii_case("[CAR_0]");
            continue;
        }
        if !in_car0 {
            continue;
        }
        if let Some((k, v)) = line.split_once('=') {
            match k.trim() {
                "DRIVER_NAME" if !v.trim().is_empty() => name = Some(v.trim().to_string()),
                "NATIONALITY" => nat = v.trim().to_string(),
                _ => {}
            }
        }
    }
    name.map(|n| (n, nat))
}

/// Installed weather presets (`content/weather/*`), sorted.
pub fn list_weathers(install_dir: &Path) -> Vec<String> {
    let Ok(entries) = fs::read_dir(install_dir.join("content").join("weather")) else {
        return Vec::new();
    };
    let mut out: Vec<String> = entries
        .filter_map(Result::ok)
        .filter(|e| e.file_type().is_ok_and(|t| t.is_dir()))
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .collect();
    out.sort_unstable_by_key(|w| w.to_ascii_lowercase());
    out
}

/// Turn a weather folder name into a label: `sol_05_broken_clouds` → `Broken clouds (Sol)`.
pub fn weather_label(id: &str) -> String {
    let (rest, suffix) = match id.strip_prefix("sol_") {
        Some(r) => (r, " (Sol)"),
        None => (id, ""),
    };
    let words: Vec<&str> = rest
        .split('_')
        .filter(|w| !w.chars().all(|c| c.is_ascii_digit()))
        .collect();
    let mut label = words.join(" ");
    if let Some(first) = label.get(..1) {
        label = first.to_uppercase() + &label[1..];
    }
    if label.is_empty() {
        id.to_string()
    } else {
        label + suffix
    }
}

#[derive(Debug)]
pub enum LaunchError {
    /// `acs.exe` (or `acs_x86.exe`) is not in the install folder.
    GameExeMissing(PathBuf),
    WriteRaceIni(io::Error),
    Spawn(io::Error),
}

impl std::fmt::Display for LaunchError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::GameExeMissing(dir) => write!(f, "acs.exe was not found in {}", dir.display()),
            Self::WriteRaceIni(e) => write!(f, "could not write race.ini ({e})"),
            Self::Spawn(e) => write!(f, "could not start the game ({e})"),
        }
    }
}

impl std::error::Error for LaunchError {}

/// A running game process started by [`launch`].
pub struct RunningGame {
    child: Child,
    started: SystemTime,
}

/// Result of one session, read after the game exits.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct DriveOutcome {
    pub exit_code: Option<i32>,
    /// Best valid lap of the player in milliseconds.
    pub best_lap_ms: Option<u32>,
    /// Laps the player completed (valid or not).
    pub laps_completed: u32,
}

/// Unix seconds at the start of `now`'s (UTC) day.
pub fn today_unix_day(now: SystemTime) -> i64 {
    const DAY: i64 = 24 * 60 * 60;
    let secs = now
        .duration_since(SystemTime::UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0);
    secs - secs.rem_euclid(DAY)
}

/// Write `race.ini` and start the game.
pub fn launch(
    install_dir: &Path,
    docs_dir: &Path,
    req: &DriveRequest,
) -> Result<RunningGame, LaunchError> {
    let exe = find_game_exe(install_dir)?;
    let mut req = req.clone();
    if req.session_day.is_none() {
        req.session_day = Some(today_unix_day(SystemTime::now()));
    }
    write_race_ini(docs_dir, &req).map_err(LaunchError::WriteRaceIni)?;
    spawn_game(install_dir, &exe)
}

/// Write a `[REMOTE]` `race.ini` and start the game to join an online server.
pub fn launch_online(
    install_dir: &Path,
    docs_dir: &Path,
    req: &OnlineJoinRequest,
) -> Result<RunningGame, LaunchError> {
    let exe = find_game_exe(install_dir)?;
    write_online_race_ini(docs_dir, req).map_err(LaunchError::WriteRaceIni)?;
    spawn_game(install_dir, &exe)
}

fn find_game_exe(install_dir: &Path) -> Result<PathBuf, LaunchError> {
    ["acs.exe", "acs_x86.exe"]
        .iter()
        .map(|n| install_dir.join(n))
        .find(|p| p.is_file())
        .ok_or_else(|| LaunchError::GameExeMissing(install_dir.to_path_buf()))
}

fn spawn_game(install_dir: &Path, exe: &Path) -> Result<RunningGame, LaunchError> {
    let started = SystemTime::now();
    #[cfg(windows)]
    let child = Command::new(exe)
        .current_dir(install_dir)
        .env("SteamAppId", AC_STEAM_APP_ID)
        .env("SteamGameId", AC_STEAM_APP_ID)
        .spawn()
        .map_err(LaunchError::Spawn)?;

    #[cfg(not(windows))]
    let child = spawn_game_linux(install_dir, exe).map_err(LaunchError::Spawn)?;

    Ok(RunningGame { child, started })
}

/// A discovered Proton compatibility tool installation on Linux.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProtonInstallation {
    pub name: String,
    pub binary: PathBuf,
}

/// Discover Proton installations across the given Steam `common/` and `compatibilitytools.d/` directories.
/// Sorted with newest/preferred Proton builds first (`Proton - Experimental`, highest `Proton X.Y`, then custom tools).
pub fn discover_proton_installations_in(
    common_dirs: &[PathBuf],
    compat_tool_dirs: &[PathBuf],
) -> Vec<ProtonInstallation> {
    let mut found: Vec<ProtonInstallation> = Vec::new();
    let mut seen_bins = std::collections::HashSet::new();

    for dir in common_dirs.iter().chain(compat_tool_dirs.iter()) {
        let Ok(entries) = fs::read_dir(dir) else {
            continue;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if !path.is_dir() {
                continue;
            }
            let bin = path.join("proton");
            if !bin.is_file() {
                continue;
            }
            let key = fs::canonicalize(&bin).unwrap_or_else(|_| bin.clone());
            if !seen_bins.insert(key) {
                continue;
            }
            let name = entry.file_name().to_string_lossy().into_owned();
            found.push(ProtonInstallation { name, binary: bin });
        }
    }

    found.sort_by(|a, b| {
        proton_rank(&b.name)
            .cmp(&proton_rank(&a.name))
            .then_with(|| a.name.cmp(&b.name))
    });
    found
}

fn proton_rank(name: &str) -> (u8, u32, u32) {
    let lower = name.to_ascii_lowercase();
    if lower == "proton - experimental" || lower == "proton experimental" {
        return (4, u32::MAX, 0);
    }
    if lower.starts_with("proton") && lower.contains("hotfix") {
        return (3, u32::MAX, 0);
    }
    if let Some(rest) = lower.strip_prefix("proton ") {
        let mut nums = rest
            .split(|c: char| !c.is_ascii_digit())
            .filter(|s| !s.is_empty())
            .filter_map(|s| s.parse::<u32>().ok());
        if let Some(major) = nums.next() {
            let minor = nums.next().unwrap_or(0);
            let is_beta = u32::from(!lower.contains("beta"));
            return (2, major * 100 + minor, is_beta);
        }
    }
    if lower.starts_with("ge-proton") {
        let mut nums = lower
            .split(|c: char| !c.is_ascii_digit())
            .filter(|s| !s.is_empty())
            .filter_map(|s| s.parse::<u32>().ok());
        let major = nums.next().unwrap_or(0);
        let minor = nums.next().unwrap_or(0);
        return (1, major, minor);
    }
    (0, 0, 0)
}

/// Choose the best matching Proton installation, honoring Steam's `CompatToolMapping` name when set.
pub fn select_proton_installation<'a>(
    installs: &'a [ProtonInstallation],
    preferred_tool: Option<&str>,
) -> Option<&'a ProtonInstallation> {
    if let Some(pref) = preferred_tool.map(str::trim).filter(|s| !s.is_empty()) {
        let pref_lower = pref.to_ascii_lowercase();
        // 1. Exact case-insensitive folder match (e.g. "GE-Proton9-20", "Proton 9.0").
        if let Some(hit) = installs
            .iter()
            .find(|i| i.name.eq_ignore_ascii_case(&pref_lower))
        {
            return Some(hit);
        }
        // 2. Steam internal compat tool IDs from config.vdf (e.g. "proton_experimental", "proton_9", "proton_10", "proton_hotfix").
        if let Some(token) = pref_lower.strip_prefix("proton_") {
            if token == "experimental"
                && let Some(hit) = installs
                    .iter()
                    .find(|i| i.name.to_ascii_lowercase().contains("experimental"))
            {
                return Some(hit);
            }
            if token == "hotfix"
                && let Some(hit) = installs
                    .iter()
                    .find(|i| i.name.to_ascii_lowercase().contains("hotfix"))
            {
                return Some(hit);
            }
            if let Some(major) = token
                .split(|c: char| !c.is_ascii_digit())
                .find(|s| !s.is_empty())
            {
                let prefix = format!("proton {major}");
                if let Some(hit) = installs
                    .iter()
                    .find(|i| i.name.to_ascii_lowercase().starts_with(&prefix))
                {
                    return Some(hit);
                }
            }
        }
    }
    installs.first()
}

/// Detect the active Proton version label for Assetto Corsa on Linux (e.g. `"Proton 9.0"`).
/// Returns `None` on Windows or when no Proton installation is detected.
pub fn detect_active_proton_label(install_dir: &Path) -> Option<String> {
    #[cfg(windows)]
    {
        let _ = install_dir;
        None
    }
    #[cfg(not(windows))]
    {
        resolve_linux_proton(install_dir).map(|p| p.name)
    }
}

#[cfg(not(windows))]
fn resolve_linux_proton(install_dir: &Path) -> Option<ProtonInstallation> {
    let mut common_dirs = Vec::new();
    if let Some(steamapps) = install_dir.parent().and_then(Path::parent) {
        common_dirs.push(steamapps.join("common"));
    }
    for lib in scrutineer_paths::steam_library_roots() {
        common_dirs.push(lib.join("steamapps").join("common"));
    }

    let mut compat_dirs = Vec::new();
    if let Some(home) = std::env::var_os("HOME").map(PathBuf::from) {
        compat_dirs.push(home.join(".steam/root/compatibilitytools.d"));
        compat_dirs.push(home.join(".steam/steam/compatibilitytools.d"));
        compat_dirs.push(home.join(".local/share/Steam/compatibilitytools.d"));
        compat_dirs.push(
            home.join(".var/app/com.valvesoftware.Steam/.local/share/Steam/compatibilitytools.d"),
        );
    }

    let installs = discover_proton_installations_in(&common_dirs, &compat_dirs);
    let preferred = scrutineer_paths::detect_steam_compat_tool(AC_STEAM_APP_ID);
    select_proton_installation(&installs, preferred.as_deref()).cloned()
}

#[cfg(not(windows))]
fn spawn_game_linux(install_dir: &Path, exe: &Path) -> io::Result<Child> {
    if let Some(proton) = resolve_linux_proton(install_dir) {
        // Prefer compatdata inside AC's own library, falling back to any Steam library that holds it.
        let mut compat_data = install_dir
            .parent()
            .and_then(Path::parent)
            .map(|sa| sa.join("compatdata").join(AC_STEAM_APP_ID))
            .unwrap_or_default();
        if !compat_data.is_dir() {
            for lib in scrutineer_paths::steam_library_roots() {
                let candidate = lib
                    .join("steamapps")
                    .join("compatdata")
                    .join(AC_STEAM_APP_ID);
                if candidate.is_dir() {
                    compat_data = candidate;
                    break;
                }
            }
        }
        let steam_root = scrutineer_paths::steam_roots()
            .into_iter()
            .next()
            .or_else(|| {
                install_dir
                    .parent()
                    .and_then(Path::parent)
                    .and_then(Path::parent)
                    .map(Path::to_path_buf)
            })
            .unwrap_or_else(|| install_dir.to_path_buf());

        return Command::new(&proton.binary)
            .arg("waitforexitandrun")
            .arg(exe)
            .current_dir(install_dir)
            .env("STEAM_COMPAT_DATA_PATH", compat_data)
            .env("STEAM_COMPAT_CLIENT_INSTALL_PATH", steam_root)
            .env("SteamAppId", AC_STEAM_APP_ID)
            .env("SteamGameId", AC_STEAM_APP_ID)
            .spawn();
    }
    // Fallback: let the running Steam client launch AC (picks up `race.ini` from the prefix).
    Command::new("steam")
        .args(["-applaunch", AC_STEAM_APP_ID])
        .spawn()
}

impl RunningGame {
    /// Block until the game exits, then read this session's result.
    pub fn wait(mut self, docs_dir: &Path) -> DriveOutcome {
        let exit_code = self.child.wait().ok().and_then(|s| s.code());
        let path = race_out_path(docs_dir);
        // Ignore a results file left over from an earlier session.
        let fresh = fs::metadata(&path)
            .and_then(|m| m.modified())
            .is_ok_and(|m| m >= self.started);
        let (best_lap_ms, laps_completed) = if fresh {
            fs::read_to_string(&path)
                .ok()
                .map(|raw| parse_race_out(&raw))
                .unwrap_or_default()
        } else {
            (None, 0)
        };
        DriveOutcome {
            exit_code,
            best_lap_ms,
            laps_completed,
        }
    }
}

/// Best valid lap (ms) and completed-lap count for the player (car 0) in `race_out.json`.
/// Invalid (cut) laps are stored with `"time": -1`.
pub fn parse_race_out(raw: &str) -> (Option<u32>, u32) {
    let Ok(json) = serde_json::from_str::<serde_json::Value>(raw.trim_start_matches('\u{feff}'))
    else {
        return (None, 0);
    };
    let mut best: Option<u32> = None;
    let mut count = 0u32;
    let sessions = json["sessions"]
        .as_array()
        .map(Vec::as_slice)
        .unwrap_or(&[]);
    for session in sessions {
        let laps = session["laps"].as_array().map(Vec::as_slice).unwrap_or(&[]);
        for lap in laps.iter().filter(|l| l["car"].as_i64() == Some(0)) {
            count += 1;
            if let Some(t) = lap["time"].as_i64().filter(|&t| t > 0) {
                let t = t as u32;
                best = Some(best.map_or(t, |b| b.min(t)));
            }
        }
    }
    (best, count)
}

/// `83456` → `"1:23.456"`.
pub fn format_lap(ms: u32) -> String {
    format!("{}:{:02}.{:03}", ms / 60_000, (ms / 1000) % 60, ms % 1000)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ini_value<'a>(ini: &'a str, section: &str, key: &str) -> Option<&'a str> {
        let mut in_section = false;
        for line in ini.lines() {
            if line.starts_with('[') {
                in_section = line == format!("[{section}]");
            } else if in_section
                && let Some((k, v)) = line.split_once('=')
                && k == key
            {
                return Some(v);
            }
        }
        None
    }

    fn req() -> DriveRequest {
        DriveRequest {
            car_id: "ks_ferrari_488_gt3".into(),
            skin_id: "00_official".into(),
            track_id: "ks_highlands".into(),
            layout_id: Some("layout_drift".into()),
            driver_name: "Tester".into(),
            nationality: "HUN".into(),
            ..Default::default()
        }
    }

    #[test]
    fn practice_ini_has_player_car_track_and_inactive_modes() {
        let ini = race_ini(&req());
        assert_eq!(ini_value(&ini, "RACE", "MODEL"), Some("ks_ferrari_488_gt3"));
        assert_eq!(ini_value(&ini, "RACE", "TRACK"), Some("ks_highlands"));
        assert_eq!(
            ini_value(&ini, "RACE", "CONFIG_TRACK"),
            Some("layout_drift")
        );
        assert_eq!(ini_value(&ini, "RACE", "CARS"), Some("1"));
        assert_eq!(ini_value(&ini, "CAR_0", "MODEL"), Some("-"));
        assert_eq!(ini_value(&ini, "CAR_0", "DRIVER_NAME"), Some("Tester"));
        assert_eq!(ini_value(&ini, "SESSION_0", "TYPE"), Some("1"));
        assert_eq!(ini_value(&ini, "SESSION_0", "SPAWN_SET"), Some("PIT"));
        assert_eq!(ini_value(&ini, "REMOTE", "ACTIVE"), Some("0"));
        assert_eq!(ini_value(&ini, "REPLAY", "ACTIVE"), Some("0"));
        assert_eq!(ini_value(&ini, "LIGHTING", "SUN_ANGLE"), Some("0.00"));
        assert!(ini_value(&ini, "CAR_1", "MODEL").is_none());
    }

    #[test]
    fn race_ini_adds_ai_cars_and_laps() {
        let mut r = req();
        r.mode = SessionMode::Race;
        r.laps = 3;
        r.opponents = 2;
        r.ai_level = 120;
        r.opponent_skins = vec!["01_red".into()];
        let ini = race_ini(&r);
        assert_eq!(ini_value(&ini, "RACE", "CARS"), Some("3"));
        assert_eq!(ini_value(&ini, "RACE", "RACE_LAPS"), Some("3"));
        assert_eq!(ini_value(&ini, "RACE", "AI_LEVEL"), Some("100"));
        assert_eq!(ini_value(&ini, "SESSION_0", "TYPE"), Some("3"));
        assert_eq!(ini_value(&ini, "SESSION_0", "LAPS"), Some("3"));
        assert_eq!(ini_value(&ini, "SESSION_0", "SPAWN_SET"), Some("START"));
        assert_eq!(
            ini_value(&ini, "CAR_2", "MODEL"),
            Some("ks_ferrari_488_gt3")
        );
        assert_eq!(ini_value(&ini, "CAR_2", "SKIN"), Some("01_red"));
    }

    #[test]
    fn single_layout_track_has_empty_config() {
        let mut r = req();
        r.layout_id = None;
        assert_eq!(ini_value(&race_ini(&r), "RACE", "CONFIG_TRACK"), Some(""));
    }

    #[test]
    fn today_is_floored_to_utc_midnight() {
        use std::time::Duration;
        let t = SystemTime::UNIX_EPOCH + Duration::from_secs(1_796_256_000 + 74_464);
        assert_eq!(today_unix_day(t), 1_796_256_000);
    }

    #[test]
    fn sun_angle_matches_ac_convention() {
        assert_eq!(sun_angle(13 * 60), 0.0);
        assert_eq!(sun_angle(12 * 60), -16.0);
        assert_eq!(sun_angle(8 * 60), -80.0);
        assert_eq!(sun_angle(23 * 60), 80.0);
        assert_eq!(unclamped_sun_angle(22 * 60), 144.0);
        assert_eq!(unclamped_sun_angle(5 * 60), -128.0);
    }

    #[test]
    fn csp_conditions_and_grip_are_written() {
        let mut r = req();
        r.time_of_day_min = 21 * 60;
        r.weather = "sol_35_rain".into();
        r.weather_type = Some(7);
        r.weather_controller = Some(PURE_CONTROLLER.into());
        r.road_c = Some(18);
        r.grip = TrackGrip::Green;
        let ini = race_ini(&r);
        assert_eq!(ini_value(&ini, "LIGHTING", "SUN_ANGLE"), Some("80.00"));
        assert_eq!(
            ini_value(&ini, "LIGHTING", "__CM_UNCLAMPED_SUN_ANGLE"),
            Some("128.00")
        );
        assert_eq!(ini_value(&ini, "LIGHTING", "__CM_WEATHER_TYPE"), Some("7"));
        assert_eq!(
            ini_value(&ini, "LIGHTING", "__CM_WEATHER_CONTROLLER"),
            Some("pureCtrl")
        );
        assert_eq!(ini_value(&ini, "TEMPERATURE", "ROAD"), Some("18"));
        assert_eq!(
            ini_value(&ini, "DYNAMIC_TRACK", "SESSION_START"),
            Some("95")
        );
        assert_eq!(ini_value(&ini, "DYNAMIC_TRACK", "LAP_GAIN"), Some("132"));

        // Vanilla request: no CSP weather keys.
        let plain = race_ini(&req());
        assert!(ini_value(&plain, "LIGHTING", "__CM_WEATHER_TYPE").is_none());
        assert!(ini_value(&plain, "LIGHTING", "__CM_WEATHER_CONTROLLER").is_none());
        assert_eq!(
            ini_value(&plain, "DYNAMIC_TRACK", "SESSION_START"),
            Some("100")
        );
    }

    #[test]
    fn parses_best_valid_lap_ignoring_cuts_and_other_cars() {
        let raw = r#"{"sessions":[{"laps":[
            {"car":0,"time":-1},
            {"car":0,"time":93456},
            {"car":1,"time":80000},
            {"car":0,"time":91234}
        ]}]}"#;
        assert_eq!(parse_race_out(raw), (Some(91234), 3));
        assert_eq!(parse_race_out("not json"), (None, 0));
        assert_eq!(format_lap(91234), "1:31.234");
    }

    #[test]
    fn weather_labels_are_readable() {
        assert_eq!(weather_label("3_clear"), "Clear");
        assert_eq!(weather_label("sol_05_broken_clouds"), "Broken clouds (Sol)");
    }

    #[test]
    fn reads_identity_and_writes_race_ini() {
        let unique = SystemTime::now()
            .duration_since(SystemTime::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let docs = std::env::temp_dir().join(format!("scrutineer_launch_{unique}"));
        fs::create_dir_all(docs.join("cfg")).unwrap();
        fs::write(
            race_ini_path(&docs),
            "[RACE]\nMODEL=x\n\n[CAR_0]\nDRIVER_NAME=likeBloodMoon\nNATIONALITY=ITA\n",
        )
        .unwrap();
        assert_eq!(
            read_driver_identity(&docs),
            Some(("likeBloodMoon".into(), "ITA".into()))
        );

        write_race_ini(&docs, &req()).unwrap();
        let written = fs::read_to_string(race_ini_path(&docs)).unwrap();
        assert_eq!(ini_value(&written, "RACE", "TRACK"), Some("ks_highlands"));
        let _ = fs::remove_dir_all(&docs);
    }

    #[test]
    fn online_race_ini_sets_remote_section_and_disables_other_modes() {
        let req = OnlineJoinRequest {
            server_ip: "198.51.100.7".into(),
            server_port: 9600,
            http_port: 8081,
            server_name: "Nordschleife Tourist".into(),
            track_id: "ks_nordschleife".into(),
            layout_id: "touristenfahrten".into(),
            car_id: "ks_porsche_911_gt3_rs".into(),
            skin_id: "00_white".into(),
            password: "secret".into(),
            guid: "76561198000000001".into(),
            driver_name: "Driver".into(),
            nationality: "DEU".into(),
            extended_physics: true,
            csp_features: Some("extended-physics".into()),
        };
        let ini = online_race_ini(&req);
        assert_eq!(ini_value(&ini, "REMOTE", "__CM_EXTENDED"), Some("1"));
        assert_eq!(
            ini_value(&ini, "REMOTE", "__FEATURES"),
            Some("extended-physics")
        );
        assert_eq!(ini_value(&ini, "REMOTE", "ACTIVE"), Some("1"));
        assert_eq!(ini_value(&ini, "REMOTE", "SERVER_IP"), Some("198.51.100.7"));
        assert_eq!(ini_value(&ini, "REMOTE", "SERVER_PORT"), Some("9600"));
        assert_eq!(ini_value(&ini, "REMOTE", "SERVER_HTTP_PORT"), Some("8081"));
        assert_eq!(ini_value(&ini, "REMOTE", "GUID"), Some("76561198000000001"));
        assert_eq!(
            ini_value(&ini, "REMOTE", "REQUESTED_CAR"),
            Some("ks_porsche_911_gt3_rs")
        );
        assert_eq!(ini_value(&ini, "REMOTE", "PASSWORD"), Some("secret"));
        assert_eq!(ini_value(&ini, "RACE", "TRACK"), Some("ks_nordschleife"));
        assert_eq!(
            ini_value(&ini, "RACE", "CONFIG_TRACK"),
            Some("touristenfahrten")
        );
        assert_eq!(
            ini_value(&ini, "RACE", "MODEL"),
            Some("ks_porsche_911_gt3_rs")
        );
        assert_eq!(ini_value(&ini, "BENCHMARK", "ACTIVE"), Some("0"));
        assert_eq!(ini_value(&ini, "REPLAY", "ACTIVE"), Some("0"));
        assert_eq!(ini_value(&ini, "CAR_0", "SKIN"), Some("00_white"));
        assert_eq!(ini_value(&ini, "CAR_0", "MODEL"), Some("-"));
    }

    #[test]
    fn discovers_ranks_and_selects_proton_installations() {
        let unique = SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let root = std::env::temp_dir().join(format!("scrutineer_proton_{unique}"));
        let common = root.join("common");
        let compat = root.join("compatibilitytools.d");
        for name in [
            "Proton 8.0",
            "Proton 9.0 (Beta)",
            "Proton 9.0",
            "Proton 10.0",
            "Proton - Experimental",
            "NotAProtonDir",
        ] {
            let dir = common.join(name);
            fs::create_dir_all(&dir).unwrap();
            if name != "NotAProtonDir" {
                fs::write(dir.join("proton"), "#!/bin/sh\n").unwrap();
            }
        }
        for name in ["GE-Proton9-20", "GE-Proton10-1"] {
            let dir = compat.join(name);
            fs::create_dir_all(&dir).unwrap();
            fs::write(dir.join("proton"), "#!/bin/sh\n").unwrap();
        }

        let installs = discover_proton_installations_in(
            &[common.clone(), common.clone()],
            std::slice::from_ref(&compat),
        );
        let names: Vec<&str> = installs.iter().map(|i| i.name.as_str()).collect();
        assert_eq!(
            names,
            vec![
                "Proton - Experimental",
                "Proton 10.0",
                "Proton 9.0",
                "Proton 9.0 (Beta)",
                "Proton 8.0",
                "GE-Proton10-1",
                "GE-Proton9-20",
            ]
        );

        assert_eq!(
            select_proton_installation(&installs, None).map(|p| p.name.as_str()),
            Some("Proton - Experimental")
        );
        assert_eq!(
            select_proton_installation(&installs, Some("proton_9")).map(|p| p.name.as_str()),
            Some("Proton 9.0")
        );
        assert_eq!(
            select_proton_installation(&installs, Some("proton_10")).map(|p| p.name.as_str()),
            Some("Proton 10.0")
        );
        assert_eq!(
            select_proton_installation(&installs, Some("GE-Proton9-20")).map(|p| p.name.as_str()),
            Some("GE-Proton9-20")
        );

        let _ = fs::remove_dir_all(&root);
    }
}
