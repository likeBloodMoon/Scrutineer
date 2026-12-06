//! Golden `race.ini` files for every session mode × weather engine × day/night.
//!
//! Each case is checked two ways:
//! - byte-for-byte against `tests/golden/<case>.ini`, so any change to what we hand the
//!   game shows up in review (regenerate with `UPDATE_GOLDEN=1 cargo test -p scrutineer-launch`);
//! - against the rules AC, CSP and Pure actually rely on, so a regenerated file can't
//!   quietly encode a wrong value.

use std::collections::HashMap;
use std::path::PathBuf;

use scrutineer_launch::{
    DriveRequest, PURE_CONTROLLER, SessionMode, TrackGrip, race_ini, sun_angle, unclamped_sun_angle,
};

#[derive(Copy, Clone, Debug, PartialEq)]
enum Engine {
    /// No CSP: only the stock keys matter.
    Vanilla,
    /// CSP with its standard weather controller.
    Csp,
    /// CSP with Pure.
    Pure,
}

#[derive(Copy, Clone, Debug)]
enum Time {
    /// 14:30, inside AC's 08:00–18:00 window.
    Day,
    /// 21:00, which only CSP can render.
    Night,
}

/// CSP `WeatherType` IDs used by the cases (CM's `WeatherType` enum).
const LIGHT_RAIN: i32 = 6;
const CLEAR: i32 = 15;
/// 2026-07-26 00:00 UTC (Spa 24h weekend).
const SESSION_DAY: i64 = 1_785_024_000;

fn request(mode: SessionMode, engine: Engine, time: Time) -> DriveRequest {
    let night = matches!(time, Time::Night);
    DriveRequest {
        car_id: "ks_porsche_911_gt3_r_2016".into(),
        skin_id: "00_official".into(),
        track_id: "spa".into(),
        layout_id: None,
        mode,
        laps: 8,
        opponents: 3,
        ai_level: 92,
        opponent_cars: Vec::new(),
        penalties: true,
        ballast_kg: 0,
        restrictor_pct: 0,
        extended_physics: false,
        ghost_car: false,
        ghost_record: true,
        ghost_advantage_s: 0.0,
        time_of_day_min: if night { 21 * 60 } else { 14 * 60 + 30 },
        weather: if night {
            "sol_21_light_rain"
        } else {
            "sol_01_clear"
        }
        .into(),
        weather_type: match engine {
            Engine::Vanilla => None,
            _ => Some(if night { LIGHT_RAIN } else { CLEAR }),
        },
        weather_controller: match engine {
            Engine::Vanilla => None,
            Engine::Csp => Some("base".into()),
            Engine::Pure => Some(PURE_CONTROLLER.into()),
        },
        ambient_c: if night { 14 } else { 26 },
        road_c: None,
        grip: if night {
            TrackGrip::Green
        } else {
            TrackGrip::Optimum
        },
        driver_name: "Test Driver".into(),
        nationality: "BEL".into(),
        opponent_skins: vec!["01_blue".into(), "02_red".into()],
        session_day: Some(SESSION_DAY),
    }
}

type Ini = HashMap<String, HashMap<String, String>>;

fn parse(ini: &str) -> (Vec<String>, Ini) {
    let mut order = Vec::new();
    let mut map: Ini = HashMap::new();
    let mut current = String::new();
    for line in ini.lines() {
        if let Some(name) = line.strip_prefix('[').and_then(|l| l.strip_suffix(']')) {
            current = name.to_string();
            assert!(!map.contains_key(&current), "duplicate section [{current}]");
            order.push(current.clone());
            map.insert(current.clone(), HashMap::new());
        } else if let Some((k, v)) = line.split_once('=') {
            let prev = map
                .get_mut(&current)
                .expect("key before any section")
                .insert(k.to_string(), v.to_string());
            assert!(prev.is_none(), "duplicate key {k} in [{current}]");
        } else {
            assert!(line.is_empty(), "unexpected line: {line}");
        }
    }
    (order, map)
}

