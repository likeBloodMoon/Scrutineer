//! Session conditions: what the installed game supports (vanilla vs. Custom Shaders Patch,
//! Pure), the weather catalogue, and the road-temperature model.

use std::fs;
use std::path::Path;

use serde::{Deserialize, Serialize};

/// Optional game extensions that change what conditions a launcher may request.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct GameFeatures {
    /// Custom Shaders Patch is installed.
    pub csp: bool,
    /// CSP renders any time of day (`CONDITIONS_24H`), not just 08:00–18:00.
    pub conditions_24h: bool,
    /// CSP WeatherFX takes the weather type and controller from the launcher
    /// (`WEATHERFX_LAUNCHER_CONTROLLED`).
    pub weather_fx: bool,
    /// Peter Boese's Pure weather controller (`extension/weather-controllers/pureCtrl`).
    pub pure: bool,
}

/// Read CSP's launcher manifest (`extension/config/data_manifest.ini`, written for
/// "Content Manager or other launchers") and look for the Pure controller.
pub fn detect_features(install_dir: &Path) -> GameFeatures {
    let ext = install_dir.join("extension");
    let csp = install_dir.join("dwrite.dll").is_file() && ext.is_dir();
    if !csp {
        return GameFeatures::default();
    }
    let manifest = fs::read(ext.join("config").join("data_manifest.ini"))
        .map(|b| String::from_utf8_lossy(&b).into_owned())
        .unwrap_or_default();
    // Feature flags sit in [FEATURES]; older builds listed them under [VERSION].
    let flag = |key| {
        ini_get(&manifest, "FEATURES", key)
            .or_else(|| ini_get(&manifest, "VERSION", key))
            .is_some_and(|v| v.trim() == "1")
    };
    GameFeatures {
        csp,
        conditions_24h: flag("CONDITIONS_24H"),
        weather_fx: flag("WEATHERFX_LAUNCHER_CONTROLLED"),
        pure: ext
            .join("weather-controllers")
            .join("pureCtrl")
            .join("controller.lua")
            .is_file(),
    }
}

/// One installed `content/weather/<id>` preset.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct WeatherPreset {
    pub id: String,
    /// `[LAUNCHER] NAME`, or a name derived from the folder.
    pub name: String,
    /// CSP weather type (`[__LAUNCHER_CM] WEATHER_TYPE`), when the preset declares one.
    pub weather_type: Option<i32>,
    /// `[LAUNCHER] TEMPERATURE_COEFF`: how much sun heats the road (negative when wet).
    pub temperature_coeff: f32,
}

/// Installed weather presets, sorted by display name.
pub fn list_weather_presets(install_dir: &Path) -> Vec<WeatherPreset> {
    let Ok(entries) = fs::read_dir(install_dir.join("content").join("weather")) else {
        return Vec::new();
    };
    let mut out: Vec<WeatherPreset> = entries
        .filter_map(Result::ok)
        .filter(|e| e.file_type().is_ok_and(|t| t.is_dir()))
        .map(|e| {
            let id = e.file_name().to_string_lossy().into_owned();
            let ini = fs::read(e.path().join("weather.ini"))
                .map(|b| String::from_utf8_lossy(&b).into_owned())
                .unwrap_or_default();
            let name = ini_get(&ini, "LAUNCHER", "NAME")
                .map(str::trim)
                .filter(|n| !n.is_empty())
                .map_or_else(|| crate::weather_label(&id), str::to_string);
            WeatherPreset {
                name,
                weather_type: ini_get(&ini, "__LAUNCHER_CM", "WEATHER_TYPE")
                    .and_then(|v| v.trim().parse().ok()),
                temperature_coeff: ini_get(&ini, "LAUNCHER", "TEMPERATURE_COEFF")
                    .and_then(|v| v.trim().parse().ok())
                    .unwrap_or(1.0),
                id,
            }
        })
        .collect();
    out.sort_unstable_by_key(|w| w.name.to_ascii_lowercase());
    out
}

/// Broad group used to lay out weather choices.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WeatherGroup {
    Dry,
    Visibility,
    Rain,
    Storm,
    Winter,
}

/// A CSP WeatherFX weather type.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct WeatherKind {
    /// CSP type ID, written as `__CM_WEATHER_TYPE`.
    pub id: i32,
    /// Copy ID (`scrutineer_ui::txt`) for the label.
    pub key: &'static str,
    pub group: WeatherGroup,
    /// Shown before "More weather" is expanded.
    pub common: bool,
}

const fn kind(id: i32, key: &'static str, group: WeatherGroup, common: bool) -> WeatherKind {
    WeatherKind {
        id,
        key,
        group,
        common,
    }
}

