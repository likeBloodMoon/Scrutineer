#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod laps;
mod platform;
mod state;
mod thumbs;
mod updater;
mod watcher;

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::mpsc::{self, Receiver, Sender, TryRecvError};
use std::thread;
use std::time::{Duration, Instant};

use eframe::egui;
use rayon::prelude::*;
use scrutineer_content::{Car, ScanReport, Track, scan_library, scan_library_cached};
use scrutineer_evo::EvoMod;
use scrutineer_install::{ArchivePreview, DisabledMod, ModKind, ReplayEntry, SetupEntry, UndoOp};
use scrutineer_launch::{
    AcGameSettings, DriveOutcome, DriveRequest, LaunchError, OnlineJoinRequest,
};
use scrutineer_online::{OnlineFetchResult, ServerInfo, ServerLiveDetails};
use scrutineer_paths::AcPaths;
use scrutineer_ui::{
    DriveStatus, Preferences, ScrutineerUi, ThemeMode, UiAction, UiSnapshot, UpdateStatus,
    install_fonts,
};

use crate::laps::{BestLapMap, LapStore};
use crate::state::{
    SavedSmartList, UserState, cache_db_path, laps_db_path, online_cache_path, open_external_url,
    open_in_file_manager, thumb_cache_dir,
};
use crate::thumbs::ThumbCache;
use crate::watcher::LibraryWatcher;

const UNDO_TOAST_TTL: Duration = Duration::from_secs(6);

enum ModJobResult {
    Inspected(Result<ArchivePreview, String>),
    Installed {
        res: Result<(usize, Vec<(ModKind, String)>), String>,
        disabled: Vec<DisabledMod>,
    },
    Toggled {
        res: Result<(String, Option<UndoOp>), String>,
        disabled: Vec<DisabledMod>,
    },
    Deleted {
        res: Result<String, String>,
        disabled: Vec<DisabledMod>,
    },
    Undone {
        res: Result<String, String>,
        disabled: Vec<DisabledMod>,
    },
}

struct GameInfoReport {
    weathers: Vec<scrutineer_launch::WeatherPreset>,
    features: scrutineer_launch::GameFeatures,
    driver: Option<(String, String)>,
    ac_settings: AcGameSettings,
    replays: Vec<ReplayEntry>,
    setups: Vec<SetupEntry>,
    proton_label: Option<String>,
}

enum OnlineJobResult {
    Cached(Vec<ServerInfo>),
    Refreshed(OnlineFetchResult),
    Pings(Vec<(String, u32)>),
    Direct(Result<ServerInfo, String>),
}

fn main() -> eframe::Result {
    let Some(_instance_guard) = platform::SingleInstanceGuard::acquire() else {
        return Ok(());
    };

    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([1280.0, 800.0])
            .with_min_inner_size([960.0, 600.0]),
        ..Default::default()
    };

    eframe::run_native(
        "Scrutineer",
        options,
        Box::new(|cc| {
            install_fonts(&cc.egui_ctx);
            Ok(Box::new(DesktopApp::new(cc.egui_ctx.clone())))
        }),
    )
}

struct DesktopApp {
    user_state: UserState,
    paths: Option<AcPaths>,
    docs_dir: Option<PathBuf>,
    /// Copy ID (`scrutineer_ui::txt`) for the last rejected AC folder.
    path_error: Option<&'static str>,
    scanning: bool,
    scan_rx: Option<Receiver<ScanReport>>,
    last_elapsed: Option<Duration>,
    cars: Vec<Car>,
    tracks: Vec<Track>,
    warnings: Vec<String>,
    thumbs: ThumbCache,
    thumb_accents: HashMap<PathBuf, egui::Color32>,
    ui: ScrutineerUi,
    /// Bumped when `cars`/`tracks` are replaced, so the UI re-resolves indices.
    data_generation: u64,
    /// Bumped when favourites or brand aliases change, so the UI refreshes filters.
    state_generation: u64,
    applied_zoom: Option<f32>,
    drive_status: DriveStatus,
    drive_rx: Option<Receiver<DriveOutcome>>,
    /// `(car_id, track_id, layout_id)` of the currently running session for PB recording.
    active_session: Option<(String, String, String)>,
    lap_store: Option<LapStore>,
    best_laps: BestLapMap,
    /// Installed weather presets (`content/weather`).
    weathers: Vec<scrutineer_launch::WeatherPreset>,
    features: scrutineer_launch::GameFeatures,
    /// Driver name / nationality from the player's existing `race.ini`.
    driver: (String, String),
    /// Debounced filesystem watcher for `content/cars` and `content/tracks`.
    watcher: Option<LibraryWatcher>,
    /// Phase 3: Mod installer & manager state.
    disabled_mods: Vec<DisabledMod>,
    pending_archive: Option<ArchivePreview>,
    installing: bool,
    install_error: Option<String>,
    mod_rx: Option<Receiver<ModJobResult>>,
    undo_toast: Option<(String, UndoOp, Instant)>,
    /// Phase 4: Online server browser state.
    steam_id: Option<String>,
    online_generation: u64,
    online_servers: Vec<ServerInfo>,
    online_loading: bool,
    online_fetched_once: bool,
    online_notice: Option<String>,
    online_tx: Sender<OnlineJobResult>,
    online_rx: Receiver<OnlineJobResult>,
    server_details: Option<ServerLiveDetails>,
    server_details_loading: bool,
    details_rx: Option<Receiver<ServerLiveDetails>>,
    /// Phase 6: AC EVO `.kspkg` car mods state.
    evo_mods_dir: Option<PathBuf>,
    evo_build_mtime: Option<u64>,
    evo_mods: Vec<EvoMod>,
    evo_error: Option<String>,
    /// Core AC & CSP settings (`cfg/*.ini`) + mod disk sizes + replays/setups.
    ac_settings: AcGameSettings,
    game_info_rx: Option<Receiver<GameInfoReport>>,
    mod_sizes: HashMap<String, u64>,
    mod_sizes_rx: Option<Receiver<HashMap<String, u64>>>,
    mod_sizes_gen: Option<u64>,
    replays: Vec<ReplayEntry>,
    setups: Vec<SetupEntry>,
    browse_rx: Option<Receiver<PathBuf>>,
    applied_titlebar_theme: Option<ThemeMode>,
    platform_label: String,
    update_status: UpdateStatus,
    update_rx: Option<Receiver<(bool, updater::UpdateCheckOutcome)>>,
}

