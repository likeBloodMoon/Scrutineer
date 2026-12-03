//! Real-game smoke test: starts Assetto Corsa with a Quick Drive request, lets the
//! session load, closes the game normally and prints what came back.
//!
//! ```text
//! cargo run -p scrutineer --example smoke -- vanilla|pure-night|race [seconds]
//! ```
//!
//! Starts the actual game; run it only when that is wanted. The player's `race.ini`
//! is restored afterwards.

use std::process::Command;
use std::time::Duration;

use scrutineer_launch::{
    DriveRequest, PURE_CONTROLLER, SessionMode, TrackGrip, launch, list_weather_presets,
    preset_for_type, race_ini_path, read_driver_identity,
};
use scrutineer_paths::AcPaths;

const LIGHT_RAIN: i32 = 6;

fn main() {
    let mut args = std::env::args().skip(1);
    let case = args.next().unwrap_or_else(|| "vanilla".into());
    let seconds: u64 = args.next().and_then(|s| s.parse().ok()).unwrap_or(60);

    let paths = AcPaths::detect().expect("Assetto Corsa not found");
    let docs = paths
        .documents_dir()
        .expect("AC Documents folder not found");
    let (driver_name, nationality) =
        read_driver_identity(&docs).unwrap_or(("Player".into(), String::new()));

    let mut req = DriveRequest {
        car_id: "ks_ferrari_f2004".into(),
        skin_id: "00_official".into(),
        track_id: "ks_red_bull_ring".into(),
        layout_id: Some("layout_gp".into()),
        mode: SessionMode::Practice,
        time_of_day_min: 14 * 60,
        weather: "3_clear".into(),
        ambient_c: 22,
        grip: TrackGrip::Optimum,
        driver_name,
        nationality,
        ..Default::default()
    };
    match case.as_str() {
        "vanilla" => {}
        "pure-night" => {
            let presets = list_weather_presets(&paths.install_dir);
            let preset = preset_for_type(&presets, LIGHT_RAIN).expect("no light-rain preset");
            req.weather = preset.id.clone();
            req.weather_type = Some(LIGHT_RAIN);
            req.weather_controller = Some(PURE_CONTROLLER.into());
            req.time_of_day_min = 21 * 60;
            req.ambient_c = 14;
            req.grip = TrackGrip::Green;
        }
        "race" => {
            req.mode = SessionMode::Race;
            req.laps = 2;
            req.opponents = 3;
            req.ai_level = 90;
            req.opponent_skins = vec!["01_ferrari_1".into(), "02_ferrari_2".into()];
        }
        other => panic!("unknown case {other}"),
    }

    let ini_path = race_ini_path(&docs);
    let backup = std::fs::read(&ini_path).ok();

    let game = launch(&paths.install_dir, &docs, &req).expect("launch failed");
    println!("launched {case}; closing in {seconds}s");
    std::thread::spawn(move || {
        std::thread::sleep(Duration::from_secs(seconds));
        // Without /F: AC gets WM_CLOSE and shuts down normally, writing race_out.json.
        let _ = Command::new("taskkill").args(["/IM", "acs.exe"]).status();
        std::thread::sleep(Duration::from_secs(30));
        let _ = Command::new("taskkill")
            .args(["/F", "/IM", "acs.exe"])
            .status();
    });
    let outcome = game.wait(&docs);
    println!("{outcome:?}");

    if let Some(bytes) = backup {
        let _ = std::fs::write(&ini_path, bytes);
    }
}
