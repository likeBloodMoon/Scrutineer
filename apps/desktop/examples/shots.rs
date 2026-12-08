//! Scripted screenshot harness: drives the real UI from small scenario files.
//!
//! ```text
//! cargo run -p scrutineer --example shots                       # every scenario in apps/desktop/shots
//! cargo run -p scrutineer --example shots -- drive picker       # only scenarios whose name matches
//! cargo run -p scrutineer --example shots -- --fixtures --out target/shots
//! ```
//!
//! Uses the real install and library (through the scan cache) when Assetto Corsa is
//! found, and a small built-in fixture library otherwise or with `--fixtures`.
//!
//! Scenario commands, one per line (`#` starts a comment):
//!
//! | command               | effect                                                    |
//! |-----------------------|-----------------------------------------------------------|
//! | `size W H`            | resize the window (logical points)                        |
//! | `theme dark\|light`   | switch theme                                              |
//! | `section drive\|…`    | jump to a sidebar section                                 |
//! | `move X Y`            | move the pointer                                          |
//! | `click X Y`           | press and release the primary button at X, Y              |
//! | `drag X1 Y1 X2 Y2`    | press at the first point, move, release at the second     |
//! | `scroll DY [X Y]`     | wheel scroll by DY points (negative = down), optionally at X, Y |
//! | `type TEXT`           | type text into the focused field                          |
//! | `key NAME`            | press a key, e.g. `Enter`, `Escape`, `ctrl+K`, `ArrowDown` |
//! | `wait N`              | run N frames                                              |
//! | `shot NAME`           | settle (thumbnails loaded) and save `NAME.png`            |
//! | `snap NAME`           | save `NAME.png` right now (for animation frames)          |
//! | `motion on\|off`      | play animations (off by default, for stable shots)       |

#[allow(dead_code)]
#[path = "../src/state.rs"]
mod state;
#[allow(dead_code)]
#[path = "../src/thumbs.rs"]
mod thumbs;

use std::collections::VecDeque;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver};
use std::time::Duration;

use eframe::egui::{
    self, Event, Key, Modifiers, PointerButton, Pos2, RawInput, UserData, Vec2, ViewportCommand,
};
use scrutineer_content::{
    Car, CarSpecs, ScanReport, Skin, Track, TrackLayout, scan_library, scan_library_cached,
};
use scrutineer_launch::{GameFeatures, WeatherPreset};
use scrutineer_paths::AcPaths;
use scrutineer_ui::{
    DriveStatus, ScrutineerUi, Section, ThemeMode, UiSnapshot, apply_theme, install_fonts,
};

use crate::state::{UserState, cache_db_path};
use crate::thumbs::ThumbCache;

/// Frames without pending thumbnails before a shot is taken.
const SETTLE_FRAMES: u32 = 4;
/// Give up waiting for thumbnails after this many frames and shoot anyway.
const MAX_SETTLE_FRAMES: u32 = 600;

#[derive(Debug, Clone)]
enum Step {
    Size(Vec2),
    Theme(ThemeMode),
    Section(Section),
    Move(Pos2),
    Click(Pos2),
    Drag(Pos2, Pos2),
    Scroll(f32, Option<Pos2>),
    Type(String),
    Key(Modifiers, Key),
    Wait(u32),
    Shot(String),
    Snap(String),
    Motion(bool),
}