/// CSP weather types in display order (IDs as used by CSP and Pure's `CM-Drive.lua`).
pub const WEATHER_KINDS: &[WeatherKind] = &[
    kind(15, "wx-clear", WeatherGroup::Dry, true),
    kind(16, "wx-few-clouds", WeatherGroup::Dry, true),
    kind(17, "wx-scattered-clouds", WeatherGroup::Dry, true),
    kind(18, "wx-broken-clouds", WeatherGroup::Dry, true),
    kind(19, "wx-overcast", WeatherGroup::Dry, true),
    kind(31, "wx-windy", WeatherGroup::Dry, false),
    kind(30, "wx-hot", WeatherGroup::Dry, false),
    kind(29, "wx-cold", WeatherGroup::Dry, false),
    kind(21, "wx-mist", WeatherGroup::Visibility, true),
    kind(20, "wx-fog", WeatherGroup::Visibility, true),
    kind(23, "wx-haze", WeatherGroup::Visibility, false),
    kind(25, "wx-dust", WeatherGroup::Visibility, false),
    kind(24, "wx-sand", WeatherGroup::Visibility, false),
    kind(22, "wx-smoke", WeatherGroup::Visibility, false),
    kind(3, "wx-light-drizzle", WeatherGroup::Rain, false),
    kind(4, "wx-drizzle", WeatherGroup::Rain, false),
    kind(5, "wx-heavy-drizzle", WeatherGroup::Rain, false),
    kind(6, "wx-light-rain", WeatherGroup::Rain, true),
    kind(7, "wx-rain", WeatherGroup::Rain, true),
    kind(8, "wx-heavy-rain", WeatherGroup::Rain, true),
    kind(0, "wx-light-thunderstorm", WeatherGroup::Storm, false),
    kind(1, "wx-thunderstorm", WeatherGroup::Storm, true),
    kind(2, "wx-heavy-thunderstorm", WeatherGroup::Storm, false),
    kind(26, "wx-squalls", WeatherGroup::Storm, false),
    kind(27, "wx-tornado", WeatherGroup::Storm, false),
    kind(28, "wx-hurricane", WeatherGroup::Storm, false),
    kind(32, "wx-hail", WeatherGroup::Storm, false),
    kind(9, "wx-light-snow", WeatherGroup::Winter, false),
    kind(10, "wx-snow", WeatherGroup::Winter, true),
    kind(11, "wx-heavy-snow", WeatherGroup::Winter, false),
    kind(12, "wx-light-sleet", WeatherGroup::Winter, false),
    kind(13, "wx-sleet", WeatherGroup::Winter, false),
    kind(14, "wx-heavy-sleet", WeatherGroup::Winter, false),
];

pub fn weather_kind(id: i32) -> Option<&'static WeatherKind> {
    WEATHER_KINDS.iter().find(|k| k.id == id)
}

/// Installed preset to put in `[WEATHER] NAME` for a CSP weather type: a Sol preset of that
/// type if present, otherwise any preset of that type. CSP/Pure read rain parameters from it.
pub fn preset_for_type(presets: &[WeatherPreset], weather_type: i32) -> Option<&WeatherPreset> {
    let matching = || {
        presets
            .iter()
            .filter(|p| p.weather_type == Some(weather_type))
    };
    matching()
        .find(|p| p.id.starts_with("sol_"))
        .or_else(|| matching().next())
}

/// Road temperature (°C) for a time of day, air temperature and weather coefficient.
///
/// Daytime curve peaks in the early afternoon; after 18:00 the asphalt radiates heat rapidly
/// down to roughly ambient (or ~1 °C cooler deep into the night), matching real-world night tracks.
pub fn road_temperature(time_of_day_min: u32, ambient_c: f32, weather_coeff: f32) -> f32 {
    const DAY_START: f32 = 8.0 * 60.0;
    const DAY_END: f32 = 18.0 * 60.0;
    let day = |minutes: f32| {
        let t = (minutes / 60.0 - 7.0) * 0.04167;
        let coeff = if weather_coeff == 0.0 {
            1.0
        } else {
            weather_coeff
        };
        ambient_c
            * (1.0
                + 5.33332
                    * coeff
                    * (1.0 - t)
                    * ((-6.0 * t).exp() * (6.0 * t).sin() + 0.25)
                    * (0.9 * t).sin())
    };
    let m = (time_of_day_min % (24 * 60)) as f32;
    if (DAY_START..=DAY_END).contains(&m) {
        return day(m);
    }
    let at_end = day(DAY_END);
    let since_end_h = if m > DAY_END {
        (m - DAY_END) / 60.0
    } else {
        (m + 24.0 * 60.0 - DAY_END) / 60.0
    };
    // Radiative cooling toward slightly below ambient (~1 °C cooler once dark).
    let night_floor = if weather_coeff < 0.0 {
        at_end.min(ambient_c - 1.5)
    } else {
        ambient_c - 1.0
    };
    let cooled = night_floor + (at_end - night_floor) * (-since_end_h * 0.85).exp();
    // Gently warm back up in the last 90 minutes before 08:00 dawn.
    let before_dawn_h = (14.0 - since_end_h).max(0.0);
    if before_dawn_h < 1.5 {
        let t = 1.0 - before_dawn_h / 1.5;
        let at_start = day(DAY_START);
        cooled + (at_start - cooled) * t * t
    } else {
        cooled
    }
}

