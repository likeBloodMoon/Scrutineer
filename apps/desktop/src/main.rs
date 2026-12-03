#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod state;
mod thumbs;

use std::path::PathBuf;
use std::sync::mpsc::{self, Receiver, TryRecvError};
use std::thread;
use std::time::Duration;

use eframe::egui;
use scrutineer_content::{Car, ScanReport, Track, scan_library, scan_library_cached};
use scrutineer_launch::{DriveOutcome, DriveRequest, LaunchError};
use scrutineer_paths::AcPaths;
use scrutineer_ui::{
    DriveStatus, Locale, Preferences, ScrutineerUi, ThemeMode, UiAction, UiSnapshot, install_fonts,
};

use crate::state::{SavedSmartList, UserState, cache_db_path, open_in_file_manager};
use crate::thumbs::ThumbCache;

fn main() -> eframe::Result {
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
    /// i18n message ID for the last rejected AC folder.
    path_error: Option<&'static str>,
    scanning: bool,
    scan_rx: Option<Receiver<ScanReport>>,
    last_elapsed: Option<Duration>,
    cars: Vec<Car>,
    tracks: Vec<Track>,
    warnings: Vec<String>,
    thumbs: ThumbCache,
    ui: ScrutineerUi,
    /// Bumped when `cars`/`tracks` are replaced, so the UI re-resolves indices.
    data_generation: u64,
    /// Bumped when favourites or brand aliases change, so the UI refreshes filters.
    state_generation: u64,
    applied_zoom: Option<f32>,
    drive_status: DriveStatus,
    drive_rx: Option<Receiver<DriveOutcome>>,
    /// Installed weather presets (`content/weather`).
    weathers: Vec<scrutineer_launch::WeatherPreset>,
    features: scrutineer_launch::GameFeatures,
    /// Driver name / nationality from the player's existing `race.ini`.
    driver: (String, String),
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
            thumbs: ThumbCache::new(ctx.clone()),
            ui: ScrutineerUi::new(),
            data_generation: 0,
            state_generation: 0,
            applied_zoom: None,
            drive_status: DriveStatus::Idle,
            drive_rx: None,
            weathers: Vec::new(),
            features: scrutineer_launch::GameFeatures::default(),
            driver: ("Player".into(), String::new()),
        };
        app.refresh_game_info();
        let prefs = app.saved_preferences();
        app.ui.apply_preferences(&ctx, prefs);

        if app.user_state.first_run_complete {
            app.start_scan(&ctx);
        }
        app
    }

    /// Re-read per-install game info used by Quick Drive.
    fn refresh_game_info(&mut self) {
        self.weathers = self
            .paths
            .as_ref()
            .map(|p| scrutineer_launch::list_weather_presets(&p.install_dir))
            .unwrap_or_default();
        self.features = self
            .paths
            .as_ref()
            .map(|p| scrutineer_launch::detect_features(&p.install_dir))
            .unwrap_or_default();
        if let Some(identity) = self
            .docs_dir
            .as_deref()
            .and_then(scrutineer_launch::read_driver_identity)
        {
            self.driver = identity;
        }
    }

    /// Validate, write `race.ini`, start `acs.exe`, and wait for it on a background thread.
    fn start_drive(&mut self, ctx: &egui::Context, req: DriveRequest) {
        if self.drive_rx.is_some() {
            return;
        }
        if !cfg!(windows) {
            self.drive_status = DriveStatus::Failed {
                key: "drive-err-unsupported",
                detail: None,
            };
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

    fn poll_drive(&mut self) {
        let Some(rx) = &self.drive_rx else {
            return;
        };
        match rx.try_recv() {
            Ok(outcome) => {
                self.drive_status = DriveStatus::Finished(outcome);
                self.drive_rx = None;
            }
            Err(TryRecvError::Disconnected) => {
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
            locale: s
                .locale
                .as_deref()
                .and_then(Locale::from_code)
                .unwrap_or(defaults.locale),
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

    fn handle_actions(&mut self, ctx: &egui::Context, actions: Vec<UiAction>) {
        for action in actions {
            match action {
                UiAction::ConfirmFirstRun => {
                    self.user_state.first_run_complete = true;
                    self.user_state.save();
                    self.start_scan(ctx);
                }
                UiAction::SetAcPath(raw) => {
                    let trimmed = raw.trim();
                    if let Some(valid) = AcPaths::from_install_dir(PathBuf::from(trimmed)) {
                        self.docs_dir = valid.documents_dir();
                        self.paths = Some(valid);
                        self.path_error = None;
                        self.refresh_game_info();
                        self.user_state.custom_ac_path = Some(trimmed.to_string());
                        self.user_state.save();
                        if self.user_state.first_run_complete {
                            self.start_scan(ctx);
                        }
                    } else {
                        self.path_error = Some("err-no-content-dir");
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
                    self.user_state.locale = Some(prefs.locale.code().to_string());
                    self.user_state.save();
                }
                UiAction::StartDrive(req) => self.start_drive(ctx, *req),
                UiAction::RemoveSmartList(idx) => {
                    if idx < self.user_state.smart_lists.len() {
                        self.user_state.smart_lists.remove(idx);
                        self.user_state.save();
                    }
                }
            }
        }
    }
}

impl eframe::App for DesktopApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.poll_scan();
        self.poll_drive();
        self.thumbs.poll(ctx);

        // Zoom multiplies the OS display scale instead of replacing it (HiDPI-safe).
        if self.applied_zoom != Some(self.ui.ui_scale) {
            ctx.set_zoom_factor(self.ui.ui_scale);
            self.applied_zoom = Some(self.ui.ui_scale);
        }

        let platform_label = if cfg!(windows) {
            "Windows"
        } else {
            "Linux (Proton)"
        };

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
            active_jobs: usize::from(self.scanning) + self.thumbs.in_flight_len(),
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