impl DesktopApp {
    fn new(ctx: egui::Context) -> Self {
        let user_state = UserState::load();
        let paths = user_state
            .custom_ac_path
            .as_deref()
            .and_then(|p| AcPaths::from_install_dir(PathBuf::from(p)))
            .or_else(AcPaths::detect);
        let docs_dir = paths.as_ref().and_then(AcPaths::documents_dir);

        let watcher = paths
            .as_ref()
            .and_then(|p| LibraryWatcher::start(&p.install_dir, ctx.clone()));
        let disabled_mods = paths
            .as_ref()
            .map(scrutineer_install::list_disabled_mods)
            .unwrap_or_default();

        let lap_store = laps_db_path().and_then(|p| LapStore::open(&p).ok());
        let best_laps = lap_store
            .as_ref()
            .map(LapStore::load_all)
            .unwrap_or_default();
        let evo_mods_dir = scrutineer_evo::detect_evo_mods_dir();
        let evo_build_mtime = scrutineer_evo::detect_evo_build_mtime();
        let evo_mods = evo_mods_dir
            .as_deref()
            .map(|d| scrutineer_evo::scan_evo_mods(d, evo_build_mtime))
            .unwrap_or_default();

        let (online_tx, online_rx) = mpsc::channel();
        let mut app = Self {
            user_state,
            paths,
            docs_dir,
            path_error: None,
            scanning: false,
            scan_rx: None,
            last_elapsed: None,
            cars: Vec::new(),
            tracks: Vec::new(),
            warnings: Vec::new(),
            thumbs: ThumbCache::with_disk_cache(ctx.clone(), thumb_cache_dir()),
            thumb_accents: HashMap::new(),
            ui: ScrutineerUi::new(),
            data_generation: 0,
            state_generation: 0,
            applied_zoom: None,
            drive_status: DriveStatus::Idle,
            drive_rx: None,
            active_session: None,
            lap_store,
            best_laps,
            weathers: Vec::new(),
            features: scrutineer_launch::GameFeatures::default(),
            driver: ("Player".into(), String::new()),
            watcher,
            disabled_mods,
            pending_archive: None,
            installing: false,
            install_error: None,
            mod_rx: None,
            undo_toast: None,
            steam_id: scrutineer_paths::detect_steam_id(),
            online_generation: 0,
            online_servers: Vec::new(),
            online_loading: false,
            online_fetched_once: false,
            online_notice: None,
            online_tx,
            online_rx,
            server_details: None,
            server_details_loading: false,
            details_rx: None,
            evo_mods_dir,
            evo_build_mtime,
            evo_mods,
            evo_error: None,
            ac_settings: AcGameSettings::default(),
            game_info_rx: None,
            mod_sizes: HashMap::new(),
            mod_sizes_rx: None,
            mod_sizes_gen: None,
            replays: Vec::new(),
            setups: Vec::new(),
            browse_rx: None,
            applied_titlebar_theme: None,
            platform_label: if cfg!(windows) {
                "Windows".to_string()
            } else {
                "Linux (Proton)".to_string()
            },
            update_status: UpdateStatus::Idle,
            update_rx: None,
        };
        app.refresh_game_info(&ctx);
        app.start_update_check(&ctx, false);
        let prefs = app.saved_preferences();
        app.ui.apply_preferences(&ctx, prefs);

        if app.user_state.first_run_complete {
            app.start_scan(&ctx);
        }
        app
    }

    /// Re-read per-install game info (weather presets, CSP schemas, replays, setups) off the UI thread
    /// so cold window startup paints its first frame immediately.
    fn refresh_game_info(&mut self, ctx: &egui::Context) {
        let install_dir = self.paths.as_ref().map(|p| p.install_dir.clone());
        let docs_dir = self.docs_dir.clone();
        let (tx, rx) = mpsc::channel();
        let ctx_clone = ctx.clone();
        self.game_info_rx = Some(rx);
        thread::spawn(move || {
            let weathers = install_dir
                .as_deref()
                .map(scrutineer_launch::list_weather_presets)
                .unwrap_or_default();
            let features = install_dir
                .as_deref()
                .map(scrutineer_launch::detect_features)
                .unwrap_or_default();
            let driver = docs_dir
                .as_deref()
                .and_then(scrutineer_launch::read_driver_identity);
            let ac_settings = install_dir
                .as_deref()
                .map(|d| scrutineer_launch::load_game_settings(d, docs_dir.as_deref()))
                .unwrap_or_default();
            let (replays, setups) = match docs_dir.as_deref() {
                Some(docs) => (
                    scrutineer_install::list_replays(docs),
                    scrutineer_install::list_setups(docs),
                ),
                None => (Vec::new(), Vec::new()),
            };
            let proton_label = install_dir
                .as_deref()
                .and_then(scrutineer_launch::detect_active_proton_label);
            let _ = tx.send(GameInfoReport {
                weathers,
                features,
                driver,
                ac_settings,
                replays,
                setups,
                proton_label,
            });
            ctx_clone.request_repaint();
        });
    }

    fn poll_game_info(&mut self) {
        let Some(rx) = &self.game_info_rx else {
            return;
        };
        match rx.try_recv() {
            Ok(info) => {
                self.weathers = info.weathers;
                self.features = info.features;
                if let Some(driver) = info.driver {
                    self.driver = driver;
                }
                self.ac_settings = info.ac_settings;
                self.replays = info.replays;
                self.setups = info.setups;
                if let Some(proton) = info.proton_label {
                    self.platform_label = format!("Linux · {proton}");
                }
                self.state_generation += 1;
                self.game_info_rx = None;
            }
            Err(TryRecvError::Disconnected) => {
                self.game_info_rx = None;
            }
            Err(TryRecvError::Empty) => {}
        }
    }