fn parse_scenario(src: &str) -> Result<Vec<Step>, String> {
    let mut steps = Vec::new();
    for (n, raw) in src.lines().enumerate() {
        let line = raw.split('#').next().unwrap_or("").trim();
        if line.is_empty() {
            continue;
        }
        let (cmd, rest) = line.split_once(' ').unwrap_or((line, ""));
        let rest = rest.trim();
        let nums: Vec<f32> = rest
            .split_whitespace()
            .filter_map(|s| s.parse().ok())
            .collect();
        let err = |what: &str| format!("line {}: {what}: {raw}", n + 1);
        let step = match (cmd, nums.as_slice()) {
            ("size", [w, h]) => Step::Size(Vec2::new(*w, *h)),
            ("theme", _) => Step::Theme(match rest {
                "light" => ThemeMode::Light,
                "dark" => ThemeMode::Dark,
                _ => return Err(err("theme must be dark or light")),
            }),
            ("section", _) => Step::Section(
                Section::ALL
                    .into_iter()
                    .find(|s| format!("{s:?}").eq_ignore_ascii_case(rest))
                    .ok_or_else(|| err("unknown section"))?,
            ),
            ("move", [x, y]) => Step::Move(Pos2::new(*x, *y)),
            ("click", [x, y]) => Step::Click(Pos2::new(*x, *y)),
            ("drag", [x1, y1, x2, y2]) => Step::Drag(Pos2::new(*x1, *y1), Pos2::new(*x2, *y2)),
            ("scroll", [dy]) => Step::Scroll(*dy, None),
            ("scroll", [dy, x, y]) => Step::Scroll(*dy, Some(Pos2::new(*x, *y))),
            ("type", _) => Step::Type(rest.to_string()),
            ("key", _) => {
                let (mods, name) = parse_key_combo(rest).ok_or_else(|| err("unknown key"))?;
                Step::Key(mods, name)
            }
            ("wait", [n]) => Step::Wait(*n as u32),
            ("shot", _) if !rest.is_empty() => Step::Shot(rest.to_string()),
            ("snap", _) if !rest.is_empty() => Step::Snap(rest.to_string()),
            ("motion", _) => Step::Motion(match rest {
                "on" => true,
                "off" => false,
                _ => return Err(err("motion must be on or off")),
            }),
            _ => return Err(err("bad command")),
        };
        steps.push(step);
    }
    Ok(steps)
}

fn parse_key_combo(s: &str) -> Option<(Modifiers, Key)> {
    let mut mods = Modifiers::NONE;
    let mut parts: Vec<&str> = s.split('+').collect();
    let key = Key::from_name(parts.pop()?.trim())?;
    for m in parts {
        match m.trim().to_ascii_lowercase().as_str() {
            "ctrl" => {
                mods.ctrl = true;
                mods.command = true;
            }
            "shift" => mods.shift = true,
            "alt" => mods.alt = true,
            _ => return None,
        }
    }
    Some((mods, key))
}

struct Scenario {
    name: String,
    steps: Vec<Step>,
}

fn load_scenarios(dir: &Path, filters: &[String]) -> Vec<Scenario> {
    let mut files: Vec<PathBuf> = std::fs::read_dir(dir)
        .map(|rd| rd.flatten().map(|e| e.path()).collect())
        .unwrap_or_default();
    files.retain(|p| p.extension().is_some_and(|e| e == "shot"));
    files.sort();
    let mut out = Vec::new();
    for path in files {
        let name = path
            .file_stem()
            .map(|s| s.to_string_lossy().into_owned())
            .unwrap_or_default();
        if !filters.is_empty() && !filters.iter().any(|f| name.contains(f.as_str())) {
            continue;
        }
        let src = std::fs::read_to_string(&path).unwrap_or_default();
        match parse_scenario(&src) {
            Ok(steps) => out.push(Scenario { name, steps }),
            Err(e) => eprintln!("{}: {e}", path.display()),
        }
    }
    out
}