fn get<'a>(ini: &'a Ini, section: &str, key: &str) -> Option<&'a str> {
    ini.get(section)?.get(key).map(String::as_str)
}

fn check_rules(req: &DriveRequest, engine: Engine, ini_text: &str) {
    let (order, ini) = parse(ini_text);
    let race = req.mode == SessionMode::Race;
    let has_ai = req.mode.has_opponents();
    let cars = if has_ai { 1 + req.opponents } else { 1 };

    // AC refuses to start (or starts a replay / benchmark / online session) without these.
    for s in ["BENCHMARK", "REPLAY", "REMOTE", "RESTART"] {
        assert_eq!(get(&ini, s, "ACTIVE"), Some("0"), "[{s}] ACTIVE");
    }
    assert_eq!(order[0], "HEADER");
    assert_eq!(get(&ini, "RACE", "MODEL"), Some(req.car_id.as_str()));
    assert_eq!(get(&ini, "RACE", "TRACK"), Some(req.track_id.as_str()));
    assert_eq!(get(&ini, "RACE", "CONFIG_TRACK"), Some(""));
    assert_eq!(get(&ini, "RACE", "CARS"), Some(cars.to_string().as_str()));
    assert_eq!(get(&ini, "CAR_0", "MODEL"), Some("-"), "player car is '-'");
    assert_eq!(get(&ini, "CAR_0", "SKIN"), Some(req.skin_id.as_str()));

    // One [CAR_n] per car, no more.
    for i in 0..cars {
        assert!(ini.contains_key(&format!("CAR_{i}")), "missing [CAR_{i}]");
    }
    assert!(!ini.contains_key(&format!("CAR_{cars}")));
    if has_ai {
        assert_eq!(get(&ini, "CAR_1", "MODEL"), Some(req.car_id.as_str()));
        assert_eq!(get(&ini, "CAR_1", "SKIN"), Some("01_blue"));
        assert_eq!(get(&ini, "CAR_3", "SKIN"), Some("01_blue"), "skins cycle");
    }
    if race {
        assert_eq!(get(&ini, "SESSION_0", "LAPS"), Some("8"));
        assert_eq!(get(&ini, "RACE", "RACE_LAPS"), Some("8"));
    }
    let (session_type, spawn) = match req.mode {
        SessionMode::Practice | SessionMode::TrackDay => ("1", "PIT"),
        SessionMode::Hotlap => ("4", "HOTLAP_START"),
        SessionMode::Race => ("3", "START"),
        SessionMode::Drift => ("6", "PIT"),
        SessionMode::TimeAttack => ("5", "PIT"),
    };
    assert_eq!(get(&ini, "SESSION_0", "TYPE"), Some(session_type));
    assert_eq!(get(&ini, "SESSION_0", "SPAWN_SET"), Some(spawn));

    // Vanilla AC clamps the sun to 08:00–18:00 (±80°); CSP reads the unclamped angle.
    let sun: f32 = get(&ini, "LIGHTING", "SUN_ANGLE").unwrap().parse().unwrap();
    assert!(
        (-80.0..=80.0).contains(&sun),
        "SUN_ANGLE {sun} out of AC range"
    );
    assert_eq!(sun, sun_angle(req.time_of_day_min));
    let unclamped: f32 = get(&ini, "LIGHTING", "__CM_UNCLAMPED_SUN_ANGLE")
        .unwrap()
        .parse()
        .unwrap();
    assert_eq!(unclamped, unclamped_sun_angle(req.time_of_day_min));

    // Weather keys: only when CSP weather is in play, in [LIGHTING] (where CM puts them).
    let wx_type = get(&ini, "LIGHTING", "__CM_WEATHER_TYPE");
    let controller = get(&ini, "LIGHTING", "__CM_WEATHER_CONTROLLER");
    match engine {
        Engine::Vanilla => {
            assert_eq!(wx_type, None);
            assert_eq!(controller, None);
        }
        Engine::Csp => assert_eq!(controller, Some("base")),
        Engine::Pure => assert_eq!(controller, Some(PURE_CONTROLLER)),
    }
    if engine != Engine::Vanilla {
        assert_eq!(wx_type, req.weather_type.map(|t| t.to_string()).as_deref());
    }
    // Without a date, CSP's Weather FX starts at the wall-clock time instead of ours
    // (verified in the real game); vanilla AC ignores the keys.
    let date: i64 = get(&ini, "LIGHTING", "__CM_DATE").unwrap().parse().unwrap();
    assert_eq!(date - SESSION_DAY, i64::from(req.time_of_day_min) * 60);
    assert_eq!(get(&ini, "LIGHTING", "__CM_DATE_USE_TIME"), Some("1"));
    assert_eq!(get(&ini, "WEATHER", "NAME"), Some(req.weather.as_str()));

    // Road temperature follows the sun (CM's model): well above air by day; after dark
    // the asphalt cools from its 18:00 value but still holds some heat.
    let ambient: i32 = get(&ini, "TEMPERATURE", "AMBIENT")
        .unwrap()
        .parse()
        .unwrap();
    let road: i32 = get(&ini, "TEMPERATURE", "ROAD").unwrap().parse().unwrap();
    assert_eq!(ambient, req.ambient_c);
    if req.time_of_day_min / 60 == 21 {
        let evening = scrutineer_launch::road_temperature(18 * 60, ambient as f32, 1.0);
        assert!(
            (ambient..=evening.round() as i32).contains(&road),
            "night road {road} not between air {ambient} and 18:00 road {evening}"
        );
    } else {
        assert!(road > ambient, "day road {road} <= air {ambient}");
    }

    // Track surface matches the tracks.ini preset.
    let (start, randomness, gain, transfer) = req.grip.dynamic_track();
    for (k, v) in [
        ("SESSION_START", start),
        ("RANDOMNESS", randomness),
        ("LAP_GAIN", gain),
        ("SESSION_TRANSFER", transfer),
    ] {
        assert_eq!(
            get(&ini, "DYNAMIC_TRACK", k),
            Some(v.to_string().as_str()),
            "{k}"
        );
    }
}