    /// Validate, write `race.ini`, start `acs.exe` (or Proton on Linux), and wait off-thread.
    fn start_drive(&mut self, ctx: &egui::Context, req: DriveRequest) {
        if self.drive_rx.is_some() {
            return;
        }
        let (Some(paths), Some(docs)) = (self.paths.clone(), self.docs_dir.clone()) else {
            self.drive_status = DriveStatus::Failed {
                key: "drive-err-no-docs",
                detail: None,
            };
            return;
        };
        if scrutineer_paths::steam_running() == Some(false) {
            self.drive_status = DriveStatus::Failed {
                key: "drive-err-steam",
                detail: None,
            };
            return;
        }
        match scrutineer_launch::launch(&paths.install_dir, &docs, &req) {
            Ok(game) => {
                let (tx, rx) = mpsc::channel();
                let ctx_clone = ctx.clone();
                thread::spawn(move || {
                    let _ = tx.send(game.wait(&docs));
                    ctx_clone.request_repaint();
                });
                self.drive_rx = Some(rx);
                self.drive_status = DriveStatus::Running;
                self.active_session = Some((
                    req.car_id.clone(),
                    req.track_id.clone(),
                    req.layout_id.clone().unwrap_or_default(),
                ));
                remember_recent(&mut self.user_state.recent_cars, &req.car_id);
                remember_recent(&mut self.user_state.recent_tracks, &req.track_id);
                self.user_state.last_drive = Some(req);
                self.user_state.save();
            }
            Err(e) => {
                let key = match e {
                    LaunchError::GameExeMissing(_) | LaunchError::Spawn(_) => "drive-err-launch",
                    LaunchError::WriteRaceIni(_) => "drive-err-no-docs",
                };
                self.drive_status = DriveStatus::Failed {
                    key,
                    detail: Some(e.to_string()),
                };
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn start_online_join(
        &mut self,
        ctx: &egui::Context,
        server: ServerInfo,
        car_id: String,
        skin_id: String,
        password: String,
        extended_physics: bool,
        csp_features: Option<String>,
    ) {
        if self.drive_rx.is_some() {
            return;
        }
        let (Some(paths), Some(docs)) = (self.paths.clone(), self.docs_dir.clone()) else {
            self.online_notice =
                Some("Assetto Corsa install or Documents folder not found.".into());
            return;
        };
        if scrutineer_paths::steam_running() == Some(false) {
            self.online_notice = Some("Steam must be running before joining a server.".into());
            return;
        }
        let skin_id = if !skin_id.is_empty() {
            skin_id
        } else {
            self.cars
                .iter()
                .find(|c| c.id == car_id)
                .and_then(|c| c.skins.first())
                .map(|s| s.id.clone())
                .unwrap_or_default()
        };
        if self.steam_id.is_none() {
            self.steam_id = scrutineer_paths::detect_steam_id();
        }
        let tcp_port = if server.tport != 0 {
            server.tport
        } else {
            server.port
        };
        let req = OnlineJoinRequest {
            server_ip: server.ip,
            server_port: tcp_port,
            http_port: server.cport,
            server_name: server.name,
            track_id: server.track_id,
            layout_id: server.layout_id,
            car_id,
            skin_id,
            password,
            guid: self.steam_id.clone().unwrap_or_default(),
            driver_name: self.driver.0.clone(),
            nationality: self.driver.1.clone(),
            extended_physics,
            csp_features,
        };
        match scrutineer_launch::launch_online(&paths.install_dir, &docs, &req) {
            Ok(game) => {
                let (tx, rx) = mpsc::channel();
                let ctx_clone = ctx.clone();
                thread::spawn(move || {
                    let _ = tx.send(game.wait(&docs));
                    ctx_clone.request_repaint();
                });
                self.drive_rx = Some(rx);
                self.drive_status = DriveStatus::Running;
                self.online_notice = Some("Launched Assetto Corsa to join server.".into());
            }
            Err(e) => {
                self.online_notice = Some(format!("Could not join server: {e}"));
            }
        }
    }

    fn poll_mod_job(&mut self, ctx: &egui::Context) {
        let Some(rx) = &self.mod_rx else {
            return;
        };
        match rx.try_recv() {
            Ok(result) => {
                self.installing = false;
                self.mod_rx = None;
                match result {
                    ModJobResult::Inspected(Ok(preview)) => {
                        self.install_error = None;
                        self.pending_archive = Some(preview);
                    }
                    ModJobResult::Inspected(Err(e)) => {
                        self.install_error = Some(e);
                    }
                    ModJobResult::Installed { res, disabled } => {
                        self.disabled_mods = disabled;
                        match res {
                            Ok((total, newly_installed)) => {
                                self.install_error = None;
                                self.pending_archive = None;
                                if !newly_installed.is_empty() {
                                    self.undo_toast = Some((
                                        format!("Installed {total} mod(s)"),
                                        UndoOp::DisableInstalled(newly_installed),
                                        Instant::now() + UNDO_TOAST_TTL,
                                    ));
                                }
                                self.start_scan(ctx);
                            }
                            Err(e) => self.install_error = Some(e),
                        }
                    }
                    ModJobResult::Toggled { res, disabled } => {
                        self.disabled_mods = disabled;
                        match res {
                            Ok((msg, undo)) => {
                                self.install_error = None;
                                if let Some(op) = undo {
                                    self.undo_toast =
                                        Some((msg, op, Instant::now() + UNDO_TOAST_TTL));
                                }
                                self.start_scan(ctx);
                            }
                            Err(e) => self.install_error = Some(e),
                        }
                    }
                    ModJobResult::Deleted { res, disabled } => {
                        self.disabled_mods = disabled;
                        match res {
                            Ok(_) => self.install_error = None,
                            Err(e) => self.install_error = Some(e),
                        }
                    }
                    ModJobResult::Undone { res, disabled } => {
                        self.disabled_mods = disabled;
                        match res {
                            Ok(_) => {
                                self.install_error = None;
                                self.start_scan(ctx);
                            }
                            Err(e) => self.install_error = Some(e),
                        }
                    }
                }
            }
            Err(TryRecvError::Disconnected) => {
                self.installing = false;
                self.mod_rx = None;
            }
            Err(TryRecvError::Empty) => {}
        }
    }

    fn poll_online(&mut self) {
        if let Some(rx) = &self.details_rx {
            match rx.try_recv() {
                Ok(details) => {
                    // Also sync live ping & player count back into the server list row.
                    if let Some(srv) = self
                        .online_servers
                        .iter_mut()
                        .find(|s| s.key() == details.server_key)
                    {
                        if let Some(ms) = details.ping_ms {
                            srv.ping_ms = Some(ms);
                        }
                        if !details.slots.is_empty() {
                            srv.clients =
                                details.slots.iter().filter(|s| s.connected).count() as u32;
                            srv.max_clients = details.slots.len() as u32;
                        }
                    }
                    self.server_details = Some(details);
                    self.server_details_loading = false;
                    self.details_rx = None;
                }
                Err(TryRecvError::Disconnected) => {
                    self.server_details_loading = false;
                    self.details_rx = None;
                }
                Err(TryRecvError::Empty) => {}
            }
        }
        loop {
            match self.online_rx.try_recv() {
                Ok(OnlineJobResult::Cached(servers)) => {
                    if self.online_servers.is_empty() {
                        self.online_servers = servers;
                        self.online_generation += 1;
                    }
                }
                Ok(OnlineJobResult::Refreshed(res)) => {
                    self.online_servers = res.servers;
                    self.online_notice = res.notice;
                    self.online_loading = false;
                    self.online_generation += 1;
                }
                Ok(OnlineJobResult::Pings(pings)) => {
                    let map: std::collections::HashMap<String, u32> = pings.into_iter().collect();
                    for srv in &mut self.online_servers {
                        if let Some(&ms) = map.get(&srv.key()) {
                            srv.ping_ms = Some(ms);
                        }
                    }
                }
                Ok(OnlineJobResult::Direct(Ok(srv))) => {
                    let key = srv.key();
                    if let Some(existing) = self.online_servers.iter_mut().find(|s| s.key() == key)
                    {
                        *existing = srv;
                    } else {
                        self.online_servers.insert(0, srv);
                    }
                    self.online_notice = None;
                    self.online_loading = false;
                    self.online_generation += 1;
                }
                Ok(OnlineJobResult::Direct(Err(e))) => {
                    self.online_notice = Some(e);
                    self.online_loading = false;
                }
                Err(TryRecvError::Disconnected | TryRecvError::Empty) => break,
            }
        }
    }

    fn start_online_refresh(&mut self, ctx: &egui::Context) {
        if self.online_loading {
            return;
        }
        if self.steam_id.is_none() {
            self.steam_id = scrutineer_paths::detect_steam_id();
        }
        let tx = self.online_tx.clone();
        let ctx_clone = ctx.clone();
        let cache = online_cache_path();
        let steam_id = self.steam_id.clone();
        self.online_loading = true;
        self.online_fetched_once = true;
        thread::spawn(move || {
            // 1. Instantly show cached servers if available while live list downloads.
            if let Some(cp) = cache.as_deref()
                && let Some(cached) = scrutineer_online::load_cached_servers(cp)
            {
                let _ = tx.send(OnlineJobResult::Cached(cached));
                ctx_clone.request_repaint();
            }
            // 2. Fetch live server list and send immediately (don't block on pings).
            let res = scrutineer_online::fetch_servers(cache.as_deref(), steam_id.as_deref());
            let servers_for_ping = res.servers.clone();
            let _ = tx.send(OnlineJobResult::Refreshed(res));
            ctx_clone.request_repaint();
            // 3. Stream parallel TCP ping probes in batches of 16 so pings pop in within ~40 ms.
            if !servers_for_ping.is_empty() {
                scrutineer_online::probe_pings_streaming(&servers_for_ping, 80, |batch| {
                    let _ = tx.send(OnlineJobResult::Pings(batch));
                    ctx_clone.request_repaint();
                });
            }
        });
    }

    fn start_direct_probe(&mut self, ctx: &egui::Context, addr: String) {
        let (ip, port) = match addr.rsplit_once(':') {
            Some((h, p)) => (
                h.trim().to_string(),
                p.trim().parse::<u16>().unwrap_or(8081),
            ),
            None => (addr.trim().to_string(), 8081),
        };
        let tx = self.online_tx.clone();
        let ctx_clone = ctx.clone();
        self.online_loading = true;
        thread::spawn(move || {
            let res = scrutineer_online::probe_direct_server(&ip, port).map(|mut s| {
                if s.ping_ms.is_none() {
                    s.ping_ms = scrutineer_online::probe_ping(&s.ip, s.cport);
                }
                s
            });
            let _ = tx.send(OnlineJobResult::Direct(res));
            ctx_clone.request_repaint();
        });
    }

    fn poll_drive(&mut self) {
        let Some(rx) = &self.drive_rx else {
            return;
        };
        match rx.try_recv() {
            Ok(outcome) => {
                if let (Some(best_ms), Some((car_id, track_id, layout_id))) =
                    (outcome.best_lap_ms, self.active_session.take())
                    && let Some(store) = &self.lap_store
                    && store.record(
                        &car_id,
                        &track_id,
                        &layout_id,
                        best_ms,
                        outcome.laps_completed,
                    )
                {
                    self.best_laps
                        .insert((car_id, track_id, layout_id), best_ms);
                }
                self.drive_status = DriveStatus::Finished(outcome);
                self.drive_rx = None;
            }
            Err(TryRecvError::Disconnected) => {
                self.active_session = None;
                self.drive_status = DriveStatus::Finished(DriveOutcome::default());
                self.drive_rx = None;
            }
            Err(TryRecvError::Empty) => {}
        }
    }

    fn start_scan(&mut self, ctx: &egui::Context) {
        let Some(paths) = self.paths.clone() else {
            return;
        };
        let (tx, rx) = mpsc::channel();
        let ctx_clone = ctx.clone();
        self.scanning = true;
        self.scan_rx = Some(rx);
        self.thumbs.clear();

        let cache_db = cache_db_path();
        thread::spawn(move || {
            let report = match cache_db {
                Some(db) => scan_library_cached(&paths, &db),
                None => scan_library(&paths),
            };
            let _ = tx.send(report);
            ctx_clone.request_repaint();
        });
    }

    fn saved_preferences(&self) -> Preferences {
        let defaults = Preferences::default();
        let s = &self.user_state;
        Preferences {
            theme_mode: s
                .theme
                .as_deref()
                .and_then(ThemeMode::from_code)
                .unwrap_or(defaults.theme_mode),
            ui_scale: s.ui_scale.unwrap_or(defaults.ui_scale),
            reduce_motion: s.reduce_motion,
            gamepad_enabled: s.gamepad_enabled,
        }
    }

    fn poll_scan(&mut self) {
        let Some(rx) = &self.scan_rx else {
            return;
        };
        match rx.try_recv() {
            Ok(report) => {
                self.scanning = false;
                self.scan_rx = None;
                self.last_elapsed = Some(report.elapsed);
                self.cars = report.cars;
                self.tracks = report.tracks;
                self.warnings = report.warnings;
                self.data_generation += 1;
                // Mod sizes are computed lazily when the user opens the Mods tab.
                self.mod_sizes_gen = None;
            }
            Err(TryRecvError::Disconnected) => {
                // The scan thread died (panicked) without sending a report.
                self.scanning = false;
                self.scan_rx = None;
                self.warnings
                    .push("Library scan failed unexpectedly. Try Rescan.".to_string());
            }
            Err(TryRecvError::Empty) => {}
        }
    }

    fn start_mod_size_calc(&mut self, ctx: &egui::Context) {
        let mut dirs: Vec<(String, PathBuf)> =
            Vec::with_capacity(self.cars.len() + self.tracks.len());
        for c in &self.cars {
            dirs.push((format!("car:{}", c.id), c.dir.clone()));
        }
        for t in &self.tracks {
            dirs.push((format!("track:{}", t.id), t.dir.clone()));
        }
        let (tx, rx) = mpsc::channel();
        let ctx_clone = ctx.clone();
        self.mod_sizes_rx = Some(rx);
        self.mod_sizes_gen = Some(self.data_generation);
        thread::spawn(move || {
            let sizes: HashMap<String, u64> = dirs
                .into_par_iter()
                .map(|(k, dir)| (k, scrutineer_install::dir_size_bytes(&dir)))
                .collect();
            let _ = tx.send(sizes);
            ctx_clone.request_repaint();
        });
    }

    fn poll_mod_sizes(&mut self) {
        let Some(rx) = &self.mod_sizes_rx else {
            return;
        };
        match rx.try_recv() {
            Ok(sizes) => {
                self.mod_sizes = sizes;
                self.mod_sizes_rx = None;
            }
            Err(TryRecvError::Disconnected) => {
                self.mod_sizes_rx = None;
            }
            Err(TryRecvError::Empty) => {}
        }
    }

    fn apply_ac_path(&mut self, ctx: &egui::Context, raw: &str) {
        let trimmed = raw.trim();
        if let Some(valid) = AcPaths::from_install_dir(PathBuf::from(trimmed)) {
            self.docs_dir = valid.documents_dir();
            self.watcher = LibraryWatcher::start(&valid.install_dir, ctx.clone());
            self.disabled_mods = scrutineer_install::list_disabled_mods(&valid);
            self.paths = Some(valid);
            self.path_error = None;
            self.refresh_game_info(ctx);
            self.user_state.custom_ac_path = Some(trimmed.to_string());
            self.user_state.save();
            if self.user_state.first_run_complete {
                self.start_scan(ctx);
            }
        } else {
            self.path_error = Some("err-no-content-dir");
        }
    }

    fn poll_browse_path(&mut self, ctx: &egui::Context) {
        let Some(rx) = &self.browse_rx else {
            return;
        };
        match rx.try_recv() {
            Ok(dir) => {
                self.browse_rx = None;
                let text = dir.to_string_lossy().into_owned();
                self.ui.settings_path_input = text.clone();
                self.apply_ac_path(ctx, &text);
            }
            Err(TryRecvError::Disconnected) => {
                self.browse_rx = None;
            }
            Err(TryRecvError::Empty) => {}
        }
    }

    fn start_update_check(&mut self, ctx: &egui::Context, user_initiated: bool) {
        if self.update_rx.is_some() {
            return;
        }
        if user_initiated {
            self.update_status = UpdateStatus::Checking;
        }
        let (tx, rx) = mpsc::channel();
        let ctx_clone = ctx.clone();
        self.update_rx = Some(rx);
        thread::spawn(move || {
            let outcome = updater::check_latest_release();
            let _ = tx.send((user_initiated, outcome));
            ctx_clone.request_repaint();
        });
    }

    fn poll_update_check(&mut self) {
        let Some(rx) = &self.update_rx else {
            return;
        };
        match rx.try_recv() {
            Ok((user_initiated, outcome)) => {
                self.update_rx = None;
                self.update_status = match outcome {
                    updater::UpdateCheckOutcome::Available { version, url } => {
                        UpdateStatus::Available { version, url }
                    }
                    updater::UpdateCheckOutcome::UpToDate => {
                        if user_initiated {
                            UpdateStatus::UpToDate
                        } else {
                            UpdateStatus::Idle
                        }
                    }
                    updater::UpdateCheckOutcome::Unavailable(msg) => {
                        if user_initiated {
                            UpdateStatus::Error(msg)
                        } else {
                            UpdateStatus::Idle
                        }
                    }
                };
            }
            Err(TryRecvError::Disconnected) => {
                self.update_rx = None;
            }
            Err(TryRecvError::Empty) => {}
        }
    }

    fn handle_actions(&mut self, ctx: &egui::Context, actions: Vec<UiAction>) {
        for action in actions {
            match action {
                UiAction::ConfirmFirstRun => {
                    self.user_state.first_run_complete = true;
                    self.user_state.save();
                    self.start_scan(ctx);
                }
                UiAction::SetAcPath(raw) => {
                    self.apply_ac_path(ctx, &raw);
                }
                UiAction::BrowseAcPath => {
                    if self.browse_rx.is_none() {
                        let initial = self.paths.as_ref().map(|p| p.install_dir.clone());
                        let (tx, rx) = mpsc::channel();
                        let ctx_clone = ctx.clone();
                        self.browse_rx = Some(rx);
                        thread::spawn(move || {
                            if let Some(dir) = platform::pick_folder_dialog(initial.as_deref()) {
                                let _ = tx.send(dir);
                                ctx_clone.request_repaint();
                            }
                        });
                    }
                }
                UiAction::Rescan => self.start_scan(ctx),
                UiAction::OpenFolder(path) => open_in_file_manager(&path),
                UiAction::CopyText(text) => ctx.copy_text(text),
                UiAction::ToggleFavoriteCar(id) => {
                    self.user_state.toggle_car_favorite(&id);
                    self.state_generation += 1;
                }
                UiAction::ToggleFavoriteTrack(id) => {
                    self.user_state.toggle_track_favorite(&id);
                    self.state_generation += 1;
                }
                UiAction::SetDetailPanelWidth(w) => {
                    self.user_state.detail_panel_width = Some(w);
                    self.user_state.save();
                }
                UiAction::SetBrandAlias { key, display_name } => {
                    self.user_state.brand_aliases.insert(key, display_name);
                    self.user_state.save();
                    self.state_generation += 1;
                }
                UiAction::PinSmartList { name, query } => {
                    if !self.user_state.smart_lists.iter().any(|s| s.query == query) {
                        self.user_state
                            .smart_lists
                            .push(SavedSmartList { name, query });
                        self.user_state.save();
                    }
                }
                UiAction::SetPreferences(prefs) => {
                    self.user_state.theme = Some(prefs.theme_mode.code().to_string());
                    self.user_state.ui_scale = Some(prefs.ui_scale);
                    self.user_state.reduce_motion = prefs.reduce_motion;
                    self.user_state.gamepad_enabled = prefs.gamepad_enabled;
                    self.user_state.save();
                    platform::sync_titlebar_theme(prefs.theme_mode == ThemeMode::Dark);
                    self.applied_titlebar_theme = Some(prefs.theme_mode);
                }
                UiAction::StartDrive(req) => self.start_drive(ctx, *req),
                UiAction::RemoveSmartList(idx) => {
                    if idx < self.user_state.smart_lists.len() {
                        self.user_state.smart_lists.remove(idx);
                        self.user_state.save();
                    }
                }
                UiAction::DropArchive(path) => {
                    let Some(paths) = self.paths.clone() else {
                        self.install_error =
                            Some("Set your Assetto Corsa folder before installing mods.".into());
                        continue;
                    };
                    if self.installing {
                        continue;
                    }
                    let (tx, rx) = mpsc::channel();
                    let ctx_clone = ctx.clone();
                    self.installing = true;
                    self.install_error = None;
                    self.mod_rx = Some(rx);
                    thread::spawn(move || {
                        let res = scrutineer_install::inspect_archive(&path, &paths);
                        let _ = tx.send(ModJobResult::Inspected(res));
                        ctx_clone.request_repaint();
                    });
                }
                UiAction::ToggleArchiveItem(idx) => {
                    if let Some(preview) = &mut self.pending_archive
                        && let Some(item) = preview.items.get_mut(idx)
                    {
                        item.selected = !item.selected;
                    }
                }
                UiAction::DismissArchivePreview => {
                    self.pending_archive = None;
                    self.install_error = None;
                }
                UiAction::InstallPendingArchive => {
                    let (Some(paths), Some(preview)) =
                        (self.paths.clone(), self.pending_archive.clone())
                    else {
                        continue;
                    };
                    if self.installing {
                        continue;
                    }
                    let (tx, rx) = mpsc::channel();
                    let ctx_clone = ctx.clone();
                    self.installing = true;
                    self.install_error = None;
                    self.mod_rx = Some(rx);
                    thread::spawn(move || {
                        let res = scrutineer_install::install_preview(&preview, &paths);
                        let disabled = scrutineer_install::list_disabled_mods(&paths);
                        let _ = tx.send(ModJobResult::Installed { res, disabled });
                        ctx_clone.request_repaint();
                    });
                }
                UiAction::SetModEnabled { kind, id, enabled } => {
                    let Some(paths) = self.paths.clone() else {
                        continue;
                    };
                    if self.installing {
                        continue;
                    }
                    let (tx, rx) = mpsc::channel();
                    let ctx_clone = ctx.clone();
                    self.installing = true;
                    self.mod_rx = Some(rx);
                    thread::spawn(move || {
                        let res = scrutineer_install::set_mod_enabled(&paths, kind, &id, enabled)
                            .map(|()| {
                                let verb = if enabled { "Enabled" } else { "Disabled" };
                                let undo = (!enabled).then(|| UndoOp::ReEnable {
                                    kind,
                                    id: id.clone(),
                                });
                                (format!("{verb} {id}"), undo)
                            });
                        let disabled = scrutineer_install::list_disabled_mods(&paths);
                        let _ = tx.send(ModJobResult::Toggled { res, disabled });
                        ctx_clone.request_repaint();
                    });
                }
                UiAction::DeleteDisabledMod { kind, id } => {
                    let Some(paths) = self.paths.clone() else {
                        continue;
                    };
                    if self.installing {
                        continue;
                    }
                    let (tx, rx) = mpsc::channel();
                    let ctx_clone = ctx.clone();
                    self.installing = true;
                    self.mod_rx = Some(rx);
                    thread::spawn(move || {
                        let res = scrutineer_install::delete_disabled_mod(&paths, kind, &id)
                            .map(|()| format!("Deleted {id}"));
                        let disabled = scrutineer_install::list_disabled_mods(&paths);
                        let _ = tx.send(ModJobResult::Deleted { res, disabled });
                        ctx_clone.request_repaint();
                    });
                }
                UiAction::UndoLastToast => {
                    let (Some(paths), Some((_, op, _))) =
                        (self.paths.clone(), self.undo_toast.take())
                    else {
                        continue;
                    };
                    if self.installing {
                        continue;
                    }
                    let (tx, rx) = mpsc::channel();
                    let ctx_clone = ctx.clone();
                    self.installing = true;
                    self.mod_rx = Some(rx);
                    thread::spawn(move || {
                        let res = scrutineer_install::apply_undo(&paths, &op);
                        let disabled = scrutineer_install::list_disabled_mods(&paths);
                        let _ = tx.send(ModJobResult::Undone { res, disabled });
                        ctx_clone.request_repaint();
                    });
                }
                UiAction::RefreshOnline => self.start_online_refresh(ctx),
                UiAction::ProbeDirectServer(addr) => self.start_direct_probe(ctx, addr),
                UiAction::ToggleFavoriteServer(key) => {
                    self.user_state.toggle_server_favorite(&key);
                    self.state_generation += 1;
                }
                UiAction::JoinServer {
                    server,
                    car_id,
                    skin_id,
                    password,
                    extended_physics,
                    csp_features,
                } => self.start_online_join(
                    ctx,
                    *server,
                    car_id,
                    skin_id,
                    password,
                    extended_physics,
                    csp_features,
                ),
                UiAction::OpenUrl(url) => open_external_url(&url),
                UiAction::InspectServer { ip, cport } => {
                    let (tx, rx) = mpsc::channel();
                    let ctx_clone = ctx.clone();
                    let steam_id = self.steam_id.clone();
                    self.server_details_loading = true;
                    self.details_rx = Some(rx);
                    thread::spawn(move || {
                        let details = scrutineer_online::fetch_server_details(
                            &ip,
                            cport,
                            steam_id.as_deref(),
                        );
                        let _ = tx.send(details);
                        ctx_clone.request_repaint();
                    });
                }
                UiAction::SaveVideoAudio(va) => {
                    if let Some(docs) = self.docs_dir.as_deref()
                        && scrutineer_launch::save_video_audio(docs, &va).is_ok()
                    {
                        self.ac_settings.video_audio = va;
                    }
                }
                UiAction::SaveFfb(ffb) => {
                    if let Some(docs) = self.docs_dir.as_deref()
                        && scrutineer_launch::save_ffb(docs, &ffb).is_ok()
                    {
                        self.ac_settings.ffb = ffb;
                    }
                }
                UiAction::SaveAssists(assists) => {
                    if let Some(docs) = self.docs_dir.as_deref()
                        && scrutineer_launch::save_assists(docs, &assists).is_ok()
                    {
                        self.ac_settings.assists = assists;
                    }
                }
                UiAction::SaveCspSetting {
                    file,
                    section,
                    key,
                    value,
                } => {
                    if let Some(docs) = self.docs_dir.as_deref()
                        && scrutineer_launch::save_csp_setting(docs, &file, &section, &key, &value)
                            .is_ok()
                        && let Some(m) = self
                            .ac_settings
                            .csp_modules
                            .iter_mut()
                            .find(|m| m.file == file)
                    {
                        if section.eq_ignore_ascii_case("BASIC")
                            && key.eq_ignore_ascii_case("ENABLED")
                        {
                            m.enabled = value == "1";
                        } else {
                            for sec in &mut m.sections {
                                if sec.id.eq_ignore_ascii_case(&section) {
                                    for item in &mut sec.items {
                                        if item.key.eq_ignore_ascii_case(&key) {
                                            item.value = value.clone();
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
                UiAction::DeleteReplay(path) => {
                    if scrutineer_install::delete_replay(&path).is_ok()
                        && let Some(docs) = self.docs_dir.as_deref()
                    {
                        self.replays = scrutineer_install::list_replays(docs);
                    }
                }
                UiAction::ClearCaches => {
                    self.thumbs.clear_disk_cache();
                    if let Some(db) = cache_db_path() {
                        let _ = std::fs::remove_file(&db);
                        let _ = std::fs::remove_file(db.with_extension("sqlite-wal"));
                        let _ = std::fs::remove_file(db.with_extension("sqlite-shm"));
                    }
                    if let Some(oc) = online_cache_path() {
                        let _ = std::fs::remove_file(oc);
                    }
                    self.online_servers.clear();
                    self.online_fetched_once = false;
                    self.online_generation += 1;
                    self.start_scan(ctx);
                }
                UiAction::InstallEvoKspkg(path) => {
                    let Some(dir) = self.evo_mods_dir.as_deref() else {
                        self.evo_error =
                            Some("Assetto Corsa EVO folder (Saved Games/ACE) not found.".into());
                        continue;
                    };
                    match scrutineer_evo::install_kspkg(&path, dir) {
                        Ok(_) => {
                            self.evo_error = None;
                            self.evo_mods =
                                scrutineer_evo::scan_evo_mods(dir, self.evo_build_mtime);
                        }
                        Err(e) => self.evo_error = Some(e),
                    }
                }
                UiAction::SetEvoModEnabled { file_name, enabled } => {
                    if let Some(dir) = self.evo_mods_dir.as_deref() {
                        match scrutineer_evo::set_evo_mod_enabled(dir, &file_name, enabled) {
                            Ok(()) => {
                                self.evo_error = None;
                                self.evo_mods =
                                    scrutineer_evo::scan_evo_mods(dir, self.evo_build_mtime);
                            }
                            Err(e) => self.evo_error = Some(e),
                        }
                    }
                }
                UiAction::DeleteDisabledEvoMod(file_name) => {
                    if let Some(dir) = self.evo_mods_dir.as_deref() {
                        match scrutineer_evo::delete_disabled_evo_mod(dir, &file_name) {
                            Ok(()) => {
                                self.evo_error = None;
                                self.evo_mods =
                                    scrutineer_evo::scan_evo_mods(dir, self.evo_build_mtime);
                            }
                            Err(e) => self.evo_error = Some(e),
                        }
                    }
                }
                UiAction::CheckForUpdates => {
                    self.start_update_check(ctx, true);
                }
            }
        }
    }
}

impl eframe::App for DesktopApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.poll_scan();
        self.poll_game_info();
        self.poll_mod_sizes();
        self.poll_drive();
        self.poll_mod_job(ctx);
        self.poll_online();
        self.poll_browse_path(ctx);
        self.poll_update_check();
        for (path, color) in self.thumbs.poll(ctx) {
            self.thumb_accents.insert(path, color);
        }

        // Keep the native Windows titlebar dark/light chrome synchronized with Scrutineer's theme.
        if self.applied_titlebar_theme != Some(self.ui.theme_mode) {
            platform::sync_titlebar_theme(self.ui.theme_mode == ThemeMode::Dark);
            self.applied_titlebar_theme = Some(self.ui.theme_mode);
        }

        // Compute per-mod disk sizes lazily in parallel only when the user opens Mods.
        if self.ui.section == scrutineer_ui::Section::Mods
            && !self.scanning
            && self.mod_sizes_rx.is_none()
            && self.mod_sizes_gen != Some(self.data_generation)
            && (!self.cars.is_empty() || !self.tracks.is_empty())
        {
            self.start_mod_size_calc(ctx);
        }

        // Auto-fetch the Kunos lobby the first time the user opens the Online section.
        if self.ui.section == scrutineer_ui::Section::Online
            && !self.online_fetched_once
            && !self.online_loading
        {
            self.start_online_refresh(ctx);
        }

        // Auto-rescan when files in content/cars or content/tracks change on disk.
        if !self.scanning
            && !self.installing
            && self.user_state.first_run_complete
            && self.watcher.as_ref().is_some_and(|w| w.poll_changed())
        {
            self.start_scan(ctx);
        }

        // Expire undo toast after TTL without polling at 60 fps.
        if let Some((_, _, expires)) = &self.undo_toast {
            let now = Instant::now();
            if now >= *expires {
                self.undo_toast = None;
            } else {
                ctx.request_repaint_after(*expires - now);
            }
        }

        // Zoom multiplies the OS display scale instead of replacing it (HiDPI-safe).
        if self.applied_zoom != Some(self.ui.ui_scale) {
            ctx.set_zoom_factor(self.ui.ui_scale);
            self.applied_zoom = Some(self.ui.ui_scale);
        }

        let platform_label = self.platform_label.as_str();

        let smart_lists: Vec<(String, String)> = self
            .user_state
            .smart_lists
            .iter()
            .map(|s| (s.name.clone(), s.query.clone()))
            .collect();

        let snap = UiSnapshot {
            data_generation: self.data_generation,
            state_generation: self.state_generation,
            first_run_complete: self.user_state.first_run_complete,
            detected_ac_dir: self.paths.as_ref().map(|p| p.install_dir.as_path()),
            detected_docs_dir: self.docs_dir.as_deref(),
            path_error: self.path_error,
            scanning: self.scanning,
            last_elapsed: self.last_elapsed,
            platform_label,
            cars: &self.cars,
            tracks: &self.tracks,
            warnings: &self.warnings,
            favorite_cars: &self.user_state.favorite_cars,
            favorite_tracks: &self.user_state.favorite_tracks,
            thumb_cache_mb: self.thumbs.approx_memory_mb(),
            active_jobs: usize::from(self.scanning)
                + usize::from(self.installing)
                + usize::from(self.online_loading)
                + self.thumbs.in_flight_len(),
            detail_panel_width: self.user_state.detail_panel_width,
            brand_aliases: &self.user_state.brand_aliases,
            smart_lists: &smart_lists,
            drive_status: &self.drive_status,
            weathers: &self.weathers,
            features: self.features,
            recent_cars: &self.user_state.recent_cars,
            recent_tracks: &self.user_state.recent_tracks,
            last_drive: self.user_state.last_drive.as_ref(),
            driver_name: &self.driver.0,
            nationality: &self.driver.1,
            disabled_mods: &self.disabled_mods,
            pending_archive: self.pending_archive.as_ref(),
            installing: self.installing,
            install_error: self.install_error.as_deref(),
            undo_toast: self.undo_toast.as_ref().map(|(m, _, _)| m.as_str()),
            online_generation: self.online_generation,
            online_servers: &self.online_servers,
            online_loading: self.online_loading,
            online_notice: self.online_notice.as_deref(),
            favorite_servers: &self.user_state.favorite_servers,
            server_details: self.server_details.as_ref(),
            server_details_loading: self.server_details_loading,
            best_laps: &self.best_laps,
            evo_mods_dir: self.evo_mods_dir.as_deref(),
            evo_mods: &self.evo_mods,
            evo_error: self.evo_error.as_deref(),
            ac_settings: &self.ac_settings,
            mod_sizes: &self.mod_sizes,
            replays: &self.replays,
            setups: &self.setups,
            thumb_accents: &self.thumb_accents,
            update_status: &self.update_status,
        };

        let actions = self
            .ui
            .update(ctx, &snap, |path| self.thumbs.get_or_request(path));
        self.handle_actions(ctx, actions);
    }
}

/// Move `id` to the front of a most-recently-used list (capped).
fn remember_recent(list: &mut Vec<String>, id: &str) {
    const MAX_RECENT: usize = 12;
    list.retain(|x| x != id);
    list.insert(0, id.to_string());
    list.truncate(MAX_RECENT);
}