fn main() -> eframe::Result {
    let manifest = Path::new(env!("CARGO_MANIFEST_DIR"));
    let workspace = manifest.ancestors().nth(2).unwrap_or(manifest);
    let mut out_dir = workspace.join("target").join("shots");
    let mut scenario_dir = manifest.join("shots");
    let mut fixtures = false;
    let mut filters = Vec::new();
    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--out" => out_dir = args.next().map(PathBuf::from).unwrap_or(out_dir),
            "--scenarios" => scenario_dir = args.next().map(PathBuf::from).unwrap_or(scenario_dir),
            "--fixtures" => fixtures = true,
            other => filters.push(other.to_string()),
        }
    }
    let _ = std::fs::create_dir_all(&out_dir);
    let scenarios = load_scenarios(&scenario_dir, &filters);
    if scenarios.is_empty() {
        eprintln!("no scenarios in {}", scenario_dir.display());
        return Ok(());
    }

    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([1280.0, 800.0])
            .with_min_inner_size([640.0, 480.0]),
        ..Default::default()
    };
    eframe::run_native(
        "Scrutineer shots",
        options,
        Box::new(move |cc| {
            install_fonts(&cc.egui_ctx);
            Ok(Box::new(ShotApp::new(
                &cc.egui_ctx,
                scenarios,
                out_dir,
                fixtures,
            )))
        }),
    )
}

/// Library and install data, shaped like what the desktop app hands to the UI.
struct World {
    cars: Vec<Car>,
    tracks: Vec<Track>,
    warnings: Vec<String>,
    weathers: Vec<WeatherPreset>,
    features: GameFeatures,
    install_dir: Option<PathBuf>,
    docs_dir: Option<PathBuf>,
    user: UserState,
    ac_settings: scrutineer_launch::AcGameSettings,
    online_servers: Vec<scrutineer_online::ServerInfo>,
    replays: Vec<scrutineer_install::ReplayEntry>,
    setups: Vec<scrutineer_install::SetupEntry>,
    scan_rx: Option<Receiver<ScanReport>>,
    elapsed: Option<Duration>,
    generation: u64,
}

impl World {
    fn real(paths: AcPaths) -> Self {
        let (tx, rx) = mpsc::channel();
        let scan_paths = paths.clone();
        std::thread::spawn(move || {
            let report = match cache_db_path() {
                Some(db) => scan_library_cached(&scan_paths, &db),
                None => scan_library(&scan_paths),
            };
            let _ = tx.send(report);
        });
        let docs_dir = paths.documents_dir();
        let ac_settings =
            scrutineer_launch::load_game_settings(&paths.install_dir, docs_dir.as_deref());
        let online_servers = state::online_cache_path()
            .as_deref()
            .and_then(scrutineer_online::load_cached_servers)
            .unwrap_or_default();
        let replays = docs_dir
            .as_deref()
            .map(scrutineer_install::list_replays)
            .unwrap_or_default();
        let setups = docs_dir
            .as_deref()
            .map(scrutineer_install::list_setups)
            .unwrap_or_default();
        Self {
            cars: Vec::new(),
            tracks: Vec::new(),
            warnings: Vec::new(),
            weathers: scrutineer_launch::list_weather_presets(&paths.install_dir),
            features: scrutineer_launch::detect_features(&paths.install_dir),
            docs_dir,
            install_dir: Some(paths.install_dir),
            user: UserState::load(),
            ac_settings,
            online_servers,
            replays,
            setups,
            scan_rx: Some(rx),
            elapsed: None,
            generation: 0,
        }
    }

    fn fixtures() -> Self {
        Self {
            cars: fixture_cars(),
            tracks: fixture_tracks(),
            warnings: Vec::new(),
            weathers: Vec::new(),
            features: GameFeatures::default(),
            install_dir: Some(PathBuf::from("C:/Fixture/assettocorsa")),
            docs_dir: Some(PathBuf::from("C:/Fixture/Documents")),
            user: UserState {
                first_run_complete: true,
                recent_cars: vec!["fx_gt3".into()],
                recent_tracks: vec!["fx_ring".into()],
                ..Default::default()
            },
            ac_settings: Default::default(),
            online_servers: Vec::new(),
            replays: Vec::new(),
            setups: Vec::new(),
            scan_rx: None,
            elapsed: Some(Duration::from_millis(12)),
            generation: 1,
        }
    }

    fn scanning(&self) -> bool {
        self.scan_rx.is_some()
    }