#[test]
fn case_weather_types_match_the_table() {
    let label = |id| scrutineer_launch::weather_kind(id).map(|k| k.key);
    assert_eq!(label(LIGHT_RAIN), Some("wx-light-rain"));
    assert_eq!(label(CLEAR), Some("wx-clear"));
}

fn golden_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/golden")
}

#[test]
fn race_ini_matches_golden_files() {
    let update = std::env::var_os("UPDATE_GOLDEN").is_some();
    let dir = golden_dir();
    let mut failures = Vec::new();
    let mut cases = 0;

    for mode in SessionMode::ALL {
        for engine in [Engine::Vanilla, Engine::Csp, Engine::Pure] {
            for time in [Time::Day, Time::Night] {
                cases += 1;
                let req = request(mode, engine, time);
                let text = race_ini(&req);
                check_rules(&req, engine, &text);

                let name = format!("{mode:?}_{engine:?}_{time:?}.ini").to_lowercase();
                let path = dir.join(&name);
                if update {
                    std::fs::create_dir_all(&dir).unwrap();
                    std::fs::write(&path, &text).unwrap();
                    continue;
                }
                // Compare line by line so a CRLF checkout doesn't fail the test.
                match std::fs::read_to_string(&path) {
                    Ok(want) if want.lines().eq(text.lines()) => {}
                    Ok(_) => failures.push(format!("{name} differs")),
                    Err(_) => failures.push(format!("{name} missing")),
                }
            }
        }
    }
    assert_eq!(cases, 24);
    assert!(
        failures.is_empty(),
        "{}\nRegenerate with UPDATE_GOLDEN=1 cargo test -p scrutineer-launch and review the diff.",
        failures.join("\n")
    );
}