/// Minimal INI lookup: value of `key` in `[section]`, with `;` comments stripped.
pub(crate) fn ini_get<'a>(text: &'a str, section: &str, key: &str) -> Option<&'a str> {
    let mut in_section = false;
    for line in text.lines() {
        let line = line.split(';').next().unwrap_or("").trim();
        if let Some(name) = line.strip_prefix('[').and_then(|l| l.strip_suffix(']')) {
            in_section = name.trim().eq_ignore_ascii_case(section);
        } else if in_section
            && let Some((k, v)) = line.split_once('=')
            && k.trim().eq_ignore_ascii_case(key)
        {
            return Some(v.trim());
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::SystemTime;

    fn temp_root(tag: &str) -> std::path::PathBuf {
        let unique = SystemTime::now()
            .duration_since(SystemTime::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        std::env::temp_dir().join(format!("scrutineer_cond_{tag}_{unique}"))
    }

    #[test]
    fn detects_csp_features_and_pure() {
        let root = temp_root("features");
        assert_eq!(detect_features(&root), GameFeatures::default());

        fs::create_dir_all(root.join("extension/config")).unwrap();
        fs::create_dir_all(root.join("extension/weather-controllers/pureCtrl")).unwrap();
        fs::write(root.join("dwrite.dll"), b"").unwrap();
        fs::write(
            root.join("extension/config/data_manifest.ini"),
            "; header\n[VERSION]\nSHADERS_PATCH=0.3.0\n\n[FEATURES]\nCONDITIONS_24H=1\nWEATHERFX_LAUNCHER_CONTROLLED=1 ; c\n",
        )
        .unwrap();
        fs::write(
            root.join("extension/weather-controllers/pureCtrl/controller.lua"),
            "",
        )
        .unwrap();
        assert_eq!(
            detect_features(&root),
            GameFeatures {
                csp: true,
                conditions_24h: true,
                weather_fx: true,
                pure: true
            }
        );
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn reads_weather_presets_and_maps_types_to_sol() {
        let root = temp_root("weather");
        for (id, ini) in [
            (
                "sol_35_rain",
                "[LAUNCHER]\nNAME=Rain (Sol)\nTEMPERATURE_COEFF=-0.2\n\n[__LAUNCHER_CM]\nWEATHER_TYPE=7\n",
            ),
            ("aenord09_SolRain", "[__LAUNCHER_CM]\nWEATHER_TYPE=7\n"),
            ("3_clear", "[LAUNCHER]\nNAME=Clear\n"),
        ] {
            let dir = root.join("content/weather").join(id);
            fs::create_dir_all(&dir).unwrap();
            fs::write(dir.join("weather.ini"), ini).unwrap();
        }
        let presets = list_weather_presets(&root);
        assert_eq!(presets.len(), 3);
        let rain = presets.iter().find(|p| p.id == "sol_35_rain").unwrap();
        assert_eq!(rain.name, "Rain (Sol)");
        assert_eq!(rain.weather_type, Some(7));
        assert_eq!(rain.temperature_coeff, -0.2);
        assert_eq!(preset_for_type(&presets, 7).unwrap().id, "sol_35_rain");
        assert!(preset_for_type(&presets, 10).is_none());
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn road_temperature_follows_the_day() {
        let noon = road_temperature(13 * 60, 26.0, 1.0);
        assert!((noon - 37.0).abs() < 0.5, "{noon}");
        let morning = road_temperature(8 * 60, 26.0, 1.0);
        assert!(morning < noon);
        // Wet weather keeps the road cooler than the air.
        assert!(road_temperature(13 * 60, 26.0, -0.2) < 26.0);
        // At night (22:00 / 23:00), road cools down to ~ambient or slightly cooler.
        let night22 = road_temperature(22 * 60, 24.0, 1.0);
        assert!(
            (22.5..=24.5).contains(&night22),
            "22:00 road temp should be near or slightly below 24°C air, got {night22}"
        );
        let late = road_temperature(23 * 60, 26.0, 1.0);
        assert!((24.5..=26.0).contains(&late), "23:00 road temp: {late}");
    }

    #[test]
    fn every_kind_is_unique() {
        let mut ids: Vec<i32> = WEATHER_KINDS.iter().map(|k| k.id).collect();
        ids.sort_unstable();
        ids.dedup();
        assert_eq!(ids.len(), WEATHER_KINDS.len());
    }
}