    fn poll(&mut self) {
        let Some(rx) = &self.scan_rx else {
            return;
        };
        if let Ok(report) = rx.try_recv() {
            self.cars = report.cars;
            self.tracks = report.tracks;
            self.warnings = report.warnings;
            self.elapsed = Some(report.elapsed);
            self.generation += 1;
            self.scan_rx = None;
        }
    }
}

/// A point in a scenario: which step runs next and what it is waiting for.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Phase {
    /// Ready to run the next step.
    Next,
    /// Waiting a fixed number of frames.
    Frames(u32),
    /// Waiting for the scan, resize and thumbnails to settle before a shot.
    Settle { quiet: u32, total: u32 },
    /// Screenshot requested; waiting for the image event.
    Capturing,
}

struct ShotApp {
    ui: ScrutineerUi,
    world: World,
    thumbs: ThumbCache,
    thumb_accents: std::collections::HashMap<PathBuf, egui::Color32>,
    scenarios: Vec<Scenario>,
    scenario: usize,
    step: usize,
    phase: Phase,
    pending_events: VecDeque<Vec<Event>>,
    pointer: Pos2,
    target_size: Option<Vec2>,
    out_dir: PathBuf,
    pending_shot: Option<String>,
    saved: Vec<PathBuf>,
    closing: bool,
    /// Virtual clock: exactly 1/60 s per frame, so animation frames are reproducible
    /// however long a screenshot takes.
    clock: f64,
}

impl ShotApp {
    fn new(
        ctx: &egui::Context,
        scenarios: Vec<Scenario>,
        out_dir: PathBuf,
        fixtures: bool,
    ) -> Self {
        let world = match (fixtures, AcPaths::detect()) {
            (false, Some(paths)) => World::real(paths),
            _ => World::fixtures(),
        };
        let mut ui = ScrutineerUi::new();
        ui.reduce_motion = true;
        Self {
            ui,
            world,
            thumbs: ThumbCache::with_disk_cache(ctx.clone(), None),
            thumb_accents: std::collections::HashMap::new(),
            scenarios,
            scenario: 0,
            step: 0,
            phase: Phase::Next,
            pending_events: VecDeque::new(),
            pointer: Pos2::new(1.0, 1.0),
            target_size: None,
            out_dir,
            pending_shot: None,
            saved: Vec::new(),
            closing: false,
            clock: 0.0,
        }
    }

    /// Start a scenario from a clean UI so scenarios don't leak into each other.
    fn reset_ui(&mut self, ctx: &egui::Context) {
        let mut ui = ScrutineerUi::new();
        ui.reduce_motion = true;
        self.ui = ui;
        ctx.memory_mut(|m| *m = Default::default());
        self.set_theme(ctx, ThemeMode::Dark);
    }

    fn set_theme(&mut self, ctx: &egui::Context, mode: ThemeMode) {
        self.ui.theme_mode = mode;
        apply_theme(ctx, mode);
    }

    fn run_step(&mut self, ctx: &egui::Context, step: Step) {
        let press = |pos, pressed| Event::PointerButton {
            pos,
            button: PointerButton::Primary,
            pressed,
            modifiers: Modifiers::NONE,
        };
        match step {
            Step::Size(size) => {
                self.target_size = Some(size);
                ctx.send_viewport_cmd(ViewportCommand::InnerSize(size));
                self.phase = Phase::Frames(3);
            }
            Step::Theme(mode) => self.set_theme(ctx, mode),
            Step::Section(section) => self.ui.section = section,
            Step::Move(p) => {
                self.pointer = p;
                self.pending_events.push_back(vec![Event::PointerMoved(p)]);
            }
            Step::Click(p) => {
                self.pointer = p;
                self.pending_events.push_back(vec![Event::PointerMoved(p)]);
                self.pending_events.push_back(vec![press(p, true)]);
                self.pending_events.push_back(vec![press(p, false)]);
            }
            Step::Drag(a, b) => {
                self.pending_events.push_back(vec![Event::PointerMoved(a)]);
                self.pending_events.push_back(vec![press(a, true)]);
                for i in 1..=8 {
                    let p = a.lerp(b, i as f32 / 8.0);
                    self.pending_events.push_back(vec![Event::PointerMoved(p)]);
                }
                self.pending_events.push_back(vec![press(b, false)]);
                self.pointer = b;
            }
            Step::Scroll(dy, at) => {
                let at = at.unwrap_or(self.pointer);
                self.pointer = at;
                self.pending_events.push_back(vec![
                    Event::PointerMoved(at),
                    Event::MouseWheel {
                        unit: egui::MouseWheelUnit::Point,
                        delta: Vec2::new(0.0, dy),
                        modifiers: Modifiers::NONE,
                    },
                ]);
            }
            Step::Type(text) => self.pending_events.push_back(vec![Event::Text(text)]),
            Step::Key(modifiers, key) => {
                let ev = |pressed| Event::Key {
                    key,
                    physical_key: None,
                    pressed,
                    repeat: false,
                    modifiers,
                };
                self.pending_events.push_back(vec![ev(true)]);
                self.pending_events.push_back(vec![ev(false)]);
            }
            Step::Wait(n) => self.phase = Phase::Frames(n),
            Step::Shot(name) => {
                self.pending_shot = Some(name);
                self.phase = Phase::Settle { quiet: 0, total: 0 };
            }
            Step::Snap(name) => {
                self.pending_shot = Some(name);
                ctx.send_viewport_cmd(ViewportCommand::Screenshot(UserData::default()));
                self.phase = Phase::Capturing;
            }
            Step::Motion(on) => self.ui.reduce_motion = !on,
        }
    }

    fn settled(&self, ctx: &egui::Context) -> bool {
        let size_ok = self.target_size.is_none_or(|want| {
            let have = ctx.screen_rect().size();
            (have - want).length() < 2.0
        });
        size_ok && !self.world.scanning() && self.thumbs.in_flight_len() == 0
    }

    /// Advance the script by at most one step per frame (input events need a frame each).
    fn advance(&mut self, ctx: &egui::Context) {
        if !self.pending_events.is_empty() {
            return;
        }
        match self.phase {
            Phase::Capturing => {}
            Phase::Frames(n) => {
                self.phase = if n <= 1 {
                    Phase::Next
                } else {
                    Phase::Frames(n - 1)
                };
            }
            Phase::Settle { quiet, total } => {
                let quiet = if self.settled(ctx) { quiet + 1 } else { 0 };
                if quiet >= SETTLE_FRAMES || total >= MAX_SETTLE_FRAMES {
                    if total >= MAX_SETTLE_FRAMES {
                        eprintln!("warning: shot taken before the UI settled");
                    }
                    ctx.send_viewport_cmd(ViewportCommand::Screenshot(UserData::default()));
                    self.phase = Phase::Capturing;
                } else {
                    self.phase = Phase::Settle {
                        quiet,
                        total: total + 1,
                    };
                }
            }
            Phase::Next => {
                if self.scenario >= self.scenarios.len() {
                    if !self.closing {
                        self.closing = true;
                        println!(
                            "{} screenshot(s) in {}",
                            self.saved.len(),
                            self.out_dir.display()
                        );
                    }
                    ctx.send_viewport_cmd(ViewportCommand::Close);
                    return;
                }
                if self.step == 0 {
                    self.reset_ui(ctx);
                }
                match self.scenarios[self.scenario].steps.get(self.step).cloned() {
                    Some(step) => {
                        self.step += 1;
                        self.run_step(ctx, step);
                    }
                    None => {
                        self.scenario += 1;
                        self.step = 0;
                    }
                }
            }
        }
    }

    fn save_capture(&mut self, ctx: &egui::Context) {
        let image = ctx.input(|i| {
            i.events.iter().find_map(|ev| match ev {
                Event::Screenshot { image, .. } => Some(image.clone()),
                _ => None,
            })
        });
        let Some(image) = image else {
            return;
        };
        if let Some(name) = self.pending_shot.take() {
            let scenario = &self.scenarios[self.scenario].name;
            let path = self.out_dir.join(format!("{scenario}_{name}.png"));
            match image::save_buffer(
                &path,
                image.as_raw(),
                image.width() as u32,
                image.height() as u32,
                image::ColorType::Rgba8,
            ) {
                Ok(()) => {
                    println!("{}", path.display());
                    self.saved.push(path);
                }
                Err(e) => eprintln!("{}: {e}", path.display()),
            }
        }
        self.phase = Phase::Next;
    }
}

impl eframe::App for ShotApp {
    fn raw_input_hook(&mut self, _ctx: &egui::Context, raw_input: &mut RawInput) {
        self.clock += 1.0 / 60.0;
        raw_input.time = Some(self.clock);
        raw_input.predicted_dt = 1.0 / 60.0;
        if let Some(events) = self.pending_events.pop_front() {
            raw_input.events.extend(events);
        } else {
            // Keep the pointer where the script left it, regardless of the real mouse.
            raw_input.events.retain(|e| {
                !matches!(
                    e,
                    Event::PointerMoved(_)
                        | Event::PointerButton { .. }
                        | Event::PointerGone
                        | Event::MouseWheel { .. }
                )
            });
        }
    }

    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.world.poll();
        for (path, color) in self.thumbs.poll(ctx) {
            self.thumb_accents.insert(path, color);
        }
        if self.phase == Phase::Capturing {
            self.save_capture(ctx);
        }
        self.advance(ctx);

        let w = &self.world;
        let smart_lists: Vec<(String, String)> = w
            .user
            .smart_lists
            .iter()
            .map(|s| (s.name.clone(), s.query.clone()))
            .collect();
        let snap = UiSnapshot {
            data_generation: w.generation,
            state_generation: 1,
            first_run_complete: true,
            detected_ac_dir: w.install_dir.as_deref(),
            detected_docs_dir: w.docs_dir.as_deref(),
            path_error: None,
            scanning: w.scanning(),
            last_elapsed: w.elapsed,
            platform_label: "Windows",
            cars: &w.cars,
            tracks: &w.tracks,
            warnings: &w.warnings,
            favorite_cars: &w.user.favorite_cars,
            favorite_tracks: &w.user.favorite_tracks,
            thumb_cache_mb: self.thumbs.approx_memory_mb(),
            active_jobs: usize::from(w.scanning()) + self.thumbs.in_flight_len(),
            detail_panel_width: w.user.detail_panel_width,
            brand_aliases: &w.user.brand_aliases,
            smart_lists: &smart_lists,
            drive_status: &DriveStatus::Idle,
            weathers: &w.weathers,
            features: w.features,
            recent_cars: &w.user.recent_cars,
            recent_tracks: &w.user.recent_tracks,
            last_drive: w.user.last_drive.as_ref(),
            driver_name: "Driver",
            nationality: "",
            disabled_mods: &[],
            pending_archive: None,
            installing: false,
            install_error: None,
            undo_toast: None,
            online_generation: if w.online_servers.is_empty() { 0 } else { 1 },
            online_servers: &w.online_servers,
            online_loading: false,
            online_notice: None,
            favorite_servers: &w.user.favorite_servers,
            server_details: None,
            server_details_loading: false,
            best_laps: &std::collections::HashMap::new(),
            evo_mods_dir: None,
            evo_mods: &[],
            evo_error: None,
            ac_settings: &w.ac_settings,
            mod_sizes: &std::collections::HashMap::new(),
            replays: &w.replays,
            setups: &w.setups,
            thumb_accents: &self.thumb_accents,
            update_status: &scrutineer_ui::UpdateStatus::Idle,
        };
        // Actions (launch, favourites, …) are ignored: shots never touch the game or state.
        let _ = self
            .ui
            .update(ctx, &snap, |path| self.thumbs.get_or_request(path));
        ctx.request_repaint();
    }
}

fn fixture_cars() -> Vec<Car> {
    let make = |id: &str, name: &str, brand: &str, class: &str, bhp: f32, kg: f32| Car {
        id: id.into(),
        dir: PathBuf::from(format!("content/cars/{id}")),
        name: name.into(),
        brand: brand.into(),
        class: class.into(),
        country: "Germany".into(),
        author: "Fixtures".into(),
        year: Some("2024".into()),
        year_num: Some(2024),
        tags: vec![class.to_lowercase()],
        description: format!("{name} fixture."),
        specs: CarSpecs {
            bhp: format!("{bhp}bhp"),
            torque: "500Nm".into(),
            weight: format!("{kg}kg"),
            topspeed: "290km/h".into(),
            acceleration: "3.4s 0-100".into(),
            pwratio: format!("{:.2}kg/hp", kg / bhp),
            bhp_num: Some(bhp),
            weight_num: Some(kg),
        },
        power_curve: Vec::new(),
        torque_curve: Vec::new(),
        skins: vec![Skin {
            id: "00_default".into(),
            name: "Default".into(),
            preview: None,
        }],
        preview: None,
        badge: None,
        search_text: format!("{name} {brand} {class}"),
    };
    vec![
        make("fx_gt3", "Apex GT3 Evo", "Apex", "GT3", 560.0, 1250.0),
        make("fx_gt4", "Korsa GT4", "Korsa", "GT4", 430.0, 1400.0),
        make(
            "fx_road",
            "Lumen Roadster",
            "Lumen",
            "Street",
            300.0,
            1100.0,
        ),
        make("fx_drift", "Stahl Drift S", "Stahl", "Drift", 480.0, 1200.0),
    ]
}

fn fixture_tracks() -> Vec<Track> {
    let layout = |id: &str, name: &str, pits: u32| TrackLayout {
        id: id.into(),
        name: name.into(),
        length: "5200m".into(),
        length_m: Some(5200.0),
        pitboxes: pits.to_string(),
        pitboxes_num: Some(pits),
        preview: None,
        outline: None,
    };
    let make = |id: &str, name: &str, layouts: Vec<TrackLayout>| Track {
        id: id.into(),
        dir: PathBuf::from(format!("content/tracks/{id}")),
        name: name.into(),
        country: "Belgium".into(),
        city: "Fixture".into(),
        length: "5200m".into(),
        length_m: Some(5200.0),
        pitboxes: "30".into(),
        pitboxes_num: Some(30),
        tags: vec!["circuit".into()],
        description: format!("{name} fixture."),
        layouts,
        preview: None,
        outline: None,
        search_text: name.into(),
    };
    vec![
        make(
            "fx_ring",
            "Forest Ring",
            vec![layout("gp", "Grand Prix", 30), layout("short", "Short", 20)],
        ),
        make("fx_harbour", "Harbour Street", Vec::new()),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_every_command() {
        let steps = parse_scenario(
            "size 1280 800\ntheme light # comment\nsection drive\nmove 1 2\nclick 3 4\n\
             drag 1 2 3 4\nscroll -200\nscroll -200 5 6\ntype porsche gt3\nkey ctrl+K\n\
             wait 3\nshot hero\n\n# done",
        )
        .unwrap();
        assert_eq!(steps.len(), 12);
        assert!(matches!(steps[2], Step::Section(Section::Drive)));
        assert!(matches!(&steps[8], Step::Type(t) if t == "porsche gt3"));
        assert!(matches!(steps[9], Step::Key(m, Key::K) if m.ctrl));
        assert!(parse_scenario("click 1").is_err());
        assert!(parse_scenario("section nowhere").is_err());
    }
}
